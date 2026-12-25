//! Private things on disk: sealed by Windows with a key of the signed-in user. Another user of this
//! computer, a copy of the folder or a stolen disk shows nothing. Programs the same user runs could
//! still ask Windows to open them; no program can protect itself from that.
use serde::{de::DeserializeOwned, Serialize};
use smooth_core::store;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// What a sealed file begins with. Anything else is from before there was a vault.
const MARK: &[u8] = b"KJHC1\n";

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}
fn taken(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(b.pbData as _)));
        v
    }
}

pub fn seal(b: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(b), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)? };
    Ok([MARK, &taken(out)].concat())
}
/// `None`: it was sealed by somebody else, or it is damaged.
pub fn open(b: &[u8]) -> Option<Vec<u8>> {
    let Some(sealed) = b.strip_prefix(MARK) else { return Some(b.to_vec()) };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(sealed), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()? };
    Some(taken(out))
}

pub fn write(path: &Path, b: &[u8]) -> std::io::Result<()> {
    store::write_atomic(path, &seal(b).map_err(std::io::Error::other)?)
}
pub fn read(path: &Path) -> Option<Vec<u8>> {
    open(&std::fs::read(path).ok()?)
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write(path, &serde_json::to_vec(value)?)
}
/// A file that is busy is tried again, because the next save would replace it.
fn bytes(path: &Path) -> Option<Vec<u8>> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => return Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    None
}
/// Reads a file, or gives the default. One that cannot be opened is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let b = bytes(path);
    if b.as_ref().is_some_and(|b| !b.starts_with(MARK)) {
        // Plain text from an older version, which the next save seals.
        return store::load(path);
    }
    if b.is_none() && !path.exists() {
        return T::default();
    }
    b.and_then(|b| open(&b)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        let _ = std::fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_readable_is_left_on_disk() {
        let p = std::env::temp_dir().join(format!("kjh-vault-{}.json", std::process::id()));
        let secret = vec!["senha muito secreta".to_string()];
        save(&p, &secret).unwrap();
        let raw = std::fs::read(&p).unwrap();
        assert!(raw.starts_with(MARK) && !raw.windows(5).any(|w| w == b"senha"));
        assert_eq!(load::<Vec<String>>(&p), secret);
        // What older versions wrote is still understood.
        std::fs::write(&p, r#"["antigo"]"#).unwrap();
        assert_eq!(load::<Vec<String>>(&p), ["antigo"]);
        // Damaged: nothing comes back, but it is not thrown away.
        std::fs::write(&p, [MARK, b"lixo"].concat()).unwrap();
        assert!(load::<Vec<String>>(&p).is_empty() && p.with_extension("bad").exists());
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
}
