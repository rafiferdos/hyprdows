//! Switch sounds played through XAudio2: synthesized ones, and a few cut from CC0 recordings (tools/make_sounds.py).
//! Design (from Material Design sound guidance + notification-sound design write-ups): very short (40-160 ms),
//! soft attack so headphones are not startled, neutral tone, restrained volume, repeatable.
//! One soft tick per desktop passed (like a detent wheel) + a lower, warmer landing thock. Some packs instead have a
//! sound that lasts as long as the slide and travels from one ear to the other (`go`).
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Audio::XAudio2::*;

pub const SR: f32 = 48_000.0;
const TAU: f32 = std::f32::consts::TAU;

struct Noise(u32);
impl Noise { fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0 } }

fn env(t: f32, attack: f32, tau: f32) -> f32 { (1.0 - (-t / attack.max(1e-4)).exp()) * (-t / tau).exp() }

fn normalize(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    // 2 ms fade-out guard against clicks, then scale to the requested peak
    let n = v.len(); let f = (0.002 * SR) as usize;
    for i in 0..f.min(n) { v[n - 1 - i] *= i as f32 / f as f32; }
    let m = v.iter().fold(0.0f32, |a, &x| a.max(x.abs())).max(1e-6);
    for x in v.iter_mut() { *x *= peak / m; }
    v
}

fn render(ms: f32, mut f: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    let n = (ms / 1000.0 * SR) as usize;
    (0..n).map(|i| f(i as f32 / SR, i as f32 / n as f32)).collect()
}

/// Stereo samples, left and right.
pub type Snd = Vec<[f32; 2]>;
#[derive(Default)]
pub struct Pack { pub tick: Snd, pub land: Snd }
pub enum Part { /** for a slide of this many ms */ Go(f32), Tick, Land }

fn mono(v: Vec<f32>) -> Snd { v.into_iter().map(|x| [x, x]).collect() }

/// A file written by tools/make_sounds.py: 44 byte header, 16-bit stereo at 48 kHz.
fn wav(b: &[u8]) -> Snd {
    let s = |c: &[u8]| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0;
    b[44..].chunks_exact(4).map(|c| [s(&c[..2]), s(&c[2..])]).collect()
}

/// Loudness of the loudest 100 ms as the ear hears it (K-weighting, ITU-R BS.1770, at 48 kHz).
fn loudness(x: &Snd) -> f32 {
    let mut e = vec![0.0f32; x.len()];
    for c in 0..2 {
        let (mut a, mut b) = ([0.0f64; 2], [0.0f64; 2]);
        for (i, s) in x.iter().enumerate() {
            let w = s[c] as f64 + 1.690_659_293_182_41 * a[0] - 0.732_480_774_215_85 * a[1];
            let y = 1.535_124_859_586_97 * w - 2.691_696_189_406_38 * a[0] + 1.198_392_810_852_85 * a[1]; a = [w, a[0]];
            let w = y + 1.990_047_454_833_98 * b[0] - 0.990_072_250_366_21 * b[1];
            let y = w - 2.0 * b[0] + b[1]; b = [w, b[0]];
            e[i] += (y * y) as f32;
        }
    }
    let n = (0.1 * SR) as usize; let (mut sum, mut best) = (0.0f32, 0.0f32);
    for i in 0..e.len() { sum += e[i]; if i >= n { sum -= e[i - n]; } best = best.max(sum); }
    (best / n as f32).sqrt()
}

/// Same loudness for every pack. Peaks that would clip are rounded off, not cut.
fn level(mut x: Snd, target: f32) -> Snd {
    if x.is_empty() { return x; }
    for _ in 0..4 { // rounding peaks costs a little loudness, so approach it
        let g = target / loudness(&x).max(1e-6);
        for v in x.iter_mut().flatten() { let y = (*v * g).abs(); *v = v.signum() * if y > 0.6 { 0.6 + 0.28 * ((y - 0.6) / 0.28).tanh() } else { y }; }
    }
    x
}

