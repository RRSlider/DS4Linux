// Linux USB DualSense actuator audio. Never open the default device or capture audio.
use crate::{bridge::Profile, pad::Device};
use alsa::{
    pcm::{Access, Format, HwParams, PCM},
    Direction, ValueOr,
};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
};
const BLOCK: usize = 192;
const RATE: u32 = 48000;

fn card(d: &Device) -> io::Result<u32> {
    if d.bt || d.pid != 0x0ce6 {
        return Err(io::Error::other("Requires a wired DualSense"));
    }
    let sys = d.sys.canonicalize()?;
    let root = sys
        .ancestors()
        .nth(2)
        .ok_or(io::Error::other("No USB parent"))?;
    if fs::read_to_string(root.join("idVendor"))?.trim() != "054c"
        || fs::read_to_string(root.join("idProduct"))?.trim() != "0ce6"
    {
        return Err(io::Error::other("USB identity changed"));
    }
    for node in fs::read_dir("/sys/class/sound")?.flatten() {
        let Some(n) = node
            .file_name()
            .to_str()
            .and_then(|s| s.strip_prefix("card")?.parse::<u32>().ok())
        else {
            continue;
        };
        if node
            .path()
            .join("device")
            .canonicalize()
            .is_ok_and(|p| p.parent() == Some(root))
            && Path::new(&format!("/dev/snd/pcmC{n}D0p")).exists()
        {
            return Ok(n);
        }
    }
    Err(io::Error::other("No matching DualSense playback device"))
}
fn open(n: u32) -> Result<PCM, alsa::Error> {
    let pcm = PCM::new(&format!("hw:{n},0"), Direction::Playback, true)?;
    {
        let params = HwParams::any(&pcm)?;
        params.set_channels(4)?;
        params.set_rate(RATE, ValueOr::Nearest)?;
        params.set_access(Access::RWInterleaved)?;
        params.set_format(Format::s16())?;
        params.set_period_size_near(BLOCK as _, ValueOr::Nearest)?;
        params.set_buffer_size_near((BLOCK * 4) as _)?;
        pcm.hw_params(&params)?;
        let sw = pcm.sw_params_current()?;
        sw.set_start_threshold((BLOCK * 2) as _)?;
        pcm.sw_params(&sw)?;
    }
    Ok(pcm)
}
#[derive(Clone, Copy, Default, PartialEq)]
struct Voice {
    amp: [f32; 2],
    delay: u32,
    len: u32,
    period: u32,
    pos: u32,
}
type Voices = [Voice; 10];
fn render(voices: &mut Voices, (style, shape): (usize, [u16; 4]), buf: &mut [i16; BLOCK * 4]) {
    let mut freq = [[56., 114.], [80., 180.], [42., 89.]][style.min(2)];
    for i in 0..2 {
        if shape[i] > 0 {
            freq[i] = shape[i] as f32;
        }
    }
    let mut mix = [[0f32; 2]; BLOCK];
    for v in voices.iter_mut().filter(|v| v.pos < v.len) {
        for sample in &mut mix {
            if v.delay > 0 {
                v.delay -= 1;
                continue;
            }
            if v.pos == v.len {
                break;
            }
            let pos = v.pos % v.period.max(1);
            let t = pos as f32 / RATE as f32;
            let time = |ms: u16| if ms == 0 { 192. } else { ms as f32 * 48. };
            let edge = (pos as f32 / time(shape[2]))
                .min((v.period - pos).min(v.len - v.pos) as f32 / time(shape[3]))
                .min(1.);
            let env = edge
                * if style == 1 {
                    0.35 + 0.65 * (-t * 34.).exp()
                } else if style == 2 {
                    0.7 + 0.3 * (t * 65.).cos()
                } else {
                    1.
                };
            for ch in 0..2 {
                sample[ch] += v.amp[ch] * env * (std::f32::consts::TAU * freq[ch] * t).sin();
            }
            v.pos += 1;
        }
    }
    for (f, s) in buf.as_chunks_mut::<4>().0.iter_mut().zip(mix) {
        *f = [
            0,
            0,
            (s[0].clamp(-1., 1.) * 16000.) as i16,
            (s[1].clamp(-1., 1.) * 16000.) as i16,
        ];
    }
}
pub struct Stream {
    voices: Arc<Mutex<Voices>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    strength: f32,
    pub underruns: Arc<std::sync::atomic::AtomicUsize>,
}
impl Stream {
    pub fn start(d: &Device, p: &Profile) -> io::Result<Self> {
        let n = card(d)?;
        let pcm = open(n).map_err(io::Error::other)?;
        if card(d)? != n {
            return Err(io::Error::other("DualSense reconnected"));
        }
        // Release classic rumble selection, leaving light, trigger and speaker fields untouched.
        let mut packet = [0u8; 48];
        packet[0] = 2;
        packet[1] = 1;
        let mut hid = fs::OpenOptions::new().write(true).open(&d.node)?;
        if hid.write(&packet)? != packet.len() {
            return Err(io::Error::other("Short haptic mode write"));
        }
        let keep = Arc::new(AtomicBool::new(false));
        let stop = keep.clone();
        let state = Arc::new(Mutex::new([Voice::default(); 10]));
        let voices = state.clone();
        let style = (p.texture, p.shape);
        let underruns = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = underruns.clone();
        let worker = thread::Builder::new()
            .name("ds4linux-haptics".into())
            .spawn(move || {
                let Ok(output) = pcm.io_i16() else { return };
                let mut buf = [0i16; BLOCK * 4];
                let mut offset = BLOCK;
                while !stop.load(Ordering::Acquire) {
                    if offset == BLOCK {
                        let mut snapshot = *voices.lock().unwrap();
                        let original = snapshot;
                        render(&mut snapshot, style, &mut buf);
                        let mut shared = voices.lock().unwrap();
                        for i in 0..10 {
                            if shared[i] == original[i] {
                                shared[i] = snapshot[i];
                            }
                        }
                        offset = 0;
                    }
                    match output.writei(&buf[offset * 4..]) {
                        Ok(n) if n > 0 => offset += n,
                        Err(e) if e.errno() == libc::EPIPE => {
                            counter.fetch_add(1, Ordering::Relaxed);
                            if pcm.prepare().is_err() {
                                break;
                            }
                        }
                        Err(e) if e.errno() != libc::EAGAIN => break,
                        _ => {
                            if pcm.wait(Some(8)).is_err() {
                                break;
                            }
                        }
                    }
                }
                let _ = pcm.drop();
            })?;
        Ok(Self {
            voices: state,
            stop: keep,
            worker: Some(worker),
            underruns,
            strength: p.waveform.min(100) as f32 / 100.,
        })
    }
    pub fn play(&self, id: usize, levels: [f32; 2], delay: u16, ms: u32) {
        self.repeat(id, levels, delay, ms, 1);
    }
    pub fn repeat(&self, id: usize, levels: [f32; 2], delay: u16, ms: u32, count: u32) {
        self.voices.lock().unwrap()[id] = Voice {
            amp: levels.map(|x| x * self.strength),
            pos: 0,
            delay: u32::from(delay) * 48,
            period: ms.min(5000) * 48,
            len: ms.saturating_mul(count).min(5000) * 48,
        };
    }
    pub fn stop(&self, id: usize) {
        self.voices.lock().unwrap()[id] = Voice::default();
    }
    pub fn failed(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.is_finished())
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
#[derive(Default)]
pub struct Driver {
    pub stream: Option<Stream>,
    pub error: Option<String>,
    last: Option<u32>,
}
impl Driver {
    pub fn configure(&mut self, d: &Device, p: &Profile) {
        *self = Self::default();
        if p.waveform == 0 || d.pid != 0xce6 || p.output_mode >= 3 {
            return;
        }
        match Stream::start(d, p) {
            Ok(w) => self.stream = Some(w),
            Err(e) => self.error = Some(format!("USB haptics unavailable ({e}). Using rumble.")),
        }
    }
    pub fn tick(&mut self, buttons: u32, p: &Profile) {
        if self.stream.as_ref().is_some_and(Stream::failed) {
            self.stream = None;
            self.error = Some("USB haptics stopped. Using rumble.".into());
        }
        if let Some(w) = &self.stream {
            let pressed = buttons & !self.last.replace(buttons).unwrap_or(buttons);
            if p.tactile && pressed & 15 != 0 {
                w.play(9, [0.35, 0.6], 0, 28);
            }
        }
    }
}
#[test]
fn output_layout() {
    for style in 0..3 {
        let mut v = [Voice {
            amp: [1., 0.],
            pos: 0,
            delay: 32,
            len: 300,
            period: 300,
        }; 10];
        let mut buf = [1; BLOCK * 4];
        render(&mut v, (style, [0; 4]), &mut buf);
        assert!(buf[..128].iter().all(|n| *n == 0));
        assert!(buf.iter().any(|n| *n != 0));
        assert!(buf
            .iter()
            .enumerate()
            .all(|(i, n)| n.unsigned_abs() <= 16000 && (*n == 0 || i % 4 == 2)));
        render(&mut v, (style, [0; 4]), &mut buf);
        render(&mut v, (style, [0; 4]), &mut buf);
        assert_eq!(buf, [0; BLOCK * 4]);
    }
}

#[test]
#[ignore]
fn actuator_pcm() -> io::Result<()> {
    use std::time::{Duration, Instant};
    let mut d = Device::open()?;
    if d.pid != 0xce6 {
        let Ok(next) = Device::matching(|id| id != d.identity) else {
            return Ok(());
        };
        d = next;
    }
    if d.pid != 0x0ce6 || d.bt {
        return Ok(());
    }
    d.lock_output()?;
    let n = card(&d)?;
    let p = Profile {
        waveform: 35,
        ..Default::default()
    };
    let w = Stream::start(&d, &p)?;
    let mut other = Driver::default();
    other.configure(&d, &p);
    assert!(other.stream.is_none() && other.error.is_some());
    for levels in [[0., 0.], [0.9, 0.], [0., 0.9], [0., 0.]] {
        w.play(0, levels, 0, 330);
        let start = Instant::now();
        let mut samples = vec![];
        while start.elapsed() < Duration::from_millis(430) {
            if let Some(f) = d.next()? {
                if (70..300).contains(&start.elapsed().as_millis()) {
                    samples.push(f.motion[3..].to_vec());
                }
            } else {
                thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(samples.len() > 10 && !w.failed());
        let spread: Vec<_> = (0..3)
            .map(|i| {
                let m = samples.iter().map(|x| x[i] as f32).sum::<f32>() / samples.len() as f32;
                (samples
                    .iter()
                    .map(|x| (x[i] as f32 - m).powi(2))
                    .sum::<f32>()
                    / samples.len() as f32)
                    .sqrt()
            })
            .collect();
        println!(
            "card {n} level {levels:?} samples {} accelerometer deviation {spread:?}",
            samples.len()
        );
    }
    drop(w);
    drop(open(n).map_err(io::Error::other)?);
    Ok(())
}

#[test]
fn repeated_hits_restart_after_initial_delay() {
    let mut vs = [Voice::default(); 10];
    vs[0] = Voice {
        amp: [0.8, 0.6],
        delay: 1920,
        pos: 0,
        period: 3840,
        len: 7680,
    };
    let mut all = Vec::new();
    for _ in 0..51 {
        let mut b = [0; BLOCK * 4];
        render(&mut vs, (1, [0; 4]), &mut b);
        all.extend(b);
    }
    assert!(all[..7680].iter().all(|x| *x == 0));
    assert_eq!(all[7680..23040], all[23040..38400]);
    assert!(all[7680..23040].iter().any(|x| *x != 0));
    assert!(all[38400..].iter().all(|x| *x == 0));
}

pub fn preview(ui: &mut eframe::egui::Ui, p: &mut Profile) {
    use eframe::egui::*;
    ui.collapsing("Waveform editor", |ui| {
        if ui.button("Use style defaults").clicked() {
            p.shape = [0; 4];
        }
        for (i, label) in ["Left Hz", "Right Hz", "Attack ms", "Release ms"]
            .iter()
            .enumerate()
        {
            let mut custom = p.shape[i] > 0;
            ui.horizontal(|ui| {
                if ui.checkbox(&mut custom, *label).changed() {
                    p.shape[i] = if custom { [56, 114, 4, 4][i] } else { 0 };
                }
                if custom {
                    ui.add(Slider::new(
                        &mut p.shape[i],
                        if i < 2 { 35..=200 } else { 1..=100 },
                    ));
                }
            });
        }
        ui.label("100 ms test signal • left and right");
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.), Sense::hover());
        let mut v = [Voice::default(); 10];
        v[0] = Voice {
            amp: [p.waveform as f32 / 100.; 2],
            period: 4800,
            len: 4800,
            ..Default::default()
        };
        let mut paths = [Vec::new(), Vec::new()];
        for i in 0..25 {
            let mut b = [0; BLOCK * 4];
            render(&mut v, (p.texture, p.shape), &mut b);
            for j in (0..BLOCK).step_by(8) {
                for k in 0..2 {
                    paths[k].push(pos2(
                        rect.left() + rect.width() * (i * BLOCK + j) as f32 / 4800.,
                        rect.top() + 24. + 48. * k as f32 - 22. * b[j * 4 + 2 + k] as f32 / 16000.,
                    ));
                }
            }
        }
        for (i, path) in paths.into_iter().enumerate() {
            ui.painter().add(Shape::line(
                path,
                Stroke::new(1.2_f32, [crate::mint(), crate::blue()][i]),
            ));
        }
    });
}
