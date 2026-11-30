use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

use super::{
    advanced::{Glyph, icon_button},
    playback::Playback,
};
use egui::Ui;
use orange_ui_controls::{
    UiTokens, components,
    file_picker::{FolderChild, FolderContents, FolderPreview},
    navigation,
    patterns::{self, CheckState},
    waveform::{
        AudioTransport, AudioTransportEvent, AudioTransportLabels, Waveform, WaveformBand,
        waveform_bands,
    },
};

fn playback_gain(db: f32) -> f32 {
    if db <= -60.0 {
        0.0
    } else {
        10.0_f32.powf(db.min(0.0) / 20.0)
    }
}
#[cfg(test)]
#[test]
fn playback_fader_has_silence_unity_and_equal_decibel_steps() {
    assert_eq!(playback_gain(-60.0), 0.0);
    assert_eq!(playback_gain(0.0), 1.0);
    assert!((playback_gain(-20.0) - 0.1).abs() < 1e-6);
    assert!((playback_gain(-40.0) - 0.01).abs() < 1e-6);
}

struct Clip {
    name: String,
    metadata: String,
    seconds: f32,
    waveform: Vec<WaveformBand>,
    audio: Arc<[f32]>,
    rate: u32,
}

impl Clip {
    fn fixture() -> Self {
        let rate = 16_000_u32;
        let hits = [
            (0, 0.82, 78.0),
            (5600, 0.35, 190.0),
            (12_000, 0.64, 152.0),
            (20_200, 0.44, 104.0),
            (24_000, 0.79, 68.0),
            (29_500, 0.27, 230.0),
            (36_900, 0.66, 130.0),
            (47_600, 0.53, 88.0),
            (53_000, 0.40, 222.0),
        ];
        let mut frames = vec![0.0; 64_000];
        let mut noise = 314_159_u32;
        for (start, gain, pitch) in hits {
            for (index, frame) in frames[start..][..4800].iter_mut().enumerate() {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let t = index as f32 / rate as f32;
                let noise_sample = f32::from((noise >> 24) as u8) / 127.5 - 1.0;
                let decay = (-t * (14.0 + pitch * 0.04)).exp();
                let phase = t * pitch * (1.0 + 0.45 * (-17.0 * t).exp()) * std::f32::consts::TAU;
                *frame += gain * decay * (0.72 * phase.sin() + 0.28 * noise_sample);
            }
        }
        Self {
            name: "Percussion preview".into(),
            metadata: "16 kHz · 00:04 · Generated PCM".into(),
            seconds: 4.0,
            waveform: waveform_bands(&frames, 2048),
            audio: frames.into(),
            rate,
        }
    }

    fn detail_at(&self, position: f32, window_ms: u32) -> (&[f32], usize) {
        let length =
            (u64::from(self.rate) * u64::from(window_ms) / 1_000).clamp(2, 16_384) as usize;
        let length = length.min(self.audio.len());
        let center = (position.clamp(0.0, 1.0) * self.audio.len() as f32).round() as usize;
        let start = center
            .saturating_sub(length / 2)
            .min(self.audio.len() - length);
        (&self.audio[start..start + length], start)
    }

    fn read(path: &Path) -> Result<Self, String> {
        let mut file = hound::WavReader::open(path).map_err(|error| error.to_string())?;
        let spec = file.spec();
        let length = file.len();
        if length == 0 || spec.sample_rate == 0 {
            return Err("The WAV has no audio samples.".into());
        }
        let channels = usize::from(spec.channels);
        if channels == 0 || (length as usize) < channels || length as usize / channels > 16_000_000
        {
            return Err("The WAV exceeds the preview limit of 16 million frames.".into());
        }
        let frames = length as usize / channels;
        let mut audio = Vec::with_capacity(frames);
        let columns = frames.min(2048);
        let mut peaks = vec![WaveformBand::default(); columns];
        let mut sum = 0.0;
        let mut push = |index: usize, sample: f32| {
            let sample = if sample.is_finite() {
                sample.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let frame = audio.len();
            if frame >= frames {
                return;
            }
            let slot = ((frame as u64 * columns as u64) / frames as u64) as usize;
            peaks[slot].push(sample);
            sum += sample;
            if index % channels == channels - 1 {
                audio.push(sum / f32::from(spec.channels));
                sum = 0.0;
            }
        };
        match spec.sample_format {
            hound::SampleFormat::Float => {
                for (index, sample) in file.samples::<f32>().enumerate() {
                    push(index, sample.map_err(|error| error.to_string())?);
                }
            }
            hound::SampleFormat::Int => {
                let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
                for (index, sample) in file.samples::<i32>().enumerate() {
                    push(
                        index,
                        sample.map_err(|error| error.to_string())? as f32 / scale,
                    );
                }
            }
        }
        let seconds = file.duration() as f32 / spec.sample_rate as f32;
        let whole = seconds as u32;
        Ok(Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            metadata: format!(
                "{}-bit · {:.1} kHz · {:02}:{:02}",
                spec.bits_per_sample,
                spec.sample_rate as f32 / 1000.0,
                whole / 60,
                whole % 60
            ),
            seconds,
            waveform: peaks,
            audio: audio.into(),
            rate: spec.sample_rate,
        })
    }
}