/// Puts a sound beside the listener, moving `from` -> `to` (-1 left .. 1 right) while it plays. The far ear hears it
/// quieter, duller and up to 0.6 ms later, as it does in a room; level alone sounds like a balance knob.
fn place(x: &Snd, from: f32, to: f32) -> Snd {
    let n = x.len(); let mut lp = [0.0f32; 2];
    let at = |i: f32, c: usize| { let a = i.floor(); let f = i - a; let g = |k: f32| if k < 0.0 { 0.0 } else { x.get(k as usize).map_or(0.0, |v| v[c]) }; g(a) * (1.0 - f) + g(a + 1.0) * f };
    (0..n + if from == to && from == 0.0 { 0 } else { 30 }).map(|i| {
        let p = (i as f32 / n as f32).min(1.0); let pos = (from + (to - from) * p * p * (3.0 - 2.0 * p)).clamp(-1.0, 1.0);
        let mut o = [0.0; 2];
        for c in 0..2 {
            let far = if c == 0 { pos.max(0.0) } else { (-pos).max(0.0) };
            let v = at(i as f32 - far * 0.0006 * SR, c);
            lp[c] += 0.25 * (v - lp[c]);
            o[c] = (v + (lp[c] - v) * far * 0.8) * (1.0 - 0.6 * far);
        }
        o
    }).collect()
}

/// The sound of a whole slide, for the packs that have one.
fn go(pack: &str, ms: f32) -> Option<Snd> {
    let ms = ms.clamp(180.0, 1200.0);
    // most curves are fastest early on, and so is the swell
    let swell = |p: f32, k: f32| (std::f32::consts::PI * p.powf(0.62)).sin().max(0.0).powf(k);
    let x = match pack {
        // Swoosh: air rushing past. Each ear gets its own turbulence on top of a shared body.
        "swoosh" => {
            let mut nz = [Noise(0x1234_5678), Noise(0x9E37_79B9), Noise(0x0BAD_CAFE)]; let mut f = [[0.0f32; 4]; 2];
            let n = (ms / 1000.0 * SR) as usize;
            (0..n).map(|i| {
                let p = i as f32 / n as f32; let both = nz[2].next(); let mut o = [0.0; 2];
                for c in 0..2 {
                    let v = both * 0.6 + nz[c].next() * 0.7; let s = &mut f[c];
                    let a = (TAU * (450.0 + 2600.0 * swell(p, 1.5)) / SR).min(0.9);
                    s[0] += a * (v - s[0]); s[1] += a * (s[0] - s[1]); s[2] += a * 0.35 * (s[1] - s[2]); // 2 low-passes minus a lower one: a band
                    o[c] = (s[1] - s[2]) * swell(p, 1.7);
                }
                o
            }).collect()
        }
        // Deep sweep: a low swell. The harmonics let small speakers, which cannot play 60 Hz, hint at it.
        "deep" => {
            let mut nz = [Noise(3), Noise(5)]; let mut f = [[0.0f32; 2]; 2]; let mut ph = 0.0f32; let n = (ms / 1000.0 * SR) as usize;
            (0..n).map(|i| {
                let p = i as f32 / n as f32; ph += TAU * (52.0 + 58.0 * swell(p, 1.2)) / SR;
                let tone = (2.2 * ph.sin()).tanh() * 0.8 + (2.0 * ph).sin() * 0.25; let mut o = [0.0; 2];
                for c in 0..2 { let s = &mut f[c]; s[0] += 0.04 * (nz[c].next() - s[0]); s[1] += 0.04 * (s[0] - s[1]); o[c] = (tone + s[1] * 2.5) * swell(p, 1.4); }
                o
            }).collect()
        }
        "paper" => wav(include_bytes!("../sounds/paper-go.wav")),
        _ => return None,
    };
    Some(level(x, LAND * 0.85))
}

/// Loudness of a landing: that of Detent, the first pack.
const LAND: f32 = 0.3;

pub fn pack(name: &str) -> Option<Pack> { synth(name).map(|p| Pack { tick: level(p.tick, LAND * 0.6), land: level(p.land, LAND) }) }

/// Notes pack: every desktop has its own note of a pentatonic scale, so any jump sounds in tune.
pub fn note(desktop: usize) -> f32 { [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0][desktop % 9] - 7.0 }

