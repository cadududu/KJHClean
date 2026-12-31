//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_compose::Bitmap;
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// How many bytes of pictures stay in memory once nothing shows them any more.
const KEPT: usize = 24 << 20;

/// The pictures that have been loaded, and when each was last painted. `None`: on its way, or there is none.
#[derive(Default)]
pub struct Pictures {
    all: HashMap<String, (Option<Rc<Bitmap>>, Cell<u64>)>,
    bytes: usize,
    round: u64,
}
impl Pictures {
    pub fn get(&self, key: &str) -> Option<Option<Rc<Bitmap>>> {
        self.all.get(key).map(|(b, used)| {
            used.set(self.round);
            b.clone()
        })
    }
    /// Was it there before?
    pub fn insert(&mut self, key: String, b: Option<Rc<Bitmap>>) -> bool {
        self.bytes += weight(&b);
        let old = self.all.insert(key, (b, Cell::new(self.round)));
        self.bytes -= old.as_ref().map_or(0, |o| weight(&o.0));
        old.is_some()
    }
    pub fn remove(&mut self, key: &str) {
        self.bytes -= self.all.remove(key).map_or(0, |o| weight(&o.0));
    }
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.all.retain(|k, _| keep(k));
        self.bytes = self.all.values().map(|p| weight(&p.0)).sum();
    }
    pub fn count(&self, which: impl Fn(&str) -> bool) -> usize {
        self.all.keys().filter(|k| which(k)).count()
    }
    pub fn full(&self) -> bool {
        self.bytes > KEPT
    }
    /// Everything with pictures in it is about to be painted.
    pub fn begin(&mut self) {
        self.round += 1;
    }
    /// It has been painted: what was not asked for is not on show. If there is too much, the longest unused goes.
    pub fn end(&mut self) {
        if !self.full() {
            return;
        }
        // Those of the background programs come from outside and cannot be asked for again.
        let mut idle: Vec<_> = self.all.iter().filter(|(k, p)| p.1.get() < self.round && p.0.is_some() && !k.starts_with("tray:")).map(|(k, p)| (p.1.get(), k.clone())).collect();
        idle.sort();
        for (_, k) in idle {
            // Some room to spare, so that this does not come up with every picture.
            if self.bytes <= KEPT / 4 * 3 {
                break;
            }
            self.remove(&k);
        }
    }
}
fn weight(b: &Option<Rc<Bitmap>>) -> usize {
    b.as_ref().map_or(0, |b| b.bgra.len())
}

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One megabyte.
    fn big() -> Option<Rc<Bitmap>> {
        Some(Bitmap::new(512, 512, vec![0; 1 << 20]))
    }
    #[test]
    fn only_what_is_out_of_sight_goes_and_the_oldest_first() {
        let mut p = Pictures::default();
        p.insert("tray:0".into(), big());
        for i in 0..22 {
            p.begin();
            p.insert(format!("{i}"), big());
        }
        p.begin();
        p.get("0");
        p.end();
        assert_eq!(p.count(|_| true), 23, "there is still room");
        p.insert("a".into(), big());
        p.insert("b".into(), big());
        assert!(p.full());
        p.begin();
        p.get("0");
        p.end();
        assert_eq!(p.count(|_| true), 18);
        assert!(p.get("0").is_some() && p.get("tray:0").is_some() && p.get("b").is_some());
        assert!(p.get("1").is_none());
    }
    #[test]
    fn what_is_on_show_stays_however_much_it_is() {
        let mut p = Pictures::default();
        for i in 0..40 {
            p.insert(format!("{i}"), big());
        }
        p.begin();
        for i in 0..40 {
            p.get(&format!("{i}"));
        }
        p.end();
        assert_eq!(p.count(|_| true), 40);
        p.begin();
        p.end();
        assert_eq!(p.count(|_| true), 18);
    }
    #[test]
    fn the_bytes_add_up() {
        let mut p = Pictures::default();
        assert!(!p.insert("a".into(), None));
        assert!(p.insert("a".into(), big()));
        p.insert("a".into(), big());
        p.insert("b".into(), big());
        assert_eq!(p.bytes, 2 << 20);
        p.retain(|k| k == "b");
        assert_eq!(p.bytes, 1 << 20);
        p.remove("b");
        p.remove("b");
        assert_eq!(p.bytes, 0);
    }
}
