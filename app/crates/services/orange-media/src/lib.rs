//! Cameras and video files through the operating system's own media frameworks.
//!
//! On Windows, Media Foundation lists cameras, captures them, and decodes video files
//! with the codecs Windows ships (H.264, HEVC where installed, MJPEG and the formats of
//! installed codec packs), and plays animated GIFs through the Windows Imaging
//! Component. Nothing extra is installed or bundled. Other platforms report
//! [`MediaError::Unsupported`] until their native backends land.
//!
//! The crate depends on no UI toolkit. Frames are straight RGBA8; hosts upload them as
//! textures. Capture and decoding run on worker threads and never block the caller.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used))]
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

mod convert;
#[cfg(windows)]
mod media_foundation;
#[cfg(windows)]
mod wic;

pub use convert::{fit_into, mono_resampled};

/// One opaque RGBA8 image, rows top to bottom.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

/// Why a media operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaError {
    /// This platform has no native backend yet.
    Unsupported,
    /// The file has no video stream the system can decode.
    NoVideo,
    /// The camera stopped delivering frames, for example when it was unplugged or
    /// another application took it.
    Stopped,
    /// No frame arrived in time, which usually means camera permission is off.
    NoFrames,
    /// Another application holds the camera.
    InUse,
    /// The camera offers no video format with exactly this size and frame rate. Ask
    /// [`camera_modes`] for the ones it does offer.
    UnsupportedMode(CameraMode),
    /// The operating system refused an operation. `detail` is its message.
    System {
        operation: &'static str,
        detail: String,
    },
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => {
                f.write_str("camera and video support is not available on this platform yet")
            }
            Self::NoVideo => f.write_str("the file has no video stream this system can decode"),
            Self::Stopped => f.write_str(
                "the camera stopped; check its connection and whether another app is using it",
            ),
            Self::InUse => {
                f.write_str("another application is using the camera; close it there and try again")
            }
            Self::NoFrames => {
                f.write_str("no camera frames arrived; check the camera privacy settings")
            }
            Self::UnsupportedMode(mode) => write!(
                f,
                "the camera does not offer {}×{} at {} fps",
                mode.width,
                mode.height,
                mode.fps()
            ),
            Self::System { operation, detail } => write!(f, "{operation} failed: {detail}"),
        }
    }
}

impl std::error::Error for MediaError {}

/// A camera the system reports.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CameraInfo {
    /// The name the system shows, such as "Logitech BRIO".
    pub name: String,
    /// The system's stable device path.
    pub(crate) id: String,
}

/// Lists the cameras the system reports, in its order. An empty list is not an error.
pub fn cameras() -> Result<Vec<CameraInfo>, MediaError> {
    #[cfg(windows)]
    {
        media_foundation::cameras()
    }
    #[cfg(not(windows))]
    {
        Err(MediaError::Unsupported)
    }
}

/// A video format a camera delivers: a frame size and a frame rate, as the device
/// reports them. [`camera_modes`] lists the ones a camera supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CameraMode {
    pub width: u32,
    pub height: u32,
    /// The frame rate is `fps_numerator / fps_denominator`, such as 30000 / 1001.
    pub fps_numerator: u32,
    pub fps_denominator: u32,
}

impl CameraMode {
    /// Frames per second, such as 29.97.
    pub fn fps(&self) -> f32 {
        self.fps_numerator as f32 / self.fps_denominator.max(1) as f32
    }

    /// The frame size as `(width, height)`.
    pub fn resolution(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Thousandths of a frame per second, compared exactly as integers.
    fn fps_milli(&self) -> u64 {
        u64::from(self.fps_numerator) * 1000 / u64::from(self.fps_denominator.max(1))
    }

    /// Whether both modes have the same size and the same frame rate, comparing
    /// rates as fractions so 30/1 matches 60/2.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && u64::from(self.fps_numerator) * u64::from(other.fps_denominator.max(1))
                == u64::from(other.fps_numerator) * u64::from(self.fps_denominator.max(1))
    }
}

/// Orders sizes largest first: more pixels, then the wider one.
fn larger_first(a: (u32, u32), b: (u32, u32)) -> std::cmp::Ordering {
    let pixels = |(width, height): (u32, u32)| u64::from(width) * u64::from(height);
    pixels(b).cmp(&pixels(a)).then(b.0.cmp(&a.0))
}