fn synth(name: &str) -> Option<Pack> {
    let mut nz = Noise(0x9E3779B9);
    Some(match name {
        // Detent: a soft mechanical notch. Sine body with a tiny filtered-noise click.
        "detent" => {
            let mut lp = 0.0f32;
            let tick = render(70.0, |t, _| { let c = nz.next(); lp += 0.35 * (c - lp); let click = (c - lp) * env(t, 0.0003, 0.0025);
                (TAU * 1900.0 * t).sin() * env(t, 0.0012, 0.012) * 0.8 + (TAU * 950.0 * t).sin() * env(t, 0.0012, 0.02) * 0.3 + click * 0.5 });
            let land = render(160.0, |t, _| { let f = 130.0 + 120.0 * (-t / 0.03).exp(); let c = nz.next(); lp += 0.08 * (c - lp);
                (TAU * f * t).sin() * env(t, 0.0015, 0.05) + lp * env(t, 0.0004, 0.006) * 0.6 });
            Pack { tick: mono(normalize(tick, 0.55)), land: mono(normalize(land, 0.85)) }
        }
        // Glass: FM bell partials, bright and quick.
        "glass" => {
            let bell = |f0: f32, tau: f32, ms: f32| render(ms, |t, _| { let idx = 2.2 * (-t / 0.03).exp();
                ((TAU * f0 * t).sin() + idx * 0.0 + (TAU * f0 * 1.0 * t + idx * (TAU * f0 * 1.4 * t).sin()).sin()) * 0.5 * env(t, 0.0008, tau) });
            Pack { tick: mono(normalize(bell(2400.0, 0.025, 110.0), 0.45)), land: mono(normalize(bell(1600.0, 0.06, 220.0), 0.75)) }
        }
        // Air: band-limited whoosh, quick swell.
        "air" => {
            let whoosh = |ms: f32, f0: f32, f1: f32, nz: &mut Noise| { let (mut lp1, mut lp2) = (0.0f32, 0.0f32);
                render(ms, move |_, p| { let f = f0 + (f1 - f0) * p; let a = (TAU * f / SR).min(0.9);
                    let c = nz.next(); lp1 += a * (c - lp1); lp2 += a * (lp1 - lp2); (lp1 - lp2) * (std::f32::consts::PI * p).sin().powf(1.5) }) };
            let mut n1 = Noise(7); let mut n2 = Noise(11);
            Pack { tick: mono(normalize(whoosh(60.0, 2500.0, 4000.0, &mut n1), 0.4)), land: mono(normalize(whoosh(150.0, 1400.0, 500.0, &mut n2), 0.7)) }
        }
        // Pebble: tiny pitch-dropping sine pop.
        "pebble" => {
            let pop = |f0: f32, f1: f32, tau: f32, ms: f32| render(ms, |t, _| { let f = f1 + (f0 - f1) * (-t / 0.012).exp(); (TAU * f * t).sin() * env(t, 0.0008, tau) });
            Pack { tick: mono(normalize(pop(900.0, 420.0, 0.022, 90.0), 0.5)), land: mono(normalize(pop(380.0, 120.0, 0.05, 170.0), 0.85)) }
        }
        // Droplet: an air bubble closing in water rises in pitch; two quieter drops follow, one on each side.
        "droplet" => {
            let drop = |f0: f32, f1: f32, tau: f32, ms: f32| { let mut ph = 0.0f32; render(ms, move |t, _| { ph += TAU * (f0 + (f1 - f0) * (t / 0.045).min(1.0).powf(1.6)) / SR; ph.sin() * env(t, 0.0012, tau) }) };
            let (big, a, b) = (drop(520.0, 1350.0, 0.032, 150.0), drop(760.0, 1800.0, 0.022, 90.0), drop(900.0, 2100.0, 0.018, 80.0));
            let mut land = mono(big); land.resize((0.235 * SR) as usize, [0.0; 2]);
            for (d, ms, g) in [(a, 72.0, [0.32, 0.1]), (b, 138.0, [0.06, 0.2])] { let o = (ms / 1000.0 * SR) as usize; for (i, v) in d.iter().enumerate() { if let Some(l) = land.get_mut(o + i) { for c in 0..2 { l[c] += v * g[c]; } } } }
            Pack { tick: mono(normalize(drop(850.0, 1900.0, 0.02, 90.0), 0.5)), land }
        }
        // Notes: a plucked tine (kalimba). The ears hear it a hair out of tune with each other, which gives it width.
        "notes" => {
            let tine = |tau: f32, ms: f32| { let ear = |d: f32| normalize(render(ms, |t, _| { let w = TAU * 392.0 * d * t;
                w.sin() * env(t, 0.0015, tau) + (2.0 * w).sin() * 0.18 * env(t, 0.001, tau * 0.6) + (5.42 * w).sin() * 0.16 * env(t, 0.0006, 0.018) }), 0.8);
                ear(1.0008).into_iter().zip(ear(0.9992)).map(|(l, r)| [l, r]).collect::<Snd>() };
            Pack { tick: tine(0.07, 240.0), land: tine(0.15, 560.0) }
        }
        "swoosh" => Pack::default(),
        // a soft floor under the end of the sweep
        "deep" => Pack { land: mono(normalize(render(240.0, |t, _| { let f = 62.0 + 70.0 * (-t / 0.025).exp(); (1.8 * (TAU * f * t).sin()).tanh() * env(t, 0.004, 0.06) }), 0.8)), ..Default::default() },
        "key" => Pack { tick: wav(include_bytes!("../sounds/key-tick.wav")), land: wav(include_bytes!("../sounds/key-land.wav")) },
        "wood" => Pack { tick: wav(include_bytes!("../sounds/wood-tick.wav")), land: wav(include_bytes!("../sounds/wood-land.wav")) },
        "switch" => Pack { tick: wav(include_bytes!("../sounds/switch-tick.wav")), land: wav(include_bytes!("../sounds/switch-land.wav")) },
        "paper" => Pack { land: wav(include_bytes!("../sounds/paper-land.wav")), ..Default::default() },
        _ => return None,
    })
}

