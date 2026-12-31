//! Being there right after signing in. Explorer starts what is under `Run` one after the other, and the last of a
//! long list waits for all others. A task of the user's own does not stand in that queue.
//! It only makes the start earlier: whether there is one at all is still decided by the entry under `Run`.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;

/// Stands for the user, whatever their name is.
fn user() -> Result<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        // Aligned, and larger than any of them.
        let (mut b, mut n) = ([0u64; 32], 0);
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(t);
        r?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s)?;
        let out = s.to_string();
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        Ok(out?)
    }
}
/// Tasks of all users are in one place.
fn name(user: &str) -> BSTR {
    BSTR::from(format!("KJH Clean {user}"))
}
fn folder() -> Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}

fn escaped(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
/// With the rights of the user and no more. What a task gets by default would be wrong for something that stays:
/// little of the processor and the disk, not on battery, and an end after three days.
fn task(user: &str, exe: &str, args: &str) -> String {
    let (exe, args) = (escaped(exe), escaped(args));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>KJH Clean</Author><Description>Abre o KJH Clean logo depois de entrar no Windows.</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><AllowHardTerminate>false</AllowHardTerminate><IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings><AllowStartOnDemand>true</AllowStartOnDemand><Enabled>true</Enabled><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
<Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>{args}</Arguments></Exec></Actions>
</Task>"#
    )
}

/// Start this whenever the user signs in. Nothing happens where that is so already.
pub fn set(exe: &str, args: &str) -> Result<()> {
    let user = user()?;
    let (folder, name) = (folder()?, name(&user));
    unsafe {
        let same = |t: IRegisteredTask| t.Xml().is_ok_and(|x| x.to_string().contains(&format!("<Command>{}</Command>", escaped(exe))));
        if folder.GetTask(&name).is_ok_and(same) {
            return Ok(());
        }
        let none = VARIANT::default();
        folder.RegisterTask(&name, &BSTR::from(task(&user, exe, args)), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(|_| ())
    }
}
pub fn clear() -> Result<()> {
    let user = user()?;
    unsafe { folder()?.DeleteTask(&name(&user), 0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_path_cannot_become_part_of_the_task() {
        let t = task("S-1-5-21-1", r"C:\a & b\<x>\kjh-clean.exe", "--logon");
        assert!(t.contains(r"<Command>C:\a &amp; b\&lt;x&gt;\kjh-clean.exe</Command><Arguments>--logon</Arguments>"));
        assert!(t.contains("LeastPrivilege") && !t.contains("Password"));
    }
    #[test]
    fn the_user_is_known() {
        assert!(user().unwrap().starts_with("S-1-5-"));
    }
}
