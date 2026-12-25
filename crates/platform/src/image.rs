//! Pictures in and out of memory: icons, files, bitmaps.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Premultiplied BGRA.
#[derive(Clone, PartialEq)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}
impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.w, self.h)
    }
}

/// More pixels than this are not taken into memory as they are: 400 MB, more than nine 4K screens side by side.
pub const MOST: u64 = 100_000_000;
/// The same for a picture that is only read to make a small one of it.
const MOST_SCALED: u64 = 500_000_000;
/// A file with a picture that comes from another program.
pub const LONGEST: usize = 256 << 20;

/// How many bytes such a picture takes, if it is one and not too big.
pub(crate) fn room(w: u32, h: u32) -> Option<usize> {
    let n = w as u64 * h as u64;
    (n > 0 && n <= MOST).then(|| n as usize * 4)
}
fn too_big() -> Error {
    Error::new(E_INVALIDARG, "the picture is too big")
}

impl Pixels {
    /// As many bytes as its size says, and not too many.
    pub(crate) fn sound(&self) -> bool {
        room(self.w, self.h) == Some(self.bgra.len())
    }
    pub fn rgba(&self) -> Vec<u8> {
        self.bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()
    }
    /// Shrink by averaging; used for colour extraction and blurring.
    pub fn shrink(&self, w: u32, h: u32) -> Pixels {
        let (w, h) = (w.clamp(1, self.w.max(1)) as usize, h.clamp(1, self.h.max(1)) as usize);
        let (from_w, from_h) = (self.w as usize, self.h as usize);
        if self.bgra.len() != from_w * from_h * 4 || self.bgra.is_empty() {
            return Pixels { w: 1, h: 1, bgra: vec![0; 4] };
        }
        let mut out = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let (y0, y1) = (y * from_h / h, ((y + 1) * from_h / h).max(y * from_h / h + 1));
            for x in 0..w {
                let (x0, x1) = (x * from_w / w, ((x + 1) * from_w / w).max(x * from_w / w + 1));
                let mut s = [0u64; 4];
                for yy in y0..y1 {
                    for p in self.bgra[(yy * from_w + x0) * 4..(yy * from_w + x1) * 4].as_chunks::<4>().0 {
                        for i in 0..4 {
                            s[i] += p[i] as u64;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u64;
                out.extend(s.map(|v| (v / n) as u8));
            }
        }
        Pixels { w: w as u32, h: h as u32, bgra: out }
    }
    /// Three box passes: close to a Gaussian and fast.
    pub fn blur(&mut self, radius: usize) {
        let (w, h) = (self.w as usize, self.h as usize);
        if w == 0 || h == 0 || radius == 0 {
            return;
        }
        let mut tmp = vec![0u8; self.bgra.len()];
        let pass = |src: &[u8], dst: &mut [u8], n: usize, lines: usize, step: usize, line: usize| {
            for l in 0..lines {
                let at = |i: isize| l * line + (i.clamp(0, n as isize - 1) as usize) * step;
                for c in 0..4 {
                    let r = radius as isize;
                    let mut sum: u32 = (-r..=r).map(|i| src[at(i) + c] as u32).sum();
                    for i in 0..n as isize {
                        dst[at(i) + c] = (sum / (2 * r as u32 + 1)) as u8;
                        sum = sum + src[at(i + r + 1) + c] as u32 - src[at(i - r) + c] as u32;
                    }
                }
            }
        };
        for _ in 0..3 {
            pass(&self.bgra, &mut tmp, w, h, 4, w * 4);
            pass(&tmp, &mut self.bgra, h, w, w * 4, 4);
        }
    }
}

pub(crate) fn wic() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}
fn copy_out(f: &IWICImagingFactory, src: &IWICBitmapSource, max: u32) -> Result<Pixels> {
    unsafe {
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(E_FAIL.into());
        }
        // What the file says about itself may be a lie, so it is asked before anything is made for it.
        if w as u64 * h as u64 > MOST_SCALED {
            return Err(too_big());
        }
        let mut src = src.clone();
        if max > 0 && w.max(h) > max {
            let k = max as f64 / w.max(h) as f64;
            (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
            let s = f.CreateBitmapScaler()?;
            s.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
            src = s.cast()?;
        }
        let size = room(w, h).ok_or_else(too_big)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut bgra = vec![0u8; size];
        c.CopyPixels(std::ptr::null(), w * 4, &mut bgra)?;
        Ok(Pixels { w, h, bgra })
    }
}
/// Decode a picture file, scaled down so that its longer side is at most `max` (0: as it is).
pub fn load(path: &str, max: u32) -> Result<Pixels> {
    unsafe {
        let f = wic()?;
        let d = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        // Icon files hold several sizes; take the biggest.
        let mut best: Option<(u32, IWICBitmapFrameDecode)> = None;
        for i in 0..d.GetFrameCount()?.min(16) {
            let fr = d.GetFrame(i)?;
            let (mut w, mut h) = (0, 0);
            fr.GetSize(&mut w, &mut h)?;
            if best.as_ref().is_none_or(|b| w > b.0) {
                best = Some((w, fr));
            }
        }
        let (_, fr) = best.ok_or(Error::from(E_FAIL))?;
        copy_out(&f, &fr.cast()?, max)
    }
}
pub fn decode(bytes: &[u8], max: u32) -> Result<Pixels> {
    if bytes.len() > LONGEST {
        return Err(too_big());
    }
    unsafe {
        let f = wic()?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        copy_out(&f, &d.GetFrame(0)?.cast()?, max)
    }
}
pub fn save_png(path: &std::path::Path, p: &Pixels) -> Result<()> {
    if !p.sound() {
        return Err(E_INVALIDARG.into());
    }
    // Half a picture must not be taken for a whole one later.
    encode(path, p).inspect_err(|_| {
        let _ = std::fs::remove_file(path);
    })
}
fn encode(path: &std::path::Path, p: &Pixels) -> Result<()> {
    unsafe {
        let f = wic()?;
        let bmp = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.bgra)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&bmp, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let s = f.CreateStream()?;
        s.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut fr = None;
        e.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
        let fr = fr.ok_or(Error::from(E_FAIL))?;
        fr.Initialize(None)?;
        fr.SetSize(p.w, p.h)?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        fr.SetPixelFormat(&mut fmt)?;
        fr.WriteSource(&c, std::ptr::null())?;
        fr.Commit()?;
        e.Commit()
    }
}

