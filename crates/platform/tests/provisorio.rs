use std::io::{Read, Write};
use std::net::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
static N: AtomicU32 = AtomicU32::new(0);
static BAD: AtomicU32 = AtomicU32::new(0);
fn once(how: Shutdown, news: bool) {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let a = l.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut b = [0; 64];
        let mut got = 0;
        loop {
            match s.read(&mut b) {
                Ok(0) => return format!("end after {got}"),
                Ok(n) => { got += n; if news && got == 5 { let _ = s.write_all(b"news"); } }
                Err(e) => return format!("{:?} after {got}", e.kind()),
            }
        }
    });
    let mut s = TcpStream::connect_timeout(&a, Duration::from_secs(2)).unwrap();
    let _ = (s.set_nodelay(true), s.set_write_timeout(Some(Duration::from_secs(2))));
    let copy = s.try_clone().unwrap();
    let (tx, rx) = channel();
    let (heard, hear) = channel();
    std::thread::spawn(move || {
        let mut b = vec![0; 16384];
        let r = loop { match s.read(&mut b) { Ok(0) => break "Ok(0)".to_string(), Ok(_) => { let _ = heard.send(()); } Err(e) => break format!("{e:?}") } };
        drop(s);
        let _ = tx.send(r);
    });
    (&copy).write_all(b"hello").unwrap();
    if news { let _ = hear.recv_timeout(Duration::from_secs(1)); }
    (&copy).write_all(b"again").unwrap();
    let r = copy.shutdown(how);
    drop(copy);
    let reader = rx.recv_timeout(Duration::from_secs(3));
    let end = server.join().unwrap();
    N.fetch_add(1, Relaxed);
    if r.is_err() || !end.starts_with("end") || reader != Ok("Ok(0)".to_string()) {
        if BAD.fetch_add(1, Relaxed) < 25 { println!("{how:?} news={news}: shutdown={r:?} server={end} reader={reader:?}"); }
    }
}
#[test]
fn stress() {
    for (how, news) in [(Shutdown::Both, true), (Shutdown::Both, false), (Shutdown::Write, true)] {
        (N.store(0, Relaxed), BAD.store(0, Relaxed));
        let t = Instant::now();
        std::thread::scope(|s| { for _ in 0..12 { s.spawn(|| while t.elapsed() < Duration::from_secs(40) { once(how, news) }); } });
        println!("== {how:?} news={news}: {} runs, {} odd", N.load(Relaxed), BAD.load(Relaxed));
    }
}
