//! Settings written by older versions, by those versions themselves. Whoever updates keeps all of them.
use smooth_core::config::Config;
use std::path::PathBuf;
use toml::{Table, Value};

const OLD: [(&str, &str); 3] = [("0.5.60", include_str!("antigas/0.5.60.toml")), ("0.5.80", include_str!("antigas/0.5.80.toml")), ("0.5.90", include_str!("antigas/0.5.90.toml"))];

/// What was in the old file and is no longer the same in the new one. What is new may be there too.
fn lost(at: &str, old: &Value, new: Option<&Value>, out: &mut Vec<String>) {
    match (old, new) {
        (Value::Table(a), Some(Value::Table(b))) => a.iter().for_each(|(k, v)| lost(&format!("{at}.{k}"), v, b.get(k), out)),
        (Value::Array(a), Some(Value::Array(b))) if a.len() == b.len() => a.iter().zip(b).enumerate().for_each(|(i, (x, y))| lost(&format!("{at}[{i}]"), x, Some(y), out)),
        (a, Some(b)) if a == b => {}
        (a, b) => out.push(format!("{at}: {a} -> {b:?}")),
    }
}
fn place(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("kjh-antigas-{name}-{}.toml", std::process::id()))
}

#[test]
fn nothing_is_lost_in_two_starts_after_an_update() {
    for (version, text) in OLD {
        let old: Table = text.parse().unwrap();
        let p = place(version);
        std::fs::write(&p, text).unwrap();
        let first = Config::load(&p);
        first.save(&p).unwrap();
        let second = Config::load(&p);
        second.save(&p).unwrap();
        let now: Table = std::fs::read_to_string(&p).unwrap().parse().unwrap();
        std::fs::remove_file(&p).unwrap();
        assert!(first == second, "{version}");
        let mut out = vec![];
        lost("", &Value::Table(old), Some(&Value::Table(now)), &mut out);
        assert!(out.is_empty(), "{version}: {out:#?}");
    }
}

/// What came later is as it was before there was a choice.
#[test]
fn what_is_new_starts_as_it_was() {
    for (version, text) in OLD {
        let (c, d) = (Config::parse(text), Config::default());
        let new = |b: &smooth_core::config::Bar| (b.locked, b.picture, b.app_spacing, b.mark, b.air, b.growth, b.magnify_speed, b.timely.clone());
        assert_eq!(new(&c.bar), new(&d.bar), "{version}");
    }
}
