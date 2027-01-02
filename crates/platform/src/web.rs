//! Fetching small documents: weather, calendars, lyrics. The one program is the next version of this one, and it
//! comes only from GitHub: see `release`.
//!
//! Some addresses come from the settings, and any server may send us on to another one. So every single step has to
//! pass the same checks: encrypted, no password in it, and out on the internet, never this computer or the network at home.
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{ERROR_FILE_TOO_LARGE, ERROR_TIMEOUT, E_ACCESSDENIED, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;
/// A calendar of many years is the biggest thing there is to fetch.
const CALENDAR: usize = 32 << 20;
/// How often a server may send us elsewhere.
const HOPS: usize = 5;
/// For everything together. Each step has a shorter time of its own.
const TIME: Duration = Duration::from_secs(60);
const LONGEST: usize = 8192;

pub fn get(url: &str) -> Result<String> {
    get_limited(url, LIMIT)
}
pub fn calendar(url: &str) -> Result<String> {
    get_limited(url, CALENDAR)
}
/// Like `get`, for small documents that must never grow resident memory:
/// lyrics and custom-widget JSON. A longer answer is an error, not half a document.
pub fn get_limited(url: &str, limit: usize) -> Result<String> {
    fetch(url, limit.min(CALENDAR)).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// A file of a release on GitHub. Whoever sends us anywhere else gets an error.
pub fn release(url: &str, limit: usize) -> Result<Vec<u8>> {
    let until = Instant::now() + 10 * TIME;
    let s = session()?;
    follow(url, look_up, |a| if of_github(&a.host) { ask(&s, a, limit, until) } else { Err(Error::new(E_ACCESSDENIED, "not GitHub")) })
}
fn of_github(host: &str) -> bool {
    host == "github.com" || host.ends_with(".githubusercontent.com")
}
/// Where an address sends whoever asks, without going there.
pub fn leads_to(url: &str) -> Result<String> {
    let a = address(url).filter(|a| allowed(a, look_up)).ok_or_else(|| Error::from(E_INVALIDARG))?;
    match ask(&session()?, &a, LIMIT, Instant::now() + TIME)? {
        Answer::Elsewhere(to) => Ok(to),
        Answer::Found(_) => Err(Error::new(E_INVALIDARG, "leads nowhere")),
    }
}
/// The server answered, and has nothing there.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404).code()
}
fn status(code: u32) -> Error {
    Error::new(HRESULT(0x8019_0000u32 as i32 | code as i32), format!("HTTP {code}"))
}

/// An address that may be asked, taken apart.
#[derive(Clone, Debug, PartialEq)]
struct Address {
    /// IPv6 without its brackets.
    host: String,
    port: u16,
    /// With the question, without the `#` part, which is nobody else's business.
    path: String,
}
/// `None` for everything that is not plainly `https://host[:port][/path]`.
fn address(url: &str) -> Option<Address> {
    let url = url.trim();
    if url.len() > LONGEST || url.contains(|c: char| c.is_control() || c == '\\') || !url.get(..8)?.eq_ignore_ascii_case("https://") {
        return None;
    }
    let rest = &url[8..];
    let (place, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (host, port) = match place.strip_prefix('[') {
        Some(six) => {
            let (host, after) = six.split_once(']')?;
            host.parse::<Ipv6Addr>().ok()?;
            (host, if after.is_empty() { None } else { Some(after.strip_prefix(':')?) })
        }
        None => match place.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (place, None),
        },
    };
    // An `@` would make the part before it a name and password. It is among the letters no host has.
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | '_');
    if host.is_empty() || host.len() > 253 || !(place.starts_with('[') || host.chars().all(plain)) {
        return None;
    }
    let port = match port {
        None | Some("") => 443,
        Some(p) if p.bytes().all(|b| b.is_ascii_digit()) => p.parse().ok().filter(|p| *p != 0)?,
        _ => return None,
    };
    let path = path.split('#').next().unwrap_or("");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Some(Address { host: host.trim_end_matches('.').to_lowercase(), port, path }).filter(|a| !a.host.is_empty())
}
/// Where a redirect leads. It may be written in short, but it may not leave encryption behind.
fn next(from: &Address, to: &str) -> Option<Address> {
    let to = to.trim();
    let host = if from.host.contains(':') { format!("[{}]", from.host) } else { from.host.clone() };
    let base = format!("https://{host}:{}", from.port);
    let scheme = to.split(['/', '?', '#']).next().is_some_and(|s| s.contains(':'));
    address(&if scheme {
        to.to_string()
    } else if to.starts_with("//") {
        format!("https:{to}")
    } else if to.starts_with('/') {
        base + to
    } else {
        let path = from.path.split('?').next().unwrap_or("/");
        let folder = if to.starts_with('?') { path } else { &path[..path.rfind('/').map_or(0, |i| i + 1)] };
        format!("{base}{folder}{to}")
    })
}

