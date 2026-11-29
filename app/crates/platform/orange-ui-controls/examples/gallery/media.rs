//! The gallery's media host: microphone capture, decoded video, camera devices and
//! audio playback. The controls themselves come from the crate's `video`, `voice`
//! and `media` modules; this file only answers their events.
use egui::{Color32, ColorImage, Ui};
use orange_ui_controls::{
    UiTokens, audio_meter,
    media::{CameraCapture, CameraEvent, CameraFrameSource, CameraLabels, CameraPreview},
    video::{VideoEvent, VideoLabels, VideoPlayer},
    voice::{
        RecorderEvent, RecorderLabels, RecorderPhase, VoiceMessage, VoiceMessageEvent,
        VoiceMessageLabels, VoiceRecorder,
    },
};

use super::{
    desktop_media::{self, CameraDevice, CameraStream, VideoClip},
    playback::Playback,
    recording::Recording,
};
use std::{sync::Arc, sync::mpsc, time::Duration};
type Loading<T> = Option<mpsc::Receiver<Result<T, String>>>;

fn load<T: Send + 'static>(
    ctx: &egui::Context,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Loading<T> {
    let (send, receive) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = send.send(work());
        ctx.request_repaint();
    });
    Some(receive)
}

fn take_result<T>(loading: &mut Loading<T>) -> Option<Result<T, String>> {
    let result = match loading.as_ref()?.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return None,
        Err(mpsc::TryRecvError::Disconnected) => Err("Media worker stopped.".into()),
    };
    *loading = None;
    Some(result)
}

const VIDEO_SECONDS: f32 = 8.0;
const FRAME_RATE: f32 = 24.0;
const VIDEO_LABELS: VideoLabels<'static> = VideoLabels {
    player: "Video player",
    play: "Play",
    pause: "Pause",
    mute: "Mute",
    unmute: "Unmute",
    no_audio: "No audio track",
    volume: "Volume",
    position: "Video position",
    speed: "Playback speed",
    expand: "Expand video",
    collapse: "Exit expanded view",
};

/// A recorded voice message and its playback.
struct VoiceClip {
    samples: Arc<[f32]>,
    rate: u32,
    peaks: Vec<f32>,
    position: f32,
    speed: f32,
    heard: bool,
    playback: Option<Playback>,
}

impl VoiceClip {
    fn new(samples: Arc<[f32]>, rate: u32) -> Self {
        Self {
            peaks: peaks(&samples, 40),
            samples,
            rate,
            position: 0.0,
            speed: 1.0,
            heard: false,
            playback: None,
        }
    }

    fn duration(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }

    fn show(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let duration = self.duration();
        if let Some(playback) = &self.playback {
            if playback.fault() {
                self.playback = None;
            } else {
                self.position = playback.position() * duration;
                if playback.position() >= 1.0 {
                    self.playback = None;
                    self.position = 0.0;
                }
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
        let event = VoiceMessage {
            peaks: &self.peaks,
            position: self.position,
            duration,
            playing: self.playback.is_some(),
            rate: self.speed,
            unheard: !self.heard,
        }
        .show(
            ui,
            tokens,
            VoiceMessageLabels {
                play: "Play voice message",
                pause: "Pause voice message",
                seek: "Voice message position",
                speed: "Playback speed",
            },
        );
        match event {
            Some(VoiceMessageEvent::Play) => {
                self.heard = true;
                self.playback = Playback::start(
                    self.samples.clone(),
                    self.rate,
                    self.position / duration.max(f32::EPSILON),
                    1.0,
                    self.speed,
                )
                .ok();
            }
            Some(VoiceMessageEvent::Pause) => self.playback = None,
            Some(VoiceMessageEvent::Seek(seconds)) => {
                self.position = seconds;
                if let Some(playback) = &self.playback {
                    playback.seek(seconds / duration.max(f32::EPSILON));
                }
            }
            Some(VoiceMessageEvent::Rate(rate)) => {
                self.speed = rate;
                if let Some(playback) = &self.playback {
                    playback.set_rate(rate);
                }
            }
            None => {}
        }
    }
}

/// Peak magnitude per bar, scaled so the loudest bar is full height.
fn peaks(samples: &[f32], bars: usize) -> Vec<f32> {
    let chunk = samples.len().div_ceil(bars.max(1)).max(1);
    let peaks: Vec<f32> = samples
        .chunks(chunk)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
        })
        .collect();
    let loudest = peaks.iter().copied().fold(f32::EPSILON, f32::max);
    peaks.into_iter().map(|peak| peak / loudest).collect()
}

