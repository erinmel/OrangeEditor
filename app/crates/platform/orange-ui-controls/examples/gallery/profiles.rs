use std::{
    io::{Cursor, Read as _},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use egui::{TextureHandle, Ui};
use orange_ui_controls::{
    ButtonTone, Surface, UiTokens,
    avatar::{self, Avatar, AvatarShape, Persona, Presence, PresenceKind},
    overlay,
    photo_crop::{Aspect, Labels},
};

const PEOPLE: [(&str, &str, &str, PresenceKind, &str); 7] = [
    (
        "Ari Chen",
        "AC",
        "Personal workspace",
        PresenceKind::Available,
        "Available",
    ),
    (
        "Mina Flores",
        "MF",
        "Studio workspace",
        PresenceKind::Away,
        "Away",
    ),
    (
        "Noor Patel",
        "NP",
        "Sound design",
        PresenceKind::Busy,
        "Busy",
    ),
    (
        "Sam Rivera",
        "SR",
        "Editing",
        PresenceKind::Offline,
        "Offline",
    ),
    (
        "Rin Sato",
        "RS",
        "Review",
        PresenceKind::Available,
        "Available",
    ),
    (
        "Jules Martin",
        "JM",
        "Production",
        PresenceKind::Away,
        "Away",
    ),
    (
        "Kim Park",
        "KP",
        "Mixing",
        PresenceKind::Available,
        "Available",
    ),
];

#[derive(Clone)]
struct PhotoEdit {
    profile: Option<usize>,
    original: std::sync::Arc<egui::ColorImage>,
    texture: TextureHandle,
    crop: orange_ui_controls::photo_crop::PhotoCrop,
}

impl PhotoEdit {
    fn show_crop(&mut self, ui: &mut Ui, tokens: UiTokens, id: egui::Id) {
        if self.profile.is_none() {
            let options = [
                (Aspect::Free, "Free"),
                (Aspect::Square, "1:1"),
                (Aspect::fixed(16, 9).unwrap(), "16:9"),
                (Aspect::fixed(3, 1).unwrap(), "3:1"),
            ];
            let mut aspect = self.crop.aspect();
            let caption = options
                .iter()
                .find(|(value, _)| *value == aspect)
                .map_or("Aspect ratio", |(_, label)| *label);
            orange_ui_controls::select(
                ui,
                Surface::Dialog,
                id.with("crop-aspect"),
                &mut aspect,
                caption,
                &options,
            )
            .accessible_name("Aspect ratio");
            self.crop.set_aspect(aspect);
        }
        self.crop.show_with_tools(
            ui,
            tokens,
            (&self.texture).into(),
            Labels {
                preview: "Photo crop position",
                rotate: "Rotate clockwise",
                zoom: "Zoom",
                reset: "Reset crop",
            },
            Some("Rotate counterclockwise"),
            Some("Resize crop frame"),
        );
        if self.profile.is_some() {
            ui.horizontal_wrapped(|ui| {
                self.crop
                    .show_circle_preview(ui, (&self.texture).into(), 48.0, "Avatar preview");
                ui.label("Avatar preview");
            });
        }
    }
}

type PhotoResult = Result<Arc<egui::ColorImage>, ()>;

#[derive(Clone)]
struct PhotoImport {
    profile: Option<usize>,
    result: Arc<OnceLock<PhotoResult>>,
}

impl PhotoImport {
    fn start(ctx: &egui::Context, profile: Option<usize>, path: PathBuf) -> Option<Self> {
        let result = Arc::new(OnceLock::new());
        let reply = Arc::downgrade(&result);
        let ctx = ctx.clone();
        let viewport = ctx.viewport_id();
        std::thread::Builder::new()
            .name("orange-photo-import".into())
            .spawn(move || {
                let photo = load_photo(&path).map(Arc::new).map_err(|_| ());
                if let Some(reply) = reply.upgrade() {
                    let _ = reply.set(photo);
                    ctx.request_repaint_of(viewport);
                }
            })
            .ok()?;
        Some(Self { profile, result })
    }
}

#[derive(Clone, Default)]
struct Profiles {
    active: usize,
    photos: [Option<TextureHandle>; 2],
    banner: Option<TextureHandle>,
    error: bool,
    menu_open: bool,
    photo_import: Option<PhotoImport>,
    photo_edit: Option<PhotoEdit>,
}

pub(super) fn show(ui: &mut Ui, tokens: UiTokens) {
    let id = ui.scope_id().with("profiles");
    let mut state = ui
        .data(|data| data.get_temp::<Profiles>(id))
        .unwrap_or_default();
    state.finish_import(ui.ctx());
    let people = PEOPLE.map(|(name, initials, detail, kind, label)| Persona {
        avatar: Avatar {
            presence: Some(Presence { kind, label }),
            ..Avatar::new(name, initials)
        },
        detail: Some(detail),
    });
    let active = state.active;
    let mut person = people[active];
    person.avatar.image = state.photos[active].as_ref().map(Into::into);

    ui.heading("Profile and presence");
    ui.horizontal(|ui| {
        let mut opened = false;
        let menu = avatar::profile_menu(ui, tokens, person.avatar, "Switch profile", |ui| {
            ui.set_width(ui.available_width().min(250.0));
            opened = !ui.is_sizing_pass();
            for (index, mut profile) in people[..2].iter().copied().enumerate() {
                profile.avatar.image = state.photos[index].as_ref().map(Into::into);
                let row = profile.selectable(ui, tokens, active == index);
                if opened && !state.menu_open && active == index {
                    row.request_focus();
                }
                if row.clicked() {
                    overlay::close(ui, overlay::MenuCloseBehavior::CloseSelf);
                    return Some(index);
                }
            }
            None
        });
        if let Some(index) = menu.inner.flatten() {
            state.active = index;
            state.error = false;
            opened = false;
            menu.response.request_focus();
        }
        state.menu_open = opened;
        ui.label("Switch profile");
    });
    person.show(ui, tokens);
    ui.horizontal_wrapped(|ui| {
        let (profile, banner) = ui
            .add_enabled_ui(state.photo_import.is_none(), |ui| {
                let profile = super::action(ui, "Choose profile photo").clicked();
                let banner = super::action(ui, "Choose banner photo").clicked();
                (profile, banner)
            })
            .inner;
        if (profile || banner)
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Photo", &["png", "jpg", "jpeg"])
                .pick_file()
        {
            state.photo_import = PhotoImport::start(ui.ctx(), profile.then_some(active), path);
            state.error = state.photo_import.is_none();
        }
        if state.photos[active].is_some() && super::action(ui, "Remove photo").clicked() {
            state.photos[active] = None;
            state.error = false;
        }
    });
    if state.photo_import.is_some() {
        ui.label("Loading photo…");
    }
    if let Some(banner) = &state.banner {
        ui.add(
            egui::Image::new(banner)
                .max_width(ui.available_width().min(360.0))
                .max_height(150.0),
        );
    }
    if let Some(mut edit) = state.photo_edit.take() {
        let mut done = false;
        let modal =
            orange_ui_controls::modal(ui.ctx(), id.with("photo-crop")).show(ui.ctx(), |ui| {
                ui.set_width((ui.ctx().content_rect().width() - 32.0).clamp(1.0, 340.0));
                ui.heading(if edit.profile.is_some() {
                    "Crop profile photo"
                } else {
                    "Crop banner photo"
                });
                egui::ScrollArea::vertical()
                    .max_height(ui.ctx().content_rect().height() * 0.64)
                    .show(ui, |ui| edit.show_crop(ui, tokens, id));
                ui.add_space(tokens.density.spacing().sm);
                let (cancel, apply) = orange_ui_controls::confirm_cancel(
                    ui,
                    Surface::Dialog,
                    "Apply crop",
                    "Cancel",
                    ButtonTone::Primary,
                    true,
                );
                if apply.clicked()
                    && let Some(photo) = edit.crop.render(
                        &edit.original,
                        if edit.profile.is_some() { 256 } else { 768 },
                    )
                {
                    let texture =
                        ui.ctx()
                            .load_texture("cropped-photo", photo, egui::TextureOptions::LINEAR);
                    if let Some(profile) = edit.profile {
                        state.photos[profile] = Some(texture);
                    } else {
                        state.banner = Some(texture);
                    }
                    done = true;
                }
                done |= cancel.clicked();
            });
        if !done && !modal.should_close() {
            state.photo_edit = Some(edit);
        }
    }
    if state.error {
        orange_ui_controls::notice(
            ui,
            orange_ui_controls::ButtonTone::Danger,
            "Could not open this photo. Choose a PNG or JPEG up to 8 MB and 2048 × 2048 pixels.",
        );
    }

    ui.separator();
    ui.label("People in the workspace");
    let mut group = people;
    for (person, photo) in group.iter_mut().zip(&state.photos) {
        person.avatar.image = photo.as_ref().map(Into::into);
    }
    avatar::group(ui, tokens, &group, |count| {
        format!("Show {count} more people")
    });
    ui.horizontal(|ui| {
        Avatar {
            shape: AvatarShape::RoundedSquare,
            count: Some((3, "3 unread updates")),
            ..Avatar::new("Studio team", "ST")
        }
        .show(ui, tokens, 28.0);
        Avatar {
            loading: Some("Profile photo loading"),
            ..Avatar::new("Guest", "")
        }
        .show(ui, tokens, 28.0);
    });
    ui.data_mut(|data| data.insert_temp(id, state));
}

impl Profiles {
    fn finish_import(&mut self, ctx: &egui::Context) {
        let Some(import) = self.photo_import.as_ref() else {
            return;
        };
        let Some(result) = import.result.get() else {
            return;
        };
        match result {
            Ok(original)
                if original
                    .size
                    .into_iter()
                    .all(|side| side <= ctx.input(|i| i.max_texture_side)) =>
            {
                let mut crop = orange_ui_controls::photo_crop::PhotoCrop::default();
                if import.profile.is_none() {
                    crop.set_aspect(Aspect::fixed(3, 1).unwrap());
                }
                self.photo_edit = Some(PhotoEdit {
                    profile: import.profile,
                    texture: ctx.load_texture(
                        "photo-to-crop",
                        egui::ImageData::Color(original.clone()),
                        egui::TextureOptions::LINEAR,
                    ),
                    original: original.clone(),
                    crop,
                });
                self.error = false;
            }
            _ => self.error = true,
        }
        self.photo_import = None;
    }
}

const PHOTO_LIMITS: orange_ui_controls::photo_crop::PhotoLimits =
    orange_ui_controls::photo_crop::PhotoLimits {
        max_file_bytes: Some(8_000_000),
        min_dimensions: None,
        max_dimensions: Some([2048, 2048]),
    };

fn load_photo(path: &Path) -> Result<egui::ColorImage, Box<dyn std::error::Error>> {
    validate_photo_file(path.metadata()?)?;
    let file = std::fs::File::open(path)?;
    validate_photo_file(file.metadata()?)?;
    let mut bytes = Vec::new();
    file.take(
        PHOTO_LIMITS
            .max_file_bytes
            .map_or(u64::MAX, |max| max.saturating_add(1)),
    )
    .read_to_end(&mut bytes)?;
    PHOTO_LIMITS
        .validate_file_size(bytes.len() as u64)
        .map_err(|_| "Photo file is too large")?;
    decode_photo(&bytes)
}

fn validate_photo_file(metadata: std::fs::Metadata) -> Result<(), Box<dyn std::error::Error>> {
    if !metadata.is_file() {
        return Err("Photo must be a regular file".into());
    }
    PHOTO_LIMITS
        .validate_file_size(metadata.len())
        .map_err(|_| "Photo file is too large".into())
}

fn decode_photo(bytes: &[u8]) -> Result<egui::ColorImage, Box<dyn std::error::Error>> {
    use image::ImageDecoder as _;
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err("Photo must be a PNG or JPEG".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = PHOTO_LIMITS.max_dimensions.map(|size| size[0]);
    limits.max_image_height = PHOTO_LIMITS.max_dimensions.map(|size| size[1]);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    PHOTO_LIMITS
        .validate_dimensions([width, height])
        .map_err(|_| "Photo dimensions are outside the allowed bounds")?;
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;
    let orientation = decoder.orientation()?;
    let mut photo = image::DynamicImage::from_decoder(decoder)?;
    photo.apply_orientation(orientation);
    let thumbnail = photo.into_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [thumbnail.width() as usize, thumbnail.height() as usize],
        thumbnail.as_raw(),
    ))
}