/// Pixels of a GDI bitmap. Frees nothing.
pub fn from_hbitmap(b: HBITMAP) -> Option<Pixels> {
    unsafe {
        let mut m = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as _)) == 0 || m.bmWidth <= 0 || m.bmHeight == 0 || m.bmHeight == i32::MIN {
            return None;
        }
        let (w, h) = (m.bmWidth, m.bmHeight.abs());
        let size = room(w as u32, h as u32)?;
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bgra = vec![0u8; size];
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(bgra.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        (n != 0).then_some(Pixels { w: w as u32, h: h as u32, bgra })
    }
}
fn premultiply(p: &mut Pixels) {
    for q in p.bgra.as_chunks_mut::<4>().0 {
        let a = q[3] as u32;
        for c in &mut q[..3] {
            *c = (*c as u32 * a / 255) as u8;
        }
    }
}
pub fn from_hicon(icon: HICON) -> Option<Pixels> {
    unsafe {
        let mut i = ICONINFO::default();
        GetIconInfo(icon, &mut i).ok()?;
        let color = (!i.hbmColor.is_invalid()).then(|| from_hbitmap(i.hbmColor)).flatten();
        let mask = from_hbitmap(i.hbmMask);
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
        let mut p = color?;
        if p.bgra.as_chunks::<4>().0.iter().all(|q| q[3] == 0) {
            // An old icon without alpha: the mask says what is transparent.
            let m = mask?;
            for (q, m) in p.bgra.as_chunks_mut::<4>().0.iter_mut().zip(m.bgra.as_chunks::<4>().0) {
                q[3] = if m[0] == 0 { 255 } else { 0 };
            }
        }
        premultiply(&mut p);
        Some(p)
    }
}
/// Trim transparent margins, so icons from different sources end up the same size.
pub fn trim(p: Pixels) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let on = |x: usize, y: usize| p.bgra[(y * w + x) * 4 + 3] > 12;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if on(x, y) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x1 <= x0 {
        return p;
    }
    // Keep it square and centred.
    let s = (x1 - x0).max(y1 - y0);
    if s * 100 >= w.max(h) * 92 {
        return p;
    }
    let (cx, cy) = (x0 + x1, y0 + y1);
    let mut out = vec![0u8; s * s * 4];
    for y in 0..s {
        for x in 0..s {
            let (sx, sy) = ((cx + 2 * x) as isize - s as isize, (cy + 2 * y) as isize - s as isize);
            let (sx, sy) = (sx / 2, sy / 2);
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                let i = (sy as usize * w + sx as usize) * 4;
                out[(y * s + x) * 4..][..4].copy_from_slice(&p.bgra[i..i + 4]);
            }
        }
    }
    Pixels { w: s as u32, h: s as u32, bgra: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn com() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }
    fn png(w: u32, h: u32) -> Vec<u8> {
        let p = std::env::temp_dir().join(format!("kjh-{}-{w}x{h}-{:?}.png", std::process::id(), std::thread::current().id()));
        save_png(&p, &Pixels { w, h, bgra: (0..w * h * 4).map(|i| if i % 4 == 3 { 255 } else { (i * 7) as u8 }).collect() }).unwrap();
        let b = std::fs::read(&p).unwrap();
        std::fs::remove_file(&p).unwrap();
        b
    }
    /// The same picture that says it has another size.
    fn claims(b: &[u8], w: u32, h: u32) -> Vec<u8> {
        let mut b = b.to_vec();
        b[16..20].copy_from_slice(&w.to_be_bytes());
        b[20..24].copy_from_slice(&h.to_be_bytes());
        let crc = !b[12..29].iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        b[29..33].copy_from_slice(&crc.to_be_bytes());
        b
    }
    #[test]
    fn enormous_pictures_are_refused_before_they_are_read() {
        com();
        let b = png(20, 10);
        assert_eq!(decode(&claims(&b, 20, 10), 0).map(|p| (p.w, p.h)).unwrap(), (20, 10));
        let since = std::time::Instant::now();
        for (w, h) in [(60_000, 60_000), (0x7fff_ffff, 0x7fff_ffff), (0x4000_0000, 1), (0, 0), (100_000, 100_000)] {
            assert!(decode(&claims(&b, w, h), 0).is_err() && decode(&claims(&b, w, h), 96).is_err(), "{w}x{h}");
        }
        assert!(since.elapsed().as_secs() < 5);
        assert!(room(10_000, 10_000).is_some() && room(10_001, 10_000).is_none() && room(u32::MAX, u32::MAX).is_none() && room(0, 5).is_none());
    }
    #[test]
    fn broken_pictures_do_no_harm() {
        com();
        let b = png(20, 10);
        let mut seed = 0x9E37_79B9u32;
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % n
        };
        for n in 0..1500 {
            let mut c = b.clone();
            for _ in 0..1 + n % 4 {
                let at = roll(c.len());
                c[at] = roll(256) as u8;
            }
            c.truncate(if n % 3 == 0 { roll(c.len()) } else { c.len() });
            if let Ok(p) = decode(&c, [0, 8][n % 2]) {
                assert!(p.sound());
            }
        }
        for bad in [&b""[..], b"\x89PNG\r\n\x1a\n", b"BM", &[0; 100]] {
            assert!(decode(bad, 0).is_err());
        }
    }
    #[test]
    fn sizes_that_do_not_fit_the_pixels() {
        com();
        let bad = Pixels { w: 100_000, h: 100_000, bgra: vec![0; 16] };
        assert_eq!(bad.shrink(4, 4).bgra.len(), 4);
        assert_eq!(Pixels { w: 0, h: 0, bgra: vec![] }.shrink(4, 4).bgra.len(), 4);
        let p = std::env::temp_dir().join(format!("kjh-never-{}.png", std::process::id()));
        assert!(save_png(&p, &bad).is_err() && !p.exists());
        assert!(from_hbitmap(HBITMAP::default()).is_none() && from_hicon(HICON::default()).is_none());
    }
    #[test]
    fn trimming_keeps_the_drawing() {
        let mut p = Pixels { w: 32, h: 32, bgra: vec![0; 32 * 32 * 4] };
        for y in 12..20 {
            for x in 8..24 {
                p.bgra[(y * 32 + x) * 4 + 3] = 255;
            }
        }
        let t = trim(p);
        assert_eq!((t.w, t.h), (16, 16));
        assert_eq!(t.bgra.as_chunks::<4>().0.iter().filter(|q| q[3] == 255).count(), 8 * 16);
    }
    #[test]
    fn blur_keeps_brightness() {
        let mut p = Pixels { w: 40, h: 20, bgra: vec![100; 40 * 20 * 4] };
        p.blur(6);
        assert!(p.bgra.iter().all(|v| *v == 100));
        assert_eq!(p.shrink(4, 4).bgra, vec![100; 64]);
    }
}
