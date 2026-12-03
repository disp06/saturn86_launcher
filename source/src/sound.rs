//! Tiny synthesized terminal sounds. Windows: PlaySound (effects) + a looping waveOut buffer (CRT hum).
//! No audio thread runs; idle cost is zero.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Hover,
    Click,
    Confirm,
    Launch,
    Error,
    Boot,
    Hyper,
}

const RATE: u32 = 22050;

fn wav(samples: &[f32], vol: f32) -> Vec<u8> {
    let n = samples.len() as u32;
    let mut v = Vec::with_capacity(44 + n as usize * 2);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + n * 2).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(n * 2).to_le_bytes());
    for s in samples {
        let x = (s * vol).clamp(-1.0, 1.0);
        v.extend_from_slice(&((x * 32000.0) as i16).to_le_bytes());
    }
    v
}

fn square(f: f32, t: f32) -> f32 {
    if (t * f).fract() < 0.5 { 1.0 } else { -1.0 }
}

fn env(i: usize, n: usize, attack: usize) -> f32 {
    let a = if i < attack { i as f32 / attack.max(1) as f32 } else { 1.0 };
    let r = 1.0 - i as f32 / n as f32;
    a * r * r
}

fn synth(s: Sfx) -> Vec<f32> {
    let secs = |x: f32| (x * RATE as f32) as usize;
    let mut seed = 0x2545F491u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    match s {
        Sfx::Hover => {
            let n = secs(0.012);
            (0..n).map(|i| square(2400.0, i as f32 / RATE as f32) * 0.10 * env(i, n, 10)).collect()
        }
        Sfx::Click => {
            let n = secs(0.035);
            (0..n).map(|i| (noise() * 0.5 + square(180.0, i as f32 / RATE as f32) * 0.3) * 0.5 * env(i, n, 5)).collect()
        }
        Sfx::Confirm => {
            let n = secs(0.16);
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = if t < 0.07 { 880.0 } else { 1320.0 };
                    square(f, t) * 0.22 * env(i, n, 30)
                })
                .collect()
        }
        Sfx::Launch => {
            let n = secs(0.55);
            let mut ph = 0.0f32;
            (0..n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let f = 220.0 + 1400.0 * t * t;
                    ph += f / RATE as f32;
                    let sq = if ph.fract() < 0.5 { 1.0 } else { -1.0 };
                    (sq * 0.22 + noise() * 0.04) * (1.0 - t).powf(0.6) * (i as f32 / 200.0).min(1.0)
                })
                .collect()
        }
        Sfx::Error => {
            let n = secs(0.3);
            (0..n).map(|i| square(110.0, i as f32 / RATE as f32) * 0.25 * env(i, n, 20)).collect()
        }
        Sfx::Boot => {
            let n = secs(0.25);
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = [523.0, 659.0, 784.0, 1046.0][((t / 0.0625) as usize).min(3)];
                    square(f, t) * 0.16 * (1.0 - i as f32 / n as f32)
                })
                .collect()
        }
        Sfx::Hyper => {
            let n = secs(0.9);
            let mut ph = 0.0f32;
            (0..n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let f = 80.0 + 900.0 * t.powf(2.5);
                    ph += f / RATE as f32;
                    ((ph * std::f32::consts::TAU).sin() * 0.3 + noise() * 0.12 * t) * (t * 6.0).min(1.0) * (1.0 - t).powf(0.3)
                })
                .collect()
        }
    }
}

fn hum_samples() -> Vec<f32> {
    // 1 second loop of mains hum + faint flyback whine + hiss
    let n = RATE as usize;
    let mut seed = 99u32;
    (0..n)
        .map(|i| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let nz = (seed >> 9) as f32 / (1u32 << 23) as f32 - 1.0;
            let t = i as f32 / RATE as f32;
            let tau = std::f32::consts::TAU;
            (tau * 50.0 * t).sin() * 0.05 + (tau * 100.0 * t).sin() * 0.03 + (tau * 150.0 * t).sin() * 0.012 + nz * 0.006
        })
        .collect()
}

