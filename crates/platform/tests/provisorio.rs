use std::io::{Read, Write};
use std::net::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc::channel, Arc};
use std::time::{Duration, Instant};
static N: AtomicU32 = AtomicU32::new(0);
static BAD: AtomicU32 = AtomicU32::new(0);
fn once(blocking: bool, clone: bool, holds: bool) {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let a = l.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let mut b = [0; 64];
        loop {
            match s.read(&mut b) {
                Ok(0) => {
                    if holds {
                        std::thread::sleep(Duration::from_millis(900));
                    }
                    return "end".to_string();
                }
                Ok(_) => {}
                Err(e) => return format!("{:?}", e.kind()),
            }
        }
    });
    let s = if blocking { TcpStream::connect(a) } else { TcpStream::connect_timeout(&a, Duration::from_secs(2)) }.unwrap();
    let _ = (s.set_nodelay(true), s.set_write_timeout(Some(Duration::from_secs(2))));
    let s = Arc::new(s);
    let copy = if clone { Arc::new(s.try_clone().unwrap()) } else { s.clone() };
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = (&*s).read(&mut [0; 64]);
        drop(s);
        let _ = tx.send(format!("{r:?}"));
    });
    (&*copy).write_all(b"hello").unwrap();
    std::thread::sleep(Duration::from_millis(5));
    let r = copy.shutdown(Shutdown::Both);
    drop(copy);
    let reader = rx.recv_timeout(Duration::from_millis(500));
    let end = server.join().unwrap();
    N.fetch_add(1, Relaxed);
    if (r.is_err() || end != "end" || reader.is_err()) && BAD.fetch_add(1, Relaxed) < 2 {
        println!("  shutdown={:?} server={end} reader={reader:?}", r.map_err(|e| e.raw_os_error()));
    }
}
#[test]
fn stress() {
    for (blocking, clone, holds) in [(true, true, false), (false, false, false), (true, false, false), (true, true, true), (false, true, false)] {
        (N.store(0, Relaxed), BAD.store(0, Relaxed));
        let t = Instant::now();
        std::thread::scope(|s| { for _ in 0..8 { s.spawn(|| while t.elapsed() < Duration::from_secs(12) && N.load(Relaxed) < 3000 { once(blocking, clone, holds) }); } });
        println!("== blocking={blocking} clone={clone} holds={holds}: {} runs, {} odd", N.load(Relaxed), BAD.load(Relaxed));
    }
}
