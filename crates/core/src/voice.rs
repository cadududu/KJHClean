//! Programs people talk with, by the names of their files.

const TALK: &[&str] = &["discord.exe", "discordptb.exe", "discordcanary.exe", "vesktop.exe", "teamspeak.exe", "ts3client_win64.exe", "ts3client_win32.exe", "mumble.exe", "zoom.exe"];

/// Whether what uses the microphone is such a program. Anything else that listens is no call.
pub fn talks(path: &str) -> bool {
    path.rsplit('\\').next().is_some_and(|n| TALK.iter().any(|t| n.eq_ignore_ascii_case(t)))
}

/// The calls that go on, the one that began last at the end.
#[derive(Default)]
pub struct Calls(Vec<(String, i64)>);
impl Calls {
    /// What records and what plays now. Some let go of the microphone while they are muted, so a call goes on as long
    /// as its program plays. Returns what is over and what is new.
    pub fn look(&mut self, records: &[&str], plays: &[&str], now: i64) -> (Vec<String>, Vec<String>) {
        let has = |l: &[&str], exe: &str| l.iter().any(|o| o.eq_ignore_ascii_case(exe));
        let mut over = vec![];
        self.0.retain(|c| {
            let on = has(records, &c.0) || has(plays, &c.0);
            if !on {
                over.push(c.0.clone());
            }
            on
        });
        let mut new: Vec<String> = vec![];
        for r in records {
            if !self.0.iter().any(|c| c.0.eq_ignore_ascii_case(r)) {
                self.0.push((r.to_string(), now));
                new.push(r.to_string());
            }
        }
        (over, new)
    }
    pub fn any(&self, f: impl Fn(&str) -> bool) -> bool {
        self.0.iter().any(|c| f(&c.0))
    }
    /// Some programs hold the microphone all day, so the one that took it last is where somebody talks.
    pub fn now(&self) -> Option<&(String, i64)> {
        self.0.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_programs_for_talking() {
        for yes in [r"C:\L\Discord\app-1.0.9215\Discord.exe", r"C:\Program Files\TeamSpeak 3 Client\ts3client_win64.exe", r"C:\L\TeamSpeak\TeamSpeak.exe"] {
            assert!(talks(yes), "{yes}");
        }
        for no in [r"C:\L\Discord\Update.exe", r"C:\Discord.exe\obs64.exe", "Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", ""] {
            assert!(!talks(no), "{no}");
        }
    }
    #[test]
    fn the_last_call_is_shown_and_then_the_one_before() {
        let (ts, dc) = (r"C:\T\TeamSpeak.exe", r"C:\D\Discord.exe");
        let mut c = Calls::default();
        assert_eq!(c.look(&[ts], &[ts], 10), (vec![], vec![ts.to_string()]));
        assert_eq!(c.look(&[ts, dc], &[ts, dc], 50).1, [dc]);
        assert_eq!(c.now(), Some(&(dc.to_string(), 50)));
        // Muted, and still listening.
        assert_eq!(c.look(&[ts], &[ts, dc], 60), (vec![], vec![]));
        assert_eq!(c.now().unwrap().1, 50);
        assert_eq!(c.look(&[r"c:\t\teamspeak.exe"], &[], 70).0, [dc]);
        assert_eq!(c.now(), Some(&(ts.to_string(), 10)));
        // Playing alone is no call.
        assert_eq!(c.look(&[], &[], 80).0, [ts]);
        assert_eq!(c.look(&[], &[dc], 90), (vec![], vec![]));
        assert_eq!(c.now(), None);
    }
}
