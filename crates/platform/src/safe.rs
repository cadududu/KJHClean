//! The safe for the user's passwords, sealed with a key that comes from the master password alone. The key is made with
//! PBKDF2 and SHA-512, and the file is sealed with AES-256-GCM, which also notices any change; both are done by Windows.
//! Neither the master password nor the key is ever written down, so nobody can open the file without the password.
use smooth_core::safe::{self, Safe, Secret, HEAD, NONCE, TAG};
use smooth_core::store;
use std::path::Path;
use windows::Win32::Security::Cryptography::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Not this password. A file that was changed looks the same.
    Wrong,
    /// It cannot be read, or it is no safe.
    Unreadable,
    /// It could not be written, and the old one is as it was.
    Unsaved,
}

/// What opens the file and seals it again. It is wiped when it is let go of.
pub struct Key {
    key: [u8; 32],
    head: [u8; HEAD],
}
impl Drop for Key {
    fn drop(&mut self) {
        safe::wipe(&mut self.key);
    }
}
impl Key {
    /// Slow on purpose.
    fn new(password: &Secret, rounds: u32, head: [u8; HEAD]) -> Option<Key> {
        let mut k = Key { key: [0; 32], head };
        let salt = &head[HEAD - 16..];
        unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA512_ALG_HANDLE, Some(password.show().as_bytes()), Some(salt), rounds as u64, &mut k.key, 0) }.is_ok().then_some(k)
    }
    /// The file as it is to be written. Each time with a new nonce: the same one twice would give the content away.
    fn seal(&self, s: &Safe) -> Option<Vec<u8>> {
        let nonce: [u8; NONCE] = random()?;
        let mut plain = s.plain();
        let mut sealed = vec![0; plain.len()];
        let mut tag = [0; TAG];
        let done = self.run(true, &nonce, &mut tag, &plain, &mut sealed);
        safe::wipe(&mut plain);
        done.then(|| [&self.head[..], &nonce, &tag, &sealed].concat())
    }
    fn unseal(&self, p: &safe::Parts) -> Option<Safe> {
        let mut plain = vec![0; p.sealed.len()];
        let mut tag = p.tag;
        let s = self.run(false, &p.nonce, &mut tag, p.sealed, &mut plain).then(|| Safe::read(&plain)).flatten();
        safe::wipe(&mut plain);
        s
    }
    /// AES-256-GCM. The head goes along unencrypted but protected. `false`: it did not work, or the tag is another one.
    fn run(&self, seal: bool, nonce: &[u8; NONCE], tag: &mut [u8; TAG], from: &[u8], to: &mut [u8]) -> bool {
        let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_ptr() as *mut u8,
            cbNonce: NONCE as u32,
            pbAuthData: self.head.as_ptr() as *mut u8,
            cbAuthData: HEAD as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: TAG as u32,
            ..Default::default()
        };
        let info = Some(&raw const info as *const core::ffi::c_void);
        let (mut key, mut n) = (BCRYPT_KEY_HANDLE::default(), 0);
        unsafe {
            if BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut key, None, &self.key, 0).is_err() {
                return false;
            }
            let long = to.len();
            let r = if seal { BCryptEncrypt(key, Some(from), info, None, Some(to), &mut n, BCRYPT_FLAGS(0)) } else { BCryptDecrypt(key, Some(from), info, None, Some(to), &mut n, BCRYPT_FLAGS(0)) };
            let _ = BCryptDestroyKey(key);
            r.is_ok() && n as usize == long
        }
    }
    /// Write all of it down.
    pub fn save(&self, path: &Path, s: &Safe) -> Result<(), Trouble> {
        let b = self.seal(s).ok_or(Trouble::Unsaved)?;
        store::write_atomic(path, &b).map_err(|_| Trouble::Unsaved)
    }
}

fn random<const N: usize>() -> Option<[u8; N]> {
    let mut b = [0; N];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(b)
}

