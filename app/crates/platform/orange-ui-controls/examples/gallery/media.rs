use egui::{Color32, ColorImage, Sense, Ui, Vec2, pos2, vec2};
use orange_ui_controls::{
    Surface, UiTokens, audio_meter, components, continuous_slider,
    media::{CameraFrameSource, CameraPreview},
};

use super::{desktop_media::{self, CameraDevice, CameraStream, VideoClip}, files::Files, playback::Playback, recording::Recording};
use std::sync::mpsc;
type Loading<T> = Option<mpsc::Receiver<Result<T, String>>>;

fn load<T: Send + 'static>(ctx: &egui::Context, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Loading<T> {
    let (send, receive) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || { let _ = send.send(work()); ctx.request_repaint(); });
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
    camera: CameraPreview,
    camera_source: Option<usize>,
    devices: Vec<CameraDevice>,
    discover: Loading<Vec<CameraDevice>>,
    camera_stream: Option<CameraStream>,
    camera_message: Option<String>,
    last_camera_frame: u32,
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

struct TestFeed {
    source: usize,
    frame: u32,
}

impl CameraFrameSource for TestFeed {
    fn latest_frame(&mut self) -> Option<ColorImage> {
        let mut image = ColorImage::filled([192, 108], Color32::from_rgb(20, 28, 43));
        let offset = self.frame as usize * 3 % 160;
        let colors = [
            [
                Color32::from_rgb(246, 177, 96),
                Color32::from_rgb(51, 114, 120),
            ],
            [
                Color32::from_rgb(156, 188, 238),
                Color32::from_rgb(67, 88, 128),
            ],
        ][self.source];
        for y in 0..108 {
            for x in 0..192 {
                let sample = &mut image.pixels[y * 192 + x];
                if (16..176).contains(&x) && (16..92).contains(&y) {
                    *sample = colors[1];
                }
                if (offset..offset + 28).contains(&x) && (46..63).contains(&y) {
                    *sample = colors[0];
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
                    self.camera_message = devices.is_empty().then(|| "No camera devices found.".into());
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
                    if self.video_volume == 0.0 { self.video_volume = 0.75; }
                }
                Err(error) => self.video_error = Some(error),
            }
        }
        if self.camera_stream.as_ref().is_some_and(CameraStream::ended) {
            self.camera_stream = None;
            self.camera_source = None;
            self.camera.clear();
            self.camera_message = Some("Camera unavailable. Check permissions, connection, or other apps using it.".into());
        }

        if let Some(recording) = &mut self.recording
            && recording.running()
        {
            if recording.full() || recording.faulted() {
                self.record_message = Some(if recording.full() {
                    "The 30-second recording is ready to save.".into()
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
                Some(_) => "Recording",
                None => "Ready to record",
            };
            ui.strong(status);
            let elapsed = self.recording.as_ref().map_or(0, Recording::seconds);
            let db = audio_meter::amplitude_dbfs(self.recording.as_ref().map_or(0.0, Recording::peak))
                .max(-60.0);
            ui.monospace(format!(
                "{:02}:{:02}  {db:.1} dBFS",
                elapsed / 60,
                elapsed % 60
            ));
            orange_ui_controls::patterns::progress(
                ui,
                tokens,
                Some((db + 60.0) / 60.0),
                "Input level",
            );
            ui.horizontal_wrapped(|ui| {
                if self.recording.is_none() && ui.button("Record").clicked() {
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
            && recording.len() > 0 && self.recording_player.is_none()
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

    pub(super) fn camera(&mut self, ui: &mut Ui) {
        ui.heading("Camera preview");
        let source_label = match self.camera_source {
            Some(0) => "Calibration feed",
            Some(index) => self.devices.get(index - 1).map_or("Camera", |device| device.label.as_str()),
            None => "Off",
        }.to_owned();
        let before = self.camera_source;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("camera-source").selected_text(source_label).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.camera_source, None, "Off");
                ui.selectable_value(&mut self.camera_source, Some(0), "Calibration feed");
                for (index, device) in self.devices.iter().enumerate() {
                    ui.selectable_value(&mut self.camera_source, Some(index + 1), &device.label);
                }
            });
            if ui.add_enabled(self.discover.is_none(), egui::Button::new("Find cameras")).clicked() {
                self.camera_source = None;
                self.camera_message = Some("Looking for cameras…".into());
                self.discover = load(ui.ctx(), desktop_media::devices);
            }
            ui.checkbox(&mut self.camera.mirrored, "Mirror");
        });
        if before != self.camera_source {
            self.camera.clear();
            self.camera_stream = None;
            self.last_camera_frame = u32::MAX;
            if let Some(index) = self.camera_source {
                self.camera_message = None;
                if index > 0 && let Some(device) = self.devices.get(index - 1) {
                    match CameraStream::start(device, ui.ctx()) {
                        Ok(stream) => self.camera_stream = Some(stream),
                        Err(error) => { self.camera_source = None; self.camera_message = Some(error); }
                    }
                }
            }
        }
        if let Some(message) = &self.camera_message { ui.label(message); }
        let Vec2 {
            x: width,
            y: height,
        } = viewport_size(ui);
        if let Some(stream) = &mut self.camera_stream {
            self.camera.update(ui.ctx(), stream);
        } else if self.camera_source == Some(0) {
            let source = 0;
            let frame = ui.input(|input| (input.time * 12.0) as u32);
            if frame != self.last_camera_frame {
                self.camera
                    .update(ui.ctx(), &mut TestFeed { source, frame });
                self.last_camera_frame = frame;
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(83));
        }
        if self
            .camera
            .show(ui, vec2(width, height), "Camera preview")
            .is_none()
        {
            let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            ui.painter()
                .rect_filled(rect, 6, ui.visuals().extreme_bg_color);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.camera_stream.is_some() { "Waiting for camera" } else { "Camera is off" },
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            );
        }
        if ui
            .add_enabled(self.camera_source.is_some(), egui::Button::new("Snapshot"))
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
            components::video_frame(
                ui,
                snapshot.into(),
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
            if ui.add_enabled(self.video_loading.is_none(), egui::Button::new("Open video")).clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("Video", &["mp4", "mov", "mkv", "webm", "avi"]).pick_file()
            {
                self.video_error = None;
                self.video_loading = load(ui.ctx(), move || VideoClip::load(&path));
            }
            if self.video_clip.is_some() && ui.button("Calibration clip").clicked() {
                self.reset_video();
                self.video_clip = None;
            }
        });
        if self.video_loading.is_some() { ui.weak("Decoding video…"); }
        if let Some(error) = &self.video_error { ui.label(error); }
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

    fn video_controls(&mut self, ui: &mut Ui, tokens: UiTokens) {
        let now = ui.input(|input| input.time);
        let seconds = self.video_clip.as_ref().map_or(VIDEO_SECONDS, VideoClip::seconds);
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
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(42));
        }
        let fps = if self.video_clip.is_some() { desktop_media::FPS } else { FRAME_RATE };
        let frame = (self.video_position * fps) as u32;
        if self.last_video_frame != Some(frame) {
            let next = self.video_clip.as_ref().map_or_else(
                || TestFeed { source: 0, frame }.latest_frame().expect("calibration frame"),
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
            let image =
                components::video_frame(ui, texture.into(), viewport_size(ui), "Video frame");
            let center = image.rect.center();
            if !self.video_playing || ui.rect_contains_pointer(image.rect) {
                let hit = egui::Rect::from_center_size(center, Vec2::splat(38.0));
                let toggle = ui
                    .interact(hit, image.id.with("play"), Sense::click())
                    .accessible_name(if self.video_playing { "Pause" } else { "Play" });
                ui.painter()
                    .circle_filled(center, 18.0, tokens.theme.bg_canvas());
                let ink = tokens.theme.primary;
                if self.video_playing {
                    for x in [-4.0, 4.0] {
                        ui.painter().vline(
                            center.x + x,
                            center.y - 6.0..=center.y + 6.0,
                            egui::Stroke::new(2.0, ink),
                        );
                    }
                } else {
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![
                            center + vec2(-4.0, -7.0),
                            center + vec2(7.0, 0.0),
                            center + vec2(-4.0, 7.0),
                        ],
                        ink,
                        egui::Stroke::NONE,
                    ));
                }
                if toggle.clicked() {
                    self.toggle_video(now);
                }
            }
        }
        let (buffer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
        ui.painter().hline(
            buffer.x_range(),
            buffer.center().y,
            egui::Stroke::new(2.0, tokens.theme.text_muted),
        );
        if continuous_slider(ui, Surface::Card, &mut self.video_position, 0.0..=seconds)
            .accessible_name("Video position").changed()
            && let Some(audio) = &self.video_audio
        {
            audio.seek(self.video_position / seconds);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.video_playing { "Pause" } else { "Play" })
                .clicked()
            {
                self.toggle_video(now);
            }
            let stamp = |value: f32| {
                let value = value.floor() as u32;
                format!("{:02}:{:02}", value / 60, value % 60)
            };
            ui.monospace(format!("{} / {}", stamp(self.video_position), stamp(seconds))); 
            if ui
                .button(if self.full_video {
                    "Exit expanded view"
                } else {
                    "Expand video"
                })
                .clicked()
            {
                self.full_video = !self.full_video;
            }
        });
        if self.video_clip.as_ref().is_some_and(|clip| !clip.audio.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.video_muted, "Mute");
                ui.add(egui::Slider::new(&mut self.video_volume, 0.0..=1.0).text("Volume"));
                if let Some(audio) = &self.video_audio {
                    audio.set_volume(if self.video_muted { 0.0 } else { self.video_volume });
                }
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
        let seconds = self.video_clip.as_ref().map_or(VIDEO_SECONDS, VideoClip::seconds);
        if self.video_position >= seconds { self.video_position = 0.0; }
        self.video_playing = !self.video_playing;
        self.video_tick = self.video_playing.then_some(now);
        self.video_audio = None;
        if self.video_playing && let Some(clip) = &self.video_clip && !clip.audio.is_empty() {
            match Playback::start(clip.audio.clone(), desktop_media::AUDIO_RATE, self.video_position / seconds,
                if self.video_muted { 0.0 } else { self.video_volume }, 1.0) {
                Ok(audio) => self.video_audio = Some(audio),
                Err(error) => self.video_error = Some(error),
            }
        }
    }
}

fn viewport_size(ui: &Ui) -> Vec2 {
    let width = ui.available_width().max(0.0);
    let height = (width * 9.0 / 16.0).min(ui.ctx().content_rect().height() * 0.66);
    pos2(width, height).to_vec2()
}