pub(super) struct Files {
    clip: Option<Clip>,
    loading: Option<mpsc::Receiver<Result<Clip, String>>>,
    error: Option<String>,
    position: f32,
    sample_detail: bool,
    detail_ms: f32,
    playback_rate: f32,
    muted: bool,
    playback: Option<Playback>,
    volume: f32,
    checked: [bool; 3],
    folder: PathBuf,
    picker_kind: orange_ui_controls::file_picker::SelectionKind,
    picker_presentation: orange_ui_controls::file_picker::Presentation,
    picker_wav_only: bool,
    selected_paths: Vec<PathBuf>,
    picker_directories: PickerDirectories,
    browsed_folder: bool,
    folders: HashMap<PathBuf, Option<Arc<[FolderEntry]>>>,
    pending_folder: Option<(PathBuf, DirectoryReply)>,
    file_filter: String,
}

type DirectoryReply = mpsc::Receiver<Option<Arc<[FolderEntry]>>>;
struct FolderEntry {
    path: PathBuf,
    name: String,
    directory: bool,
}

#[derive(Default)]
struct PickerDirectories {
    loaded: HashMap<PathBuf, FolderContents>,
    pending: Option<(PathBuf, mpsc::Receiver<FolderContents>)>,
}

impl PickerDirectories {
    fn children(&mut self, ui: &Ui, path: &Path) -> FolderContents {
        if let Some(contents) = self.loaded.get(path) {
            return contents.clone();
        }
        if self.pending.is_none() {
            let (tx, rx) = mpsc::sync_channel(1);
            self.pending = Some((path.to_path_buf(), rx));
            let path = path.to_path_buf();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let _ = tx.send(picker_folder_contents(&path));
                ctx.request_repaint();
            });
        }
        FolderContents::Loading
    }

    fn retain_selection(&mut self, selected: &[PathBuf]) {
        let retained = |path: &Path| selected.iter().any(|root| path.starts_with(root));
        self.loaded.retain(|path, _| retained(path));
        if let Some((path, reply)) = &self.pending {
            let contents = match reply.try_recv() {
                Ok(contents) => contents,
                Err(mpsc::TryRecvError::Disconnected) => FolderContents::Unavailable,
                Err(mpsc::TryRecvError::Empty) => return,
            };
            if retained(path) {
                self.loaded.insert(path.clone(), contents);
            }
            self.pending = None;
        }
    }
}

fn picker_folder_contents(path: &Path) -> FolderContents {
    const LIMIT: usize = 256;
    let Ok(entries) = path.read_dir() else {
        return FolderContents::Unavailable;
    };
    let mut entries = entries.take(LIMIT + 1);
    let mut children: Vec<_> = entries
        .by_ref()
        .take(LIMIT)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            (kind.is_dir() || kind.is_file()).then(|| FolderChild {
                path: entry.path(),
                folder: kind.is_dir(),
            })
        })
        .collect();
    children.sort_by(|a, b| b.folder.cmp(&a.folder).then(a.path.cmp(&b.path)));
    FolderContents::Ready {
        children: children.into(),
        truncated: entries.next().is_some(),
    }
}