/// Sorts modes largest first and, for one size, fastest first, dropping repeats and
/// modes with no size or rate.
pub(crate) fn sorted_modes(mut modes: Vec<CameraMode>) -> Vec<CameraMode> {
    modes.retain(|mode| {
        mode.width > 0 && mode.height > 0 && mode.fps_numerator > 0 && mode.fps_denominator > 0
    });
    modes.sort_by(|a, b| {
        larger_first(a.resolution(), b.resolution()).then(
            (u64::from(b.fps_numerator) * u64::from(a.fps_denominator))
                .cmp(&(u64::from(a.fps_numerator) * u64::from(b.fps_denominator))),
        )
    });
    modes.dedup_by(|later, earlier| later.same_as(earlier));
    modes
}

/// The distinct frame sizes in `modes`, largest first, for a resolution picker.
pub fn camera_resolutions(modes: &[CameraMode]) -> Vec<(u32, u32)> {
    let mut sizes: Vec<_> = sorted_modes(modes.to_vec())
        .iter()
        .map(CameraMode::resolution)
        .collect();
    sizes.dedup();
    sizes
}

/// The modes in `modes` at `resolution`, fastest first and each rate once, for a
/// frame-rate picker. Each can be passed to [`CameraOptions::with_mode`].
pub fn camera_rates_at(modes: &[CameraMode], resolution: (u32, u32)) -> Vec<CameraMode> {
    sorted_modes(
        modes
            .iter()
            .filter(|mode| mode.resolution() == resolution)
            .copied()
            .collect(),
    )
}

/// The mode at `resolution` whose rate is closest to `fps`, preferring the faster one
/// on a tie. Use it to keep the frame rate when a picker changes the resolution.
pub fn closest_camera_mode(
    modes: &[CameraMode],
    resolution: (u32, u32),
    fps: f32,
) -> Option<CameraMode> {
    camera_rates_at(modes, resolution)
        .into_iter()
        .min_by(|a, b| (a.fps() - fps).abs().total_cmp(&(b.fps() - fps).abs()))
}

/// The mode a camera opens in when none is chosen: the highest resolution at the
/// highest frame rate it can deliver smoothly.
///
/// Among modes of about 30 fps or more (29.97 counts), it takes the largest size and,
/// at that size, the highest rate. Without one, it does the same among modes of 24 fps
/// or more. Otherwise it is the largest mode at its fastest rate. A still-photo mode
/// such as a Logitech C920's 2560×1472 at 2 fps therefore never wins over 1080p at
/// 30 fps. [`CameraOptions::NATIVE`] opens this mode.
pub fn default_camera_mode(modes: &[CameraMode]) -> Option<CameraMode> {
    // Sorted largest first and, for one size, fastest first, so the first mode at or
    // above a rate is the largest size that reaches it, at its highest rate.
    let modes = sorted_modes(modes.to_vec());
    let smooth = |min_milli: u64| {
        modes
            .iter()
            .find(|mode| mode.fps_milli() >= min_milli)
            .copied()
    };
    smooth(29_900)
        .or_else(|| smooth(23_900))
        .or_else(|| modes.first().copied())
}

#[cfg(test)]
fn mode(width: u32, height: u32, fps_numerator: u32, fps_denominator: u32) -> CameraMode {
    CameraMode {
        width,
        height,
        fps_numerator,
        fps_denominator,
    }
}

/// The modes a Logitech C920 reports through Media Foundation.
#[cfg(test)]
fn c920_modes() -> Vec<CameraMode> {
    let mut modes = vec![mode(2560, 1472, 2, 1)];
    for (width, height) in [
        (1920, 1080),
        (1600, 896),
        (1280, 720),
        (960, 720),
        (1024, 576),
        (800, 600),
        (864, 480),
        (800, 448),
        (640, 480),
        (640, 360),
        (432, 240),
        (352, 288),
        (320, 240),
        (320, 180),
        (176, 144),
        (160, 120),
        (160, 90),
    ] {
        for (numerator, denominator) in
            [(5, 1), (15, 2), (10, 1), (15, 1), (20, 1), (24, 1), (30, 1)]
        {
            modes.push(mode(width, height, numerator, denominator));
        }
    }
    modes
}

#[cfg(test)]
#[test]
fn camera_modes_sort_largest_then_fastest_without_repeats() {
    let modes = sorted_modes(vec![
        mode(640, 480, 30, 1),
        mode(1920, 1080, 5, 1),
        mode(1920, 1080, 30, 1),
        mode(1920, 1080, 60, 2),
        mode(2560, 1472, 2, 1),
        mode(640, 480, 0, 1),
    ]);
    assert_eq!(
        modes,
        [
            mode(2560, 1472, 2, 1),
            mode(1920, 1080, 30, 1),
            mode(1920, 1080, 5, 1),
            mode(640, 480, 30, 1),
        ]
    );
    assert_eq!(mode(1280, 720, 30_000, 1001).fps(), 30_000.0 / 1001.0);
    assert_eq!(
        MediaError::UnsupportedMode(mode(2560, 1440, 200, 1)).to_string(),
        "the camera does not offer 2560×1440 at 200 fps"
    );
}

