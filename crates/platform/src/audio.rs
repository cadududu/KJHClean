//! Volume, outputs, per-app volume, and the live levels behind the music animation.
#![allow(non_snake_case)] // for `IPolicyConfig`, whose names are not ours
use crate::util::{process_path, take};
use crate::Post;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub headphones: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Program path, or empty for system sounds.
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
    /// Id of the output in use; empty when there is none.
    pub device: String,
    pub devices: Vec<Device>,
    pub sessions: Vec<Session>,
    /// The last app changed in steps.
    pub stepped: Option<Stepped>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stepped {
    pub volume: f32,
    /// Counts the changes, so that one at the very end of the scale is news as well.
    pub times: u32,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    Volume(f32),
    /// Change by hundredths.
    Step(i32),
    ToggleMute,
    Device(String),
    Session(String, f32),
    SessionMute(String, bool),
    /// Change what these programs play by hundredths.
    SessionStep(Vec<String>, i32),
    /// Keep the per-app list fresh; only while someone is looking at it.
    Watch(bool),
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Listener(Sender<Cmd>);
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

pub(crate) fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn devices(e: &IMMDeviceEnumerator) -> Result<Vec<Device>> {
    unsafe {
        let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let p = d.OpenPropertyStore(STGM_READ)?;
            let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
            let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            out.push(Device { id: take(d.GetId()?), name: p.GetValue(&key)?.to_string(), headphones: matches!(form as i32, 3 | 5) });
        }
        Ok(out)
    }
}

pub(crate) type Control = (IAudioSessionControl2, ISimpleAudioVolume, String);
pub(crate) fn controls(d: &IMMDevice) -> Result<Vec<Control>> {
    unsafe {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut out = vec![];
        for i in 0..l.GetCount()? {
            let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
            if c.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let exe = if c.IsSystemSoundsSession().0 == 0 { String::new() } else { c.GetProcessId().ok().and_then(process_path).unwrap_or_default() };
            if exe.is_empty() && c.IsSystemSoundsSession().0 != 0 {
                continue;
            }
            let v = c.cast()?;
            out.push((c, v, exe));
        }
        Ok(out)
    }
}
fn sessions(d: &IMMDevice) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for (c, v, exe) in controls(d).unwrap_or_default() {
        unsafe {
            let s = Session { exe, volume: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), playing: c.GetState().is_ok_and(|s| s == AudioSessionStateActive) };
            match out.iter_mut().find(|o| o.exe == s.exe) {
                Some(o) => o.playing |= s.playing,
                None => out.push(s),
            }
        }
    }
    out.sort_by_key(|s| (s.exe.is_empty(), !s.playing, s.exe.to_lowercase()));
    out
}