#[derive(Default)]
pub(super) struct Media {
    camera: CameraPreview,
    capture: CameraCapture,
    camera_source: CameraSource,
    devices: Vec<CameraDevice>,
    discover: Loading<Vec<CameraDevice>>,
    camera_stream: Option<CameraStream>,
    camera_message: Option<String>,
    last_camera_frame: Option<u32>,
    photo: Option<egui::TextureHandle>,
    video: Option<egui::TextureHandle>,
    video_playing: bool,
    video_clip: Option<VideoClip>,
    video_loading: Loading<VideoClip>,
    video_audio: Option<Playback>,
    video_volume: f32,
    video_muted: bool,
    video_rate: f32,
    video_error: Option<String>,
    video_position: f32,
    last_video_frame: Option<u32>,
    video_tick: Option<f64>,
    full_video: bool,
    recording: Option<Recording>,
    recorder: VoiceRecorder,
    take: Option<VoiceClip>,
    sent: Vec<VoiceClip>,
}

#[derive(Clone, Default, PartialEq, Eq)]
enum CameraSource {
    Off,
    #[default]
    Test,
    Device(CameraDevice),
}

struct TestFeed {
    frame: u32,
}

impl CameraFrameSource for TestFeed {
    fn latest_frame(&mut self) -> Option<ColorImage> {
        let mut image = ColorImage::filled([192, 108], Color32::from_rgb(20, 28, 43));
        let offset = self.frame as usize * 3 % 160;
        let background = Color32::from_rgb(51, 114, 120);
        let marker = Color32::from_rgb(246, 177, 96);
        for y in 0..108 {
            for x in 0..192 {
                let sample = &mut image.pixels[y * 192 + x];
                if (16..176).contains(&x) && (16..92).contains(&y) {
                    *sample = background;
                }
                if (offset..offset + 28).contains(&x) && (46..63).contains(&y) {
                    *sample = marker;
                }
                if x == 95 || y == 53 {
                    *sample = Color32::WHITE.gamma_multiply(0.42);
                }
            }
        }
        Some(image)
    }
}

impl Media {
    pub(super) fn new() -> Self {
        Self {
            video_volume: 0.75,
            video_rate: 1.0,
            recorder: VoiceRecorder::default().with_limit(Duration::from_secs(30)),
            ..Self::default()
        }
    }

