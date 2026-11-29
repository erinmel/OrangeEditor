use egui::{Color32, ColorImage, Sense, Ui, Vec2, pos2, vec2};
use orange_ui_controls::{
    Surface, UiTokens, audio_meter, components, continuous_slider,
    media::{CameraFrameSource, CameraPreview},
};

use super::{
    desktop_media::{self, CameraDevice, CameraStream, VideoClip},
    files::Files,
    playback::Playback,
    recording::Recording,
};
use std::{path::PathBuf, sync::mpsc};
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

#[derive(Default)]
pub(super) struct Media {
    ffmpeg: Option<PathBuf>,
    camera: CameraPreview,
    camera_source: CameraSource,
    devices: Vec<CameraDevice>,
    discover: Loading<Vec<CameraDevice>>,
    camera_stream: Option<CameraStream>,
    camera_message: Option<String>,
    last_camera_frame: Option<u32>,
    snapshot: Option<egui::TextureHandle>,
    video: Option<egui::TextureHandle>,
    video_playing: bool,
    video_clip: Option<VideoClip>,
    video_loading: Loading<VideoClip>,
    video_audio: Option<Playback>,
    video_volume: f32,
    video_muted: bool,
    video_error: Option<String>,
    video_position: f32,
    last_video_frame: Option<u32>,
    video_tick: Option<f64>,
    full_video: bool,
    recording: Option<Recording>,
    record_message: Option<String>,
    recording_player: Option<Files>,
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
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }

        self.advance_video(ctx);

        if let Some(recording) = &mut self.recording
            && recording.running()
        {
            if recording.full() || recording.faulted() || recording.input_timed_out() {
                self.record_message = Some(if recording.full() {
                    "The 30-second recording is ready to save.".into()
                } else if recording.len() == 0 {
                    "No audio arrived from the default microphone. Check its connection and microphone permissions, then retry.".into()
                } else {
                    "Input was interrupted. Captured audio is available to save.".into()
                });
                recording.stop();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
    }

    pub(super) fn recorder(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Audio recorder");
        ui.weak("Default input · Mono WAV · 30 seconds");
        components::card(ui, tokens, |ui| {
            let status = match self.recording.as_ref() {
                Some(recording) if !recording.running() => "Recording stopped",
                Some(recording) if recording.paused() => "Recording paused",
                Some(recording) if recording.waiting_for_input() => "Waiting for microphone",
                Some(_) => "Recording",
                None => "Ready to record",
            };
            ui.strong(status);
            let elapsed = self
                .recording
                .as_ref()
                .map_or(std::time::Duration::ZERO, Recording::elapsed);
            let db =
                audio_meter::amplitude_dbfs(self.recording.as_ref().map_or(0.0, Recording::peak))
                    .max(-60.0);
            ui.monospace(format!(
                "{:02}:{:02}.{:01}  {db:.1} dBFS",
                elapsed.as_secs() / 60,
                elapsed.as_secs() % 60,
                elapsed.subsec_millis() / 100
            ));
            orange_ui_controls::patterns::progress(
                ui,
                tokens,
                Some((db + 60.0) / 60.0),
                "Input level",
            );
            ui.horizontal_wrapped(|ui| {
                let retry = self
                    .recording
                    .as_ref()
                    .is_some_and(|take| !take.running() && take.len() == 0);
                if (self.recording.is_none() || retry)
                    && orange_ui_controls::button(
                        ui,
                        Surface::Card,
                        orange_ui_controls::Action::Destructive,
                        true,
                        egui::Button::new(if retry { "Retry recording" } else { "Record" }),
                    )
                    .clicked()
                {
                    match Recording::start() {
                        Ok(recording) => {
                            self.recording = Some(recording);
                            self.record_message = None;
                            ui.ctx().request_repaint();
                        }
                        Err(error) => self.record_message = Some(error),
                    }
                }
                if let Some(recording) = &mut self.recording {
                    if recording.running() {
                        if ui
                            .button(if recording.paused() {
                                "Resume"
                            } else {
                                "Pause"
                            })
                            .clicked()
                        {
                            recording.toggle_pause();
                        }
                        if ui.button("Stop").clicked() {
                            recording.stop();
                        }
                    } else {
                        if ui
                            .add_enabled(recording.len() > 0, egui::Button::new("Save WAV"))
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("WAV", &["wav"])
                                .set_file_name("recording.wav")
                                .save_file()
                        {
                            self.record_message = Some(match recording.save(&path) {
                                Ok(()) => "Recording saved.".into(),
                                Err(error) => error.to_string(),
                            });
                        }
                        if ui.button("Discard").clicked() {
                            self.recording = None;
                            self.record_message = None;
                        }
                    }
                }
            });
            if let Some(text) = &self.record_message {
                ui.label(text);
            }
        });
        if self.recording.as_ref().is_none_or(Recording::running) {
            self.recording_player = None;
        } else if let Some(recording) = &self.recording
            && recording.len() > 0
            && self.recording_player.is_none()
        {
            let (samples, rate) = recording.samples();
            let mut player = Files::default();
            player.set_recording(samples, rate);
            self.recording_player = Some(player);
        }
        if let Some(player) = &mut self.recording_player {
            ui.separator();
            player.show_player(ui, tokens);
        }
    }

    pub(super) fn new() -> Self {
        Self {
            video_volume: 0.75,
            ..Self::default()
        }
    }

    pub(super) fn camera(&mut self, ui: &mut Ui) {
        ui.heading("Camera preview");
        let source_label = match &self.camera_source {
            CameraSource::Off => "Off",
            CameraSource::Test => "Test feed",
            CameraSource::Device(device) => &device.label,
        };
        let mut source = self.camera_source.clone();
        let find = ui
            .horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("camera-source")
                    .selected_text(source_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut source, CameraSource::Off, "Off");
                        ui.selectable_value(&mut source, CameraSource::Test, "Test feed");
                        for device in &self.devices {
                            ui.selectable_value(
                                &mut source,
                                CameraSource::Device(device.clone()),
                                &device.label,
                            );
                        }
                    });
                let find = ui
                    .add_enabled(
                        self.discover.is_none(),
                        egui::Button::new(if self.devices.is_empty() {
                            "Find cameras"
                        } else {
                            "Refresh cameras"
                        }),
                    )
                    .clicked();
                ui.checkbox(&mut self.camera.mirrored, "Mirror");
                find
            })
            .inner;
        if find {
            self.discover_cameras(ui);
        }
        if source != self.camera_source {
            self.camera.clear();
            self.camera_stream = None;
            self.last_camera_frame = None;
            self.camera_message = None;
            self.camera_source = source;
            if let CameraSource::Device(device) = &self.camera_source {
                match CameraStream::start(device, ui.ctx(), self.ffmpeg.as_deref()) {
                    Ok(stream) => self.camera_stream = Some(stream),
                    Err(error) => {
                        self.camera_source = CameraSource::Off;
                        self.camera_message = Some(error);
                    }
                }
            }
        }
        if let Some(message) = &self.camera_message {
            ui.label(message);
        }
        if self
            .camera_message
            .as_ref()
            .is_some_and(|message| message.contains("FFmpeg"))
            && self.choose_ffmpeg(ui)
        {
            self.discover_cameras(ui);
        }
        let Vec2 {
            x: width,
            y: height,
        } = viewport_size(ui);
        if let Some(stream) = &mut self.camera_stream {
            self.camera.update(ui.ctx(), stream);
        } else if self.camera_source == CameraSource::Test {
            let frame = ui.input(|input| (input.time * 12.0) as u32);
            if self.last_camera_frame != Some(frame) {
                self.camera.update(ui.ctx(), &mut TestFeed { frame });
                self.last_camera_frame = Some(frame);
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(83));
        }
        ui.scope(|ui| {
            ui.set_height(height);
            if self
                .camera
                .show(ui, vec2(width, height), "Camera preview")
                .is_some()
            {
                return;
            }
            let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            ui.painter()
                .rect_filled(rect, 6, ui.visuals().extreme_bg_color);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.camera_stream.is_some() {
                    "Waiting for camera"
                } else {
                    "Camera is off"
                },
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            );
        });
        if ui
            .add_enabled(
                self.camera_source != CameraSource::Off,
                egui::Button::new("Snapshot"),
            )
            .clicked()
            && let Some(frame) = self.camera.snapshot()
        {
            self.snapshot = Some(ui.ctx().load_texture(
                "camera-snapshot",
                frame,
                egui::TextureOptions::LINEAR,
            ));
        }
        if let Some(snapshot) = &self.snapshot {
            let label = ui.button("Clear snapshot");
            preview_frame(
                ui,
                snapshot,
                vec2(width.min(192.0), 108.0),
                "Captured snapshot",
            );
            if label.clicked() {
                self.snapshot = None;
            }
        }
    }

    pub(super) fn video(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.heading("Video player");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.video_loading.is_none(),
                    egui::Button::new("Open video"),
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Video", &["mp4", "mov", "mkv", "webm", "avi"])
                    .pick_file()
            {
                self.video_error = None;
                let ffmpeg = self.ffmpeg.clone();
                self.video_loading =
                    load(ui.ctx(), move || VideoClip::load(&path, ffmpeg.as_deref()));
            }
            if self.video_clip.is_some() && ui.button("Calibration clip").clicked() {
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
        if self
            .video_error
            .as_ref()
            .is_some_and(|error| error.contains("FFmpeg"))
            && self.choose_ffmpeg(ui)
        {
            self.video_error = None;
        }
        if let Some(clip) = &self.video_clip {
            ui.weak(format!("{} · First 30 seconds", clip.label));
        } else {
            ui.weak("Generated calibration clip");
        }
        self.video_controls(ui, tokens);
    }

    pub(super) fn fullscreen_video(&mut self, ui: &mut Ui) {
        if self.full_video {
            let modal = components::modal(
                ui.ctx(),
                ui.scope_id().with("fullscreen-video"),
                UiTokens::resolve(ui.ctx()),
                |ui, tokens| {
                    ui.set_width((ui.ctx().content_rect().width() - 40.0).clamp(160.0, 1280.0));
                    self.video_controls(ui, tokens);
                },
            );
            if modal.should_close() {
                self.full_video = false;
            }
        }
    }

    fn discover_cameras(&mut self, ui: &Ui) {
        self.camera_message = Some("Looking for cameras.".into());
        let ffmpeg = self.ffmpeg.clone();
        self.discover = load(ui.ctx(), move || desktop_media::devices(ffmpeg.as_deref()));
    }

    fn choose_ffmpeg(&mut self, ui: &mut Ui) -> bool {
        if ui.button("Choose FFmpeg executable").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_title("Choose FFmpeg executable")
                .pick_file()
        {
            self.ffmpeg = Some(path);
            return true;
        }
        false
    }

    fn advance_video(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let seconds = self
            .video_clip
            .as_ref()
            .map_or(VIDEO_SECONDS, VideoClip::seconds);
        if self.video_playing {
            let previous = self.video_tick.replace(now).unwrap_or(now);
            self.video_position =
                (self.video_position + (now - previous).max(0.0) as f32).min(seconds);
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
            ctx.request_repaint_after(std::time::Duration::from_millis(42));
        }
    }

    fn video_controls(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let now = ui.input(|input| input.time);
        let seconds = self
            .video_clip
            .as_ref()
            .map_or(VIDEO_SECONDS, VideoClip::seconds);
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
        if let Some(texture) = &self.video {
            let image = preview_frame(ui, texture, viewport_size(ui), "Video frame");
            let has_audio = self
                .video_clip
                .as_ref()
                .is_some_and(|clip| !clip.audio.is_empty());
            let motion = orange_ui_controls::AnimationConfig::from_ui(ui).animate(
                ui,
                image.id.with("transport-opacity"),
                if !self.video_playing || ui.rect_contains_pointer(image.rect) {
                    1.0
                } else {
                    0.58
                },
                orange_ui_controls::Motion::Overlay,
            );
            let strip = egui::Rect::from_min_max(
                pos2(
                    image.rect.left() + 4.0,
                    (image.rect.bottom() - 33.0).max(image.rect.top()),
                ),
                image.rect.right_bottom() - vec2(4.0, 3.0),
            );
            if strip.width() >= 106.0 && strip.height() >= 24.0 {
                let mut transport = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(image.id.with("transport"))
                        .max_rect(strip)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                transport.set_clip_rect(ui.clip_rect().intersect(image.rect));
                transport.set_opacity(motion);
                transport.spacing_mut().item_spacing.x = 3.0;
                transport.painter().rect_filled(
                    strip,
                    7,
                    tokens.theme.bg_canvas().lerp_to_gamma(Color32::BLACK, 0.8),
                );
                let play = if self.video_playing { "Pause" } else { "Play" };
                if transport_icon(
                    &mut transport,
                    play,
                    if self.video_playing {
                        TransportIcon::Pause
                    } else {
                        TransportIcon::Play
                    },
                    true,
                )
                .clicked()
                {
                    self.toggle_video(now);
                }
                let muted = self.video_muted || self.video_volume == 0.0;
                let mute = if !has_audio {
                    "No audio track"
                } else if muted {
                    "Unmute"
                } else {
                    "Mute"
                };
                if transport_icon(
                    &mut transport,
                    mute,
                    TransportIcon::Volume {
                        muted: muted || !has_audio,
                    },
                    has_audio,
                )
                .clicked()
                {
                    self.video_muted = !muted;
                    if muted && self.video_volume == 0.0 {
                        self.video_volume = 0.75;
                    }
                }
                if has_audio && strip.width() >= 178.0 {
                    transport.allocate_ui_with_layout(
                        vec2((strip.width() - 90.0).min(90.0), 28.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            if continuous_slider(
                                ui,
                                Surface::Dialog,
                                &mut self.video_volume,
                                0.0..=1.0,
                            )
                            .accessible_name("Video volume")
                            .changed()
                            {
                                self.video_muted = false;
                            }
                        },
                    );
                }
                transport.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.full_video {
                        "Exit expanded view"
                    } else {
                        "Expand video"
                    };
                    if transport_icon(
                        ui,
                        label,
                        TransportIcon::Expand {
                            expanded: self.full_video,
                        },
                        true,
                    )
                    .clicked()
                    {
                        self.full_video = !self.full_video;
                    }
                });
            }
        }
        if continuous_slider(ui, Surface::Card, &mut self.video_position, 0.0..=seconds)
            .accessible_name("Video position")
            .changed()
        {
            if let Some(audio) = &self.video_audio {
                audio.seek(self.video_position / seconds);
            }
            ui.ctx().request_repaint();
        }
        let stamp = |value: f32| {
            let value = value.floor() as u32;
            format!("{:02}:{:02}", value / 60, value % 60)
        };
        ui.monospace(format!(
            "{} / {}",
            stamp(self.video_position),
            stamp(seconds)
        ));
        if let Some(audio) = &self.video_audio {
            audio.set_volume(if self.video_muted {
                0.0
            } else {
                self.video_volume
            });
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
        let seconds = self
            .video_clip
            .as_ref()
            .map_or(VIDEO_SECONDS, VideoClip::seconds);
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
                1.0,
            ) {
                Ok(audio) => self.video_audio = Some(audio),
                Err(error) => self.video_error = Some(error),
            }
        }
    }
}

