//! The microphone, on every OS: CoreAudio on macOS, ALSA/PipeWire on Linux, WASAPI on Windows (all through cpal).
//!
//! The callback only converts to mono f32 and hands the block on; resampling and recognition happen elsewhere, so the
//! audio thread never waits.

#[cfg(feature = "mic")]
pub use mic::*;
#[cfg(not(feature = "mic"))]
pub use nomic::*;

#[cfg(not(feature = "mic"))]
mod nomic {
    pub struct Mic {
        pub rate: u32,
        pub rx: std::sync::mpsc::Receiver<Vec<f32>>,
    }
    const NO: &str = "this yapyap was built without the microphone (feature `mic`)";
    pub fn list() -> Result<Vec<String>, String> {
        Err(NO.into())
    }
    pub fn open(_want: &str) -> Result<Mic, String> {
        Err(NO.into())
    }
}

#[cfg(feature = "mic")]
mod mic {
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::mpsc::{self, Receiver, Sender};

pub struct Mic {
    _stream: cpal::Stream,
    pub rate: u32,
    pub rx: Receiver<Vec<f32>>,
}

fn device_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| d.to_string())
}

pub fn list() -> Result<Vec<String>, String> {
    let host = cpal::default_host();
    let devices = host.input_devices().map_err(|e| e.to_string())?;
    Ok(devices.map(|d| device_name(&d)).collect())
}

/// Opens the microphone whose name contains `want` (any case), or the default one, and starts it.
pub fn open(want: &str) -> Result<Mic, String> {
    let host = cpal::default_host();
    let device = if want.is_empty() {
        host.default_input_device().ok_or("no microphone found")?
    } else {
        let w = want.to_lowercase();
        host.input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| device_name(d).to_lowercase().contains(&w))
            .ok_or_else(|| format!("no microphone named like {want:?}; `yapyap devices` lists them"))?
    };
    let name = device_name(&device);
    let config = device.default_input_config().map_err(|e| format!("{name}: {e}"))?;
    let rate = config.sample_rate();
    let channels = config.channels() as usize;
    let (tx, rx) = mpsc::channel();
    let err = |e: cpal::Error| eprintln!("microphone: {e}");
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config.into(), channels, tx, err),
        SampleFormat::I16 => build::<i16>(&device, config.into(), channels, tx, err),
        SampleFormat::I32 => build::<i32>(&device, config.into(), channels, tx, err),
        SampleFormat::U16 => build::<u16>(&device, config.into(), channels, tx, err),
        SampleFormat::I8 => build::<i8>(&device, config.into(), channels, tx, err),
        f => return Err(format!("{name}: sample format {f} is not supported")),
    }
    .map_err(|e| mic_error(&name, &e))?;
    stream.play().map_err(|e| mic_error(&name, &e))?;
    Ok(Mic { _stream: stream, rate, rx })
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    tx: Sender<Vec<f32>>,
    err: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            let mono: Vec<f32> = data
                .chunks(channels.max(1))
                .map(|frame| frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / frame.len() as f32)
                .collect();
            let _ = tx.send(mono);
        },
        err,
        None,
    )
}

fn mic_error(name: &str, e: &cpal::Error) -> String {
    let hint = if cfg!(target_os = "macos") {
        " On macOS, allow the microphone for the app that runs yapyap (your terminal, or tuios) in System Settings > Privacy & Security > Microphone."
    } else {
        ""
    };
    format!("{name}: {e}.{hint}")
}
}

/// Turns any rate into TinyASR's 16 kHz. Going down, each output sample is the mean of the input it covers, a box
/// filter that keeps most aliasing out of the speech band; going up, it interpolates.
pub struct Resampler {
    step: f64,
    pos: f64,
    buf: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32) -> Resampler {
        Resampler { step: from as f64 / tinyasr::SAMPLE_RATE as f64, pos: 0.0, buf: Vec::new() }
    }

    pub fn push(&mut self, input: &[f32]) -> Vec<f32> {
        if (self.step - 1.0).abs() < 1e-9 {
            return input.to_vec();
        }
        self.buf.extend_from_slice(input);
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 1);
        if self.step > 1.0 {
            while self.pos + self.step <= self.buf.len() as f64 {
                let a = self.pos as usize;
                let b = ((self.pos + self.step) as usize).max(a + 1).min(self.buf.len());
                out.push(self.buf[a..b].iter().sum::<f32>() / (b - a) as f32);
                self.pos += self.step;
            }
        } else {
            while self.pos + 1.0 < self.buf.len() as f64 {
                let i = self.pos as usize;
                let f = (self.pos - i as f64) as f32;
                out.push(self.buf[i] * (1.0 - f) + self.buf[i + 1] * f);
                self.pos += self.step;
            }
        }
        let used = (self.pos as usize).min(self.buf.len());
        self.buf.drain(..used);
        self.pos -= used as f64;
        out
    }
}

/// Loudness of a block, 0..1, for a level meter.
pub fn level(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    let rms = (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
    (rms * 8.0).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_lengths() {
        for from in [8_000, 16_000, 44_100, 48_000] {
            let mut r = Resampler::new(from);
            let mut n = 0;
            for _ in 0..100 {
                n += r.push(&vec![0.5; (from / 100) as usize]).len();
            }
            assert!((n as i64 - 16_000).abs() <= 2, "{from}: {n}");
        }
    }

    #[test]
    fn resample_keeps_dc() {
        let mut r = Resampler::new(48_000);
        let out = r.push(&vec![0.25; 4800]);
        assert!(out.iter().all(|s| (s - 0.25).abs() < 1e-6));
    }
}