pub struct Sound {
    bank: Vec<(Sfx, Vec<u8>)>,
    vol: f32,
    #[allow(dead_code)]
    hum: Option<hum::Hum>,
}

impl Sound {
    pub fn new(vol: f32) -> Self {
        let mut s = Sound { bank: vec![], vol: -1.0, hum: None };
        s.set_volume(vol);
        s
    }

    pub fn set_volume(&mut self, vol: f32) {
        if (vol - self.vol).abs() < 0.001 {
            return;
        }
        self.vol = vol;
        stop_all();
        let all = [Sfx::Hover, Sfx::Click, Sfx::Confirm, Sfx::Launch, Sfx::Error, Sfx::Boot, Sfx::Hyper];
        self.bank = all.iter().map(|&s| (s, wav(&synth(s), vol))).collect();
        if self.hum.is_some() {
            self.hum = None;
            self.hum = hum::Hum::start(&wav(&hum_samples(), vol));
        }
    }

    pub fn play(&self, s: Sfx) {
        if let Some((_, data)) = self.bank.iter().find(|(k, _)| *k == s) {
            play_mem(data);
        }
    }

    pub fn set_hum(&mut self, on: bool) {
        match (on, self.hum.is_some()) {
            (true, false) => self.hum = hum::Hum::start(&wav(&hum_samples(), self.vol)),
            (false, true) => self.hum = None,
            _ => {}
        }
    }
}

#[cfg(windows)]
fn play_mem(data: &[u8]) {
    use windows_sys::Win32::Media::Audio::*;
    // PlaySound with SND_ASYNC|SND_MEMORY reads the buffer while playing; the bank outlives playback
    // (it's only replaced on volume change, when we stop the current sound first).
    unsafe {
        PlaySoundW(data.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}
#[cfg(not(windows))]
fn play_mem(_data: &[u8]) {}

#[cfg(windows)]
fn stop_all() {
    unsafe {
        windows_sys::Win32::Media::Audio::PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
    }
}
#[cfg(not(windows))]
fn stop_all() {}

impl Drop for Sound {
    fn drop(&mut self) {
        stop_all();
    }
}

#[cfg(windows)]
mod hum {
    use windows_sys::Win32::Media::Audio::*;

    pub struct Hum {
        h: HWAVEOUT,
        hdr: Box<WAVEHDR>,
        _pcm: Vec<u8>,
    }

    impl Hum {
        pub fn start(wav: &[u8]) -> Option<Hum> {
            let pcm = wav[44..].to_vec();
            unsafe {
                let fmt = WAVEFORMATEX {
                    wFormatTag: 1,
                    nChannels: 1,
                    nSamplesPerSec: super::RATE,
                    nAvgBytesPerSec: super::RATE * 2,
                    nBlockAlign: 2,
                    wBitsPerSample: 16,
                    cbSize: 0,
                };
                let mut h: HWAVEOUT = std::mem::zeroed();
                if waveOutOpen(&mut h, WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) != 0 {
                    return None;
                }
                let mut hdr: Box<WAVEHDR> = Box::new(std::mem::zeroed());
                hdr.lpData = pcm.as_ptr() as *mut u8;
                hdr.dwBufferLength = pcm.len() as u32;
                hdr.dwFlags = WHDR_BEGINLOOP | WHDR_ENDLOOP;
                hdr.dwLoops = u32::MAX;
                waveOutPrepareHeader(h, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32);
                waveOutWrite(h, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32);
                Some(Hum { h, hdr, _pcm: pcm })
            }
        }
    }

    impl Drop for Hum {
        fn drop(&mut self) {
            unsafe {
                waveOutReset(self.h);
                waveOutUnprepareHeader(self.h, &mut *self.hdr, std::mem::size_of::<WAVEHDR>() as u32);
                waveOutClose(self.h);
            }
        }
    }
}

#[cfg(not(windows))]
mod hum {
    pub struct Hum;
    impl Hum {
        pub fn start(_wav: &[u8]) -> Option<Hum> {
            Some(Hum)
        }
    }
}