/// Out on the internet: not this computer, not the network at home or at work, not a machine's own services.
fn public4(a: Ipv4Addr) -> bool {
    let [x, y, z, _] = a.octets();
    let shared = x == 100 && (64..128).contains(&y);
    let reserved = x == 0 || x >= 240 || (x, y, z) == (192, 0, 0);
    !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_multicast() || a.is_documentation() || shared || reserved)
}
fn public(a: IpAddr) -> bool {
    let a = match a {
        IpAddr::V4(a) => return public4(a),
        IpAddr::V6(a) => a,
    };
    let s = a.segments();
    let inner = |hi: u16, lo: u16| public4(Ipv4Addr::from((hi as u32) << 16 | lo as u32));
    match s {
        // An IPv4 address in disguise: mapped, translated (NAT64) or wrapped (6to4).
        [0, 0, 0, 0, 0, 0xffff, hi, lo] | [0x64, 0xff9b, 0, 0, 0, 0, hi, lo] => inner(hi, lo),
        [0x2002, hi, lo, ..] => inner(hi, lo),
        // What is given out to the internet begins with 001; the rest is local, link-local, multicast or nothing.
        _ => s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && (s[1] == 0 || s[1] == 0xdb8)),
    }
}
/// Names that by agreement never lead out.
fn home_name(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or("");
    // A number is an address in an unusual spelling (`0x7f.1`), and those exist only to get past checks like this one.
    last.starts_with(|c: char| c.is_ascii_digit())
        || !host.contains(['.', ':'])
        || matches!(last, "localhost" | "local" | "internal" | "lan" | "home" | "corp" | "intranet")
        || host.ends_with(".home.arpa")
}
/// Whether that place may be asked. A name that cannot be looked up here is left to WinHTTP: behind a proxy only the
/// proxy knows names. Should a name lead elsewhere a moment later, the certificate would not fit and nothing is sent.
fn allowed(a: &Address, find: impl Fn(&Address) -> Vec<IpAddr>) -> bool {
    match a.host.parse::<IpAddr>() {
        Ok(ip) => public(ip),
        Err(_) => !home_name(&a.host) && find(a).into_iter().all(public),
    }
}
fn look_up(a: &Address) -> Vec<IpAddr> {
    (a.host.as_str(), a.port).to_socket_addrs().map(|v| v.map(|s| s.ip()).collect()).unwrap_or_default()
}

/// What a server says.
enum Answer {
    Found(Vec<u8>),
    Elsewhere(String),
}
/// Ask, and go where we are sent, as long as that is allowed.
fn follow(url: &str, find: impl Fn(&Address) -> Vec<IpAddr>, mut ask: impl FnMut(&Address) -> Result<Answer>) -> Result<Vec<u8>> {
    let mut at = address(url).ok_or_else(|| Error::from(E_INVALIDARG))?;
    for _ in 0..=HOPS {
        if !allowed(&at, &find) {
            return Err(Error::new(E_ACCESSDENIED, "not a place on the internet"));
        }
        match ask(&at)? {
            Answer::Found(b) => return Ok(b),
            Answer::Elsewhere(to) => at = next(&at, &to).ok_or_else(|| Error::new(E_ACCESSDENIED, "sent to an address that is not allowed"))?,
        }
    }
    Err(Error::new(E_ACCESSDENIED, "sent from one place to the next"))
}
/// Read until there is nothing left, but never more than `limit` bytes and never past `until`.
fn collect(limit: usize, until: Instant, mut read: impl FnMut(&mut [u8]) -> Result<usize>) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut b = [0u8; 16384];
    loop {
        if Instant::now() > until {
            return Err(ERROR_TIMEOUT.into());
        }
        let n = read(&mut b)?.min(b.len());
        if n == 0 {
            return Ok(out);
        }
        if out.len() + n > limit {
            return Err(ERROR_FILE_TOO_LARGE.into());
        }
        out.extend_from_slice(&b[..n]);
    }
}

