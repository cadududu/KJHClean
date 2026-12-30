//! Which app a process belongs to, so that a list shows apps and not their helpers.
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct Member {
    pub parent: u32,
    pub exe: String,
    /// When it started, on any clock that is the same for all.
    pub born: u64,
    /// It opens programs that are not its own, as the Explorer does.
    pub opener: bool,
}

/// Longer chains than this are not real.
const DEPTH: usize = 8;

fn name(exe: &str) -> &str {
    exe.rsplit('\\').next().unwrap_or(exe)
}

/// `child` lives in the folder of `parent` or below. Games live inside the folder of Steam and are not part of it.
fn inside(child: &str, parent: &str) -> bool {
    let Some(at) = parent.rfind('\\') else { return false };
    let (child, folder) = (child.to_lowercase(), parent[..=at].to_lowercase());
    child.strip_prefix(&folder).is_some_and(|rest| !rest.starts_with(r"steamapps\"))
}

/// The process that `pid` works for: itself when it is an app of its own.
pub fn owner(all: &HashMap<u32, Member>, pid: u32) -> u32 {
    let mut at = pid;
    for _ in 0..DEPTH {
        let Some(m) = all.get(&at) else { break };
        let Some(p) = all.get(&m.parent) else { break };
        // Windows gives the number of a process that ended to a new one, which is then no parent.
        if m.parent == at || p.born > m.born || p.exe.is_empty() {
            break;
        }
        // Many apps draw themselves with the browser of Windows, which has a folder of its own.
        let web = name(&m.exe).eq_ignore_ascii_case("msedgewebview2.exe") && !name(&p.exe).eq_ignore_ascii_case("svchost.exe");
        if !web && (p.opener || !inside(&m.exe, &p.exe)) {
            break;
        }
        at = m.parent;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(rows: &[(u32, u32, &str, u64)]) -> HashMap<u32, Member> {
        rows.iter().map(|r| (r.0, Member { parent: r.1, exe: r.2.into(), born: r.3, opener: r.2.starts_with(r"C:\Windows\") })).collect()
    }

    #[test]
    fn helpers_count_for_their_app() {
        let a = all(&[
            (10, 1, r"C:\Windows\explorer.exe", 1),
            (20, 10, r"C:\Program Files (x86)\Steam\steam.exe", 2),
            (21, 20, r"C:\Program Files (x86)\Steam\bin\cef\steamwebhelper.exe", 3),
            (22, 21, r"c:\program files (x86)\steam\bin\cef\steamwebhelper.exe", 4),
            (30, 10, r"C:\Program Files\WindowsApps\WhatsApp\WhatsApp.Root.exe", 2),
            (31, 30, r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1\msedgewebview2.exe", 3),
            (32, 31, r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1\msedgewebview2.exe", 4),
        ]);
        assert_eq!([20, 21, 22].map(|p| owner(&a, p)), [20; 3]);
        assert_eq!([30, 31, 32].map(|p| owner(&a, p)), [30; 3]);
    }

    #[test]
    fn apps_do_not_count_for_what_opened_them() {
        let a = all(&[
            (10, 1, r"C:\Windows\explorer.exe", 1),
            (11, 10, r"C:\Windows\System32\notepad.exe", 2),
            (20, 10, r"D:\Steam\steam.exe", 2),
            (23, 20, r"D:\Steam\steamapps\common\Hades\Hades.exe", 3),
            (24, 23, r"D:\Steam\steamapps\common\Hades\crash\report.exe", 4),
            (40, 20, r"C:\Programa\outro.exe", 5),
        ]);
        assert_eq!([11, 20, 23, 24, 40].map(|p| owner(&a, p)), [11, 20, 23, 23, 40]);
    }

    #[test]
    fn numbers_used_again_and_circles() {
        let a = all(&[(5, 6, r"C:\A\a.exe", 1), (6, 7, r"C:\A\b.exe", 9), (7, 6, r"C:\A\c.exe", 9), (8, 8, r"C:\A\d.exe", 1)]);
        assert_eq!(owner(&a, 5), 5);
        assert_eq!(owner(&a, 8), 8);
        assert_eq!(owner(&a, 99), 99);
        let _ = owner(&a, 6);
    }
}
