use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use cpal::{
    FromSample, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use orange_ui_controls::voice::{LIVE_LEVEL_HISTORY, LIVE_LEVEL_INTERVAL};

struct Capture {
    samples: Box<[AtomicU32]>,
    captured: AtomicUsize,
    paused: AtomicBool,
    /// Set when the stream ended for good, with the system's reason.
    fault: Mutex<Option<String>>,
}

impl Capture {
    fn new(capacity: usize) -> Self {
        Self {
            samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            captured: AtomicUsize::new(0),
            paused: AtomicBool::new(false),
            fault: Mutex::new(None),
        }
    }

    fn store_block<T: SizedSample>(&self, block: &[T], channels: usize)
    where
        f32: FromSample<T>,
    {
        if self.paused.load(Ordering::Relaxed) {
            return;
        }
        let mut offset = self.captured.load(Ordering::Relaxed);
        let channel_weight = (channels as f32).recip();
        for frame in block.chunks_exact(channels) {
            let Some(slot) = self.samples.get(offset) else {
                break;
            };
            let sum = frame
                .iter()
                .copied()
                .map(|value| {
                    let sample = value.to_sample::<f32>();
                    if sample.is_finite() {
                        sample.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .sum::<f32>();
            let sample = sum * channel_weight;
            slot.store(sample.to_bits(), Ordering::Relaxed);
            offset += 1;
        }
        self.captured.store(offset, Ordering::Release);
    }
}

pub(super) struct Recording {
    stream: Option<cpal::Stream>,
    capture: Arc<Capture>,
    rate: u32,
    last_progress: Instant,
    last_samples: usize,
    level_cursor: usize,
}

#[derive(Default)]
pub(super) struct AudioDevices {
    pub inputs: Vec<(cpal::DeviceId, String)>,
    pub default_input: Option<String>,
    pub output: Option<String>,
}

pub(super) fn audio_devices() -> Result<AudioDevices, String> {
    let host = cpal::default_host();
    let inputs = host
        .input_devices()
        .map_err(|error| error.to_string())?
        .filter_map(|device| {
            Some((
                device.id().ok()?,
                device.description().ok()?.name().to_owned(),
            ))
        })
        .collect();
    let output = host
        .default_output_device()
        .and_then(|device| device.description().ok())
        .map(|description| description.name().to_owned());
    let default_input = host
        .default_input_device()
        .and_then(|device| device.description().ok())
        .map(|description| description.name().to_owned());
    Ok(AudioDevices {
        inputs,
        default_input,
        output,
    })
}

impl Recording {
    pub(super) fn start(input_id: Option<&cpal::DeviceId>) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = match input_id {
            Some(id) => host
                .device_by_id(id)
                .ok_or("The selected microphone is unavailable. Choose another input.")?,
            None => host
                .default_input_device()
                .ok_or("No default input device.")?,
        };
        let format = device
            .default_input_config()
            .map_err(|error| error.to_string())?;
        let config = format.config();
        if config.channels == 0 || !(8_000..=192_000).contains(&config.sample_rate) {
            return Err("The input channel count or sample rate is unsupported.".into());
        }
        let capacity = config.sample_rate as usize * 30;
        let capture = Arc::new(Capture::new(capacity));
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
            level_cursor: 0,
        })
    }

    pub(super) fn len(&self) -> usize {
        self.capture.captured.load(Ordering::Acquire)
    }

    #[cfg(test)]
    fn elapsed(&self) -> Duration {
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
        self.last_progress = Instant::now();
    }

    /// Reads only newly published samples, capped to the visible waveform history.
    pub(super) fn levels(&mut self, mut push: impl FnMut(f32, Duration)) {
        let captured = self.len();
        let rate = self.rate as usize;
        let intervals = 1000 / LIVE_LEVEL_INTERVAL.as_millis() as usize;
        let latest = (captured * intervals).saturating_sub(1) / rate;
        let oldest = (latest + 1).saturating_sub(LIVE_LEVEL_HISTORY) * rate / intervals;
        let mut start = self.level_cursor.max(oldest);
        while start < captured {
            let window = ((start + 1) * intervals - 1) / rate;
            let end = (((window + 1) * rate) / intervals).min(captured);
            let peak = self.capture.samples[start..end]
                .iter()
                .map(|sample| f32::from_bits(sample.load(Ordering::Relaxed)).abs())
                .fold(0.0, f32::max);
            push(
                peak,
                Duration::from_secs_f64(end as f64 / f64::from(self.rate)),
            );
            start = end;
        }
        self.level_cursor = captured;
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
    let channels = usize::from(config.channels);
    let fault = capture.clone();
    device.build_input_stream(
        config,
        move |block: &[T], _| capture.store_block(block, channels),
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
        level_cursor: 0,
        capture: Arc::new(Capture::new(capacity)),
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
fn capture_downmixes_sanitizes_and_bounds_blocks_without_a_device() {
    let recording = simulated_recording(Instant::now(), 3);
    let capture = &recording.capture;
    capture.store_block(&[f32::NAN, 1.0, 9.0, -1.0, 0.25], 2);
    assert_eq!(recording.len(), 2);
    capture.paused.store(true, Ordering::Relaxed);
    capture.store_block(&[1.0_f32, 1.0], 2);
    assert_eq!(recording.len(), 2);
    capture.paused.store(false, Ordering::Relaxed);
    capture.store_block(&[0.25_f32, 0.25, 1.0, 1.0], 2);
    assert!(recording.full());
    assert_eq!(recording.samples().0.as_ref(), [0.5, 0.0, 0.25]);
}

#[test]
fn delayed_poll_preserves_each_capture_window() {
    let mut recording = simulated_recording(Instant::now(), 7200);
    for amplitude in [0.25_f32, 0.75, 0.5] {
        recording.capture.store_block(&[amplitude; 2400], 1);
    }
    let mut levels = Vec::new();
    recording.levels(|peak, elapsed| levels.push((peak, elapsed.as_millis())));
    assert_eq!(levels, [(0.25, 50), (0.75, 100), (0.5, 150)]);
    recording.levels(|_, _| panic!("old samples were read twice"));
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
