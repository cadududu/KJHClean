//! How warm the parts of the computer are.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Processor,
    Graphics,
    Disk,
    /// Whatever the maker of the board calls a thermal zone. On some desktops it never moves.
    Board,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: Sensor,
    pub name: String,
    pub celsius: f32,
    /// The letters of what is on a disk.
    pub letters: Vec<char>,
}

impl Part {
    /// `None` for what no sensor means: an empty reading, or one out of this world.
    pub fn new(kind: Sensor, name: &str, celsius: f32) -> Option<Part> {
        (celsius > 0.0 && celsius <= 125.0).then(|| Part { kind, name: name.trim().into(), celsius, letters: vec![] })
    }
    /// 0–1, where the colours of a load fit: from 0.8 on it is warm, from 0.92 on too hot.
    pub fn load(&self) -> f32 {
        let limit = match self.kind {
            Sensor::Processor | Sensor::Graphics => 100.0,
            Sensor::Disk => 75.0,
            Sensor::Board => 105.0,
        };
        (self.celsius / limit).clamp(0.0, 1.0)
    }
}

/// The one that stands for all of them: the closest to its limit. The board only counts when nothing else speaks.
pub fn hottest(parts: &[Part]) -> Option<&Part> {
    parts.iter().max_by(|a, b| (a.kind != Sensor::Board).cmp(&(b.kind != Sensor::Board)).then(a.load().total_cmp(&b.load())))
}

/// The warmest of a kind.
pub fn warmest(parts: &[Part], kind: Sensor) -> Option<&Part> {
    parts.iter().filter(|p| p.kind == kind).max_by(|a, b| a.celsius.total_cmp(&b.celsius))
}
/// What the bar shows: processor and graphics card, or whatever there is when neither tells.
pub fn leading(parts: &[Part]) -> Vec<&Part> {
    let two: Vec<_> = [Sensor::Processor, Sensor::Graphics].into_iter().filter_map(|k| warmest(parts, k)).collect();
    if two.is_empty() {
        hottest(parts).into_iter().collect()
    } else {
        two
    }
}

/// So much of what Core Temp shares with other programs is looked at.
pub const SHARED: usize = 2686;
/// The warmest core, from what Core Temp shares while it is open. It lies there without gaps: 256 loads, 128 limits,
/// how many cores and processors, 256 temperatures, four numbers, a name of 100 letters, and two switches.
pub fn core_temp(b: &[u8]) -> Option<f32> {
    let four = |at: usize| Some(<[u8; 4]>::try_from(b.get(at..at + 4)?).unwrap());
    let int = |at| four(at).map(u32::from_le_bytes);
    let (cores, chips) = (int(1536)? as usize, int(1540)? as usize);
    let all = cores.checked_mul(chips).filter(|n| (1..=256).contains(n) && chips <= 128)?;
    let (fahrenheit, below) = (*b.get(2684)? != 0, *b.get(2685)? != 0);
    let temps = (0..all).filter_map(|n| {
        let t = f32::from_le_bytes(four(1544 + n * 4)?);
        // Some only tell how far they are from their limit.
        let t = if below { int(1024 + n / cores * 4)? as f32 - t } else { t };
        Some(if fahrenheit { (t - 32.0) / 1.8 } else { t })
    });
    temps.filter(|t| t.is_finite()).reduce(f32::max)
}

/// From the status a SATA disk keeps about itself (SCT, log 0xE0).
pub fn sct(b: &[u8]) -> Option<f32> {
    let version = u16::from_le_bytes([*b.first()?, *b.get(1)?]);
    let now = *b.get(200)? as i8;
    (matches!(version, 2 | 3) && now > 0).then_some(now as f32)
}

/// From the statistics of a SATA disk about its temperature (log 4, page 5).
pub fn statistics(b: &[u8]) -> Option<f32> {
    // The upper two bits: it has such a number, and the number is good.
    let (page, now, state) = (*b.get(2)?, *b.get(8)? as i8, *b.get(15)?);
    (page == 5 && state & 0xc0 == 0xc0 && now > 0).then_some(now as f32)
}
/// From the health of an NVMe disk (log 2), in Kelvin.
pub fn health(b: &[u8]) -> Option<f32> {
    let kelvin = u16::from_le_bytes([*b.get(1)?, *b.get(2)?]);
    (kelvin > 273).then(|| (kelvin - 273) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonsense_is_no_temperature() {
        for t in [0.0, -273.0, 6553.5, f32::NAN, f32::INFINITY] {
            assert_eq!(Part::new(Sensor::Graphics, "x", t), None, "{t}");
        }
        assert_eq!(Part::new(Sensor::Disk, " SSD ", 41.0).unwrap().name, "SSD");
    }
    #[test]
    fn processor_and_graphics_lead() {
        let p = |k, t| Part::new(k, "", t).unwrap();
        let all = [p(Sensor::Disk, 70.0), p(Sensor::Graphics, 40.0), p(Sensor::Graphics, 50.0), p(Sensor::Processor, 45.0)];
        assert_eq!(leading(&all), [&all[3], &all[2]]);
        assert_eq!(leading(&all[..1]), [&all[0]]);
        assert!(leading(&[]).is_empty());
    }
    #[test]
    fn core_temp_is_understood() {
        let mut b = vec![0u8; SHARED];
        let mut put = |at: usize, v: [u8; 4]| b[at..at + 4].copy_from_slice(&v);
        put(1024, 95u32.to_le_bytes());
        put(1536, 2u32.to_le_bytes());
        put(1540, 1u32.to_le_bytes());
        put(1544, 41f32.to_le_bytes());
        put(1548, 47f32.to_le_bytes());
        put(1552, 90f32.to_le_bytes());
        assert_eq!(core_temp(&b), Some(47.0), "the third is no core");
        b[2685] = 1;
        assert_eq!(core_temp(&b), Some(54.0));
        assert_eq!(core_temp(&b[..2000]), None);
        assert_eq!(core_temp(&[0; SHARED]), None);
        assert_eq!(core_temp(&[255; SHARED]), None);
    }
    #[test]
    fn disks_keep_a_status() {
        let mut b = vec![0u8; 512];
        assert_eq!(sct(&b), None);
        (b[0], b[200]) = (3, 38);
        assert_eq!(sct(&b), Some(38.0));
        b[200] = 0x80;
        assert_eq!(sct(&b), None);
        assert_eq!(sct(&b[..9]), None);
        let mut b = vec![0u8; 512];
        (b[2], b[8], b[15]) = (5, 41, 0xc0);
        assert_eq!(statistics(&b), Some(41.0));
        b[15] = 0x80;
        assert_eq!(statistics(&b), None);
        (b[1], b[2]) = (0x41, 1);
        assert_eq!(health(&b), Some(48.0));
        assert_eq!(health(&[0; 512]), None);
    }
    #[test]
    fn the_closest_to_its_limit_stands_for_all() {
        let p = |k, t| Part::new(k, "", t).unwrap();
        let all = [p(Sensor::Board, 100.0), p(Sensor::Graphics, 65.0), p(Sensor::Disk, 62.0)];
        assert_eq!(hottest(&all), Some(&all[2]), "65 is nothing for a graphics card, 62 is warm for a disk");
        assert_eq!(hottest(&all[..1]), Some(&all[0]));
        assert_eq!(hottest(&[]), None);
    }
}
