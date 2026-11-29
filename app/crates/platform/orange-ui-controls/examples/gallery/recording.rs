use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use cpal::{
    FromSample, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

struct Capture {
    samples: Box<[AtomicU32]>,
    captured: AtomicUsize,
    peak: AtomicU32,
    paused: AtomicBool,
    faulted: AtomicBool,
}

pub(super) struct Recording {
    stream: Option<cpal::Stream>,
    capture: Arc<Capture>,
    rate: u32,
    started: Instant,
}

impl Recording {
    pub(super) fn start() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("No default input device.")?;
        let format = device
            .default_input_config()
            .map_err(|error| error.to_string())?;
        let config = format.config();
        if config.channels == 0 || !(8_000..=192_000).contains(&config.sample_rate) {
            return Err("The input channel count or sample rate is unsupported.".into());
        }
        let capacity = config.sample_rate as usize * 30;
        let capture = Arc::new(Capture {
            samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            captured: AtomicUsize::new(0),
            peak: AtomicU32::new(0),
            paused: AtomicBool::new(false),
            faulted: AtomicBool::new(false),
        });
        let rate = config.sample_rate;
        macro_rules! open {
            ($sample:ty) => {
                input::<$sample>(&device, config, capture.clone())
            };
        }
        let stream = match format.sample_format() {
            cpal::SampleFormat::F32 => open!(f32),
            cpal::SampleFormat::F64 => open!(f64),
            cpal::SampleFormat::I16 => open!(i16),
            cpal::SampleFormat::I8 => open!(i8),
            cpal::SampleFormat::I24 => open!(cpal::I24),
            cpal::SampleFormat::I32 => open!(i32),
            cpal::SampleFormat::I64 => open!(i64),
            cpal::SampleFormat::U8 => open!(u8),
            cpal::SampleFormat::U16 => open!(u16),
            cpal::SampleFormat::U32 => open!(u32),
            cpal::SampleFormat::U64 => open!(u64),
            _ => return Err("The default input sample format is unsupported.".into()),
        }
        .map_err(|error| error.to_string())?;
        stream.play().map_err(|error| error.to_string())?;
        Ok(Self {
            stream: Some(stream),
            capture,
            rate,
            started: Instant::now(),
        })
    }

    pub(super) fn len(&self) -> usize {
        self.capture.captured.load(Ordering::Acquire)
    }

    pub(super) fn elapsed(&self) -> Duration {
        Duration::from_secs_f64(self.len() as f64 / f64::from(self.rate))
    }

    pub(super) fn waiting_for_input(&self) -> bool {
        self.running() && self.len() == 0
    }

    pub(super) fn input_timed_out(&self) -> bool {
        self.waiting_for_input()
            && !self.paused()
            && self.started.elapsed() >= Duration::from_secs(3)
    }

    pub(super) fn running(&self) -> bool {
        self.stream.is_some()
    }

    pub(super) fn paused(&self) -> bool {
        self.capture.paused.load(Ordering::Relaxed)
    }

    pub(super) fn toggle_pause(&mut self) {
        self.capture.paused.fetch_xor(true, Ordering::Relaxed);
        self.capture.peak.store(0, Ordering::Relaxed);
        self.started = Instant::now();
    }

    pub(super) fn peak(&self) -> f32 {
        if self.paused() || !self.running() {
            return 0.0;
        }
        f32::from_bits(self.capture.peak.load(Ordering::Relaxed))
    }

    pub(super) fn faulted(&self) -> bool {
        self.capture.faulted.load(Ordering::Relaxed)
    }

    pub(super) fn full(&self) -> bool {
        self.len() == self.capture.samples.len()
    }

    pub(super) fn stop(&mut self) {
        self.stream = None;
    }

    pub(super) fn samples(&self) -> (Arc<[f32]>, u32) {
        let samples = self.capture.samples[..self.len()]
            .iter()
            .map(|sample| f32::from_bits(sample.load(Ordering::Relaxed)))
            .collect();
        (samples, self.rate)
    }

    pub(super) fn save(&self, path: &std::path::Path) -> Result<(), hound::Error> {
        let mut writer = hound::WavWriter::create(
            path,
            hound::WavSpec {
                channels: 1,
                sample_rate: self.rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )?;
        for sample in &self.capture.samples[..self.len()] {
            writer.write_sample(f32::from_bits(sample.load(Ordering::Relaxed)))?;
        }
        writer.finalize()
    }
}

fn input<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    capture: Arc<Capture>,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let count = f32::from(config.channels);
    let channels = usize::from(config.channels);
    let fault = capture.clone();
    device.build_input_stream(
        config,
        move |block: &[T], _| {
            if capture.paused.load(Ordering::Relaxed) {
                return;
            }
            let mut offset = capture.captured.load(Ordering::Relaxed);
            let mut peak = 0.0_f32;
            for frame in block.chunks_exact(channels) {
                let Some(slot) = capture.samples.get(offset) else {
                    break;
                };
                let sample = frame
                    .iter()
                    .copied()
                    .map(|value| value.to_sample::<f32>())
                    .sum::<f32>()
                    / count;
                let sample = if sample.is_finite() {
                    sample.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                peak = peak.max(sample.abs());
                slot.store(sample.to_bits(), Ordering::Relaxed);
                offset += 1;
            }
            capture.peak.store(peak.to_bits(), Ordering::Relaxed);
            capture.captured.store(offset, Ordering::Release);
        },
        move |_| {
            fault.faulted.store(true, Ordering::Relaxed);
        },
        None,
    )
}

#[test]
fn elapsed_uses_captured_frames_and_preserves_short_takes() {
    let recording = Recording {
        stream: None,
        rate: 48_000,
        started: Instant::now(),
        capture: Arc::new(Capture {
            samples: Box::new([]),
            captured: AtomicUsize::new(0),
            peak: AtomicU32::new(0),
            paused: AtomicBool::new(false),
            faulted: AtomicBool::new(false),
        }),
    };
    assert_eq!(recording.elapsed(), Duration::ZERO);
    recording.capture.captured.store(6_000, Ordering::Release);
    assert_eq!(recording.elapsed(), Duration::from_millis(125));
}