#[cfg(test)]
#[test]
fn pickers_list_sizes_largest_first_and_rates_fastest_first() {
    let modes = c920_modes();
    let sizes = camera_resolutions(&modes);
    assert_eq!(sizes.len(), 18);
    assert_eq!(&sizes[..3], [(2560, 1472), (1920, 1080), (1600, 896)]);
    assert_eq!(sizes.last(), Some(&(160, 90)));
    // 960×720 and 1024×576 have almost the same pixel count; more pixels comes first.
    let at = |size| sizes.iter().position(|found| *found == size);
    assert!(at((960, 720)) < at((1024, 576)));

    let rates: Vec<f32> = camera_rates_at(&modes, (640, 480))
        .iter()
        .map(CameraMode::fps)
        .collect();
    assert_eq!(rates, [30.0, 24.0, 20.0, 15.0, 10.0, 7.5, 5.0]);
    assert_eq!(
        camera_rates_at(&modes, (2560, 1472)),
        [mode(2560, 1472, 2, 1)]
    );
    assert!(camera_rates_at(&modes, (3840, 2160)).is_empty());

    // Changing the size keeps the nearest rate the new size offers.
    assert_eq!(
        closest_camera_mode(&modes, (1280, 720), 15.0),
        Some(mode(1280, 720, 15, 1))
    );
    assert_eq!(
        closest_camera_mode(&modes, (2560, 1472), 30.0),
        Some(mode(2560, 1472, 2, 1))
    );
    assert_eq!(
        closest_camera_mode(&modes, (1920, 1080), 2.0),
        Some(mode(1920, 1080, 5, 1))
    );
    assert_eq!(closest_camera_mode(&modes, (1, 1), 30.0), None);
}

#[cfg(test)]
#[test]
fn default_mode_takes_the_largest_smooth_size_at_its_highest_rate() {
    // A C920 must open 1080p at 30 fps, not its 2560×1472 still mode at 2 fps.
    assert_eq!(
        default_camera_mode(&c920_modes()),
        Some(mode(1920, 1080, 30, 1))
    );
    // Size comes first: 4K at 30 fps beats 1080p at 60 fps.
    assert_eq!(
        default_camera_mode(&[mode(1920, 1080, 60, 1), mode(3840, 2160, 30, 1)]),
        Some(mode(3840, 2160, 30, 1))
    );
    // At that size, the highest rate.
    assert_eq!(
        default_camera_mode(&[mode(1920, 1080, 30, 1), mode(1920, 1080, 60, 1)]),
        Some(mode(1920, 1080, 60, 1))
    );
    // A faster smaller mode does not beat 1080p at 30 fps, and 29.97 counts as 30.
    assert_eq!(
        default_camera_mode(&[mode(1280, 720, 60, 1), mode(1920, 1080, 30_000, 1001)]),
        Some(mode(1920, 1080, 30_000, 1001))
    );
    // Without about 30 fps, the largest size with 24 fps or more.
    assert_eq!(
        default_camera_mode(&[
            mode(3840, 2160, 24, 1),
            mode(1920, 1080, 25, 1),
            mode(640, 480, 15, 1),
        ]),
        Some(mode(3840, 2160, 24, 1))
    );
    // A camera with only 2 fps modes still opens at its largest.
    assert_eq!(
        default_camera_mode(&[
            mode(640, 480, 2, 1),
            mode(2560, 1472, 2, 1),
            mode(1280, 720, 2, 1),
        ]),
        Some(mode(2560, 1472, 2, 1))
    );
    assert_eq!(default_camera_mode(&[]), None);
}

/// Lists the video modes `camera` supports, largest first and, for one size, fastest
/// first. Each pair of size and rate appears once, whatever pixel formats carry it.
pub fn camera_modes(camera: &CameraInfo) -> Result<Vec<CameraMode>, MediaError> {
    #[cfg(windows)]
    {
        media_foundation::camera_modes(camera).map(sorted_modes)
    }
    #[cfg(not(windows))]
    {
        let _ = camera;
        Err(MediaError::Unsupported)
    }
}

