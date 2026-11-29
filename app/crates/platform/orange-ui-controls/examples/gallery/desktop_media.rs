//! Optional FFmpeg adapter for gallery media. The gallery keeps a generated fallback.
use std::{
    io::{self, BufRead, BufReader, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use egui::{ColorImage, Context};
use orange_ui_controls::media::CameraFrameSource;

const WIDTH: usize = 256;
const HEIGHT: usize = 144;
const FRAME_BYTES: usize = WIDTH * HEIGHT * 3;
pub(super) const FPS: f32 = 12.0;
pub(super) const AUDIO_RATE: u32 = 16_000;
pub(super) const PREVIEW_SECONDS: &str = "30";

fn ffmpeg_error(error: io::Error, operation: &str) -> String {
    if error.kind() == io::ErrorKind::NotFound {
        return format!(
            "{operation} needs FFmpeg. Add it to PATH or choose the FFmpeg executable."
        );
    }
    format!("Could not start FFmpeg for {operation}: {error}")
}

fn command(executable: Option<&Path>) -> Command {
    let mut cmd = Command::new(executable.unwrap_or_else(|| Path::new("ffmpeg")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args(["-hide_banner", "-nostdin"]);
    cmd
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct CameraDevice {
    pub label: String,
    input: String,
}

pub(super) fn devices(executable: Option<&Path>) -> Result<Vec<CameraDevice>, String> {
    let output = match std::env::consts::OS {
        "windows" => command(executable)
            .args(["-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .output(),
        "macos" => command(executable)
            .args(["-list_devices", "true", "-f", "avfoundation", "-i", ""])
            .output(),
        "linux" => {
            let version = command(executable)
                .arg("-version")
                .output()
                .map_err(|error| ffmpeg_error(error, "Camera discovery"))?;
            if !version.status.success() {
                return Err("The selected executable could not run FFmpeg.".into());
            }
            let mut devices: Vec<_> = std::fs::read_dir("/dev")
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let name = entry.file_name();
                    let name = name.to_str()?;
                    let index = name.strip_prefix("video")?.parse::<u32>().ok()?;
                    let label =
                        std::fs::read_to_string(format!("/sys/class/video4linux/{name}/name"))
                            .map_or_else(
                                |_| name.to_owned(),
                                |label| format!("{} ({name})", label.trim()),
                            );
                    Some((
                        index,
                        CameraDevice {
                            label,
                            input: format!("/dev/{name}"),
                        },
                    ))
                })
                .collect();
            devices.sort_by_key(|(index, _)| *index);
            return Ok(devices.into_iter().map(|(_, device)| device).collect());
        }
        _ => return Err("Camera discovery is unavailable on this platform.".into()),
    }
    .map_err(|error| ffmpeg_error(error, "Camera discovery"))?;
    let log = String::from_utf8_lossy(&output.stderr);
    let devices = if cfg!(windows) {
        directshow_devices(&log)
    } else {
        avfoundation_devices(&log)
    };
    let backend = if cfg!(windows) {
        "dshow"
    } else {
        "avfoundation"
    };
    if devices.is_empty() && !log.contains(&format!("[{backend} @")) {
        return Err(format!(
            "Camera discovery could not start the FFmpeg {backend} input."
        ));
    }
    Ok(devices)
}

fn directshow_devices(log: &str) -> Vec<CameraDevice> {
    let mut devices = Vec::<CameraDevice>::new();
    let mut last_video = false;
    for line in log.lines() {
        let Some(name) = line.split('"').nth(1) else {
            last_video = false;
            continue;
        };
        if line.contains("Alternative name") && last_video {
            if let Some(device) = devices.last_mut() {
                device.input = format!("video={name}");
            }
            last_video = false;
        } else {
            last_video = line.contains("(video");
            if last_video {
                devices.push(CameraDevice {
                    input: format!("video={name}"),
                    label: name.to_owned(),
                });
            }
        }
    }
    devices
}

fn avfoundation_devices(log: &str) -> Vec<CameraDevice> {
    log.lines()
        .skip_while(|line| !line.contains("video devices:"))
        .skip(1)
        .take_while(|line| !line.contains("audio devices:"))
        .filter_map(|line| {
            let (_, entry) = line.split_once("] [")?;
            let (index, label) = entry.split_once("] ")?;
            index.parse::<u32>().ok()?;
            Some(CameraDevice {
                label: label.to_owned(),
                input: format!("{index}:none"),
            })
        })
        .collect()
}

pub(super) struct CameraStream {
    child: Child,
    latest: Arc<Mutex<Option<ColorImage>>>,
    ended: Arc<AtomicBool>,
    received_frame: Arc<AtomicBool>,
    started: Instant,
    error: Arc<Mutex<Option<String>>>,
}

impl CameraStream {
    pub(super) fn start(
        device: &CameraDevice,
        ctx: &Context,
        executable: Option<&Path>,
    ) -> Result<Self, String> {
        let backend = match std::env::consts::OS {
            "windows" => "dshow",
            "macos" => "avfoundation",
            "linux" => "v4l2",
            _ => return Err("This platform has no gallery camera adapter.".into()),
        };
        let mut child = command(executable).args(["-loglevel", "error", "-f", backend, "-i", &device.input])
            .args(["-an", "-vf", "fps=12,scale=256:144:force_original_aspect_ratio=decrease,pad=256:144:(ow-iw)/2:(oh-ih)/2",
                "-threads:v", "1", "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"])
            .stderr(Stdio::piped()).stdout(Stdio::piped()).spawn()
            .map_err(|error| ffmpeg_error(error, "Camera preview"))?;
        let mut stdout = child.stdout.take().expect("piped camera stdout");
        let stderr = child.stderr.take().expect("piped camera stderr");
        let error = Arc::new(Mutex::new(None));
        let diagnostics = Arc::clone(&error);
        let stderr_ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut line = Vec::with_capacity(512);
            loop {
                line.clear();
                if !reader
                    .by_ref()
                    .take(1024)
                    .read_until(b'\n', &mut line)
                    .is_ok_and(|len| len > 0)
                {
                    break;
                }
                if let Ok(mut last) = diagnostics.lock() {
                    *last = Some(String::from_utf8_lossy(&line).trim().to_owned());
                }
            }
            stderr_ctx.request_repaint();
        });
        let latest = Arc::new(Mutex::new(None));
        let output = latest.clone();
        let ended = Arc::new(AtomicBool::new(false));
        let finished = ended.clone();
        let received_frame = Arc::new(AtomicBool::new(false));
        let received = Arc::clone(&received_frame);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut bytes = vec![0; FRAME_BYTES];
            while stdout.read_exact(&mut bytes).is_ok() {
                let frame = ColorImage::from_rgb([WIDTH, HEIGHT], &bytes);
                *output.lock().expect("camera frame lock") = Some(frame);
                received.store(true, Ordering::Release);
                ctx.request_repaint();
            }
            finished.store(true, Ordering::Release);
            ctx.request_repaint();
        });
        Ok(Self {
            child,
            latest,
            ended,
            received_frame,
            started: Instant::now(),
            error,
        })
    }

    pub(super) fn failure(&self) -> Option<String> {
        if self.ended.load(Ordering::Acquire) {
            let detail = self.error.lock().ok().and_then(|error| error.clone());
            Some(detail.filter(|line| !line.is_empty()).map_or_else(
                || {
                    "Camera stopped. Check permissions, connection, or other apps using it."
                        .to_owned()
                },
                |detail| format!("Camera stopped: {detail}"),
            ))
        } else if self.waiting_for_frame() && self.started.elapsed() >= Duration::from_secs(8) {
            Some("No camera frames arrived. Check the device and camera permissions.".to_owned())
        } else {
            None
        }
    }

    pub(super) fn waiting_for_frame(&self) -> bool {
        !self.received_frame.load(Ordering::Acquire)
    }
}

impl CameraFrameSource for CameraStream {
    fn latest_frame(&mut self) -> Option<ColorImage> {
        self.latest.lock().ok()?.take()
    }
}

impl Drop for CameraStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) struct VideoClip {
    pub label: String,
    frames: Vec<u8>,
    pub audio: Arc<[f32]>,
}

