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
    desktop_media::{self, CameraDevice, CameraMode, CameraStream, VideoClip},
    playback::Playback,
    recording::{self, AudioDevices, Recording},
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

fn schedule_scan<T: Send + 'static>(
    ui: &Ui,
    next: &mut f64,
    pending: &mut Loading<T>,
    scan: impl FnOnce() -> Result<T, String> + Send + 'static,
) {
    let now = ui.input(|input| input.time);
    if pending.is_none() && now >= *next {
        *next = now + 3.0;
        *pending = load(ui.ctx(), scan);
    }
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f64((*next - now).max(0.25)));
}

const VIDEO_SECONDS: f32 = 8.0;
const FRAME_RATE: f32 = 30.0;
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
    error: Option<String>,
}

impl VoiceClip {
    fn new(samples: Arc<[f32]>, rate: u32) -> Self {
        let peak = samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let samples = if (0.003..0.75).contains(&peak) {
            let gain = (0.75 / peak).min(4.0);
            samples.iter().map(|sample| sample * gain).collect()
        } else {
            samples
        };
        Self {
            peaks: peaks(&samples, 40),
            samples,
            rate,
            position: 0.0,
            speed: 1.0,
            heard: false,
            playback: None,
            error: None,
        }
    }

    fn duration(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }

    fn update(&mut self, ctx: &egui::Context) {
        if let Some(playback) = &self.playback {
            if playback.fault() {
                self.playback = None;
                self.error = Some("Audio output was lost. Play again to retry.".into());
            } else {
                let fraction = playback.position();
                self.position = fraction * self.duration();
                if fraction >= 1.0 {
                    self.playback = None;
                } else {
                    ctx.request_repaint_after(Duration::from_millis(33));
                }
            }
        }
    }

