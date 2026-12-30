//! How hard the graphics card works, out of what Windows counts: one number for every program on every engine of every card.

/// The engine an entry like `pid_4_luid_0x0_0x1_phys_0_eng_3_engtype_3D` is about, whichever program uses it.
fn engine(name: &str) -> Option<&str> {
    let (pid, rest) = name.strip_prefix("pid_")?.split_once('_')?;
    pid.bytes().all(|b| b.is_ascii_digit()).then_some(rest)
}

/// The load of the busiest engine, 0–1, which is what the Task Manager calls the load of the card.
/// `None` when there is no engine at all.
pub fn busiest<'a>(all: impl IntoIterator<Item = (&'a str, f64)>) -> Option<f32> {
    let mut sums = std::collections::HashMap::new();
    for (name, percent) in all {
        if let Some(e) = engine(name).filter(|_| percent.is_finite()) {
            *sums.entry(e).or_insert(0.0) += percent.max(0.0);
        }
    }
    sums.into_values().reduce(f64::max).map(|v| (v / 100.0).min(1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_on_one_engine_add_up_and_engines_do_not() {
        let e = |pid: u32, n: u32, kind: &str| format!("pid_{pid}_luid_0x00000000_0x0000C5B7_phys_0_eng_{n}_engtype_{kind}");
        let all = [(e(4, 0, "3D"), 20.0), (e(812, 0, "3D"), 25.0), (e(812, 1, "Copy"), 30.0), (e(4, 2, "VideoDecode"), f64::NAN)];
        let v = busiest(all.iter().map(|(n, v)| (n.as_str(), *v))).unwrap();
        assert!((v - 0.45).abs() < 1e-6, "{v}");
        let over = [(e(1, 0, "3D"), 80.0), (e(2, 0, "3D"), 60.0)];
        assert_eq!(busiest(over.iter().map(|(n, v)| (n.as_str(), *v))), Some(1.0));
    }
    #[test]
    fn no_card_is_not_an_idle_card() {
        assert_eq!(busiest([]), None);
        assert_eq!(busiest([("_Total", 12.0), ("pid_x_eng", 3.0)]), None);
        assert_eq!(busiest([("pid_4_luid_0_eng_0", 0.0)]), Some(0.0));
    }
}
