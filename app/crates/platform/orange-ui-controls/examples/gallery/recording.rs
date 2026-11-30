use std::sync::{
    Arc, Mutex,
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
    /// Set when the stream ended for good, with the system's reason.
    fault: Mutex<Option<String>>,
}

pub(super) struct Recording {
    stream: Option<cpal::Stream>,
    capture: Arc<Capture>,
    rate: u32,
    last_progress: Instant,
    last_samples: usize,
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
            fault: Mutex::new(None),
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
            last_progress: Instant::now(),
            last_samples: 0,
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

    pub(super) fn input_timed_out(&mut self) -> bool {
        self.running() && self.input_timed_out_at(Instant::now())
    }

    pub(super) fn full(&self) -> bool {
        self.len() >= self.capture.samples.len()
    }

    fn input_timed_out_at(&mut self, now: Instant) -> bool {
        let samples = self.len();
        if samples != self.last_samples {
            self.last_samples = samples;
            self.last_progress = now;
        }
        !self.paused()
            && !self.full()
            && now.saturating_duration_since(self.last_progress) >= Duration::from_secs(3)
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
        self.last_progress = Instant::now();
    }

    pub(super) fn peak(&self) -> f32 {
        if self.paused() || !self.running() {
            return 0.0;
        }
        f32::from_bits(self.capture.peak.load(Ordering::Relaxed))
    }

    /// Why the stream ended, when it ended for good.
    pub(super) fn fault(&self) -> Option<String> {
        self.capture.fault.lock().ok()?.clone()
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
        move |error: cpal::Error| {
            // Route changes, overruns and refused real-time priority leave the stream
            // running; only errors that end it count as a fault.
            use cpal::ErrorKind;
            if matches!(
                error.kind(),
                ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
            ) {
                return;
            }
            if let Ok(mut fault) = fault.fault.lock() {
                fault.get_or_insert_with(|| error.to_string());
            }
        },
        None,
    )
}

#[cfg(test)]
fn simulated_recording(now: Instant, capacity: usize) -> Recording {
    Recording {
        stream: None,
        rate: 48_000,
        last_progress: now,
        last_samples: 0,
        capture: Arc::new(Capture {
            samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            captured: AtomicUsize::new(0),
            peak: AtomicU32::new(0),
            paused: AtomicBool::new(false),
            fault: Mutex::new(None),
        }),
    }
}

#[test]
fn elapsed_uses_captured_frames_and_preserves_short_takes() {
    let recording = simulated_recording(Instant::now(), 6_000);
    assert_eq!(recording.elapsed(), Duration::ZERO);
    recording.capture.captured.store(6_000, Ordering::Release);
    assert_eq!(recording.elapsed(), Duration::from_millis(125));
    assert!(recording.full());
}

#[test]
fn input_timeout_tracks_the_last_frames_and_skips_paused_or_full_takes() {
    let start = Instant::now();
    let mut recording = simulated_recording(start, 2);
    let at = |seconds| start + Duration::from_secs(seconds);
    assert!(!recording.input_timed_out_at(at(2)));
    recording.capture.captured.store(1, Ordering::Release);
    assert!(!recording.input_timed_out_at(at(3)));
    assert!(!recording.input_timed_out_at(at(5)));
    assert!(recording.input_timed_out_at(at(6)));
    recording.capture.paused.store(true, Ordering::Relaxed);
    assert!(!recording.input_timed_out_at(at(10)));
    recording.capture.paused.store(false, Ordering::Relaxed);
    recording.capture.captured.store(2, Ordering::Release);
    assert!(!recording.input_timed_out_at(at(10)));
    assert!(!recording.input_timed_out_at(at(20)));
}

/// Needs a microphone: `cargo test -p orange-ui-controls --example gallery -- --ignored microphone`
#[test]
#[ignore = "needs a microphone"]
fn microphone_delivers_samples() {
    let host = cpal::default_host();
    let device = host.default_input_device().expect("default input");
    let name = device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_default();
    let config = device.default_input_config().expect("input config");
    println!("host {:?}, device {name}, config {config:?}", host.id());
    let mut recording = Recording::start().expect("start");
    std::thread::sleep(Duration::from_secs(2));
    println!(
        "captured {} samples, peak {}, fault {:?}",
        recording.len(),
        recording.peak(),
        recording.fault()
    );
    recording.stop();
    assert!(recording.len() > 0, "no samples arrived");
    let (samples, rate) = recording.samples();
    let playback =
        super::playback::Playback::start(samples, rate, 0.0, 0.0, 1.0).expect("start muted replay");
    std::thread::sleep(Duration::from_millis(300));
    assert!(playback.position() > 0.0, "muted replay did not advance");
    playback.seek(0.75);
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        playback.position() > 0.75,
        "muted replay did not advance after seek"
    );
    assert!(!playback.fault(), "muted replay reported an output fault");
}