fn session() -> Result<Handle> {
    let agent = HSTRING::from(concat!("KJH-Clean/", env!("CARGO_PKG_VERSION")));
    let s = Handle::new(unsafe { WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0) })?;
    unsafe { WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)? };
    Ok(s)
}
fn fetch(url: &str, limit: usize) -> Result<Vec<u8>> {
    let until = Instant::now() + TIME;
    let s = session()?;
    follow(url, look_up, |a| ask(&s, a, limit, until))
}
fn ask(s: &Handle, a: &Address, limit: usize, until: Instant) -> Result<Answer> {
    unsafe {
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &HSTRING::from(&a.host), a.port, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(&a.path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        // Windows would go where it is sent without asking.
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        match code {
            200 => {}
            301 | 302 | 303 | 307 | 308 => {
                let mut b = vec![0u16; LONGEST];
                let mut n = (b.len() * 2) as u32;
                WinHttpQueryHeaders(r.0, WINHTTP_QUERY_LOCATION, None, Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut())?;
                return Ok(Answer::Elsewhere(crate::util::text(&b)));
            }
            _ => return Err(status(code)),
        }
        collect(limit, until, |b| {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            Ok(n as usize)
        })
        .map(Answer::Found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn at(host: &str, port: u16, path: &str) -> Option<Address> {
        Some(Address { host: host.into(), port, path: path.into() })
    }
    const OUT: IpAddr = IpAddr::V4(Ipv4Addr::new(93, 184, 215, 14));

    #[test]
    fn releases_come_from_github() {
        for yes in ["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"] {
            assert!(of_github(yes), "{yes}");
        }
        for no in ["github.com.evil.com", "evilgithub.com", "githubusercontent.com.br", "xgithubusercontent.com", "gist.github.com"] {
            assert!(!of_github(no), "{no}");
        }
    }
    #[test]
    fn only_plain_encrypted_addresses() {
        assert_eq!(address("https://Example.com"), at("example.com", 443, "/"));
        assert_eq!(address(" HTTPS://a.b.:8443/x?y=1#z "), at("a.b", 8443, "/x?y=1"));
        assert_eq!(address("https://a.b?q=@"), at("a.b", 443, "/?q=@"));
        assert_eq!(address("https://[2606:4700::1]:444/x"), at("2606:4700::1", 444, "/x"));
        assert_eq!(address("https://münchen.de/ü"), at("münchen.de", 443, "/ü"));
        for bad in [
            "",
            "https://",
            "https:///x",
            "https://?x",
            "http://a.b/",
            "ftp://a.b/",
            "file:///C:/x",
            "javascript:x",
            "//a.b/",
            r"\\server\share",
            "https://user:pw@a.b/",
            "https://a.b@evil.example/",
            r"https://a.b\@evil.example/",
            "https://a.b:0/",
            "https://a.b:99999/",
            "https://a.b:+80/",
            "https://a.b:80:80/",
            "https://[::1/",
            "https://[::1]x/",
            "https://[a.b]/",
            "https://a b/",
            "https://a.b/\r\nHost: evil",
            "https://%6c/",
            "https://./",
            "https:/€",
        ] {
            assert_eq!(address(bad), None, "{bad}");
        }
        assert_eq!(address(&format!("https://a.b/{}", "x".repeat(LONGEST))), None);
    }
    #[test]
    fn nothing_local_is_asked() {
        for bad in [
            "127.0.0.1",
            "127.9.9.9",
            "0.0.0.0",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "192.0.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.0.1",
            "64:ff9b::10.0.0.1",
            "2002:c0a8:0101::1",
            "2001:db8::1",
            "2001::1",
        ] {
            assert!(!public(bad.parse().unwrap()), "{bad}");
        }
        for good in ["1.1.1.1", "93.184.215.14", "172.32.0.1", "100.128.0.1", "198.18.0.7", "2606:4700::1111", "::ffff:1.1.1.1", "64:ff9b::1.1.1.1", "2002:0101:0101::1"] {
            assert!(public(good.parse().unwrap()), "{good}");
        }
        let ok = |url: &str, ips: &[IpAddr]| allowed(&address(url).unwrap(), |_| ips.to_vec());
        for bad in [
            "https://localhost/",
            "https://x.localhost/",
            "https://router/",
            "https://nas.local/",
            "https://nas.home.arpa/",
            "https://metadata.google.internal/",
            "https://[::1]/",
            "https://127.0.0.1:8443/",
        ] {
            assert!(!ok(bad, &[OUT]), "{bad}");
        }
        // An honest name that leads home, one way of several or the only one.
        assert!(!ok("https://a.b/", &["192.168.0.1".parse().unwrap()]) && !ok("https://a.b/", &[OUT, "::1".parse().unwrap()]));
        // Written in a way only the look-up understands.
        assert!(!allowed(&address("https://2130706433/").unwrap(), look_up) && !allowed(&address("https://0x7f.1/").unwrap(), look_up));
        assert!(ok("https://a.b/", &[OUT]) && ok("https://a.b/", &[]));
    }
    #[test]
    fn redirects_are_resolved() {
        let from = address("https://a.b:444/x/y?q=1").unwrap();
        for (to, want) in [
            ("https://c.d/z", at("c.d", 443, "/z")),
            ("//c.d/z", at("c.d", 443, "/z")),
            ("/z", at("a.b", 444, "/z")),
            ("z", at("a.b", 444, "/x/z")),
            ("?r", at("a.b", 444, "/x/y?r")),
            ("/z?u=https://e.f", at("a.b", 444, "/z?u=https://e.f")),
            ("http://a.b/z", None),
            ("ftp://a.b/z", None),
            ("https://u:p@a.b/", None),
            (r"/\evil.example", None),
        ] {
            assert_eq!(next(&from, to), want, "{to}");
        }
    }
    #[test]
    fn suspicious_redirects_are_not_followed() {
        let go = |to: &'static str| {
            let asked = Cell::new(0);
            let r = follow(
                "https://a.b/",
                |_| vec![OUT],
                |a| {
                    asked.set(asked.get() + 1);
                    Ok(if a.path == "/end" { Answer::Found(b"ok".to_vec()) } else { Answer::Elsewhere(to.into()) })
                },
            );
            (r.ok(), asked.get())
        };
        assert_eq!(go("https://c.d/end"), (Some(b"ok".to_vec()), 2));
        for bad in ["http://a.b/end", "https://127.0.0.1/end", "https://[::1]/end", "https://localhost/end", "https://192.168.0.1/end", "file:///C:/end", "https://x@a.b/end", ""] {
            assert!(matches!(go(bad), (None, 1 | 6)), "{bad}");
        }
        // In circles, but not for ever.
        assert_eq!(go("/again"), (None, HOPS + 1));
    }
    #[test]
    fn long_answers_are_an_error() {
        let soon = Instant::now() + Duration::from_secs(60);
        let send = |size: usize, limit: usize| {
            let mut left = size;
            collect(limit, soon, |b| {
                let n = left.min(b.len()).min(1000);
                left -= n;
                Ok(n)
            })
        };
        assert_eq!(send(50_000, 50_000).unwrap().len(), 50_000);
        assert!(send(50_001, 50_000).is_err() && send(usize::MAX, 1 << 20).is_err());
        // One that trickles for ever.
        assert!(collect(100, Instant::now() - Duration::from_millis(1), |_| Ok(1)).is_err());
        assert!(collect(100, soon, |_| Err(E_INVALIDARG.into())).is_err());
    }
    /// Asks real servers: `cargo test -p smooth-platform -- --ignored internet`.
    #[test]
    #[ignore]
    fn the_internet_still_answers() {
        assert!(get("https://api.open-meteo.com/v1/forecast?latitude=1&longitude=1&current=temperature_2m").unwrap().contains("temperature_2m"));
        assert!(get("https://geocoding-api.open-meteo.com/v1/search?count=1&language=pt&name=S%C3%A3o%20Paulo").unwrap().contains("Paulo"));
        // From one address to another.
        assert!(get("https://github.com/rust-lang/rust/raw/main/README.md").unwrap().contains("Rust"));
        assert!(get_limited("https://github.com/rust-lang/rust/raw/main/README.md", 100).is_err());
        assert!(get("https://localhost/").is_err() && get("http://example.com/").is_err());
    }
}
