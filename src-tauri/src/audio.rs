use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};
use std::sync::{Arc, Mutex};

/// (mono samples, peak since last read)
type Buf = Arc<Mutex<(Vec<f32>, f32)>>;

pub struct Rec {
    _stream: cpal::Stream,
    buf: Buf,
    rate: u32,
}

pub fn mics() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|it| it.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

/// Starts capturing from the input device named `mic`, or the default one.
pub fn start(mic: &str) -> Result<Rec, String> {
    let host = cpal::default_host();
    let dev = host
        .input_devices()
        .ok()
        .and_then(|mut it| it.find(|d| !mic.is_empty() && d.name().is_ok_and(|n| n == mic)))
        .or_else(|| host.default_input_device())
        .ok_or("no microphone found")?;
    let sc = dev.default_input_config().map_err(|e| e.to_string())?;
    let cfg = sc.config();
    if cfg.channels == 0 {
        return Err("microphone reports 0 channels".into());
    }
    let buf: Buf = Arc::default();
    let stream = match sc.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&dev, &cfg, buf.clone()),
        cpal::SampleFormat::I16 => build::<i16>(&dev, &cfg, buf.clone()),
        cpal::SampleFormat::I32 => build::<i32>(&dev, &cfg, buf.clone()),
        cpal::SampleFormat::U16 => build::<u16>(&dev, &cfg, buf.clone()),
        f => return Err(format!("unsupported sample format {f}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Rec { _stream: stream, buf, rate: cfg.sample_rate.0 })
}

fn build<T: SizedSample>(dev: &cpal::Device, cfg: &cpal::StreamConfig, buf: Buf) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    f32: FromSample<T>,
{
    let ch = cfg.channels as usize;
    dev.build_input_stream(
        cfg,
        move |d: &[T], _: &cpal::InputCallbackInfo| {
            let mut b = buf.lock().unwrap_or_else(|e| e.into_inner());
            for f in d.chunks(ch) {
                let s = f.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / ch as f32;
                b.1 = b.1.max(s.abs());
                b.0.push(s);
            }
        },
        |e| eprintln!("mic: {e}"),
        None,
    )
}

impl Rec {
    /// Overlay bar level 0..1 since the last call (same curve as the Windows pill).
    pub fn level(&self) -> f32 {
        let mut b = self.buf.lock().unwrap_or_else(|e| e.into_inner());
        let p = std::mem::take(&mut b.1);
        (p.sqrt() * 1.5).min(1.0)
    }

    /// Stops capture, writes a 16 kHz mono WAV to `path`, returns seconds.
    pub fn finish(self, path: &str) -> Result<f64, String> {
        let Rec { _stream, buf, rate } = self;
        drop(_stream);
        let all = std::mem::take(&mut buf.lock().unwrap_or_else(|e| e.into_inner()).0);
        let pcm = resample(&all, rate);
        crate::write_private(std::path::Path::new(path), &wav(&pcm))?;
        Ok(pcm.len() as f64 / 16000.0)
    }
}

/// Resample mono f32 to 16 kHz i16: box average when downsampling (same as toWav() in index.html),
/// linear interpolation when upsampling (8 kHz Bluetooth mics).
pub fn resample(all: &[f32], rate: u32) -> Vec<i16> {
    let len = all.len();
    if len == 0 || rate == 0 {
        return Vec::new();
    }
    let ratio = rate as f64 / 16000.0;
    let n = (len as f64 / ratio) as usize;
    let pcm = |s: f64| (s.clamp(-1.0, 1.0) * 32767.0) as i16;
    if rate < 16000 {
        return (0..n)
            .map(|i| {
                let x = i as f64 * ratio;
                let (a, f) = (x as usize, x.fract());
                let b = (a + 1).min(len - 1);
                pcm(all[a] as f64 * (1.0 - f) + all[b] as f64 * f)
            })
            .collect();
    }
    (0..n)
        .map(|i| {
            let a = (i as f64 * ratio) as usize;
            let z = len.min(((i + 1) as f64 * ratio) as usize);
            pcm(all[a..z].iter().map(|&x| x as f64).sum::<f64>() / (z - a).max(1) as f64)
        })
        .collect()
}

/// 16 kHz mono 16-bit PCM WAV file bytes.
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let d = (pcm.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + d as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + d).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 1 | (1 << 16), 16000, 32000, 2 | (16 << 16)] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(b"data");
    b.extend_from_slice(&d.to_le_bytes());
    pcm.iter().for_each(|s| b.extend_from_slice(&s.to_le_bytes()));
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_48k_averages_boxes() {
        let mut x = vec![0.0f32; 6];
        x[0] = 0.3;
        x[1] = 0.6;
        x[2] = 0.9;
        x[3] = -1.5; // clipped
        x[4] = -1.5;
        x[5] = -1.5;
        assert_eq!(resample(&x, 48000), vec![(0.6 * 32767.0) as i16, -32767]);
        assert_eq!(resample(&vec![0.0; 48000], 48000).len(), 16000);
    }

    #[test]
    fn resample_44k1_length_and_16k_passthrough() {
        assert_eq!(resample(&vec![0.0; 44100], 44100).len(), 16000);
        assert_eq!(resample(&[0.5, -0.5], 16000), vec![16383, -16383]);
        assert!(resample(&[], 48000).is_empty());
    }

    #[test]
    fn resample_8k_upsamples_without_gaps() {
        let out = resample(&vec![0.5; 100], 8000);
        assert_eq!(out.len(), 200);
        assert!(out.iter().all(|&s| s == 16383), "{out:?}");
    }

    #[test]
    fn resample_edge_inputs() {
        assert!(resample(&[], 8000).is_empty());
        assert!(resample(&[0.5], 0).is_empty());
        assert_eq!(resample(&[0.5], 8000), vec![16383, 16383]);
        assert_eq!(resample(&[0.5], 16000), vec![16383]);
        assert!(resample(&[0.5], 48000).is_empty());
    }

    #[test]
    fn wav_header() {
        let b = wav(&[1, -2, 3]);
        assert_eq!(b.len(), 44 + 6);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 36 + 6);
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(b[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes([b[20], b[21]]), 1); // PCM
        assert_eq!(u16::from_le_bytes([b[22], b[23]]), 1); // mono
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), 16000);
        assert_eq!(u32::from_le_bytes(b[28..32].try_into().unwrap()), 32000);
        assert_eq!(u16::from_le_bytes([b[32], b[33]]), 2);
        assert_eq!(u16::from_le_bytes([b[34], b[35]]), 16);
        assert_eq!(&b[36..40], b"data");
        assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()), 6);
        assert_eq!(&b[44..], &[1, 0, 0xFE, 0xFF, 3, 0]);
    }
}