#[derive(Clone, Copy)]
enum TransportIcon {
    Play,
    Pause,
    Volume { muted: bool },
    Expand { expanded: bool },
}

fn transport_icon(ui: &mut Ui, label: &str, icon: TransportIcon, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::Atom::paint(Vec2::splat(16.0), move |ui, args| {
            let center = args.rect.center();
            let ink = Color32::from_white_alpha(if enabled { 255 } else { 112 });
            let stroke = egui::Stroke::new(1.5, ink);
            let line = |a: (f32, f32), b: (f32, f32)| {
                ui.painter()
                    .line_segment([center + vec2(a.0, a.1), center + vec2(b.0, b.1)], stroke);
            };
            let polygon = |points: &[(f32, f32)]| {
                ui.painter().add(egui::Shape::convex_polygon(
                    points.iter().map(|&(x, y)| center + vec2(x, y)).collect(),
                    ink,
                    egui::Stroke::NONE,
                ));
            };
            match icon {
                TransportIcon::Play => polygon(&[(-4.0, -6.0), (6.0, 0.0), (-4.0, 6.0)]),
                TransportIcon::Pause => {
                    line((-2.5, -5.0), (-2.5, 5.0));
                    line((2.5, -5.0), (2.5, 5.0));
                }
                TransportIcon::Volume { muted } => {
                    polygon(&[
                        (-7.0, -2.0),
                        (-4.0, -2.0),
                        (0.0, -5.5),
                        (0.0, 5.5),
                        (-4.0, 2.0),
                        (-7.0, 2.0),
                    ]);
                    if muted {
                        line((3.0, -2.0), (7.0, 2.0));
                        line((7.0, -2.0), (3.0, 2.0));
                    } else {
                        line((3.0, -3.0), (5.0, 0.0));
                        line((5.0, 0.0), (3.0, 3.0));
                    }
                }
                TransportIcon::Expand { expanded } => {
                    let (edge, tail) = if expanded { (3.0, 7.0) } else { (7.0, 3.0) };
                    for x in [-1.0, 1.0] {
                        for y in [-1.0, 1.0] {
                            line((x * edge, y * edge), (x * tail, y * edge));
                            line((x * edge, y * edge), (x * edge, y * tail));
                        }
                    }
                }
            }
        }))
        .min_size(vec2(28.0, 26.0))
        .frame(false),
    )
    .accessible_name(label)
    .on_hover_text(label)
}