impl Default for Files {
    fn default() -> Self {
        Self {
            clip: Some(Clip::fixture()),
            loading: None,
            error: None,
            position: 0.0,
            sample_detail: true,
            detail_ms: 12.0,
            playback_rate: 1.0,
            muted: false,
            playback: None,
            volume: -2.0,
            checked: [true, false, false],
            picker_kind: orange_ui_controls::file_picker::SelectionKind::MultiFile,
            picker_presentation: orange_ui_controls::file_picker::Presentation::DropZone,
            picker_wav_only: false,
            selected_paths: Vec::new(),
            picker_directories: PickerDirectories::default(),
            folder: PathBuf::from("Projects/Audio/Session 01"),
            browsed_folder: false,
            folders: HashMap::new(),
            pending_folder: None,
            file_filter: String::new(),
        }
    }
}

impl Files {
    pub(super) fn seek_to(&mut self, seconds: f32) {
        if let Some(clip) = &self.clip {
            self.position = (seconds / clip.seconds).clamp(0.0, 1.0);
            if let Some(playback) = &self.playback {
                playback.seek(self.position);
            }
        }
    }

    fn load(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.loading.is_some() {
            return;
        }
        let ctx = ctx.clone();
        let (sender, receiver) = mpsc::channel();
        self.loading = Some(receiver);
        self.error = None;
        std::thread::spawn(move || {
            let result = Clip::read(&path);
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    }

    fn update(&mut self) {
        let Some(receiver) = &self.loading else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => {
                self.loading = None;
                match result {
                    Ok(clip) => {
                        self.clip = Some(clip);
                        self.position = 0.0;
                        self.playback = None;
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.loading = None;
                self.error = Some("The audio preview worker stopped.".into());
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, tokens: UiTokens) {
        self.update();
        ui.heading("Audio files and folders");
        let dropzone = components::card(ui, tokens, |ui| {
            ui.set_min_width(ui.available_width());
            ui.strong("Drop a local WAV here");
            if self.loading.is_some() {
                patterns::progress(ui, tokens, None, "Loading WAV");
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button((Glyph::Browse.atom(), "Browse / Replace"))
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("WAV", &["wav"])
                        .pick_file()
                {
                    self.load(ui.ctx(), path);
                }
                if super::action(ui, "Clear").clicked() {
                    self.loading = None;
                    self.clear_player();
                }
            });
        })
        .response;
        if ui.rect_contains_pointer(dropzone.rect)
            && let Some(path) = ui.input(|input| {
                input
                    .raw
                    .dropped_files
                    .iter()
                    .map(|file| file.path())
                    .find(|path| !path.as_os_str().is_empty())
                    .map(Path::to_path_buf)
            })
        {
            self.load(ui.ctx(), path);
        }

        self.show_player(ui, tokens);
    }

    pub(super) fn clear_player(&mut self) {
        self.clip = None;
        self.playback = None;
        self.position = 0.0;
        self.error = None;
    }

    pub(super) fn show_player(&mut self, ui: &mut Ui, tokens: UiTokens) {
        if let Some(clip) = &self.clip {
            ui.strong(&clip.name);
            ui.weak(&clip.metadata);
            if let Some(playback) = &self.playback {
                self.position = playback.position();
                if playback.fault() {
                    self.error = Some("The audio output was interrupted.".into());
                    self.playback = None;
                } else if self.position >= 1.0 {
                    self.playback = None;
                }
            }
            let event = AudioTransport {
                waveform: Waveform::Bands(&clip.waveform),
                position: self.position * clip.seconds,
                duration: clip.seconds,
                playing: self.playback.is_some(),
            }
            .show(
                ui,
                tokens,
                AudioTransportLabels {
                    play: "Play",
                    pause: "Pause",
                    stop: "Stop",
                    seek: "Playback position",
                    seek_hint: "Click or drag to seek. Use Left/Right or Home/End when focused.",
                },
            );
            match event {
                Some(AudioTransportEvent::Play) => {
                    if self.position >= 1.0 {
                        self.position = 0.0;
                    }
                    match Playback::start(
                        clip.audio.clone(),
                        clip.rate,
                        self.position,
                        if self.muted {
                            0.0
                        } else {
                            playback_gain(self.volume)
                        },
                        self.playback_rate,
                    ) {
                        Ok(playback) => {
                            self.playback = Some(playback);
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Some(AudioTransportEvent::Pause) => self.playback = None,
                Some(AudioTransportEvent::Stop) => {
                    self.playback = None;
                    self.position = 0.0;
                }
                Some(AudioTransportEvent::Seek(seconds)) => {
                    self.position = (seconds / clip.seconds).clamp(0.0, 1.0);
                    if let Some(playback) = &self.playback {
                        playback.seek(self.position);
                    }
                }
                None => {}
            }
            if self.playback.is_some() {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            if self.sample_detail {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "the slider bounds the detail window to 2 through 200 milliseconds"
                )]
                let detail_ms = self.detail_ms.round() as u32;
                let (samples, start) = clip.detail_at(self.position, detail_ms);
                let millis = start as f32 * 1000.0 / clip.rate as f32;
                ui.weak(format!(
                    "Sample detail · {millis:.1} ms · {} samples",
                    samples.len()
                ));
                super::audio::waveform(ui, tokens, Waveform::Samples(samples));
            }
            ui.horizontal_wrapped(|ui| {
                for (label, offset) in [("-5 s", -5.0), ("+5 s", 5.0)] {
                    if super::action(ui, label).clicked() {
                        self.position = (self.position + offset / clip.seconds).clamp(0.0, 1.0);
                        if let Some(playback) = &self.playback {
                            playback.seek(self.position);
                        }
                    }
                }
                super::check(ui, &mut self.sample_detail, "Sample detail");
                let before = self.playback_rate;
                let speeds =
                    [0.5, 0.75, 1.0, 1.25, 1.5, 2.0].map(|speed| (speed, format!("{speed:.2}x")));
                let options: Vec<_> = speeds
                    .iter()
                    .map(|(speed, label)| (*speed, label.as_str()))
                    .collect();
                let current = format!("{:.2}x", self.playback_rate);
                orange_ui_controls::select(
                    ui,
                    orange_ui_controls::Surface::Card,
                    egui::Id::unique("playback-rate"),
                    &mut self.playback_rate,
                    &current,
                    &options,
                )
                .accessible_name("Playback speed");
                if self.playback_rate != before
                    && let Some(playback) = &self.playback
                {
                    playback.set_rate(self.playback_rate);
                }
            });
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width().min(280.0));
                if self.sample_detail {
                    let label = ui.label(format!("Detail window · {:.0} ms", self.detail_ms));
                    orange_ui_controls::logarithmic_slider(
                        ui,
                        orange_ui_controls::Surface::Card,
                        &mut self.detail_ms,
                        2.0..=200.0,
                    )
                    .labelled_by(label.id);
                }
                let (mute_changed, volume_changed) = ui
                    .horizontal_wrapped(|ui| {
                        let mute_text = if self.muted { "Unmute" } else { "Mute" };
                        let mute_changed = orange_ui_controls::button(
                            ui,
                            orange_ui_controls::Surface::Card,
                            orange_ui_controls::Action::Secondary,
                            true,
                            egui::Button::new(mute_text),
                        )
                        .clicked();
                        if mute_changed {
                            self.muted = !self.muted;
                        }
                        let value = if self.volume <= -60.0 || self.muted {
                            "Muted".to_owned()
                        } else {
                            format!("{:.1} dB", self.volume)
                        };
                        let label = ui.monospace(value);
                        let width = ui.available_width().clamp(1.0, 144.0);
                        let volume_changed = ui
                            .allocate_ui_with_layout(
                                egui::vec2(width, ui.spacing().interact_size.y),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    orange_ui_controls::continuous_slider(
                                        ui,
                                        orange_ui_controls::Surface::Card,
                                        &mut self.volume,
                                        -60.0..=0.0,
                                    )
                                    .accessible_name("Playback volume")
                                    .labelled_by(label.id)
                                    .changed()
                                },
                            )
                            .inner;
                        (mute_changed, volume_changed)
                    })
                    .inner;
                if (mute_changed || volume_changed)
                    && let Some(playback) = &self.playback
                {
                    playback.set_volume(if self.muted {
                        0.0
                    } else {
                        playback_gain(self.volume)
                    });
                }
            });
        } else {
            patterns::empty_state(
                ui,
                tokens,
                "No audio loaded",
                "Drop a WAV to preview its waveform.",
            );
        }
        if let Some(error) = &self.error {
            ui.colored_label(tokens.theme.danger, error);
        }
    }

    pub(super) fn picker(&mut self, ui: &mut Ui, tokens: UiTokens) {
        use orange_ui_controls::file_picker::{
            FilePicker, FilePickerLabels, Presentation, SelectionKind,
        };
        ui.heading("File and folder selection");
        const KINDS: [(SelectionKind, &str); 5] = [
            (SelectionKind::SingleFile, "Single file"),
            (SelectionKind::SingleFolder, "Single folder"),
            (SelectionKind::MultiFile, "Multiple files"),
            (SelectionKind::MultiFolder, "Multiple folders"),
            (SelectionKind::MixedFilesAndFolders, "Files and folders"),
        ];
        const PRESENTATIONS: [(Presentation, &str); 3] = [
            (Presentation::DropZone, "Drop zone"),
            (Presentation::PathBar, "Path bar"),
            (Presentation::CompactButton, "Compact button"),
        ];
        let kind = KINDS
            .iter()
            .find(|(kind, _)| *kind == self.picker_kind)
            .map_or("", |(_, label)| *label);
        let presentation = PRESENTATIONS
            .iter()
            .find(|(presentation, _)| *presentation == self.picker_presentation)
            .map_or("", |(_, label)| *label);
        let selection_label = ui.label("Accept");
        if orange_ui_controls::select(
            ui,
            orange_ui_controls::Surface::Card,
            ui.scope_id().with("selection-kind"),
            &mut self.picker_kind,
            kind,
            &KINDS,
        )
        .labelled_by(selection_label.id)
        .changed()
        {
            self.selected_paths.clear();
        }
        let can_filter = matches!(
            self.picker_kind,
            SelectionKind::SingleFile | SelectionKind::MultiFile
        );
        if can_filter && super::check(ui, &mut self.picker_wav_only, "WAV files only").changed() {
            self.selected_paths.clear();
        }
        let wav_only = can_filter && self.picker_wav_only;
        let presentation_label = ui.label("Presentation");
        orange_ui_controls::select(
            ui,
            orange_ui_controls::Surface::Card,
            ui.scope_id().with("picker-presentation"),
            &mut self.picker_presentation,
            presentation,
            &PRESENTATIONS,
        )
        .labelled_by(presentation_label.id);
        let (browse, drop_prompt) = match self.picker_kind {
            SelectionKind::SingleFile if wav_only => ("Choose WAV file", "Drop one WAV file here"),
            SelectionKind::MultiFile if wav_only => ("Add WAV files", "Drop WAV files here"),
            SelectionKind::SingleFile => ("Choose file", "Drop one file here"),
            SelectionKind::SingleFolder => ("Choose folder", "Drop one folder here"),
            SelectionKind::MultiFile => ("Add files", "Drop files here"),
            SelectionKind::MultiFolder => ("Add folders", "Drop folders here"),
            SelectionKind::MixedFilesAndFolders => ("Add files", "Drop files or folders here"),
        };
        let labels = FilePickerLabels {
            empty: "No selection",
            browse,
            copy: "Copy path",
            reveal: "Reveal folder",
            drop_prompt,
            clear: "Clear all",
            remove: "Remove",
        };
        self.picker_directories
            .retain_selection(&self.selected_paths);
        ui.push_id(self.picker_presentation as u8, |ui| {
            let mut children = |ui: &Ui, path: &Path| self.picker_directories.children(ui, path);
            FilePicker {
                selection_kind: self.picker_kind,
                presentation: self.picker_presentation,
                ..Default::default()
            }
            .show_with_folder_preview(
                ui,
                tokens,
                &mut self.selected_paths,
                labels,
                |kind| {
                    let mut dialog = rfd::FileDialog::new();
                    if wav_only {
                        dialog = dialog.add_filter("WAV", &["wav"]);
                    }
                    match kind {
                        SelectionKind::SingleFile => dialog.pick_file().map(|path| vec![path]),
                        SelectionKind::SingleFolder => dialog.pick_folder().map(|path| vec![path]),
                        SelectionKind::MultiFile => dialog.pick_files(),
                        SelectionKind::MultiFolder => dialog.pick_folders(),
                        SelectionKind::MixedFilesAndFolders => dialog.pick_files(),
                    }
                },
                |path| classify_picker_path(path, wav_only),
                reveal_folder,
                Some(FolderPreview {
                    empty: "Empty folder",
                    loading: "Loading folder…",
                    unavailable: "Folder unavailable",
                    truncated: "Preview limited to the first 256 entries",
                    children: &mut children,
                }),
            );
        });
        if self.picker_kind == SelectionKind::MixedFilesAndFolders
            && orange_ui_controls::button(
                ui,
                orange_ui_controls::Surface::Card,
                orange_ui_controls::Action::Secondary,
                true,
                egui::Button::new((Glyph::Browse.atom(), "Add folders")),
            )
            .clicked()
            && let Some(folders) = rfd::FileDialog::new().pick_folders()
        {
            for path in folders {
                if !self.selected_paths.contains(&path) {
                    self.selected_paths.push(path);
                }
            }
        }
    }

    pub(super) fn folder(&mut self, ui: &mut Ui, tokens: UiTokens) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Project folder");
            if super::action(ui, (Glyph::Browse.atom(), "Browse folder")).clicked()
                && let Some(path) = rfd::FileDialog::new().pick_folder()
            {
                self.folder = path;
                self.browsed_folder = true;
                self.folders.clear();
                self.pending_folder = None;
            }
            if self.browsed_folder && super::action(ui, "Refresh tree").clicked() {
                self.folders.clear();
                self.pending_folder = None;
            }
        });
        let paths: Vec<_> = self
            .folder
            .ancestors()
            .take_while(|path| !path.as_os_str().is_empty())
            .collect();
        let names: Vec<_> = paths
            .iter()
            .rev()
            .map(|path| {
                path.file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy()
            })
            .collect();
        let labels = names.iter().map(|name| name.as_ref()).collect::<Vec<_>>();
        if let Some(index) = navigation::breadcrumbs(ui, &labels) {
            self.folder = paths[paths.len() - 1 - index].to_path_buf();
        }
        if self.browsed_folder {
            super::advanced::search_field(
                ui,
                "tree-filter",
                &mut self.file_filter,
                "Filter files in expanded folders",
                ui.available_width(),
            );
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    let folder = self.folder.clone();
                    self.path_tree(ui, &folder);
                });
        } else {
            orange_ui_controls::tree::branch(
                ui,
                orange_ui_controls::Surface::Card,
                "session-01",
                "Session 01",
                true,
                false,
                orange_ui_controls::TreeStyle::default(),
                |ui| {
                    let count = self.checked.iter().filter(|&&checked| checked).count();
                    let mut state = match count {
                        0 => CheckState::Off,
                        3 => CheckState::On,
                        _ => CheckState::Mixed,
                    };
                    if patterns::tri_checkbox(ui, tokens, "Select all", &mut state).changed() {
                        self.checked.fill(state == CheckState::On);
                    }
                    for (index, name) in ["rehearsal.wav", "voice.wav", "room.wav"]
                        .into_iter()
                        .enumerate()
                    {
                        self.fixture_file(ui, index, name);
                    }
                },
            );
        }
    }

    fn fixture_file(&mut self, ui: &mut Ui, index: usize, name: &str) {
        ui.horizontal(|ui| {
            let glyph = super::advanced::icon(ui, Glyph::Wave);
            glyph.on_hover_text("WAV audio");
            super::check(ui, &mut self.checked[index], name);
            if icon_button(ui, Glyph::Play, &format!("Preview {name}")).clicked() {
                let mut clip = Clip::fixture();
                clip.name = name.into();
                self.clip = Some(clip);
                self.position = 0.0;
                self.playback = None;
            }
        });
    }

    fn path_tree(&mut self, ui: &mut Ui, directory: &Path) {
        if let Some((path, receiver)) = &self.pending_folder {
            match receiver.try_recv() {
                Ok(result) => {
                    self.folders.insert(path.clone(), result);
                    self.pending_folder = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.folders.insert(path.clone(), None);
                    self.pending_folder = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        use orange_ui_controls::tree::{TreeEvent, TreeView};

        let root = folder_node(
            &self.folders,
            &self.file_filter,
            directory,
            "Project folder",
            0,
        )
        .default_open(true);
        let tree = TreeView {
            surface: orange_ui_controls::Surface::Card,
            default_open: false,
            ..TreeView::new("project-folder")
        };
        let mut preview = None;
        let response = tree.show_with(ui, &[root], None, "", &Default::default(), |ui, row| {
            let Some(path) = row.node.key else {
                return ui.weak(row.node.label);
            };
            ui.horizontal(|ui| {
                super::advanced::icon(ui, Glyph::Wave);
                let play_width = ui.spacing().interact_size.y + ui.spacing().item_spacing.x;
                let check_width = (ui.available_width() - play_width).max(0.0);
                let id = ui.make_persistent_id(path);
                let mut selected = ui.data(|data| data.get_temp(id)).unwrap_or(false);
                let response = ui
                    .allocate_ui(egui::vec2(check_width, row.height), |ui| {
                        ui.set_width(check_width);
                        let name = row.node.label;
                        let label = format!("{} {name}", if selected { "☑" } else { "☐" });
                        let response = orange_ui_controls::tree::label_leaf(
                            ui,
                            row.surface,
                            row.height,
                            &label,
                            selected,
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::CheckBox,
                                response.enabled(),
                                selected,
                                name,
                            )
                        });
                        if response.clicked() {
                            selected = !selected;
                            ui.data_mut(|data| data.insert_temp(id, selected));
                        }
                        response
                    })
                    .inner;
                if icon_button(ui, Glyph::Play, "Load audio preview").clicked() {
                    preview = Some(path.to_path_buf());
                }
                response
            })
            .inner
        });
        let request = response.events.into_iter().find_map(|event| match event {
            TreeEvent::LoadChildren(path) => path.map(Path::to_path_buf),
            _ => None,
        });
        if let Some(path) = preview {
            self.load(ui.ctx(), path);
        }
        if self.pending_folder.is_none()
            && let Some(path) = request
        {
            let (tx, rx) = mpsc::sync_channel(1);
            self.pending_folder = Some((path.clone(), rx));
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let result = read_folder(&path);
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
    }
}

fn classify_picker_path(path: &Path, wav_only: bool) -> Option<bool> {
    let entry = path.metadata().ok()?;
    if entry.is_dir() {
        Some(true)
    } else {
        (entry.is_file()
            && (!wav_only
                || path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))))
        .then_some(false)
    }
}

