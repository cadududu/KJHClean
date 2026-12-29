//! Programs people talk with, by the names of their files.

const TALK: &[&str] = &["discord.exe", "discordptb.exe", "discordcanary.exe", "vesktop.exe", "teamspeak.exe", "ts3client_win64.exe", "ts3client_win32.exe", "mumble.exe", "zoom.exe"];

/// Whether what uses the microphone is such a program. Anything else that listens is no call.
pub fn talks(path: &str) -> bool {
    path.rsplit('\\').next().is_some_and(|n| TALK.iter().any(|t| n.eq_ignore_ascii_case(t)))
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
}