/// How to open a camera, and limits for captured frames so previews stay cheap to
/// upload. Start from [`CameraOptions::default`] or [`CameraOptions::NATIVE`] and use
/// the `with_` methods, so new options do not break hosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CameraOptions {
    /// Frames larger than this are scaled down to fit, keeping their aspect ratio. Not
    /// applied when `mode` is set.
    pub max_width: usize,
    pub max_height: usize,
    /// A mode from [`camera_modes`] to open exactly, without scaling frames. `None`
    /// picks one automatically: [`default_camera_mode`] for [`CameraOptions::NATIVE`],
    /// otherwise a smooth mode within the size limits.
    pub mode: Option<CameraMode>,
}

impl Default for CameraOptions {
    fn default() -> Self {
        Self {
            max_width: 1280,
            max_height: 720,
            mode: None,
        }
    }
}

impl CameraOptions {
    /// Opens the camera in [`default_camera_mode`], without resizing frames: the
    /// largest size at about 30 fps or more at its highest rate, else the same at
    /// 24 fps or more, else the largest mode.
    pub const NATIVE: Self = Self {
        max_width: usize::MAX,
        max_height: usize::MAX,
        mode: None,
    };

    /// Opens exactly `mode`, or picks one automatically when it is `None`.
    #[must_use]
    pub fn with_mode(mut self, mode: Option<CameraMode>) -> Self {
        self.mode = mode;
        self
    }
}

/// Shared between a camera and its capture thread.
#[derive(Default)]
pub(crate) struct Feed {
    pub latest: Mutex<Option<Frame>>,
    pub received: AtomicBool,
    pub stop: AtomicBool,
    pub failure: Mutex<Option<MediaError>>,
}

#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only native backends feed frames")
)]
impl Feed {
    pub(crate) fn publish(&self, frame: Frame) {
        if let Ok(mut latest) = self.latest.lock() {
            *latest = Some(frame);
        }
        self.received.store(true, Ordering::Release);
    }

    pub(crate) fn fail(&self, error: MediaError) {
        if let Ok(mut failure) = self.failure.lock() {
            failure.get_or_insert(error);
        }
    }
}

/// An open camera. Capture runs on its own thread; the newest frame replaces any frame
/// not yet taken. Dropping the camera stops capture and releases the device.
pub struct Camera {
    feed: Arc<Feed>,
    started: Instant,
    thread: Option<JoinHandle<()>>,
    mode: Option<CameraMode>,
}

impl fmt::Debug for Camera {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Camera")
            .field("receiving", &!self.waiting())
            .finish_non_exhaustive()
    }
}

/// How long a camera may stay silent after opening before it counts as failed.
const FIRST_FRAME: Duration = Duration::from_secs(8);