#[test]
fn photo_decode_accepts_png_and_preserves_aspect_ratio() {
    use image::ImageEncoder as _;

    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(&[255; 8], 2, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let photo = decode_photo(&bytes).unwrap();
    assert_eq!(photo.size, [2, 1]);
    assert_eq!(photo.pixels, [egui::Color32::WHITE; 2]);
    assert!(decode_photo(b"invalid image").is_err());
}

#[test]
fn photo_import_applies_jpeg_orientation_and_rejects_oversized_png() {
    use image::ImageEncoder as _;

    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .write_image(&[255; 18], 2, 3, image::ExtendedColorType::Rgb8)
        .unwrap();
    // APP1 with a little-endian TIFF IFD containing orientation 6 (90° clockwise).
    jpeg.splice(
        2..2,
        [
            0xff, 0xe1, 0, 34, b'E', b'x', b'i', b'f', 0, 0, b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0,
            0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ],
    );
    assert_eq!(decode_photo(&jpeg).unwrap().size, [3, 2]);

    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&[0; 2049], 2049, 1, image::ExtendedColorType::L8)
        .unwrap();
    assert!(decode_photo(&png).is_err());
}

#[test]
fn crop_confirmation_updates_the_profile_owned_by_the_import() {
    use orange_testkit::ui::{click, text_center};

    let ctx = egui::Context::default();
    let import = PhotoImport {
        profile: Some(1),
        result: Arc::new(OnceLock::from(Ok(Arc::new(egui::ColorImage::filled(
            [4, 2],
            egui::Color32::RED,
        ))))),
    };
    let state_id = std::cell::Cell::new(egui::Id::NULL);
    let frame = |events| {
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                if state_id.get() == egui::Id::NULL {
                    let id = ui.scope_id().with("profiles");
                    state_id.set(id);
                    ui.data_mut(|data| {
                        data.insert_temp(
                            id,
                            Profiles {
                                photo_import: Some(import.clone()),
                                ..Default::default()
                            },
                        )
                    });
                }
                show(ui, UiTokens::resolve(&ctx));
            },
        );
        let apply = text_center(&output.shapes, "Apply crop");
        output.drop_without_applying_deltas();
        apply
    };
    frame(vec![]);
    let apply = frame(vec![]).expect("the crop dialog is visible");
    let state = || ctx.data(|data| data.get_temp::<Profiles>(state_id.get()).unwrap());
    assert!(state().photos.iter().all(Option::is_none));
    click(apply, egui::PointerButton::Primary, |events| {
        frame(events);
    });
    let result = state();
    assert!(result.photos[0].is_none());
    assert_eq!(result.photos[1].as_ref().unwrap().size(), [2, 2]);
    assert!(result.photo_edit.is_none());
}
