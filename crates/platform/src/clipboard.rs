//! Reading and writing the clipboard. Anything a password manager marks as secret is ignored.
use crate::image::Pixels;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Text(String),
    Files(Vec<String>),
    Image(Pixels),
    /// A picture as a PNG file has it, with whatever is transparent in it.
    Png(Vec<u8>),
}

struct Open;
impl Open {
    fn new(owner: isize) -> Option<Open> {
        // Another program may be holding it for a moment.
        for _ in 0..8 {
            if unsafe { OpenClipboard(Some(crate::util::hwnd(owner))) }.is_ok() {
                return Some(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// The window that last put something in.
pub fn owner() -> isize {
    unsafe { GetClipboardOwner() }.map_or(0, crate::util::id)
}
/// The program that window belongs to, if it can be told.
pub fn owner_program() -> Option<String> {
    let h = unsafe { GetClipboardOwner() }.ok()?;
    crate::util::process_path(crate::wins::pid(h))
}
/// Ask to be told, through `WM_CLIPBOARDUPDATE`, when the clipboard changes.
pub fn watch(h: isize) {
    unsafe {
        let _ = AddClipboardFormatListener(crate::util::hwnd(h));
    }
}

/// More than this is not something to keep a note of.
const LONGEST: usize = 200_000;
/// A bitmap with as many pixels as we take, and its header.
const BIGGEST_DIB: usize = crate::image::MOST as usize * 4 + 4096;
/// Files in one copy or drag.
const MOST_FILES: usize = 500;
/// The longest path Windows knows.
const LONGEST_PATH: usize = 32_767;
/// The name under which programs leave a picture as a PNG file.
const PNG: PCWSTR = w!("PNG");

/// Text in a block of memory that another program filled, with or without a zero at its end.
/// # Safety
/// `g` must be a live handle.
pub unsafe fn text_in(g: HGLOBAL) -> Option<String> {
    // Every unit makes at least one byte of the text, so what is too long shows without reading on.
    let b = unsafe { copy(g, LONGEST * 2) }?;
    let t = crate::util::text(&units(&b));
    (!t.trim().is_empty() && t.len() < LONGEST).then_some(t)
}
fn units(b: &[u8]) -> Vec<u16> {
    b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect()
}
/// A block of memory that is locked for as long as this lives.
struct Locked {
    g: HGLOBAL,
    p: *mut u8,
    size: usize,
}
impl Locked {
    /// # Safety
    /// `g` must be a live handle, and stay one.
    unsafe fn new(g: HGLOBAL) -> Option<Locked> {
        unsafe {
            let p = GlobalLock(g) as *mut u8;
            (!p.is_null()).then(|| Locked { g, p, size: GlobalSize(g) })
        }
    }
    fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.p, self.size) }
    }
}
impl Drop for Locked {
    fn drop(&mut self) {
        unsafe {
            let _ = GlobalUnlock(self.g);
        }
    }
}
/// The beginning of a block, `most` bytes of it. How long it is was up to the other program.
unsafe fn copy(g: HGLOBAL, most: usize) -> Option<Vec<u8>> {
    let l = unsafe { Locked::new(g) }?;
    let b = l.bytes();
    Some(b[..b.len().min(most)].to_vec())
}
/// Something on the clipboard, whole or not at all.
fn whole(format: u32, most: usize) -> Option<Vec<u8>> {
    unsafe {
        let l = Locked::new(HGLOBAL(GetClipboardData(format).ok()?.0))?;
        (l.size > 0 && l.size <= most).then(|| l.bytes().to_vec())
    }
}

pub fn read(owner: isize) -> Option<Clip> {
    unsafe {
        let _open = Open::new(owner)?;
        let has = |f: u32| IsClipboardFormatAvailable(f).is_ok();
        for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] {
            if has(RegisterClipboardFormatW(name)) {
                return None;
            }
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if has(history) && GetClipboardData(history).ok().and_then(|h| copy(HGLOBAL(h.0), 4)).is_some_and(|b| b.first() == Some(&0)) {
            return None;
        }
        if has(CF_HDROP.0 as u32) {
            let d = HDROP(GetClipboardData(CF_HDROP.0 as u32).ok()?.0);
            return Some(Clip::Files(dropped(d))).filter(|c| *c != Clip::Files(vec![]));
        }
        if has(CF_UNICODETEXT.0 as u32) {
            return text_in(HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0)).map(Clip::Text);
        }
        // The usual bitmap knows nothing of transparency.
        let png = RegisterClipboardFormatW(PNG);
        if let Some(b) = has(png).then(|| whole(png, crate::image::LONGEST)).flatten().filter(|b| b.starts_with(b"\x89PNG\r\n\x1a\n")) {
            return Some(Clip::Png(b));
        }
        if has(CF_DIB.0 as u32) {
            return dib(&whole(CF_DIB.0 as u32, BIGGEST_DIB)?).map(Clip::Image);
        }
        None
    }
}

/// Paths carried by a drag or a file copy.
pub fn dropped(d: HDROP) -> Vec<String> {
    unsafe {
        let Some(l) = Locked::new(HGLOBAL(d.0)) else { return vec![] };
        match list(l.bytes()) {
            Some(Names::Wide(v)) => v,
            // Names in the old alphabet. The list ends where it should, so Windows may walk through it.
            Some(Names::Old) => (0..DragQueryFileW(d, u32::MAX, None).min(MOST_FILES as u32))
                .map(|i| {
                    let mut b = vec![0u16; (DragQueryFileW(d, i, None) as usize).min(LONGEST_PATH) + 1];
                    DragQueryFileW(d, i, Some(&mut b));
                    crate::util::text(&b)
                })
                .collect(),
            None => vec![],
        }
    }
}
#[derive(Debug, PartialEq)]
enum Names {
    Wide(Vec<String>),
    Old,
}
/// Windows walks through such a list until it meets an empty name, wherever that is. So the end is looked for here,
/// and never beyond the end of the block.
fn list(b: &[u8]) -> Option<Names> {
    let u = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let (start, wide) = (u(0)? as usize, u(16)? != 0);
    let names = b.get(start..).filter(|_| start >= size_of::<DROPFILES>())?;
    if !wide {
        return names.windows(2).any(|w| w == [0, 0]).then_some(Names::Old);
    }
    let mut out = vec![];
    let mut rest = names.as_chunks::<2>().0;
    while out.len() < MOST_FILES {
        let n = rest.iter().position(|c| *c == [0, 0]).unwrap_or(rest.len());
        if n == 0 {
            break;
        }
        if n <= LONGEST_PATH {
            out.push(String::from_utf16_lossy(&units(rest[..n].as_flattened())));
        }
        rest = rest.get(n + 1..).unwrap_or(&[]);
    }
    Some(Names::Wide(out))
}

/// Where the pixels of a device-independent bitmap begin. `None` if the block is too short for what it says, or says
/// something GDI would have to believe without being able to check it.
fn pixels_at(b: &[u8]) -> Option<usize> {
    if b.len() < size_of::<BITMAPINFOHEADER>() {
        return None;
    }
    let h = unsafe { std::ptr::read_unaligned(b.as_ptr() as *const BITMAPINFOHEADER) };
    let (w, rows) = (u32::try_from(h.biWidth).ok()?, h.biHeight.unsigned_abs());
    if h.biSize < 40 || w > 20_000 || rows > 20_000 || !matches!(h.biBitCount, 8 | 16 | 24 | 32) {
        return None;
    }
    crate::image::room(w, rows)?;
    // Packed pictures say themselves how long they are; only plain ones can be measured.
    let fields = h.biCompression == BI_BITFIELDS.0;
    if h.biCompression != BI_RGB.0 && !(fields && matches!(h.biBitCount, 16 | 32)) {
        return None;
    }
    let colors = match (h.biBitCount, h.biClrUsed) {
        (8, 0) => 256,
        (8, n) if n > 256 => return None,
        (_, n) => n.min(256),
    };
    let masks = if fields && h.biSize == 40 { 12 } else { 0 };
    let start = (h.biSize as usize).checked_add(masks + colors as usize * 4)?;
    let stride = (w as usize * h.biBitCount as usize).div_ceil(32) * 4;
    let end = start.checked_add(stride.checked_mul(rows as usize)?)?;
    (b.len() >= end).then_some(start)
}
/// A device-independent bitmap. GDI converts every variant for us.
fn dib(b: &[u8]) -> Option<Pixels> {
    unsafe {
        let start = pixels_at(b)?;
        let dc = GetDC(None);
        // The header is read where it lies: the longer kinds go on after the part we know.
        let bmp = CreateDIBitmap(dc, Some(b.as_ptr() as *const BITMAPINFOHEADER), CBM_INIT as u32, Some(b.as_ptr().add(start) as _), Some(b.as_ptr() as *const BITMAPINFO), DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let p = crate::image::from_hbitmap(bmp);
        let _ = DeleteObject(bmp.into());
        let mut p = p?;
        p.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|q| q[3] = 255);
        Some(p)
    }
}

/// The picture on white paper, from the bottom row up.
fn as_dib(p: &Pixels) -> Vec<u8> {
    if !p.sound() {
        return vec![];
    }
    let h = BITMAPINFOHEADER { biSize: 40, biWidth: p.w as i32, biHeight: p.h as i32, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut b = Vec::with_capacity(40 + p.bgra.len());
    b.extend_from_slice(unsafe { std::slice::from_raw_parts(&h as *const _ as *const u8, 40) });
    for row in p.bgra.chunks_exact(p.w as usize * 4).rev() {
        b.extend(row.as_chunks::<4>().0.iter().flat_map(|q| {
            let rest = 255 - q[3];
            [q[0].saturating_add(rest), q[1].saturating_add(rest), q[2].saturating_add(rest), 255]
        }));
    }
    b
}
fn put(format: u32, data: &[u8]) -> bool {
    if data.is_empty() {
        return false;
    }
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(g);
        let ok = SetClipboardData(format, Some(HANDLE(g.0))).is_ok();
        if !ok {
            // Windows has not taken it over, so it is still ours.
            let _ = GlobalFree(Some(g));
        }
        ok
    }
}
/// Marks that keep something out of the histories, here and in the cloud. Programs like this one respect them.
const PRIVATE: [PCWSTR; 3] = [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")];
/// A password: there to be pasted, and marked as nothing to remember. Without the marks it is not put there at all.
pub fn write_secret(owner: isize, t: &str) -> bool {
    unsafe {
        let Some(_open) = Open::new(owner) else { return false };
        let _ = EmptyClipboard();
        // Two of them say no with a zero, and for the first it is enough to be there.
        let mut b: Vec<u8> = Vec::with_capacity(t.len() * 2 + 2);
        b.extend(t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        let ok = PRIVATE.iter().all(|n| put(RegisterClipboardFormatW(*n), &0u32.to_le_bytes())) && put(CF_UNICODETEXT.0 as u32, &b);
        smooth_core::safe::wipe(&mut b);
        if !ok {
            let _ = EmptyClipboard();
        }
        ok
    }
}
/// Take a password of ours away again, if it is still there. `false`: the clipboard was busy.
pub fn forget_secret(owner: isize) -> bool {
    unsafe {
        let ours = || self::owner() == owner && IsClipboardFormatAvailable(RegisterClipboardFormatW(PRIVATE[0])).is_ok();
        if !ours() {
            return true;
        }
        let Some(_open) = Open::new(owner) else { return false };
        !ours() || EmptyClipboard().is_ok()
    }
}
pub fn write(owner: isize, c: &Clip) -> bool {
    unsafe {
        let Some(_open) = Open::new(owner) else { return false };
        let _ = EmptyClipboard();
        match c {
            Clip::Text(t) => put(CF_UNICODETEXT.0 as u32, &t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()),
            Clip::Files(f) => {
                // DROPFILES: offset 20, unicode names, a double zero at the end.
                let mut b = vec![0u8; 20];
                b[0] = 20;
                b[16] = 1;
                b.extend(f.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]).flat_map(u16::to_le_bytes));
                put(CF_HDROP.0 as u32, &b)
            }
            Clip::Image(p) => put(CF_DIB.0 as u32, &as_dib(p)),
            // Both, because half of all programs know only one of them.
            Clip::Png(b) => {
                let plain = crate::image::decode(b, 0).is_ok_and(|p| put(CF_DIB.0 as u32, &as_dib(&p)));
                put(RegisterClipboardFormatW(PNG), b) || plain
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A block as another program would leave it.
    fn block(b: &[u8]) -> HGLOBAL {
        unsafe {
            let g = GlobalAlloc(GMEM_MOVEABLE, b.len()).unwrap();
            let p = GlobalLock(g) as *mut u8;
            assert!(!p.is_null());
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            let _ = GlobalUnlock(g);
            g
        }
    }
    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }
    /// Only where the clipboard is nobody's.
    #[test]
    fn a_password_comes_and_goes() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return;
        }
        let h = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None) }.unwrap();
        let me = crate::util::id(h);
        let there = || unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32) }.is_ok();
        assert!(write_secret(me, "çã 1") && there());
        assert_eq!(super::read(me), None, "marked as private");
        assert!(forget_secret(me) && !there());
        // What came after it is left alone.
        assert!(write_secret(me, "x") && write(me, &Clip::Text("lista".into())) && forget_secret(me));
        assert_eq!(super::read(me), Some(Clip::Text("lista".into())));
        unsafe { DestroyWindow(h) }.unwrap();
    }
    #[test]
    fn text_of_any_length() {
        let read = |b: &[u8]| unsafe {
            let g = block(b);
            let t = text_in(g);
            let _ = GlobalFree(Some(g));
            t
        };
        assert_eq!(read(&wide("olá\0lixo")).as_deref(), Some("olá"));
        assert_eq!(read(&wide("sem fim")).as_deref(), Some("sem fim"));
        assert_eq!(read(b"a\0b").as_deref(), Some("a"), "half a letter at the end");
        assert_eq!((read(&wide("  \0")), read(&[0])), (None, None));
        assert_eq!(read(&wide(&"x".repeat(LONGEST - 1))).map(|t| t.len()), Some(LONGEST - 1));
        assert_eq!(read(&wide(&"x".repeat(LONGEST))), None);
        // 64 MB, of which next to nothing is looked at.
        assert_eq!(read(&vec![0x41; 64 << 20]), None);
        // Short text in a block that is far too big.
        let mut b = wide("curto\0");
        b.resize(8 << 20, 0x41);
        assert_eq!(read(&b).as_deref(), Some("curto"));
    }
    fn drop_of(start: u32, wide: u32, names: &[u8]) -> Vec<u8> {
        [&start.to_le_bytes()[..], &[0; 12], &wide.to_le_bytes(), names].concat()
    }
    #[test]
    fn lists_of_files_end_with_the_block() {
        let get = |b: &[u8]| list(b);
        let two = || Some(Names::Wide(vec![r"C:\a".into(), r"C:\ü".into()]));
        assert_eq!(get(&drop_of(20, 1, &wide("C:\\a\0C:\\ü\0\0C:\\no\0"))), two());
        assert_eq!(get(&drop_of(20, 1, &wide("C:\\a\0C:\\ü"))), two(), "no end at all");
        assert_eq!(get(&drop_of(20, 1, &wide("\0"))), Some(Names::Wide(vec![])));
        assert_eq!(get(&drop_of(20, 0, b"C:\\a\0\0")), Some(Names::Old));
        for bad in [drop_of(20, 0, b"C:\\a"), drop_of(20, 0, b""), drop_of(u32::MAX, 1, b"aaaa"), drop_of(0, 1, b"aaaa"), vec![20, 0, 0], vec![]] {
            assert_eq!(get(&bad), None);
        }
        let many = "a\0".repeat(5000) + "\0";
        assert!(matches!(get(&drop_of(20, 1, &wide(&many))), Some(Names::Wide(v)) if v.len() == MOST_FILES));
        // The whole way, both kinds.
        for b in [drop_of(20, 1, &wide("C:\\a\0C:\\b\0\0")), drop_of(20, 0, b"C:\\a\0C:\\b\0\0")] {
            let g = block(&b);
            assert_eq!(dropped(HDROP(g.0)), [r"C:\a", r"C:\b"]);
            unsafe {
                let _ = GlobalFree(Some(g));
            }
        }
    }
    fn header(w: i32, h: i32, bits: u16, packed: u32, colors: u32, size: u32) -> Vec<u8> {
        let h = BITMAPINFOHEADER { biSize: size, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: bits, biCompression: packed, biClrUsed: colors, ..Default::default() };
        unsafe { std::slice::from_raw_parts(&h as *const _ as *const u8, 40) }.to_vec()
    }
    #[test]
    fn bitmaps_that_lie_are_refused() {
        let room = [0u8; 4096];
        let with = |h: Vec<u8>| [&h[..], &room].concat();
        for (w, h, bits, packed, colors, size) in [
            (0, 1, 32, 0, 0, 40),
            (-1, 1, 32, 0, 0, 40),
            (1, 0, 32, 0, 0, 40),
            (1, i32::MIN, 32, 0, 0, 40),
            (i32::MAX, i32::MAX, 32, 0, 0, 40),
            (20_000, 20_000, 32, 0, 0, 40),
            (20_001, 1, 8, 0, 0, 40),
            (1000, 1000, 32, 0, 0, 40),
            (4, 4, 13, 0, 0, 40),
            (4, 4, 8, 0, 257, 40),
            (4, 4, 8, 0, u32::MAX, 40),
            // Packed ones: GDI would believe the length they state.
            (4, 4, 8, 1, 0, 40),
            (4, 4, 0, 4, 0, 40),
            (4, 4, 24, 5, 0, 40),
            (4, 4, 24, 3, 0, 40),
            (4, 4, 32, 0, 0, 39),
            (4, 4, 32, 0, 0, u32::MAX),
        ] {
            assert!(dib(&with(header(w, h, bits, packed, colors, size))).is_none(), "{w} {h} {bits} {packed} {colors} {size}");
        }
        assert!(dib(&[]).is_none() && dib(&header(1, 1, 32, 0, 0, 40)).is_none());
        // These are what programs really send: 8, 16, 24 and 32 bits, upside down, with masks, and the long header.
        for (h, bits, packed, size) in [(4, 8, 0, 40), (4, 16, 0, 40), (4, 24, 0, 40), (4, 32, 0, 40), (-4, 32, 0, 40), (4, 32, 0, 124)] {
            let p = dib(&with(header(4, h, bits, packed, 0, size)));
            assert_eq!(p.map(|p| (p.w, p.h)), Some((4, 4)), "{h} {bits} {packed} {size}");
        }
        let masks: Vec<u8> = [0xff_0000u32, 0xff00, 0xff].iter().flat_map(|m| m.to_le_bytes()).collect();
        for size in [40, 124] {
            // Either way the masks come right after the first forty bytes.
            let p = dib(&[&header(4, 4, 32, 3, 0, size)[..], &masks, &room].concat());
            assert_eq!(p.map(|p| (p.w, p.h)), Some((4, 4)), "{size}");
        }
    }
    #[test]
    fn damaged_blocks_do_no_harm() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let picture = [header(4, 4, 32, 0, 0, 40), vec![7; 64]].concat();
        let files = drop_of(20, 1, &wide("C:\\a\0C:\\b\0\0"));
        for n in 0..20_000 {
            for good in [&picture, &files] {
                let mut b = good.clone();
                for _ in 0..1 + n % 5 {
                    let at = roll(b.len().min(60));
                    b[at] = [0, 1, 0x7f, 0x80, 0xff, roll(256) as u8][roll(6)];
                }
                b.truncate(b.len() - if n % 3 == 0 { roll(b.len()) } else { 0 });
                if let Some(at) = pixels_at(&b) {
                    assert!(at < b.len());
                    if n % 10 == 0 {
                        assert!(dib(&b).is_none_or(|p| p.sound()));
                    }
                }
                let _ = list(&b);
            }
        }
        assert!(as_dib(&Pixels { w: 0, h: 0, bgra: vec![] }).is_empty() && as_dib(&Pixels { w: 9, h: 9, bgra: vec![0; 4] }).is_empty());
    }
    #[test]
    fn transparent_pictures_lie_on_white() {
        // Clear, half red (premultiplied), solid blue, above a row of black.
        let top = [[0, 0, 0, 0], [0, 0, 128, 128], [255, 0, 0, 255]];
        let p = Pixels { w: 3, h: 2, bgra: top.into_iter().chain([[0, 0, 0, 255]; 3]).flatten().collect() };
        let back = dib(&as_dib(&p)).unwrap();
        let want = [[255, 255, 255, 255], [127, 127, 255, 255], [255, 0, 0, 255]];
        assert_eq!((back.w, back.h), (3, 2));
        assert_eq!(back.bgra, want.into_iter().chain([[0, 0, 0, 255]; 3]).flatten().collect::<Vec<u8>>());
    }
}