/// Runs until the sender is dropped.
pub fn start(post: Post<Sound>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("sound", move || unsafe {
        let Ok(e) = enumerator() else { return };
        let on_volume: IAudioEndpointVolumeCallback = Listener(own.clone()).into();
        let on_device: IMMNotificationClient = Listener(own.clone()).into();
        let _ = e.RegisterEndpointNotificationCallback(&on_device);
        let mut open: Option<(IMMDevice, IAudioEndpointVolume, String)> = None;
        let mut last = Sound::default();
        let mut watch = false;
        let mut stepped: Option<Stepped> = None;
        let mut next = Cmd::Refresh;
        // Taken from the queue, but not yet its turn.
        let mut kept = None;
        loop {
            let current = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
            let id = current.as_ref().and_then(|d| d.GetId().ok()).map(take).unwrap_or_default();
            if open.as_ref().map_or("", |o| o.2.as_str()) != id {
                if let Some(o) = open.take() {
                    let _ = o.1.UnregisterControlChangeNotify(&on_volume);
                }
                if let Some(d) = current {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.RegisterControlChangeNotify(&on_volume);
                        open = Some((d, v, id.clone()));
                    }
                }
            }
            if let Some((d, v, _)) = &open {
                match &next {
                    Cmd::Volume(x) => {
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(*x <= 0.001, std::ptr::null());
                    }
                    Cmd::Step(n) => {
                        let now = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                        let x = ((now * 100.0).round() + *n as f32) / 100.0;
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(x <= 0.001, std::ptr::null());
                    }
                    Cmd::ToggleMute => {
                        let m = v.GetMute().is_ok_and(|m| m.as_bool());
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                    Cmd::Session(exe, x) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null());
                            let _ = s.SetMute(false, std::ptr::null());
                        }
                    }
                    Cmd::SessionStep(exes, n) => {
                        let mut all = controls(d).unwrap_or_default();
                        all.retain(|c| !c.2.is_empty() && exes.iter().any(|e| e.eq_ignore_ascii_case(&c.2)));
                        if let Some(now) = all.first().map(|c| c.1.GetMasterVolume().unwrap_or(1.0)) {
                            let x = (((now * 100.0).round() + *n as f32) / 100.0).clamp(0.0, 1.0);
                            for (_, s, _) in &all {
                                let _ = s.SetMasterVolume(x, std::ptr::null());
                                let _ = s.SetMute(x <= 0.001, std::ptr::null());
                            }
                            stepped = Some(Stepped { volume: x, times: stepped.map_or(0, |s| s.times).wrapping_add(1) });
                        }
                    }
                    Cmd::SessionMute(exe, m) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMute(*m, std::ptr::null());
                        }
                    }
                    _ => {}
                }
            }
            match &next {
                Cmd::Device(id) => {
                    if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) {
                        let id = HSTRING::from(id);
                        for role in [eConsole, eMultimedia, eCommunications] {
                            let _ = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok();
                        }
                    }
                }
                Cmd::Watch(w) => watch = *w,
                _ => {}
            }
            let mut now = Sound { device: id, devices: devices(&e).unwrap_or_default(), stepped: stepped.clone(), ..Default::default() };
            if let Some((d, v, _)) = &open {
                now.volume = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                now.muted = v.GetMute().is_ok_and(|m| m.as_bool());
                if watch {
                    now.sessions = sessions(d);
                }
            }
            if now != last {
                last = now.clone();
                post(now);
            }
            next = match kept.take() {
                Some(c) => c,
                None => match if watch { rx.recv_timeout(Duration::from_millis(900)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => Cmd::Refresh,
                    Err(_) => break,
                },
            };
            // A dragged slider sends many values; only the latest matters.
            while let Ok(c) = rx.try_recv() {
                match (&next, &c) {
                    (_, Cmd::Refresh) => {}
                    (Cmd::Refresh, _) | (Cmd::Volume(_), Cmd::Volume(_)) => next = c,
                    (Cmd::Session(a, _), Cmd::Session(b, _)) if a == b => next = c,
                    (Cmd::Step(a), Cmd::Step(b)) => next = Cmd::Step(a + b),
                    (Cmd::SessionStep(a, x), Cmd::SessionStep(b, y)) if a == b => next = Cmd::SessionStep(b.clone(), x + y),
                    _ => {
                        kept = Some(c);
                        break;
                    }
                }
            }
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
pub const BANDS: usize = 5;
static LISTENING: AtomicU32 = AtomicU32::new(0);

/// Listen to what is being played and report how loud each band is, about 30 times a second.
/// Only the loudness leaves this function; the sound itself is thrown away.
pub fn listen(post: Post<[f32; BANDS]>) {
    let me = LISTENING.fetch_add(1, Relaxed) + 1;
    crate::util::thread("levels", move || {
        while LISTENING.load(Relaxed) == me {
            // The output may change or vanish; start over with whatever is there.
            let _ = follow(me, &post);
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}
pub fn stop_listening() {
    LISTENING.fetch_add(1, Relaxed);
}

const N: usize = 1024;
/// When no band is louder than this, the mix may not be what is heard.
const FAINT: f32 = 0.2;
/// Something plays, so when nothing louder than `FAINT` was measured for so long, it is Windows that does not tell.
const UNHEARD: Duration = Duration::from_millis(1500);
/// How loud it is taken to be then.
const OWN_PEAK: f32 = 0.25;

/// What tells how loud each program is, on every output. Not of ourselves, and not of who only talks.
fn players(e: &IMMDeviceEnumerator) -> Result<Vec<IAudioMeterInformation>> {
    let mut out = vec![];
    unsafe {
        let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..c.GetCount()? {
            for (s, _, exe) in controls(&c.Item(i)?).unwrap_or_default() {
                let other = s.GetProcessId().is_ok_and(|p| p != std::process::id()) && !exe.is_empty() && !smooth_core::voice::talks(&exe);
                if other && s.GetState().is_ok_and(|s| s == AudioSessionStateActive) {
                    out.extend(s.cast::<IAudioMeterInformation>());
                }
            }
        }
    }
    Ok(out)
}
/// Bands made up from nothing but how loud a program is (0–1), at `t` seconds. They rise and fall with it, and each
/// goes its own way.
fn from_peak(peak: f32, t: f32) -> [f32; BANDS] {
    let loud = ((20.0 * peak.max(1e-6).log10() + 40.0) / 38.0).clamp(0.0, 1.0);
    const OWN: [(f32, f32); BANDS] = [(5.3, 0.95), (7.1, 0.9), (8.9, 0.8), (6.3, 0.75), (10.7, 0.6)];
    std::array::from_fn(|b| loud * OWN[b].1 * (0.7 + 0.3 * (t * OWN[b].0 + b as f32 * 1.7).sin()))
}

/// The mix of Windows on the output in use.
struct Tap {
    id: String,
    client: IAudioClient,
    packets: IAudioCaptureClient,
    channels: usize,
    rate: f32,
    ring: Vec<f32>,
    at: usize,
}
impl Tap {
    fn new(e: &IMMDeviceEnumerator) -> Result<Tap> {
        unsafe {
            let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let id = take(d.GetId()?);
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let f = client.GetMixFormat()?;
            let (channels, rate, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f32, (*f).wBitsPerSample);
            let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None);
            CoTaskMemFree(Some(f as _));
            r?;
            // The shared mix is always 32-bit float.
            if bits != 32 || channels == 0 {
                return Err(AUDCLNT_E_UNSUPPORTED_FORMAT.into());
            }
            let packets = client.GetService()?;
            client.Start()?;
            Ok(Tap { id, client, packets, channels, rate, ring: vec![0.0; N], at: 0 })
        }
    }
    fn hear(&mut self) -> Result<[f32; BANDS]> {
        let mut any = false;
        unsafe {
            while self.packets.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                self.packets.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                for i in 0..n as usize {
                    let s = if silent { 0.0 } else { (0..self.channels).map(|k| *(p as *const f32).add(i * self.channels + k)).sum::<f32>() / self.channels as f32 };
                    self.ring[self.at] = s;
                    self.at = (self.at + 1) % N;
                }
                any |= n > 0 && !silent;
                self.packets.ReleaseBuffer(n)?;
            }
        }
        Ok(if any { bands(&self.ring, self.at, self.rate) } else { [0.0; BANDS] })
    }
}
impl Drop for Tap {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// Only runs while something plays, so there is always something to show: the mix itself, or else how loud the
/// programs say they are, or, when Windows tells nothing at all, a movement of our own.
fn follow(me: u32, post: &Post<[f32; BANDS]>) -> Result<()> {
    let e = enumerator()?;
    // Some drivers do not let anybody listen.
    let mut tap = Tap::new(&e).ok();
    let mut out = [0f32; BANDS];
    let mut quiet = 0;
    let mut meters: Vec<IAudioMeterInformation> = vec![];
    let begun = Instant::now();
    let (mut looked, mut heard) = (None::<Instant>, begun);
    while LISTENING.load(Relaxed) == me {
        std::thread::sleep(Duration::from_millis(33));
        let mut now = tap.as_mut().map_or(Ok([0.0; BANDS]), Tap::hear).unwrap_or_else(|_| {
            tap = None;
            [0.0; BANDS]
        });
        // On some devices the sound goes past the mix, and next to nothing of it is heard here.
        if now.iter().all(|v| *v < FAINT) {
            if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                looked = Some(Instant::now());
                let id = unsafe { e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.GetId()) }.map(take).unwrap_or_default();
                if tap.as_ref().is_none_or(|t| t.id != id) {
                    tap = Tap::new(&e).ok();
                }
                meters = players(&e).unwrap_or_default();
            }
            let peak = meters.iter().filter_map(|m| unsafe { m.GetPeakValue() }.ok()).fold(0.0, f32::max);
            let t = begun.elapsed().as_secs_f32();
            let mut guess = from_peak(peak, t);
            // A trace of sound is no better than none: the drawing would be a flat line all the same.
            if guess.iter().any(|v| *v >= FAINT) {
                heard = Instant::now();
            } else if heard.elapsed() > UNHEARD {
                guess = from_peak(OWN_PEAK, t);
            }
            now = std::array::from_fn(|b| now[b].max(guess[b]));
        } else {
            heard = Instant::now();
        }
        for (o, n) in out.iter_mut().zip(now) {
            // Up at once, down gently.
            *o = if n > *o { *o + (n - *o) * 0.65 } else { *o * 0.80 + n * 0.20 };
        }
        quiet = if out.iter().all(|v| *v < 0.01) { quiet + 1 } else { 0 };
        if quiet < 4 {
            post(out);
        }
    }
    Ok(())
}

/// Loudness of five bands, 0–1, from the last `N` samples.
fn bands(ring: &[f32], at: usize, rate: f32) -> [f32; BANDS] {
    let mut re: Vec<f32> = (0..N).map(|i| ring[(at + i) % N] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    fft(&mut re, &mut im);
    const EDGES: [f32; BANDS + 1] = [50.0, 160.0, 400.0, 1000.0, 3000.0, 10000.0];
    std::array::from_fn(|b| {
        let i = |hz: f32| ((hz * N as f32 / rate) as usize).clamp(1, N / 2 - 1);
        let (lo, hi) = (i(EDGES[b]), i(EDGES[b + 1]).max(i(EDGES[b]) + 1));
        let peak = (lo..hi).map(|k| re[k].hypot(im[k])).fold(0.0, f32::max) / (N as f32 / 4.0);
        // Music gets quieter towards the treble; lift it so that all bars dance.
        let db = 20.0 * (peak * (1.0 + b as f32 * 0.9)).max(1e-6).log10();
        ((db + 52.0) / 46.0).clamp(0.0, 1.0)
    })
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-std::f32::consts::TAU / len as f32).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in s..s + len / 2 {
                let m = k + len / 2;
                let (tr, ti) = (re[m] * cr - im[m] * ci, re[m] * ci + im[m] * cr);
                (re[m], im[m]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_loud_a_program_is_moves_the_bands() {
        assert_eq!(from_peak(0.0, 3.0), [0.0; BANDS]);
        for i in 0..100 {
            let t = i as f32 * 0.033;
            let (soft, loud) = (from_peak(0.1, t), from_peak(0.5, t));
            assert!((0..BANDS).all(|b| soft[b] < loud[b] && loud[b] <= 1.0), "{t}: {soft:?} {loud:?}");
            assert!(loud[0].max(loud[1]) > 0.3, "{t}: {loud:?}");
        }
        // What stands in for a device that does not tell is never a flat line, and a trace of sound is not enough.
        assert!((0..300).all(|i| from_peak(OWN_PEAK, i as f32 * 0.033).iter().any(|v| *v >= FAINT)));
        assert!(from_peak(0.003, 1.0).iter().all(|v| *v < FAINT));
        // The same loudness all the time does not stand still.
        assert!((from_peak(0.5, 0.0)[0] - from_peak(0.5, 0.3)[0]).abs() > 0.1);
    }
    #[test]
    fn a_tone_lights_up_its_band() {
        for (hz, band) in [(90.0, 0), (250.0, 1), (700.0, 2), (2000.0, 3), (6000.0, 4)] {
            let ring: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.5).collect();
            let b = bands(&ring, 0, 48000.0);
            let top = (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert_eq!(top, band, "{hz} Hz: {b:?}");
        }
        assert_eq!(bands(&vec![0.0; N], 0, 48000.0), [0.0; BANDS]);
    }
}
