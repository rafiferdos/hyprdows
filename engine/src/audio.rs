//! Procedurally synthesized switch sounds played through XAudio2.
//! Design (from Material Design sound guidance + notification-sound design write-ups): very short (40-160 ms),
//! soft attack so headphones are not startled, neutral tone, restrained volume, repeatable.
//! One soft tick per desktop passed (like a detent wheel) + a lower, warmer landing thock.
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

pub struct Pack { pub tick: Vec<f32>, pub land: Vec<f32> }

pub fn synth(name: &str) -> Option<Pack> {
    let mut nz = Noise(0x9E3779B9);
    Some(match name {
        // Detent: a soft mechanical notch. Sine body with a tiny filtered-noise click.
        "detent" => {
            let mut lp = 0.0f32;
            let tick = render(70.0, |t, _| { let c = nz.next(); lp += 0.35 * (c - lp); let click = (c - lp) * env(t, 0.0003, 0.0025);
                (TAU * 1900.0 * t).sin() * env(t, 0.0012, 0.012) * 0.8 + (TAU * 950.0 * t).sin() * env(t, 0.0012, 0.02) * 0.3 + click * 0.5 });
            let land = render(160.0, |t, _| { let f = 130.0 + 120.0 * (-t / 0.03).exp(); let c = nz.next(); lp += 0.08 * (c - lp);
                (TAU * f * t).sin() * env(t, 0.0015, 0.05) + lp * env(t, 0.0004, 0.006) * 0.6 });
            Pack { tick: normalize(tick, 0.55), land: normalize(land, 0.85) }
        }
        // Glass: FM bell partials, bright and quick.
        "glass" => {
            let bell = |f0: f32, tau: f32, ms: f32| render(ms, |t, _| { let idx = 2.2 * (-t / 0.03).exp();
                ((TAU * f0 * t).sin() + idx * 0.0 + (TAU * f0 * 1.0 * t + idx * (TAU * f0 * 1.4 * t).sin()).sin()) * 0.5 * env(t, 0.0008, tau) });
            Pack { tick: normalize(bell(2400.0, 0.025, 110.0), 0.45), land: normalize(bell(1600.0, 0.06, 220.0), 0.75) }
        }
        // Air: band-limited whoosh, quick swell.
        "air" => {
            let whoosh = |ms: f32, f0: f32, f1: f32, nz: &mut Noise| { let (mut lp1, mut lp2) = (0.0f32, 0.0f32);
                render(ms, move |_, p| { let f = f0 + (f1 - f0) * p; let a = (TAU * f / SR).min(0.9);
                    let c = nz.next(); lp1 += a * (c - lp1); lp2 += a * (lp1 - lp2); (lp1 - lp2) * (std::f32::consts::PI * p).sin().powf(1.5) }) };
            let mut n1 = Noise(7); let mut n2 = Noise(11);
            Pack { tick: normalize(whoosh(60.0, 2500.0, 4000.0, &mut n1), 0.4), land: normalize(whoosh(150.0, 1400.0, 500.0, &mut n2), 0.7) }
        }
        // Pebble: tiny pitch-dropping sine pop.
        "pebble" => {
            let pop = |f0: f32, f1: f32, tau: f32, ms: f32| render(ms, |t, _| { let f = f1 + (f0 - f1) * (-t / 0.012).exp(); (TAU * f * t).sin() * env(t, 0.0008, tau) });
            Pack { tick: normalize(pop(900.0, 420.0, 0.022, 90.0), 0.5), land: normalize(pop(380.0, 120.0, 0.05, 170.0), 0.85) }
        }
        _ => return None,
    })
}

/// Perceptual volume curve: a linear slider feels far too quiet in its lower half.
pub fn gain(v: f32) -> f32 { v.clamp(0.0, 1.0).powf(0.6) }