fn folder_node<'a>(
    folders: &'a HashMap<PathBuf, Option<Arc<[FolderEntry]>>>,
    filter: &str,
    directory: &'a Path,
    name: &'a str,
    depth: usize,
) -> orange_ui_controls::tree::TreeNode<'a, Option<&'a Path>> {
    use orange_ui_controls::tree::TreeNode;
    let Some(cached) = folders.get(directory) else {
        let mut branch = TreeNode::lazy(Some(directory), name);
        branch
            .children
            .push(TreeNode::leaf(None, "Loading folder."));
        return branch;
    };
    let children = if let Some(entries) = cached {
        let children: Vec<_> = entries
            .iter()
            .filter_map(|entry| {
                if entry.directory && depth < 6 {
                    Some(folder_node(
                        folders,
                        filter,
                        &entry.path,
                        &entry.name,
                        depth + 1,
                    ))
                } else if !entry.directory && entry.name.contains(filter) {
                    Some(TreeNode::leaf(Some(entry.path.as_path()), &entry.name))
                } else {
                    None
                }
            })
            .collect();
        if children.is_empty() {
            vec![TreeNode::leaf(None, "No matching files")]
        } else {
            children
        }
    } else {
        vec![TreeNode::leaf(None, "Folder unavailable")]
    };
    TreeNode::branch(Some(directory), name, children)
}

