//! Private things on disk: sealed by Windows with a key of the signed-in user. Another user of this
//! computer, a copy of the folder or a stolen disk shows nothing. Programs the same user runs could
//! still ask Windows to open them; no program can protect itself from that.
use serde::{de::DeserializeOwned, Serialize};
use smooth_core::store;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, ERROR_INVALID_DATA, E_INVALIDARG, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// What a sealed file begins with. Anything else is from before there was a vault.
const MARK: &[u8] = b"KJHC1\n";

fn blob(b: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    // The length travels as 32 bits; a longer piece must not be cut silently.
    let n = u32::try_from(b.len()).map_err(|_| Error::from(E_INVALIDARG))?;
    Ok(CRYPT_INTEGER_BLOB { cbData: n, pbData: b.as_ptr() as *mut u8 })
}
/// What Windows allocated for the answer. It is wiped before it is given back, because it may be the open text.
fn taken(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if b.pbData.is_null() {
        return vec![];
    }
    unsafe {
        let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
        for i in 0..b.cbData as usize {
            b.pbData.add(i).write_volatile(0);
        }
        LocalFree(Some(HLOCAL(b.pbData as _)));
        v
    }
}

pub fn seal(b: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(b)?, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)? };
    Ok([MARK, &taken(out)].concat())
}
/// `None`: it was sealed by somebody else, or it is damaged.
pub fn open(b: &[u8]) -> Option<Vec<u8>> {
    unseal(b).ok()
}
fn unseal(b: &[u8]) -> Result<Vec<u8>> {
    let Some(sealed) = b.strip_prefix(MARK) else { return Ok(b.to_vec()) };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(sealed)?, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)? };
    Ok(taken(out))
}
/// Just after signing in Windows may not have its keys ready. That passes, and is no reason to give a file up.
fn unseal_patiently(b: &[u8]) -> Result<Vec<u8>> {
    let damaged = ERROR_INVALID_DATA.to_hresult();
    let mut last = Error::from(damaged);
    for wait in [0, 100, 300, 800] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match unseal(b) {
            Err(e) if e.code() != damaged => last = e,
            done => return done,
        }
    }
    Err(last)
}

pub fn write(path: &Path, b: &[u8]) -> std::io::Result<()> {
    store::write_atomic(path, &seal(b).map_err(std::io::Error::other)?)
}
pub fn read(path: &Path) -> Option<Vec<u8>> {
    open(&store::read_limited(path, store::LARGEST).ok()?)
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write(path, &serde_json::to_vec(value)?)
}
/// Reads a file, or gives the default. One that cannot be opened is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let b = store::read_patiently(path, store::LARGEST);
    match &b {
        // Plain text from an older version, which the next save seals.
        Ok(b) if !b.starts_with(MARK) => return store::load(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return T::default(),
        _ => {}
    }
    b.ok().and_then(|b| unseal_patiently(&b).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        store::put_aside(path, "bad", true);
        T::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damage_is_noticed_and_nothing_is_lost() {
        let d = std::env::temp_dir().join(format!("kjh-damage-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("todos.json");
        let good = seal(br#"["a"]"#).unwrap();
        assert_eq!(open(&good).unwrap(), br#"["a"]"#);
        // Every place in turn, and every length. What Windows sealed is either whole or refused.
        for i in MARK.len()..good.len() {
            let mut b = good.clone();
            b[i] ^= 0x41;
            assert!(open(&b).is_none_or(|t| t == br#"["a"]"#), "{i}");
            assert!(open(&good[..i]).is_none(), "{i}");
        }
        assert_eq!(open(&seal(b"").unwrap()).as_deref(), Some(&b""[..]));
        // Two accidents, two copies.
        let (one, two) = ([MARK, b"one"].concat(), good[..good.len() - 1].to_vec());
        for b in [&one, &two] {
            std::fs::write(&p, b).unwrap();
            assert!(load::<Vec<String>>(&p).is_empty() && !p.exists());
        }
        assert_eq!((std::fs::read(d.join("todos.bad")).unwrap(), std::fs::read(d.join("todos.2.bad")).unwrap()), (one, two));
        // Too big to be ours.
        std::fs::File::create(&p).unwrap().set_len(store::LARGEST + 1).unwrap();
        assert!(read(&p).is_none() && load::<Vec<String>>(&p).is_empty() && d.join("todos.3.bad").exists());
        save(&p, &["b"]).unwrap();
        assert_eq!(load::<Vec<String>>(&p), ["b"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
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