impl Camera {
    /// Opens `camera`. `on_frame` runs on the capture thread after each new frame, for
    /// example to request a repaint.
    pub fn open(
        camera: &CameraInfo,
        options: CameraOptions,
        on_frame: impl Fn() + Send + 'static,
    ) -> Result<Self, MediaError> {
        #[cfg(windows)]
        {
            let feed = Arc::new(Feed::default());
            let (thread, mode) =
                media_foundation::capture(camera, options, Arc::clone(&feed), Box::new(on_frame))?;
            Ok(Self {
                feed,
                started: Instant::now(),
                thread: Some(thread),
                mode,
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (camera, options, on_frame);
            Err(MediaError::Unsupported)
        }
    }

    /// The mode the camera opened in, such as 1920×1080 at 30 fps, or `None` when the
    /// device did not report its size and rate.
    pub fn mode(&self) -> Option<CameraMode> {
        self.mode
    }

    /// Takes the newest frame, if one arrived since the last call.
    pub fn take_frame(&self) -> Option<Frame> {
        self.feed.latest.lock().ok()?.take()
    }

    /// Whether no frame has arrived yet.
    pub fn waiting(&self) -> bool {
        !self.feed.received.load(Ordering::Acquire)
    }

    /// Why capture stopped, if it did.
    pub fn failure(&self) -> Option<MediaError> {
        if let Some(error) = self
            .feed
            .failure
            .lock()
            .ok()
            .and_then(|failure| failure.clone())
        {
            return Some(error);
        }
        (self.waiting() && self.started.elapsed() >= FIRST_FRAME).then_some(MediaError::NoFrames)
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.feed.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What to keep from a video file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecodeOptions {
    /// Decoding stops after this much of the file.
    pub max_seconds: f32,
    /// Frames are sampled at this rate, repeating a frame where the file has gaps.
    pub fps: f32,
    /// Each frame is letterboxed into this size.
    pub width: usize,
    pub height: usize,
    /// The audio track is mixed to mono at this rate.
    pub audio_rate: u32,
}

/// A decoded stretch of a video file, held in memory.
#[derive(Clone)]
pub struct VideoClip {
    pub options: DecodeOptions,
    /// Concatenated RGBA8 frames of `options.width` × `options.height`.
    frames: Vec<u8>,
    /// Mono samples at `options.audio_rate`, empty when the file has no audio.
    pub audio: Vec<f32>,
}

impl fmt::Debug for VideoClip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VideoClip")
            .field("frames", &self.frame_count())
            .field("audio_samples", &self.audio.len())
            .finish_non_exhaustive()
    }
}

impl VideoClip {
    fn frame_bytes(&self) -> usize {
        self.options
            .width
            .saturating_mul(self.options.height)
            .saturating_mul(4)
    }

    pub fn frame_count(&self) -> usize {
        self.frames
            .len()
            .checked_div(self.frame_bytes())
            .unwrap_or(0)
    }

    pub fn seconds(&self) -> f32 {
        self.frame_count() as f32 / self.options.fps
    }

    /// Borrows RGBA8 pixels at `index`, clamped to the last frame for a nonempty clip.
    pub fn frame_rgba(&self, index: usize) -> Option<&[u8]> {
        let count = self.frame_count();
        let bytes = self.frame_bytes();
        let start = index.min(count.checked_sub(1)?) * bytes;
        Some(&self.frames[start..start + bytes])
    }

    /// The owned frame at `index`, clamped to the last frame.
    pub fn frame(&self, index: usize) -> Option<Frame> {
        Some(Frame {
            width: self.options.width,
            height: self.options.height,
            rgba: self.frame_rgba(index)?.to_vec(),
        })
    }
}

#[cfg(test)]
#[test]
fn owned_and_borrowed_video_frames_agree_at_the_end_and_on_empty_clips() {
    let mut clip = VideoClip {
        options: DecodeOptions {
            width: 1,
            height: 1,
            fps: 30.0,
            max_seconds: 1.0,
            audio_rate: 16_000,
        },
        frames: vec![1, 2, 3, 255, 4, 5, 6, 255],
        audio: Vec::new(),
    };
    assert_eq!(clip.frame_rgba(usize::MAX), Some(&[4, 5, 6, 255][..]));
    assert_eq!(
        clip.frame_rgba(0),
        Some(clip.frame(0).unwrap().rgba.as_slice())
    );
    clip.options.width = usize::MAX;
    assert_eq!(clip.frame_rgba(0), None);
    clip.options.width = 0;
    assert_eq!(clip.frame_count(), 0);
    assert_eq!(clip.frame_rgba(0), None);
}

/// Decodes the start of a video file with the system's codecs. Call it off the UI
/// thread: it reads the whole stretch before returning.
pub fn decode(path: &Path, options: DecodeOptions) -> Result<VideoClip, MediaError> {
    #[cfg(windows)]
    {
        let animated = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("gif"));
        let (frames, audio) = if animated {
            (wic::decode(path, options)?, Vec::new())
        } else {
            media_foundation::decode(path, options)?
        };
        Ok(VideoClip {
            options,
            frames,
            audio,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (path, options);
        Err(MediaError::Unsupported)
    }
}

/// On-demand preview of a local video, preserving frame dimensions and timestamps.
/// The worker retains only the neighbouring samples and the latest output frame.
#[derive(Debug)]
pub struct VideoPreview {
    duration: f32,
    pub audio: Vec<f32>,
    pub audio_rate: u32,
    request: Arc<Mutex<f32>>,
    wake: std::sync::mpsc::SyncSender<()>,
    latest: Arc<Mutex<Option<Result<Frame, MediaError>>>>,
}

impl VideoPreview {
    pub fn duration(&self) -> f32 {
        self.duration
    }

    /// Opens the video and reads the audio for the requested preview duration.
    pub fn open(
        path: &Path,
        max_seconds: f32,
        audio_rate: u32,
        on_frame: impl Fn() + Send + 'static,
    ) -> Result<Self, MediaError> {
        #[cfg(windows)]
        {
            media_foundation::preview(path, max_seconds, audio_rate, on_frame)
        }
        #[cfg(not(windows))]
        {
            let _ = (path, max_seconds, audio_rate, on_frame);
            Err(MediaError::Unsupported)
        }
    }

    /// Requests the frame visible at this time. New requests supersede queued ones.
    pub fn request(&self, seconds: f32) {
        if let Ok(mut request) = self.request.lock() {
            let seconds = if seconds.is_finite() {
                seconds.clamp(0.0, self.duration)
            } else {
                0.0
            };
            if *request != seconds {
                *request = seconds;
                let _ = self.wake.try_send(());
            }
        }
    }

    pub fn take_frame(&self) -> Option<Result<Frame, MediaError>> {
        self.latest.lock().ok()?.take()
    }
}
