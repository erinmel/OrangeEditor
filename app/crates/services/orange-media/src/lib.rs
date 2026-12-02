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

/// Limits for captured frames, so previews stay cheap to upload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraOptions {
    /// Frames larger than this are scaled down to fit, keeping their aspect ratio.
    pub max_width: usize,
    pub max_height: usize,
}

impl Default for CameraOptions {
    fn default() -> Self {
        Self {
            max_width: 1280,
            max_height: 720,
        }
    }
}

impl CameraOptions {
    /// Use the highest native camera resolution, without resizing frames.
    pub const NATIVE: Self = Self {
        max_width: usize::MAX,
        max_height: usize::MAX,
    };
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
            let thread =
                media_foundation::capture(camera, options, Arc::clone(&feed), Box::new(on_frame))?;
            Ok(Self {
                feed,
                started: Instant::now(),
                thread: Some(thread),
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (camera, options, on_frame);
            Err(MediaError::Unsupported)
        }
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