/// A strong password that nobody has thought of. `None` if Windows has no random numbers to give.
pub fn suggest() -> Option<Secret> {
    safe::suggest(|| random::<1>().map(|b| b[0]))
}
/// Is there a safe? One that cannot be looked at counts, so that no new one takes its place.
pub fn exists(path: &Path) -> bool {
    path.try_exists().unwrap_or(true)
}
/// A new and empty one. It never replaces another.
pub fn create(path: &Path, password: &Secret) -> Result<(Key, Safe), Trouble> {
    make(path, password, safe::ROUNDS)
}
fn make(path: &Path, password: &Secret, rounds: u32) -> Result<(Key, Safe), Trouble> {
    if exists(path) {
        return Err(Trouble::Unsaved);
    }
    let salt = random().ok_or(Trouble::Unsaved)?;
    let k = Key::new(password, rounds, safe::head(rounds, &salt)).ok_or(Trouble::Unsaved)?;
    let s = Safe::default();
    k.save(path, &s)?;
    Ok((k, s))
}
pub fn open(path: &Path, password: &Secret) -> Result<(Key, Safe), Trouble> {
    let b = store::read_patiently(path, store::LARGEST).map_err(|_| Trouble::Unreadable)?;
    let p = safe::parts(&b).ok_or(Trouble::Unreadable)?;
    let k = Key::new(password, p.rounds, p.head).ok_or(Trouble::Unreadable)?;
    let s = k.unseal(&p).ok_or(Trouble::Wrong)?;
    Ok((k, s))
}
/// The key for a new master password, if the old one is right. The file stays as it is until something is saved with it.
pub fn rekey(path: &Path, old: &Secret, new: &Secret) -> Result<Key, Trouble> {
    change(path, old, new, safe::ROUNDS)
}
fn change(path: &Path, old: &Secret, new: &Secret, rounds: u32) -> Result<Key, Trouble> {
    open(path, old)?;
    let salt = random().ok_or(Trouble::Unsaved)?;
    Key::new(new, rounds, safe::head(rounds, &salt)).ok_or(Trouble::Unsaved)
}
/// Copy a safe, sealed as it is, if it looks like one.
pub fn copy(from: &Path, to: &Path) -> Result<(), Trouble> {
    let b = store::read_limited(from, store::LARGEST).map_err(|_| Trouble::Unreadable)?;
    safe::parts(&b).ok_or(Trouble::Unreadable)?;
    store::write_atomic(to, &b).map_err(|_| Trouble::Unsaved)
}
/// Make a copy the safe of this PC. It never replaces another.
pub fn bring(from: &Path, path: &Path) -> Result<(), Trouble> {
    if exists(path) {
        return Err(Trouble::Unsaved);
    }
    copy(from, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn secret(s: &str) -> Secret {
        Secret::new(s.into())
    }
    #[test]
    fn the_key_is_the_one_everybody_else_gets() {
        // PBKDF2-HMAC-SHA512 of "password" and "salt", first with one round and then with 4096.
        let mut head = [0; HEAD];
        head[HEAD - 16..].copy_from_slice(b"saltsaltsaltsalt");
        let k = |n| Key::new(&secret("password"), n, head).unwrap().key;
        assert_ne!(k(1), k(2));
        let mut out = [0u8; 32];
        for (n, begins) in [(1, [0x86, 0x7f, 0x70, 0xcf]), (4096, [0xd1, 0x97, 0xb1, 0xb3])] {
            assert!(unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA512_ALG_HANDLE, Some(b"password"), Some(b"salt"), n, &mut out, 0) }.is_ok());
            assert_eq!(out[..4], begins);
        }
    }
    #[test]
    fn only_the_master_password_opens_it() {
        let d = std::env::temp_dir().join(format!("kjh-safe-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("senhas.kjh");
        assert!(!exists(&p) && open(&p, &secret("a")).err() == Some(Trouble::Unreadable));
        let (k, mut s) = make(&p, &secret("frase bem longa"), 100_000).unwrap();
        s.add("banco", "ana", secret("muito secreta"));
        k.save(&p, &s).unwrap();
        let one = std::fs::read(&p).unwrap();
        for word in ["muito secreta", "banco", "ana", "frase"] {
            assert!(!one.windows(word.len()).any(|w| w == word.as_bytes()), "{word}");
        }
        // The same content never looks the same twice.
        k.save(&p, &s).unwrap();
        assert_ne!(std::fs::read(&p).unwrap()[HEAD..], one[HEAD..]);
        assert!(open(&p, &secret("frase bem longa")).is_ok_and(|x| x.1 == s));
        assert_eq!(open(&p, &secret("frase bem longa ")).err(), Some(Trouble::Wrong));
        // Nothing takes the place of what is there.
        let before = std::fs::read(&p).unwrap();
        assert_eq!(create(&p, &secret("outra")).err(), Some(Trouble::Unsaved));
        assert_eq!(std::fs::read(&p).unwrap(), before);
        // Any change is noticed, in the head as well.
        for i in (0..HEAD + NONCE + TAG).chain([one.len() / 2, one.len() - 1]) {
            let mut b = one.clone();
            b[i] ^= 1;
            let same = safe::parts(&b).and_then(|p| Key { key: k.key, head: p.head }.unseal(&p));
            assert_eq!(same, None, "{i}");
        }
        assert_eq!(k.unseal(&safe::parts(&one).unwrap()), Some(s));
        // Another master password: the old one opens only what was copied before.
        let old = d.join("copia.kjh");
        copy(&p, &old).unwrap();
        let (first, new) = (secret("frase bem longa"), secret("outra frase longa"));
        assert_eq!(change(&p, &new, &new, 100_000).err(), Some(Trouble::Wrong));
        let s = open(&p, &first).unwrap().1;
        change(&p, &first, &new, 100_000).unwrap().save(&p, &s).unwrap();
        assert_eq!(open(&p, &first).err(), Some(Trouble::Wrong));
        assert!(open(&p, &new).is_ok_and(|x| x.1 == s) && open(&old, &first).is_ok_and(|x| x.1 == s));
        // A copy comes back only where there is nothing.
        assert_eq!(bring(&old, &p), Err(Trouble::Unsaved));
        std::fs::remove_file(&p).unwrap();
        bring(&old, &p).unwrap();
        assert!(open(&p, &first).is_ok());
        std::fs::write(&p, b"lixo").unwrap();
        assert_eq!(copy(&p, &old), Err(Trouble::Unreadable));
        assert!(open(&old, &first).is_ok());
        assert_eq!(open(&p, &secret("a")).err(), Some(Trouble::Unreadable));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