/// Perceptual volume curve: a linear slider feels far too quiet in its lower half.
pub fn gain(v: f32) -> f32 { v.clamp(0.0, 1.0).powf(0.6) }

fn pitched(x: &Snd, st: f32) -> Snd { let r = 2f32.powf(st / 12.0); (0..(x.len() as f32 / r) as usize).map(|i| { let p = i as f32 * r; let a = p as usize; let f = p - a as f32; let n = x.get(a + 1).copied().unwrap_or_default(); [0, 1].map(|c| x[a][c] * (1.0 - f) + n[c] * f) }).collect() }

/// What a jump from desktop 1 to 3 sounds like.
fn sequence(name: &str) -> Snd {
    let p = pack(name).unwrap(); let n = |d: usize, st: f32| if name == "notes" { note(d) } else { st };
    let mut seq = vec![[0.0f32; 2]; (SR * 0.75) as usize];
    let parts = [(0.0, place(&go(name, 420.0).unwrap_or_default(), -0.9, 0.9)), (0.11, place(&pitched(&p.tick, n(1, 1.0)), 0.0, 0.0)), (0.3, place(&pitched(&p.land, n(2, 0.5)), 0.6, 0.6))];
    for (at, snd) in parts { let o = (at * SR) as usize; for (i, v) in snd.iter().enumerate() { if let Some(s) = seq.get_mut(o + i) { for c in 0..2 { s[c] += v[c]; } } } }
    seq
}