impl VideoClip {
    pub(super) fn load(path: &Path, executable: Option<&Path>) -> Result<Self, String> {
        let input = |cmd: &mut Command| {
            cmd.args([
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(path)
            .args(["-t", PREVIEW_SECONDS]);
        };
        let mut cmd = command(executable);
        input(&mut cmd);
        let output = cmd.args(["-map", "0:v:0", "-an", "-vf",
            "fps=12,scale=256:144:force_original_aspect_ratio=decrease,pad=256:144:(ow-iw)/2:(oh-ih)/2",
            "-threads:v", "1", "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"])
            .output().map_err(|error| ffmpeg_error(error, "Opening a video file"))?;
        if !output.status.success() || output.stdout.len() < FRAME_BYTES {
            return Err("FFmpeg could not decode a video stream from this file.".into());
        }
        let mut audio_cmd = command(executable);
        input(&mut audio_cmd);
        let audio = audio_cmd
            .args([
                "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "pipe:1",
            ])
            .output()
            .ok()
            .filter(|output| output.status.success());
        let mut samples: Vec<_> = audio
            .into_iter()
            .flat_map(|output| {
                output
                    .stdout
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|bytes| {
                        let value = f32::from_le_bytes(*bytes);
                        if value.is_finite() {
                            value.clamp(-1.0, 1.0)
                        } else {
                            0.0
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        if !samples.is_empty() {
            samples.resize(
                output.stdout.len() / FRAME_BYTES * AUDIO_RATE as usize / FPS as usize,
                0.0,
            );
        }
        Ok(Self {
            label: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            frames: output.stdout,
            audio: samples.into(),
        })
    }

    pub(super) fn seconds(&self) -> f32 {
        (self.frames.len() / FRAME_BYTES) as f32 / FPS
    }

    pub(super) fn frame(&self, index: usize) -> ColorImage {
        let index = index.min(self.frames.len() / FRAME_BYTES - 1) * FRAME_BYTES;
        ColorImage::from_rgb([WIDTH, HEIGHT], &self.frames[index..index + FRAME_BYTES])
    }
}

#[test]
fn detects_only_video_device_entries() {
    let directshow = r#"[dshow] "Camera A" (video)
[dshow] Alternative name "@device_pnp_camera"
[dshow] "Mic" (audio)
[dshow] Alternative name "@device_cm_audio"
[dshow] "Camera B" (video)"#;
    let cameras = directshow_devices(directshow);
    assert_eq!(cameras.len(), 2);
    assert_eq!(cameras[0].input, "video=@device_pnp_camera");
    assert_eq!(cameras[1].input, "video=Camera B");
    let mac = "[avfoundation] AVFoundation video devices:
[avfoundation] [2] USB Camera
[avfoundation] AVFoundation audio devices:
[avfoundation] [0] Microphone";
    let devices = avfoundation_devices(mac);
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].input, "2:none");
}