fn read_folder(directory: &Path) -> Option<Arc<[FolderEntry]>> {
    let entries = directory.read_dir().ok()?;
    let mut folders: Vec<_> = entries
        .take(512)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            let path = entry.path();
            let wav = kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
            (kind.is_dir() || wav).then(|| FolderEntry {
                path,
                name: entry.file_name().to_string_lossy().into_owned(),
                directory: kind.is_dir(),
            })
        })
        .collect();
    folders.sort_by(|a, b| b.directory.cmp(&a.directory).then(a.name.cmp(&b.name)));
    Some(folders.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_stereo_wav_keeps_silence_and_transient_aligned_with_seek() {
        let path = std::env::temp_dir().join(format!(
            "orange-gallery-transient-{}.wav",
            std::process::id()
        ));
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 8_192,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let frames = 65_536;
        let hit = frames * 3 / 4;
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for frame in 0..frames {
            let [left, right] = if frame == hit {
                [16_384_i16, -8_192]
            } else {
                [0, 0]
            };
            writer.write_sample(left).unwrap();
            writer.write_sample(right).unwrap();
        }
        writer.finalize().unwrap();
        let loaded = Clip::read(&path);
        std::fs::remove_file(&path).unwrap();
        let clip = loaded.unwrap();
        let slot = hit * clip.waveform.len() / frames;
        assert_eq!(clip.waveform[slot - 1].peak().min, 0.0);
        assert_eq!(clip.waveform[slot - 1].peak().max, 0.0);
        assert_eq!(clip.waveform[slot].peak().min, -0.25);
        assert_eq!(clip.waveform[slot].peak().max, 0.5);
        assert!((clip.seconds - 8.0).abs() < f32::EPSILON);
        let (detail, start) = clip.detail_at(0.75, 10);
        assert_eq!(start + detail.len() / 2, hit);
        assert_eq!(detail[hit - start], 0.125);
        assert_eq!(detail[hit - start - 1], 0.0);
    }

    #[test]
    fn loaded_stereo_wav_provides_preview_peaks_and_mono_playback_frames() {
        let path =
            std::env::temp_dir().join(format!("orange-gallery-preview-{}.wav", std::process::id()));
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..480 {
            writer.write_sample(16_384_i16).unwrap();
            writer.write_sample(-8192_i16).unwrap();
        }
        writer.finalize().unwrap();
        assert_eq!(classify_picker_path(&path, true), Some(false));
        let loaded = Clip::read(&path);
        std::fs::remove_file(&path).unwrap();
        let clip = loaded.unwrap();
        assert!((clip.seconds - 0.01).abs() < f32::EPSILON);
        assert!(
            clip.waveform
                .iter()
                .all(|peak| peak.peak().min == -0.25 && peak.peak().max == 0.5)
        );
        assert_eq!(clip.rate, 48_000);
        assert_eq!(clip.audio.len(), 480);
        assert!(clip.audio.iter().all(|&sample| sample == 0.125));
        let (detail, start) = clip.detail_at(1.0, 2);
        assert_eq!(start, 384);
        assert_eq!(detail, &clip.audio[384..]);
        assert_eq!(clip.detail_at(0.0, 200).0.len(), 480);
    }

    #[test]
    fn file_filter_keeps_folders_and_rejects_other_extensions() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let other = source.join("file_picker.rs");
        assert_eq!(classify_picker_path(&source, true), Some(true));
        assert_eq!(classify_picker_path(&other, false), Some(false));
        assert_eq!(classify_picker_path(&other, true), None);
        let FolderContents::Ready {
            children,
            truncated,
        } = picker_folder_contents(&source)
        else {
            panic!("expected directory preview");
        };
        assert!(!truncated);
        assert!(
            children
                .iter()
                .any(|entry| entry.path == other && !entry.folder)
        );
    }

    #[cfg(windows)]
    #[test]
    fn native_drop_positions_use_scaled_client_coordinates() {
        let bounds = egui::Rect::from_min_size(egui::pos2(-300.0, 100.0), egui::vec2(400.0, 250.0));
        assert!(matches!(
            native_drop_pointer_event(bounds, 2.0, -440, 320),
            egui::Event::PointerMoved(client) if client == egui::pos2(80.0, 60.0)
        ));
        assert!(matches!(
            native_drop_pointer_event(bounds, 2.0, -440, 180),
            egui::Event::PointerGone
        ));
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub(super) fn update_native_drop_pointer(ctx: &egui::Context, input: &mut egui::RawInput) {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

    if input.hovered_files.is_empty() && input.dropped_files.is_empty() {
        return;
    }
    let viewport = input.viewport();
    let (Some(bounds), Some(native_scale)) =
        (viewport.inner_rect, viewport.native_pixels_per_point)
    else {
        return;
    };

    // Winit's Windows file drag events carry paths but do not update the cursor.
    let mut cursor = POINT { x: 0, y: 0 };
    // SAFETY: GetCursorPos writes to a valid, initialized POINT.
    let event = if unsafe { GetCursorPos(&mut cursor) } != 0 {
        native_drop_pointer_event(bounds, native_scale * ctx.zoom_factor(), cursor.x, cursor.y)
    } else {
        egui::Event::PointerGone
    };
    input.events.push(event);
    if !input.hovered_files.is_empty() {
        ctx.request_repaint_after(Duration::from_millis(32));
    }
}

#[cfg(windows)]
fn native_drop_pointer_event(bounds: egui::Rect, scale: f32, x: i32, y: i32) -> egui::Event {
    let screen = egui::pos2(x as f32 / scale, y as f32 / scale);
    if bounds.contains(screen) {
        egui::Event::PointerMoved(screen - bounds.min.to_vec2())
    } else {
        egui::Event::PointerGone
    }
}

fn reveal_folder(path: &Path) {
    let folder = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    let Some(folder) = folder.filter(|path| path.is_absolute()) else {
        return;
    };
    let command = if cfg!(target_os = "windows") {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(command).arg(folder).spawn();
}