    pub(super) fn update(&mut self, ctx: &egui::Context) {
        if let Some(result) = take_result(&mut self.discover) {
            match result {
                Ok(devices) => {
                    self.camera_message = devices
                        .is_empty()
                        .then(|| "No camera devices found.".into());
                    self.devices = devices;
                }
                Err(error) => self.camera_message = Some(error),
            }
        }
        if let Some(result) = take_result(&mut self.video_loading) {
            match result {
                Ok(clip) => {
                    self.reset_video();
                    self.video_clip = Some(clip);
                }
                Err(error) => self.video_error = Some(error),
            }
        }
        if let Some(stream) = &self.camera_stream {
            if let Some(error) = stream.failure() {
                self.camera_stream = None;
                self.camera_source = CameraSource::Off;
                self.camera.clear();
                self.camera_message = Some(error);
            } else if stream.waiting_for_frame() {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        self.advance_video(ctx);
        if let Some(recording) = &mut self.recording
            && recording.running()
        {
            self.recorder.push_level(
                audio_meter::amplitude_dbfs(recording.peak()),
                recording.elapsed(),
            );
            let failure = recording
                .fault()
                .map(|fault| format!("The microphone stopped: {fault}"))
                .or_else(|| {
                    recording.input_timed_out().then(|| {
                        "No audio arrived from the default microphone. Check its connection and microphone privacy settings, then retry.".to_owned()
                    })
                });
            if let Some(failure) = failure {
                recording.stop();
                self.recording = None;
                self.recorder.fail(failure);
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
    }

    pub(super) fn recorder(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Voice messages");
        ui.weak(
            "Hold the microphone to record; slide left to cancel or up to lock. Click it for hands-free recording.",
        );
        for clip in &mut self.sent {
            ui.push_id(Arc::as_ptr(&clip.samples).cast::<()>(), |ui| {
                clip.show(ui, tokens);
            });
        }
        if let Some(take) = &mut self.take {
            take.show(ui, tokens);
        }
        let event = self.recorder.show_with_hands_free(
            ui,
            tokens,
            RecorderLabels {
                record: "Record voice message",
                hint: "Hold the microphone, then release to review.",
                slide_to_cancel: "← Slide left to cancel",
                slide_to_lock: "Slide up to lock",
                pause: "Pause recording",
                resume: "Resume recording",
                stop: "Stop and review",
                discard: "Discard recording",
                send: "Send voice message",
                retry: "Retry recording",
                too_short: "Hold longer to record a message.",
            },
            Some("Record hands-free"),
        );
        match event {
            Some(RecorderEvent::Start) => {
                self.take = None;
                match Recording::start() {
                    Ok(recording) => self.recording = Some(recording),
                    Err(error) => self.recorder.fail(error),
                }
            }
            Some(RecorderEvent::Pause | RecorderEvent::Resume) => {
                if let Some(recording) = &mut self.recording {
                    recording.toggle_pause();
                }
            }
            Some(RecorderEvent::Stop) => self.take = self.finish(),
            Some(RecorderEvent::Cancel) => {
                if let Some(recording) = &mut self.recording {
                    recording.stop();
                }
                self.recording = None;
                self.take = None;
            }
            Some(RecorderEvent::Send) => {
                if let Some(clip) = self.take.take().or_else(|| self.finish()) {
                    self.sent.push(clip);
                    if self.sent.len() > 3 {
                        self.sent.remove(0);
                    }
                }
            }
            None => {}
        }
        if self.recorder.phase() == RecorderPhase::Review
            && let Some(take) = &self.take
            && super::action(ui, "Save WAV").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("WAV", &["wav"])
                .set_file_name("voice-message.wav")
                .save_file()
        {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: take.rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            if let Ok(mut writer) = hound::WavWriter::create(&path, spec) {
                for &sample in take.samples.iter() {
                    let _ = writer.write_sample(sample);
                }
                let _ = writer.finalize();
            }
        }
    }

    /// Stops capture and keeps what arrived as a playable clip.
    fn finish(&mut self) -> Option<VoiceClip> {
        let mut recording = self.recording.take()?;
        recording.stop();
        (recording.len() > 0).then(|| {
            let (samples, rate) = recording.samples();
            VoiceClip::new(samples, rate)
        })
    }

    pub(super) fn camera(&mut self, ui: &mut Ui) {
        let tokens = UiTokens::resolve(ui.ctx());
        ui.heading("Camera");
        let mut sources = vec!["Off", "Test feed"];
        sources.extend(self.devices.iter().map(|device| device.name.as_str()));
        let selected = match &self.camera_source {
            CameraSource::Off => 0,
            CameraSource::Test => 1,
            CameraSource::Device(device) => self
                .devices
                .iter()
                .position(|candidate| candidate == device)
                .map_or(0, |index| index + 2),
        };
        if let Some(stream) = &mut self.camera_stream {
            self.camera.update(ui.ctx(), stream);
        } else if self.camera_source == CameraSource::Test {
            let frame = ui.input(|input| (input.time * 12.0) as u32);
            if self.last_camera_frame != Some(frame) {
                self.camera.update(ui.ctx(), &mut TestFeed { frame });
                self.last_camera_frame = Some(frame);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(83));
        }
        let no_camera = if self.camera_stream.is_some() {
            "Waiting for camera"
        } else {
            "Camera is off"
        };
        let event = self.capture.show(
            ui,
            tokens,
            &mut self.camera,
            &sources,
            selected,
            CameraLabels {
                source: "Camera source",
                mirror: "Mirror",
                timer: "Timer",
                timer_off: "Off",
                capture: "Take photo",
                retake: "Retake",
                use_photo: "Use photo",
                no_camera,
            },
        );
        let chosen = match event {
            Some(CameraEvent::Source(index)) => Some(match index {
                0 => CameraSource::Off,
                1 => CameraSource::Test,
                index => self
                    .devices
                    .get(index - 2)
                    .cloned()
                    .map_or(CameraSource::Off, CameraSource::Device),
            }),
            Some(CameraEvent::Photo(image)) => {
                self.photo = Some(ui.ctx().load_texture(
                    "camera-photo",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
                None
            }
            None => None,
        };
        if let Some(source) = chosen {
            self.select_camera(ui, source);
        }
        ui.horizontal_wrapped(|ui| {
            let label = if self.devices.is_empty() {
                "Find cameras"
            } else {
                "Refresh cameras"
            };
            if self.discover.is_none() && super::action(ui, label).clicked() {
                self.discover_cameras(ui);
            }
        });
        if let Some(message) = &self.camera_message {
            ui.label(message);
        }
        if let Some(photo) = &self.photo {
            ui.weak("Last photo");
            let size = photo.size_vec2();
            let scale = (192.0 / size.x).min(108.0 / size.y);
            ui.add(
                egui::Image::new(photo)
                    .fit_to_exact_size(size * scale)
                    .alt_text("Last photo"),
            );
        }
    }

    fn select_camera(&mut self, ui: &Ui, source: CameraSource) {
        self.camera.clear();
        self.camera_stream = None;
        self.last_camera_frame = None;
        self.camera_message = None;
        self.camera_source = source;
        if let CameraSource::Device(device) = &self.camera_source {
            match CameraStream::start(device, ui.ctx()) {
                Ok(stream) => self.camera_stream = Some(stream),
                Err(error) => {
                    self.camera_source = CameraSource::Off;
                    self.camera_message = Some(error);
                }
            }
        }
    }

    pub(super) fn video(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Video player");
        ui.horizontal_wrapped(|ui| {
            if self.video_loading.is_none()
                && super::action(ui, "Open video or GIF").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Video or GIF",
                        &["mp4", "mov", "mkv", "webm", "avi", "wmv", "gif"],
                    )
                    .pick_file()
            {
                self.video_error = None;
                self.video_loading = load(ui.ctx(), move || VideoClip::load(&path));
            }
            if self.video_clip.is_some() && super::action(ui, "Calibration clip").clicked() {
                self.reset_video();
                self.video_clip = None;
            }
        });
        if self.video_loading.is_some() {
            ui.weak("Decoding video…");
        }
        if let Some(error) = &self.video_error {
            ui.label(error);
        }
        if let Some(clip) = &self.video_clip {
            ui.weak(format!("{} · First 30 seconds", clip.label));
        } else {
            ui.weak("Generated calibration clip");
        }
        ui.weak("Focus the player for Space, J, L, arrows, M and F.");
        let height = ui.ctx().content_rect().height() * 0.5;
        self.player(ui, tokens, height);
    }

    pub(super) fn fullscreen_video(&mut self, ui: &mut Ui) {
        if self.full_video {
            let tokens = UiTokens::resolve(ui.ctx());
            let height = ui.ctx().content_rect().height() - 120.0;
            let modal = orange_ui_controls::modal(ui.ctx(), ui.scope_id().with("fullscreen-video"))
                .show(ui.ctx(), |ui| {
                    ui.set_width((ui.ctx().content_rect().width() - 40.0).clamp(160.0, 1280.0));
                    self.player(ui, tokens, height);
                });
            if modal.should_close() {
                self.full_video = false;
            }
        }
    }

    fn player(&mut self, ui: &mut Ui, tokens: UiTokens, max_height: f32) {
        let now = ui.input(|input| input.time);
        let seconds = self.seconds();
        let fps = if self.video_clip.is_some() {
            desktop_media::FPS
        } else {
            FRAME_RATE
        };
        let frame = (self.video_position * fps) as u32;
        if self.last_video_frame != Some(frame) {
            let next = self.video_clip.as_ref().map_or_else(
                || {
                    TestFeed { frame }
                        .latest_frame()
                        .expect("calibration frame")
                },
                |clip| clip.frame(frame as usize),
            );
            if let Some(texture) = &mut self.video {
                texture.set(next, egui::TextureOptions::LINEAR);
            } else {
                self.video = Some(ui.ctx().load_texture(
                    "calibration-clip",
                    next,
                    egui::TextureOptions::LINEAR,
                ));
            }
            self.last_video_frame = Some(frame);
        }
        let (_, event) = VideoPlayer {
            frame: self.video.as_ref().map(Into::into),
            position: self.video_position,
            duration: seconds,
            playing: self.video_playing,
            volume: self.video_volume,
            muted: self.video_muted,
            rate: self.video_rate,
            has_audio: self
                .video_clip
                .as_ref()
                .is_some_and(|clip| !clip.audio.is_empty()),
            expanded: self.full_video,
        }
        .show(ui, tokens, max_height, VIDEO_LABELS);
        match event {
            Some(VideoEvent::Play | VideoEvent::Pause) => self.toggle_video(now),
            Some(VideoEvent::Seek(position)) => {
                self.video_position = position.clamp(0.0, seconds);
                if let Some(audio) = &self.video_audio {
                    audio.seek(self.video_position / seconds);
                }
                ui.ctx().request_repaint();
            }
            Some(VideoEvent::Volume(volume)) => {
                self.video_volume = volume;
                self.video_muted = false;
            }
            Some(VideoEvent::Mute(muted)) => self.video_muted = muted,
            Some(VideoEvent::Rate(rate)) => {
                self.video_rate = rate;
                if let Some(audio) = &self.video_audio {
                    audio.set_rate(rate);
                }
            }
            Some(VideoEvent::Expand(expanded)) => self.full_video = expanded,
            None => {}
        }
        if let Some(audio) = &self.video_audio {
            audio.set_volume(if self.video_muted {
                0.0
            } else {
                self.video_volume
            });
        }
    }

    fn seconds(&self) -> f32 {
        self.video_clip
            .as_ref()
            .map_or(VIDEO_SECONDS, VideoClip::seconds)
    }

    fn discover_cameras(&mut self, ui: &Ui) {
        self.camera_message = Some("Looking for cameras.".into());
        self.discover = load(ui.ctx(), desktop_media::devices);
    }

    fn advance_video(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let seconds = self.seconds();
        if self.video_playing {
            let previous = self.video_tick.replace(now).unwrap_or(now);
            self.video_position = (self.video_position
                + (now - previous).max(0.0) as f32 * self.video_rate)
                .min(seconds);
            if let Some(audio) = &self.video_audio {
                if audio.fault() {
                    self.video_audio = None;
                    self.video_error = Some("Video playback lost its audio output.".into());
                } else {
                    self.video_position = audio.position() * seconds;
                }
            }
            if self.video_position >= seconds {
                self.video_playing = false;
                self.video_audio = None;
            }
            ctx.request_repaint_after(Duration::from_millis(42));
        }
    }

    fn reset_video(&mut self) {
        self.video_playing = false;
        self.video_audio = None;
        self.video_position = 0.0;
        self.video_tick = None;
        self.last_video_frame = None;
        self.video_error = None;
    }

    fn toggle_video(&mut self, now: f64) {
        let seconds = self.seconds();
        if self.video_position >= seconds {
            self.video_position = 0.0;
        }
        self.video_playing = !self.video_playing;
        self.video_tick = self.video_playing.then_some(now);
        self.video_audio = None;
        if self.video_playing
            && let Some(clip) = &self.video_clip
            && !clip.audio.is_empty()
        {
            match Playback::start(
                clip.audio.clone(),
                desktop_media::AUDIO_RATE,
                self.video_position / seconds,
                if self.video_muted {
                    0.0
                } else {
                    self.video_volume
                },
                self.video_rate,
            ) {
                Ok(audio) => self.video_audio = Some(audio),
                Err(error) => self.video_error = Some(error),
            }
        }
    }
}

#[test]
fn inline_video_uploads_and_paints_its_frame() {
    let ctx = egui::Context::default();
    let mut media = Media::new();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        ui.set_width(320.0);
        media.video(ui, UiTokens::resolve(&ctx));
    });
    output.textures_delta.clear();
    assert!(!media.full_video);
    let texture = media.video.expect("inline video uploads its frame").id();
    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
    assert!(primitives.iter().any(|shape| {
        matches!(&shape.primitive, egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == texture)
    }));
}

#[test]
fn voice_peaks_scale_to_the_loudest_bar() {
    let samples = [0.0, 0.5, -0.25, 0.1];
    assert_eq!(peaks(&samples, 2), [1.0, 0.5]);
}