    fn show(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let duration = self.duration();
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
                if self.position >= duration {
                    self.position = 0.0;
                }
                match Playback::start(
                    self.samples.clone(),
                    self.rate,
                    self.position / duration.max(f32::EPSILON),
                    1.0,
                    self.speed,
                ) {
                    Ok(playback) => {
                        self.heard = true;
                        self.error = None;
                        self.playback = Some(playback);
                        ui.ctx().request_repaint();
                    }
                    Err(error) => {
                        self.error = Some(format!(
                            "Couldn't play the message: {error}. Play again to retry."
                        ))
                    }
                }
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
        if let Some(error) = &self.error {
            orange_ui_controls::notice(ui, orange_ui_controls::ButtonTone::Danger, error);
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
    /// The chosen camera mode; `None` opens `orange_media::default_camera_mode`.
    camera_mode: Option<CameraMode>,
    /// The modes of the last camera opened, which the resolution and frame-rate
    /// pickers list.
    camera_modes: Option<(CameraDevice, Vec<CameraMode>)>,
    /// Frames per second the live preview showed recently.
    camera_fps: Option<f32>,
    devices: Vec<CameraDevice>,
    discover: Loading<Vec<CameraDevice>>,
    camera_scan_at: f64,
    camera_scan_message: Option<String>,
    camera_stream: Option<CameraStream>,
    camera_loading: Loading<Option<CameraStream>>,
    camera_message: Option<String>,
    retry_camera: Option<CameraDevice>,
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
    video_focus_target: Option<bool>,
    recording: Option<Recording>,
    audio_scan: Loading<AudioDevices>,
    audio_scan_at: f64,
    audio_devices: AudioDevices,
    audio_scan_message: Option<String>,
    input_id: Option<cpal::DeviceId>,
    recorder: VoiceRecorder,
    take: Option<VoiceClip>,
    sent: Vec<VoiceClip>,
    save_message: Option<Result<String, String>>,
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
        const WIDTH: usize = 480;
        const HEIGHT: usize = 270;
        let mut image = ColorImage::filled([WIDTH, HEIGHT], Color32::from_rgb(20, 28, 43));
        let offset = self.frame as usize * 6 % 400;
        let background = Color32::from_rgb(51, 114, 120);
        let marker = Color32::from_rgb(246, 177, 96);
        let guide = Color32::WHITE.gamma_multiply(0.42);
        let (rows, _) = image.pixels.as_chunks_mut::<WIDTH>();
        for (y, row) in rows.iter_mut().enumerate() {
            if (40..230).contains(&y) {
                row[40..440].fill(background);
            }
            if (115..158).contains(&y) {
                row[offset..offset + 70].fill(marker);
                if y == HEIGHT / 2 {
                    row.fill(guide);
                } else {
                    row[WIDTH / 2] = guide;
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
                    self.camera_scan_message = devices
                        .is_empty()
                        .then(|| "No camera devices found.".into());
                    self.devices = devices;
                }
                Err(error) => self.camera_scan_message = Some(error),
            }
        }
        if let Some(result) = take_result(&mut self.audio_scan) {
            match result {
                Ok(devices) => {
                    self.audio_devices = devices;
                    self.audio_scan_message = None;
                }
                Err(error) => self.audio_scan_message = Some(error),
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
        if let Some(result) = take_result(&mut self.camera_loading) {
            match result {
                Ok(stream) => {
                    if let (Some(stream), CameraSource::Device(device)) =
                        (&stream, &self.camera_source)
                    {
                        self.camera_modes = Some((device.clone(), stream.modes.clone()));
                    }
                    self.camera_stream = stream;
                }
                Err(error) => self.camera_failed(ctx, error),
            }
        }
        if let Some(stream) = &self.camera_stream {
            if let Some(error) = stream.failure() {
                self.camera_failed(ctx, error);
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
        self.advance_video(ctx);
        for clip in self.sent.iter_mut().chain(self.take.as_mut()) {
            clip.update(ctx);
        }
        if let Some(recording) = &mut self.recording
            && recording.running()
        {
            recording.levels(|peak, elapsed| {
                self.recorder
                    .push_level(audio_meter::amplitude_dbfs(peak), elapsed);
            });
            let failure = recording
                .fault()
                .map(|fault| format!("The microphone stopped: {fault}"))
                .or_else(|| {
                    recording.input_timed_out().then(|| {
                        "Audio stopped arriving from the microphone. Check its connection and microphone privacy settings, then retry.".to_owned()
                    })
                });
            if let Some(failure) = failure {
                self.take = self.finish();
                if self.take.is_some() {
                    self.recorder.review_interrupted(failure);
                } else {
                    self.recorder.fail(failure);
                }
            } else if recording.full() {
                self.stop_recording();
            } else {
                ctx.request_repaint_after(Duration::from_millis(if recording.paused() {
                    250
                } else {
                    16
                }));
            }
        }
    }

    pub(super) fn capture_status(&mut self, ui: &mut Ui) {
        if matches!(
            self.recorder.phase(),
            RecorderPhase::Recording { locked: true } | RecorderPhase::Paused
        ) {
            let status = if self.recorder.phase() == RecorderPhase::Paused {
                "Recording paused"
            } else if self
                .recording
                .as_ref()
                .is_some_and(Recording::waiting_for_input)
            {
                "Waiting for microphone"
            } else {
                "Microphone recording"
            };
            ui.strong(status);
            if super::action(ui, "Stop and review").clicked() {
                self.stop_recording();
            }
        }
        if matches!(self.camera_source, CameraSource::Device(_)) {
            let status = if self
                .camera_stream
                .as_ref()
                .is_none_or(CameraStream::waiting_for_frame)
            {
                "Starting camera"
            } else {
                "Camera live"
            };
            ui.strong(status);
            if super::action(ui, "Stop camera").clicked() {
                self.select_camera(ui.ctx(), CameraSource::Off);
            }
        }
    }

    pub(super) fn recorder(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let heading = ui.heading("Voice messages");
        if ui.is_rect_visible(heading.rect) && !ui.is_sizing_pass() {
            schedule_scan(
                ui,
                &mut self.audio_scan_at,
                &mut self.audio_scan,
                recording::audio_devices,
            );
        }
        for clip in &mut self.sent {
            ui.push_id(Arc::as_ptr(&clip.samples).cast::<()>(), |ui| {
                clip.show(ui, tokens);
            });
        }
        if let Some(take) = &mut self.take {
            take.show(ui, tokens);
        }
        let event = self.recorder.show(
            ui,
            tokens,
            RecorderLabels {
                record: "Record voice message",
                hint: "Hold to record · Slide up to lock",
                slide_to_cancel: "← Slide left and release to cancel",
                slide_to_lock: "Release here to lock",
                pause: "Pause recording",
                resume: "Resume recording",
                stop: "Stop and review",
                discard: "Discard recording",
                send: "Send voice message",
                retry: "Retry recording",
                too_short: "Hold longer to record a message.",
            },
        );
        match event {
            Some(RecorderEvent::Start) => {
                self.take = None;
                self.save_message = None;
                match Recording::start(self.input_id.as_ref()) {
                    Ok(recording) => self.recording = Some(recording),
                    Err(error) => self.recorder.fail(error),
                }
            }
            Some(RecorderEvent::Pause | RecorderEvent::Resume) => {
                if let Some(recording) = &mut self.recording {
                    recording.toggle_pause();
                }
            }
            Some(RecorderEvent::Stop) => self.stop_recording(),
            Some(RecorderEvent::Cancel) => {
                if let Some(recording) = &mut self.recording {
                    recording.stop();
                }
                self.recording = None;
                self.take = None;
            }
            Some(RecorderEvent::Send) => {
                if let Some(clip) = self.take.take() {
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
            let saved = (|| -> Result<(), hound::Error> {
                let mut writer = hound::WavWriter::create(&path, spec)?;
                for &sample in take.samples.iter() {
                    writer.write_sample(sample)?;
                }
                writer.finalize()
            })();
            match saved {
                Ok(()) => self.save_message = Some(Ok("Voice message saved.".into())),
                Err(error) => {
                    self.save_message = Some(Err(format!("Couldn't save the WAV: {error}")))
                }
            }
        }
        if let Some(message) = &self.save_message {
            let (tone, message) = match message {
                Ok(message) => (orange_ui_controls::ButtonTone::Success, message),
                Err(message) => (orange_ui_controls::ButtonTone::Danger, message),
            };
            orange_ui_controls::notice(ui, tone, message);
        }
        let default_label = self.audio_devices.default_input.as_ref().map_or_else(
            || "System default microphone".to_owned(),
            |name| format!("System default: {name}"),
        );
        let mut choices = vec![(0, default_label.as_str())];
        choices.extend(
            self.audio_devices
                .inputs
                .iter()
                .enumerate()
                .map(|(index, (_, name))| (index + 1, name.as_str())),
        );
        let mut selected = self.input_id.as_ref().map_or(0, |id| {
            self.audio_devices
                .inputs
                .iter()
                .position(|(candidate, _)| candidate == id)
                .map_or(usize::MAX, |index| index + 1)
        });
        let current = choices
            .get(selected)
            .map_or("Selected microphone unavailable", |(_, name)| *name);
        ui.add_enabled_ui(self.recording.is_none(), |ui| {
            if orange_ui_controls::select(
                ui,
                orange_ui_controls::Surface::Card,
                ui.scope_id().with("audio-input"),
                &mut selected,
                current,
                &choices,
            )
            .accessible_name("Microphone input")
            .changed()
            {
                self.input_id = selected
                    .checked_sub(1)
                    .and_then(|index| self.audio_devices.inputs.get(index))
                    .map(|(id, _)| id.clone());
            }
        });
        if let Some(output) = &self.audio_devices.output {
            ui.weak(format!("Playback output: {output}"));
        }
        if let Some(error) = &self.audio_scan_message {
            ui.weak(error);
        }
    }

    fn stop_recording(&mut self) {
        self.recorder.stop_for_review();
        self.take = self.finish();
        if self.take.is_none() {
            self.recorder
                .fail("No audio was captured. Try recording again.");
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
        let heading = ui.heading("Camera");
        if ui.is_rect_visible(heading.rect) && !ui.is_sizing_pass() {
            schedule_scan(
                ui,
                &mut self.camera_scan_at,
                &mut self.discover,
                desktop_media::devices,
            );
        }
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
        self.camera_fps = None;
        if let Some(stream) = &mut self.camera_stream {
            self.camera.update(ui.ctx(), stream);
            self.camera_fps = stream.measured_fps();
        } else if self.camera_source == CameraSource::Test {
            let frame = ui.input(|input| (input.time * f64::from(FRAME_RATE)) as u32);
            if self.last_camera_frame != Some(frame) {
                self.camera.update(ui.ctx(), &mut TestFeed { frame });
                self.last_camera_frame = Some(frame);
            }
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f32(1.0 / FRAME_RATE));
        }
        let no_camera = if matches!(self.camera_source, CameraSource::Device(_)) {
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
            self.select_camera(ui.ctx(), source);
        }
        if let Some(mode) = self.camera_mode_pickers(ui)
            && let CameraSource::Device(device) = self.camera_source.clone()
        {
            self.camera_mode = mode;
            self.select_camera(ui.ctx(), CameraSource::Device(device));
        }
        if !matches!(self.camera_source, CameraSource::Device(_))
            && let Some([width, height]) = self.camera.frame_size()
        {
            ui.weak(format!("{width} × {height}"));
        }
        if let Some(message) = &self.camera_message {
            ui.label(message);
        } else if let Some(message) = &self.camera_scan_message {
            ui.weak(message);
        }
        if let Some(device) = self.retry_camera.clone()
            && self.discover.is_none()
            && super::action(ui, "Retry camera").clicked()
        {
            self.select_camera(ui.ctx(), CameraSource::Device(device));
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

    /// Resolution and frame-rate pickers filled only from the modes the selected
    /// camera reports, and the mode it runs in with the frame rate the preview really
    /// shows. Returns the newly chosen mode, `None` meaning Automatic.
    fn camera_mode_pickers(&mut self, ui: &mut Ui) -> Option<Option<CameraMode>> {
        let device = match &self.camera_source {
            CameraSource::Device(device) => Some(device),
            _ => None,
        };
        let modes = match (&self.camera_modes, device) {
            (Some((listed, modes)), Some(device)) if listed == device => modes.clone(),
            _ => Vec::new(),
        };
        let active = self.camera_stream.as_ref().and_then(CameraStream::mode);
        // What Automatic opens: the camera's own answer once it runs.
        let automatic = active
            .filter(|_| self.camera_mode.is_none())
            .or_else(|| orange_media::default_camera_mode(&modes));
        let shown = self.camera_mode.or(automatic);

        let resolutions = orange_media::camera_resolutions(&modes);
        let resolution_labels: Vec<String> = resolutions
            .iter()
            .map(|size| desktop_media::resolution_label(*size))
            .collect();
        let automatic_label = automatic.map_or_else(
            || "Automatic".to_owned(),
            |mode| {
                format!(
                    "Automatic ({})",
                    desktop_media::resolution_label(mode.resolution())
                )
            },
        );
        let mut resolution_options = vec![(None, automatic_label.as_str())];
        resolution_options.extend(
            resolutions
                .iter()
                .zip(&resolution_labels)
                .map(|(size, label)| (Some(*size), label.as_str())),
        );
        let mut resolution = self.camera_mode.map(|mode| mode.resolution());
        let resolution_text = resolution_options
            .iter()
            .find(|(size, _)| *size == resolution)
            .map_or(automatic_label.as_str(), |(_, label)| *label)
            .to_owned();

        let rates = shown
            .map(|mode| orange_media::camera_rates_at(&modes, mode.resolution()))
            .unwrap_or_default();
        let rate_labels: Vec<String> = rates
            .iter()
            .map(|mode| desktop_media::rate_label(mode.fps()))
            .collect();
        let rate_options: Vec<(Option<CameraMode>, &str)> = rates
            .iter()
            .zip(&rate_labels)
            .map(|(mode, label)| (Some(*mode), label.as_str()))
            .collect();
        let mut rate = shown;
        let rate_text = shown.map_or_else(
            || "-".to_owned(),
            |mode| desktop_media::rate_label(mode.fps()),
        );

        let mut chosen = None;
        let width = 170.0_f32.min(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!modes.is_empty(), |ui| {
                ui.vertical(|ui| {
                    let label = ui.label("Resolution");
                    let changed = orange_ui_controls::select_sized(
                        ui,
                        orange_ui_controls::Surface::Card,
                        ui.scope_id().with("camera-resolution"),
                        &mut resolution,
                        &resolution_text,
                        &resolution_options,
                        Some(width),
                    )
                    .labelled_by(label.id)
                    .changed();
                    if changed {
                        // Keep the closest rate the new size offers.
                        let fps = shown.map_or(30.0, |mode| mode.fps());
                        chosen =
                            Some(resolution.and_then(|size| {
                                orange_media::closest_camera_mode(&modes, size, fps)
                            }));
                    }
                });
                ui.vertical(|ui| {
                    let label = ui.label("Frame rate");
                    let changed = orange_ui_controls::select_sized(
                        ui,
                        orange_ui_controls::Surface::Card,
                        ui.scope_id().with("camera-frame-rate"),
                        &mut rate,
                        &rate_text,
                        &rate_options,
                        Some(width),
                    )
                    .labelled_by(label.id)
                    .changed();
                    if changed {
                        chosen = Some(rate);
                    }
                });
            });
        });

        let status = if device.is_none() {
            "Choose a camera to pick its resolution and frame rate.".to_owned()
        } else if let Some(mode) = active {
            let how = if self.camera_mode.is_none() {
                " (automatic)"
            } else {
                ""
            };
            let measured = self
                .camera_fps
                .map_or_else(|| "measuring".to_owned(), |fps| format!("{fps:.1} fps"));
            format!(
                "Active: {}{how} · preview {measured}",
                desktop_media::mode_label(&mode)
            )
        } else if modes.is_empty() {
            "Listing the camera's modes...".to_owned()
        } else {
            "Opening the camera...".to_owned()
        };
        ui.label(status);
        chosen.filter(|mode| *mode != self.camera_mode)
    }

    fn camera_failed(&mut self, ctx: &egui::Context, error: String) {
        let CameraSource::Device(device) = self.camera_source.clone() else {
            return;
        };
        // Retry in the automatic mode rather than repeating a mode that failed.
        self.camera_mode = None;
        self.select_camera(ctx, CameraSource::Off);
        self.retry_camera = Some(device);
        self.camera_message = Some(error);
    }

    fn select_camera(&mut self, ctx: &egui::Context, source: CameraSource) {
        self.camera.clear();
        self.capture.cancel_countdown();
        self.last_camera_frame = None;
        self.camera_message = None;
        self.retry_camera = None;
        let device = match &source {
            CameraSource::Device(device) => Some(device.clone()),
            _ => None,
        };
        if let Some(device) = &device
            && self
                .camera_modes
                .as_ref()
                .is_none_or(|(listed, _)| listed != device)
        {
            // Another camera's modes would not fit this one.
            self.camera_mode = None;
            self.camera_modes = None;
        }
        self.camera_source = source;
        let stream = self.camera_stream.take();
        let opening = self.camera_loading.take();
        if stream.is_none() && opening.is_none() && device.is_none() {
            return;
        }
        let repaint = ctx.clone();
        let mode = self.camera_mode;
        self.camera_loading = load(ctx, move || {
            drop(stream);
            if let Some(opening) = opening {
                // Stop a previous device before asking the OS to open the next one.
                drop(opening.recv());
            }
            device
                .map(|device| CameraStream::start(&device, &repaint, mode))
                .transpose()
        });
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
                let repaint = ui.ctx().clone();
                self.video_loading = load(ui.ctx(), move || VideoClip::load(&path, repaint));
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
            ui.weak(format!("{} · Preview up to 30 seconds", clip.label));
        } else {
            ui.weak("Generated calibration clip");
        }
        ui.weak("Click or Tab into the player for Space, J, L, arrows and F. Clips with audio also support M.");
        let height = ui.ctx().content_rect().height() * 0.5;
        ui.add_enabled_ui(!self.full_video, |ui| {
            self.player(ui, tokens, height, false)
        });
    }

    pub(super) fn fullscreen_video(&mut self, ui: &mut Ui) {
        if self.full_video {
            let tokens = UiTokens::resolve(ui.ctx());
            let height = ui.ctx().content_rect().height() - 120.0;
            let modal = orange_ui_controls::modal(ui.ctx(), ui.scope_id().with("fullscreen-video"))
                .show(ui.ctx(), |ui| {
                    ui.set_width((ui.ctx().content_rect().width() - 40.0).clamp(160.0, 1280.0));
                    self.player(ui, tokens, height, true);
                });
            if modal.should_close() {
                self.expand_video(ui.ctx(), false);
            }
        }
    }

    fn expand_video(&mut self, ctx: &egui::Context, expanded: bool) {
        self.full_video = expanded;
        self.video_focus_target = Some(expanded);
        ctx.request_repaint();
    }

    fn player(&mut self, ui: &mut Ui, tokens: UiTokens, max_height: f32, expanded: bool) {
        let now = ui.input(|input| input.time);
        let seconds = self.seconds();
        let next = if let Some(clip) = &self.video_clip {
            match clip.frame(self.video_position, &mut self.last_video_frame) {
                Ok(frame) => frame,
                Err(error) => {
                    self.video_playing = false;
                    self.video_audio = None;
                    self.video_error = Some(error);
                    None
                }
            }
        } else {
            let frame = (self.video_position * FRAME_RATE) as u32;
            if self.last_video_frame == Some(frame) {
                None
            } else {
                self.last_video_frame = Some(frame);
                TestFeed { frame }.latest_frame()
            }
        };
        if let Some(next) = next {
            if let Some(texture) = &mut self.video {
                texture.set(next, egui::TextureOptions::LINEAR);
            } else {
                self.video = Some(ui.ctx().load_texture(
                    "calibration-clip",
                    next,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        let (viewport, event) = VideoPlayer {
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
            expanded,
        }
        .show(ui, tokens, max_height, VIDEO_LABELS);
        if !ui.is_sizing_pass() && self.video_focus_target == Some(expanded) {
            viewport.request_focus();
            self.video_focus_target = None;
        }
        match event {
            Some(VideoEvent::Play | VideoEvent::Pause) => self.toggle_video(now),
            Some(VideoEvent::Seek(position)) => {
                self.video_position = position.clamp(0.0, seconds);
                let audio_seconds = self.video_audio_seconds();
                if self.video_position >= audio_seconds {
                    self.video_audio = None;
                } else if let Some(audio) = &self.video_audio {
                    audio.seek(self.video_position / audio_seconds);
                } else if self.video_playing {
                    self.start_video_audio();
                }
                ui.ctx().request_repaint();
            }
            Some(VideoEvent::Volume(volume)) => {
                self.video_volume = volume;
                self.video_muted = false;
                self.apply_video_volume();
            }
            Some(VideoEvent::Mute(muted)) => {
                self.video_muted = muted;
                self.apply_video_volume();
            }
            Some(VideoEvent::Rate(rate)) => {
                self.video_rate = rate;
                if let Some(audio) = &self.video_audio {
                    audio.set_rate(rate);
                }
            }
            Some(VideoEvent::Expand(expanded)) => self.expand_video(ui.ctx(), expanded),
            None => {}
        }
    }

    fn apply_video_volume(&self) {
        if let Some(audio) = &self.video_audio {
            audio.set_volume(self.effective_video_volume());
        }
    }

    fn effective_video_volume(&self) -> f32 {
        if self.video_muted {
            0.0
        } else {
            self.video_volume
        }
    }

    fn seconds(&self) -> f32 {
        self.video_clip
            .as_ref()
            .map_or(VIDEO_SECONDS, VideoClip::seconds)
    }

    fn advance_video(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let seconds = self.seconds();
        if self.video_playing {
            let previous = self.video_tick.replace(now).unwrap_or(now);
            self.video_position = (self.video_position
                + (now - previous).max(0.0) as f32 * self.video_rate)
                .min(seconds);
            let audio_seconds = self.video_audio_seconds();
            if let Some(audio) = &self.video_audio {
                if audio.fault() {
                    self.video_audio = None;
                    self.video_error =
                        Some("Audio output was lost. Pause and play again to retry audio.".into());
                } else {
                    let position = audio.position();
                    if let Some(at) = video_audio_clock(position, audio_seconds, seconds) {
                        self.video_position = at;
                    } else {
                        self.video_position = self.video_position.max(audio_seconds).min(seconds);
                        self.video_audio = None;
                    }
                }
            }
            if self.video_position >= seconds {
                self.video_playing = false;
                self.video_audio = None;
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(1.0 / 60.0));
            }
        }
    }

    fn reset_video(&mut self) {
        self.video_playing = false;
        self.video_audio = None;
        self.video_position = 0.0;
        self.video_tick = None;
        self.last_video_frame = None;
        self.video = None;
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
        if self.video_playing {
            self.start_video_audio();
        }
    }

    fn video_audio_seconds(&self) -> f32 {
        self.video_clip
            .as_ref()
            .map_or(0.0, VideoClip::audio_seconds)
    }

    fn start_video_audio(&mut self) {
        let audio_seconds = self.video_audio_seconds();
        if let Some(clip) = &self.video_clip
            && self.video_position < audio_seconds
        {
            match Playback::start(
                clip.audio.clone(),
                desktop_media::AUDIO_RATE,
                self.video_position / audio_seconds,
                self.effective_video_volume(),
                self.video_rate,
            ) {
                Ok(audio) => {
                    self.video_audio = Some(audio);
                    self.video_error = None;
                }
                Err(error) => self.video_error = Some(error),
            }
        }
    }
}

fn video_audio_clock(fraction: f32, audio_seconds: f32, video_seconds: f32) -> Option<f32> {
    (0.0..1.0)
        .contains(&fraction)
        .then(|| (fraction * audio_seconds).min(video_seconds))
}

#[test]
fn video_uses_audio_seconds_and_releases_the_clock_at_the_end_of_the_track() {
    assert_eq!(video_audio_clock(0.5, 4.0, 10.0), Some(2.0));
    assert_eq!(video_audio_clock(0.9, 10.0, 4.0), Some(4.0));
    assert_eq!(video_audio_clock(1.0, 4.0, 10.0), None);
}

#[test]
fn narrow_camera_card_keeps_all_timer_choices_visible() {
    let ctx = egui::Context::default();
    let mut media = Media::new();
    let output = ctx.run_ui(Default::default(), |ui| {
        super::card_grid(ui, 1, 300.0, 1, |ui, _| media.camera(ui));
    });
    for label in ["Off", "3 s", "10 s"] {
        assert!(
            output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text)
                if text.galley.text() == label
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect()))
            }),
            "camera timer choice {label} was missing or clipped"
        );
    }
    output.drop_without_applying_deltas();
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
fn fullscreen_video_receives_and_returns_keyboard_focus() {
    let ctx = egui::Context::default();
    let mut media = Media::new();
    let render = |media: &mut Media, events| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                media.video(ui, UiTokens::resolve(&ctx));
                media.fullscreen_video(ui);
            },
        )
        .drop_without_applying_deltas();
    };
    // Inline focus would normally come from a click or Tab.
    media.expand_video(&ctx, false);
    render(&mut media, Vec::new());
    let mut press = |key| {
        for pressed in [true, false] {
            render(
                &mut media,
                vec![egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        (
            media.full_video,
            media.video_playing,
            media.video_focus_target,
        )
    };
    assert_eq!(press(egui::Key::F), (true, false, None));
    assert_eq!(press(egui::Key::Space), (true, true, None));
    assert_eq!(press(egui::Key::F), (false, true, None));
    assert_eq!(press(egui::Key::Space), (false, false, None));
}

#[test]
fn voice_peaks_scale_to_the_loudest_bar() {
    let samples = [0.0, 0.5, -0.25, 0.1];
    assert_eq!(peaks(&samples, 2), [1.0, 0.5]);
}

#[test]
fn quiet_voice_gets_bounded_gain_and_loud_clips_keep_headroom() {
    let quiet = VoiceClip::new(Arc::from([0.0, 0.02, -0.04]), 48_000);
    assert_eq!(&*quiet.samples, &[0.0, 0.08, -0.16]);
    let loud = VoiceClip::new(Arc::from([0.95, -0.92]), 48_000);
    assert_eq!(&*loud.samples, &[0.95, -0.92]);
    let silent = VoiceClip::new(Arc::from([0.0, 0.0]), 48_000);
    assert_eq!(&*silent.samples, &[0.0, 0.0]);
}

#[test]
fn switching_to_test_feed_ignores_the_previous_camera_open_result() {
    let ctx = egui::Context::default();
    let mut media = Media::new();
    let (send, previous) = mpsc::channel();
    media.camera_loading = Some(previous);
    media.select_camera(&ctx, CameraSource::Test);
    send.send(Err("outdated device error".into())).unwrap();
    let current = media.camera_loading.take().expect("source transition");
    assert!(
        current
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .unwrap()
            .is_none()
    );
    assert!(media.camera_source == CameraSource::Test);
    assert!(media.camera_message.is_none());
}