/// Writes a 1 -> 3 jump with every pack as 16-bit stereo WAV files, for the docs.
pub fn export_wavs(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for name in PACKS {
        let x = sequence(name); let n = (x.len() * 4) as u32; let mut b = Vec::with_capacity(44 + x.len() * 4);
        b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(2u16.to_le_bytes());
        b.extend((SR as u32).to_le_bytes()); b.extend((SR as u32 * 4).to_le_bytes()); b.extend(4u16.to_le_bytes()); b.extend(16u16.to_le_bytes()); b.extend(b"data"); b.extend(n.to_le_bytes());
        for v in x.iter().flatten() { b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
        std::fs::write(dir.join(format!("{name}-jump-1-to-3.wav")), b)?;
    }
    Ok(())
}

pub const PACKS: [&str; 12] = ["detent", "glass", "air", "pebble", "swoosh", "deep", "key", "wood", "switch", "paper", "droplet", "notes"];

pub struct Audio {
    _xa: IXAudio2,
    _master: IXAudio2MasteringVoice,
    voices: Vec<IXAudio2SourceVoice>,
    next: usize,
    /// voice of the last travelling sound
    going: Option<usize>,
    /// the last slide sound made; making one takes 2 ms
    made: Option<(String, f32, Snd)>,
    packs: HashMap<String, Pack>,
    /// what each voice is playing; XAudio2 reads it while it plays
    bufs: Vec<Snd>,
}

impl Audio {
    pub fn new() -> std::result::Result<Audio, String> {
        unsafe {
            let mut xa: Option<IXAudio2> = None;
            XAudio2CreateWithVersionInfo(&mut xa, 0, XAUDIO2_DEFAULT_PROCESSOR, 0x0A00_0000).map_err(|e| e.to_string())?;
            let xa = xa.ok_or("no xaudio2")?;
            let mut master: Option<IXAudio2MasteringVoice> = None;
            xa.CreateMasteringVoice(&mut master, 0, 0, 0, PCWSTR::null(), None, AudioCategory_GameEffects).map_err(|e| e.to_string())?;
            let master = master.ok_or("no master")?;
            let det = IXAudio2Voice::GetVoiceDetails(&master);
            let fmt = WAVEFORMATEX { wFormatTag: 3 /*IEEE float*/, nChannels: 2, nSamplesPerSec: SR as u32, nAvgBytesPerSec: SR as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
            let chans = det.InputChannels.max(1) as usize;
            let mut m = vec![0.0f32; 2 * chans]; // left and right go to the front speakers only
            if chans == 1 { m = vec![0.5, 0.5]; } else { m[0] = 1.0; m[3] = 1.0; }
            let mut voices = vec![];
            for _ in 0..16 {
                let mut v: Option<IXAudio2SourceVoice> = None;
                xa.CreateSourceVoice(&mut v, &fmt, 0, 4.0, None, None, None).map_err(|e| e.to_string())?;
                let v = v.ok_or("no voice")?; v.SetOutputMatrix(None, 2, chans as u32, m.as_ptr(), XAUDIO2_COMMIT_NOW).map_err(|e| e.to_string())?; v.Start(0, XAUDIO2_COMMIT_NOW).map_err(|e| e.to_string())?; voices.push(v);
            }
            let packs = PACKS.iter().map(|p| (p.to_string(), pack(p).unwrap())).collect();
            Ok(Audio { _xa: xa, _master: master, bufs: vec![vec![]; voices.len()], voices, next: 0, going: None, made: None, packs })
        }
    }

    /// Does this pack have a sound for the whole slide?
    pub fn travels(pack: &str) -> bool { matches!(pack, "swoosh" | "deep" | "paper") }

    /// Plays a part of a pack, moving `from` -> `to` (-1 left .. 1 right). Pitch in semitones. Returns the first failing XAudio2 call.
    pub fn play(&mut self, pack: &str, part: Part, volume: f32, semitones: f32, from: f32, to: f32) -> std::result::Result<(), String> {
        let Some(p) = self.packs.get(pack) else { return Err(format!("unknown pack '{pack}'")) };
        let e = |what: &str| { let what = what.to_string(); move |e: windows::core::Error| format!("{what}: {e}") };
        let travels = matches!(part, Part::Go(_));
        let data = match part { Part::Go(ms) => {
                if !self.made.as_ref().is_some_and(|m| m.0 == pack && m.1 == ms) { let Some(x) = go(pack, ms) else { return Ok(()) }; self.made = Some((pack.into(), ms, x)); }
                self.made.as_ref().map_or(vec![], |m| place(&m.2, from, to))
            }
            Part::Tick => place(&p.tick, from, to), Part::Land => place(&p.land, from, to) };
        if data.iter().all(|v| *v == [0.0; 2]) { return Ok(()); }
        unsafe {
            // a new slide replaces the previous one's sound (XAudio2 ramps the volume, so no click)
            if travels { if let Some(i) = self.going.take() { let _ = self.voices[i].SetVolume(0.0, XAUDIO2_COMMIT_NOW); } }
            let n = self.voices.len();
            let free = |i: &usize| { let mut s = XAUDIO2_VOICE_STATE::default(); self.voices[*i].GetState(&mut s, XAUDIO2_VOICE_NOSAMPLESPLAYED); s.BuffersQueued == 0 };
            let Some(i) = (0..n).map(|k| (self.next + k) % n).find(free) else { return Ok(()) }; // 16 sounds at once: nobody misses one more
            self.next = (i + 1) % n; self.bufs[i] = data;
            let (v, data) = (&self.voices[i], &self.bufs[i]);
            v.SetVolume(gain(volume), XAUDIO2_COMMIT_NOW).map_err(e("SetVolume"))?;
            v.SetFrequencyRatio(2f32.powf(semitones / 12.0).clamp(0.25, 4.0), XAUDIO2_COMMIT_NOW).map_err(e("SetFrequencyRatio"))?;
            let buf = XAUDIO2_BUFFER { Flags: XAUDIO2_END_OF_STREAM, AudioBytes: (data.len() * 8) as u32, pAudioData: data.as_ptr() as *const u8, ..Default::default() };
            v.SubmitSourceBuffer(&buf, None).map_err(e("SubmitSourceBuffer"))?;
            v.Start(0, XAUDIO2_COMMIT_NOW).map_err(e("Start"))?;
            if travels { self.going = Some(i); }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn volume_curve_is_monotonic_and_lifts_low_volumes() {
        assert_eq!(gain(0.0), 0.0); assert_eq!(gain(1.0), 1.0); assert!(gain(0.45) > 0.55 && gain(0.45) < 0.7);
        let mut last = 0.0; for i in 0..=100 { let g = gain(i as f32 / 100.0); assert!(g >= last); last = g; }
    }
    fn peak(s: &Snd) -> f32 { s.iter().flatten().fold(0.0f32, |a, &x| a.max(x.abs())) }
    #[test] fn packs_are_sane() {
        for name in PACKS {
            let p = pack(name).unwrap(); let g = go(name, 440.0);
            assert_eq!(g.is_some(), Audio::travels(name));
            for (label, s, min_ms, max_ms, loud) in [("tick", &p.tick, 25.0, 250.0, LAND * 0.6), ("land", &p.land, 90.0, 570.0, LAND), ("go", &g.unwrap_or_default(), 300.0, 450.0, LAND * 0.85)] {
                if s.is_empty() { assert!(label == "go" || Audio::travels(name), "{name} {label} missing"); continue; }
                let ms = s.len() as f32 / SR * 1000.0; let db = 20.0 * (loudness(s) / loud).log10();
                println!("{name:8} {label} {ms:4.0} ms, peak {:.2}, loudness {db:+.1} dB", peak(s));
                assert!(ms >= min_ms && ms <= max_ms, "{name} {label} length {ms}ms");
                assert!(db.abs() < 1.5, "{name} {label} is {db:.1} dB off");
                assert!(peak(s) <= 0.891, "{name} {label} clips");
                assert!(s.iter().flatten().all(|x| x.is_finite()), "{name} {label} NaN");
                assert!(s.last().unwrap().iter().all(|x| x.abs() < 0.02), "{name} {label} ends abruptly");
            }
        }
    }
    #[test] #[ignore] fn cost_of_a_slide_sound() { // cargo test --release cost -- --ignored --nocapture
        for name in ["swoosh", "deep", "paper"] { let t = std::time::Instant::now(); let x = place(&go(name, 440.0).unwrap(), -0.9, 0.9); println!("{name} {} samples {:?}", x.len(), t.elapsed()); }
    }
    #[test] fn slides_travel_from_ear_to_ear() {
        let side = |s: &[[f32; 2]]| { let e = |c: usize| s.iter().map(|v| v[c] * v[c]).sum::<f32>(); 10.0 * (e(1) / e(0)).log10() };
        for name in PACKS.into_iter().filter(|n| Audio::travels(n)) {
            let x = place(&go(name, 440.0).unwrap(), -0.9, 0.9); let n = x.len();
            assert!(side(&x[n / 12..n / 4]) < -3.0 && side(&x[n * 3 / 4..n * 11 / 12]) > 3.0, "{name}: {} -> {}", side(&x[n / 12..n / 4]), side(&x[n * 3 / 4..n * 11 / 12]));
        }
    }
    /// 1 -> 3 jumps compared by how much energy each octave has in every 25 ms.
    #[test] fn packs_do_not_sound_alike() {
        let print = |name: &str| -> Vec<f32> {
            let x: Vec<f32> = sequence(name).iter().map(|v| v[0] + v[1]).collect(); let mut out = vec![];
            for w in x.chunks(1200) { for k in 0..8 {
                let c = 2.0 * (TAU * 70.0 * 2f32.powi(k) / SR).cos(); let (mut a, mut b) = (0.0f32, 0.0f32);
                for v in w { let s = v + c * a - b; b = a; a = s; }
                out.push(((a * a + b * b - c * a * b).max(0.0) / 1200.0 + 1e-3).log10());
            } }
            out
        };
        let all: Vec<_> = PACKS.iter().map(|n| (n, print(n))).collect(); let mut d = vec![];
        for (i, a) in all.iter().enumerate() { for b in &all[..i] { d.push(((a.1.iter().zip(&b.1).map(|(x, y)| (x - y).powi(2)).sum::<f32>() / a.1.len() as f32).sqrt(), a.0, b.0)); } }
        d.sort_by(|a, b| a.0.total_cmp(&b.0)); println!("closest: {:?}", &d[..6]);
        assert!(d[0].0 > 0.2, "{:?} sound alike", d[0]);
    }
}