/// Writes 16-bit mono PCM WAV files of every pack (single sounds + a 1->3 style sequence) for the docs.
pub fn export_wavs(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let wav = |name: &str, x: &[f32]| -> std::io::Result<()> {
        let mut b = Vec::with_capacity(44 + x.len() * 2);
        let n = (x.len() * 2) as u32;
        b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(1u16.to_le_bytes());
        b.extend((SR as u32).to_le_bytes()); b.extend((SR as u32 * 2).to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(16u16.to_le_bytes()); b.extend(b"data"); b.extend(n.to_le_bytes());
        for v in x { b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
        std::fs::write(dir.join(name), b)
    };
    let pitch = |x: &[f32], st: f32| -> Vec<f32> { let r = 2f32.powf(st / 12.0); (0..(x.len() as f32 / r) as usize).map(|i| { let p = i as f32 * r; let a = p as usize; let f = p - a as f32; x[a] * (1.0 - f) + x.get(a + 1).copied().unwrap_or(0.0) * f }).collect() };
    for name in PACKS {
        let p = synth(name).unwrap();
        wav(&format!("{name}-tick.wav"), &p.tick)?;
        wav(&format!("{name}-land.wav"), &p.land)?;
        // what a 1 -> 3 jump sounds like: tick, higher tick, landing
        let (t1, t2) = (pitch(&p.tick, 1.0), pitch(&p.tick, 1.7));
        let mut seq = vec![0.0f32; (SR * 0.62) as usize];
        for (at, snd, g) in [(0.0, &t1, 0.75f32), (0.11, &t2, 0.75), (0.24, &p.land, 1.0)] { let o = (at * SR) as usize; for (i, v) in snd.iter().enumerate() { if o + i < seq.len() { seq[o + i] += v * g; } } }
        wav(&format!("{name}-jump-1-to-3.wav"), &seq)?;
    }
    Ok(())
}

pub const PACKS: [&str; 4] = ["detent", "glass", "air", "pebble"];

pub struct Audio {
    _xa: IXAudio2,
    _master: IXAudio2MasteringVoice,
    voices: Vec<IXAudio2SourceVoice>,
    next: usize,
    chans: u32,
    packs: HashMap<String, Pack>,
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
            let fmt = WAVEFORMATEX { wFormatTag: 3 /*IEEE float*/, nChannels: 1, nSamplesPerSec: SR as u32, nAvgBytesPerSec: SR as u32 * 4, nBlockAlign: 4, wBitsPerSample: 32, cbSize: 0 };
            let mut voices = vec![];
            for _ in 0..16 {
                let mut v: Option<IXAudio2SourceVoice> = None;
                xa.CreateSourceVoice(&mut v, &fmt, 0, 4.0, None, None, None).map_err(|e| e.to_string())?;
                let v = v.ok_or("no voice")?; v.Start(0, XAUDIO2_COMMIT_NOW).map_err(|e| e.to_string())?; voices.push(v);
            }
            let packs = PACKS.iter().map(|p| (p.to_string(), synth(p).unwrap())).collect();
            Ok(Audio { _xa: xa, _master: master, voices, next: 0, chans: det.InputChannels.max(1), packs })
        }
    }

    /// land: false = tick, true = landing. pan -1..1, pitch in semitones. Returns the first failing XAudio2 call.
    pub fn play(&mut self, pack: &str, land: bool, volume: f32, semitones: f32, pan: f32) -> std::result::Result<(), String> {
        let Some(p) = self.packs.get(pack) else { return Err(format!("unknown pack '{pack}'")) };
        let data = if land { &p.land } else { &p.tick };
        let v = &self.voices[self.next]; self.next = (self.next + 1) % self.voices.len();
        let e = |what: &str| { let what = what.to_string(); move |e: windows::core::Error| format!("{what}: {e}") };
        unsafe {
            v.Stop(0, XAUDIO2_COMMIT_NOW).map_err(e("Stop"))?;
            v.FlushSourceBuffers().map_err(e("FlushSourceBuffers"))?;
            let buf = XAUDIO2_BUFFER { Flags: XAUDIO2_END_OF_STREAM, AudioBytes: (data.len() * 4) as u32, pAudioData: data.as_ptr() as *const u8, ..Default::default() };
            v.SubmitSourceBuffer(&buf, None).map_err(e("SubmitSourceBuffer"))?;
            v.SetVolume(gain(volume), XAUDIO2_COMMIT_NOW).map_err(e("SetVolume"))?;
            v.SetFrequencyRatio(2f32.powf(semitones / 12.0).clamp(0.25, 4.0), XAUDIO2_COMMIT_NOW).map_err(e("SetFrequencyRatio"))?;
            if self.chans >= 2 {
                let a = (pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * std::f32::consts::PI; // equal-power pan
                let mut m = vec![0.0f32; self.chans as usize]; m[0] = a.cos(); m[1] = a.sin();
                v.SetOutputMatrix(None, 1, self.chans, m.as_ptr(), XAUDIO2_COMMIT_NOW).map_err(e("SetOutputMatrix"))?;
            }
            v.Start(0, XAUDIO2_COMMIT_NOW).map_err(e("Start"))?;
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
    #[test] fn packs_are_sane() {
        for name in PACKS {
            let p = synth(name).unwrap();
            for (label, s, min_ms, max_ms) in [("tick", &p.tick, 40.0, 130.0), ("land", &p.land, 120.0, 260.0)] {
                let ms = s.len() as f32 / SR * 1000.0;
                let peak = s.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
                assert!(ms >= min_ms && ms <= max_ms, "{name} {label} length {ms}ms");
                assert!(peak > 0.2, "{name} {label} silent (peak {peak})");
                assert!(peak <= 0.891, "{name} {label} clips (peak {peak} > -1 dBFS)");
                assert!(s.iter().all(|x| x.is_finite()), "{name} {label} NaN");
                assert!(s.last().unwrap().abs() < 0.01, "{name} {label} ends abruptly");
            }
        }
    }
}