fn viewport_size(ui: &Ui) -> Vec2 {
    let width = ui.available_width().max(0.0);
    let height = (width * 9.0 / 16.0).min(ui.ctx().content_rect().height() * 0.66);
    pos2(width, height).to_vec2()
}

fn preview_frame(
    ui: &mut Ui,
    texture: &egui::TextureHandle,
    size: Vec2,
    label: &str,
) -> egui::Response {
    // A grid cell can have zero remaining height before the preview lays out.
    ui.scope(|ui| {
        ui.set_height(size.y);
        components::video_frame(ui, texture.into(), size, label)
    })
    .inner
}

#[test]
fn inline_video_paints_with_no_remaining_layout_height() {
    let ctx = egui::Context::default();
    let mut media = Media::default();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        ui.set_width(320.0);
        ui.set_height(0.0);
        media.video(ui, UiTokens::resolve(&ctx));
    });
    output.textures_delta.clear();
    assert!(!media.full_video);
    let texture = media.video.expect("inline video uploads its frame").id();
    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
    assert!(primitives.iter().any(|shape| {
        matches!(
            &shape.primitive,
            egui::epaint::Primitive::Mesh(mesh)
                if mesh.texture_id == texture && mesh.calc_bounds().height() > 0.0
        )
    }));
}
