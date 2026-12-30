//! Only trying: `--try` works in a folder of its own that is gone afterwards, so nothing it writes, wherever
//! in the program that happens, reaches the profile of the user.
use smooth_core::config::Config;
use smooth_core::store::write_atomic;
use smooth_platform::util;
use std::path::{Path, PathBuf};

fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("kjh-clean-try-{:016x}", crate::guard::number(&util::profile_dir())))
}
/// Whatever a trial that did not end properly has left. Only for the one copy that runs.
pub fn clean() {
    let _ = std::fs::remove_dir_all(folder());
}
/// From here on all data goes into that folder.
pub fn begin() -> std::io::Result<()> {
    clean();
    let to = folder();
    prepare(&util::profile_dir(), &to)?;
    util::redirect(to);
    Ok(())
}
/// The look of the user comes along, but nothing they have written, copied or done.
fn prepare(profile: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut c = Config::default();
    if profile.join("config.toml").exists() {
        // From a copy: a file that cannot be read is renamed by whoever loads it.
        std::fs::copy(profile.join("config.toml"), to.join("config.toml"))?;
        c = Config::load(&to.join("config.toml"));
    }
    // Copies are not collected unless somebody asks for it here.
    c.feeds.clipboard = false;
    c.general.welcomed = true;
    c.save(&to.join("config.toml"))
}
/// Make these settings the real ones.
pub fn keep(c: &Config) -> std::io::Result<()> {
    keep_in(c, &util::profile_dir(), &util::data_dir())
}
fn keep_in(c: &Config, profile: &Path, from: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(profile)?;
    let mut c = c.clone();
    // That it was off here was not a choice of the user.
    let own = profile.join("config.toml");
    c.feeds.clipboard |= if own.exists() { Config::load(&own).feeds.clipboard } else { Config::default().feeds.clipboard };
    // Pictures chosen meanwhile would be gone with the folder.
    for p in c.bar.icons.values_mut() {
        let old = PathBuf::from(&*p);
        if let (true, Some(name)) = (old.starts_with(from), old.file_name()) {
            let new = profile.join(name);
            write_atomic(&new, &std::fs::read(&old)?)?;
            *p = new.to_string_lossy().into_owned();
        }
    }
    c.save(&own)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Edge;
    #[test]
    fn the_profile_changes_only_when_asked() {
        let d = std::env::temp_dir().join(format!("kjh-trial-test-{}", std::process::id()));
        let (own, to) = (d.join("own"), d.join("try"));
        std::fs::create_dir_all(&own).unwrap();
        let mut c = Config::default();
        c.bar.edge = Edge::Top;
        c.save(&own.join("config.toml")).unwrap();
        std::fs::write(own.join("todos.json"), "mine").unwrap();
        let was = std::fs::read(own.join("config.toml")).unwrap();

        prepare(&own, &to).unwrap();
        let mut c = Config::load(&to.join("config.toml"));
        assert!(c.bar.edge == Edge::Top && !c.feeds.clipboard && !to.join("todos.json").exists());
        c.bar.edge = Edge::Left;
        std::fs::write(to.join("start-button-1.png"), "png").unwrap();
        c.bar.icons.insert("start".into(), to.join("start-button-1.png").to_string_lossy().into_owned());
        c.save(&to.join("config.toml")).unwrap();
        assert_eq!(std::fs::read(own.join("config.toml")).unwrap(), was);

        keep_in(&c, &own, &to).unwrap();
        std::fs::remove_dir_all(&to).unwrap();
        let kept = Config::load(&own.join("config.toml"));
        assert!(kept.bar.edge == Edge::Left && kept.feeds.clipboard);
        assert_eq!(std::fs::read_to_string(&kept.bar.icons["start"]).unwrap(), "png");
        assert_eq!(std::fs::read_to_string(own.join("todos.json")).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(d);
    }
}
