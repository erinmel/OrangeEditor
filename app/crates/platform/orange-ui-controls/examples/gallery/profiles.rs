use std::{
    io::{Cursor, Read as _},
    path::Path,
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

#[derive(Clone, Default)]
struct Profiles {
    active: usize,
    photos: [Option<TextureHandle>; 2],
    banner: Option<TextureHandle>,
    error: bool,
    menu_open: bool,
    photo_edit: Option<PhotoEdit>,
}

pub(super) fn show(ui: &mut Ui, tokens: UiTokens) {
    let id = ui.scope_id().with("profiles");
    let mut state = ui
        .data(|data| data.get_temp::<Profiles>(id))
        .unwrap_or_default();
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
        let profile = super::action(ui, "Choose profile photo").clicked();
        let banner = super::action(ui, "Choose banner photo").clicked();
        if (profile || banner)
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Photo", &["png", "jpg", "jpeg"])
                .pick_file()
        {
            match load_photo(&path) {
                Ok(photo) => {
                    let original = std::sync::Arc::new(photo);
                    let mut crop = orange_ui_controls::photo_crop::PhotoCrop::default();
                    if banner {
                        crop.set_aspect(Aspect::fixed(3, 1).unwrap());
                    }
                    state.photo_edit = Some(PhotoEdit {
                        profile: profile.then_some(active),
                        texture: ui.ctx().load_texture(
                            "photo-to-crop",
                            egui::ImageData::Color(original.clone()),
                            egui::TextureOptions::LINEAR,
                        ),
                        original,
                        crop,
                    });
                    state.error = false;
                }
                Err(_) => state.error = true,
            }
        }
        if state.photos[active].is_some() && super::action(ui, "Remove photo").clicked() {
            state.photos[active] = None;
            state.error = false;
        }
    });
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
                if edit.profile.is_none() {
                    let options = [
                        (Aspect::Free, "Free"),
                        (Aspect::Square, "1:1"),
                        (Aspect::fixed(16, 9).unwrap(), "16:9"),
                        (Aspect::fixed(3, 1).unwrap(), "3:1"),
                    ];
                    let mut aspect = edit.crop.aspect();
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
                    edit.crop.set_aspect(aspect);
                }
                edit.crop.show_with_tools(
                    ui,
                    tokens,
                    (&edit.texture).into(),
                    Labels {
                        preview: "Photo crop position",
                        rotate: "Rotate clockwise",
                        zoom: "Zoom",
                        reset: "Reset crop",
                    },
                    Some("Rotate counterclockwise"),
                    Some("Resize crop frame"),
                );
                if edit.profile.is_some() {
                    ui.horizontal(|ui| {
                        edit.crop.show_circle_preview(
                            ui,
                            (&edit.texture).into(),
                            48.0,
                            "Avatar preview",
                        );
                        ui.label("Avatar preview");
                    });
                }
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

const PHOTO_LIMITS: orange_ui_controls::photo_crop::PhotoLimits =
    orange_ui_controls::photo_crop::PhotoLimits {
        max_file_bytes: Some(8_000_000),
        min_dimensions: None,
        max_dimensions: Some([2048, 2048]),
    };

fn load_photo(path: &Path) -> Result<egui::ColorImage, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(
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

fn decode_photo(bytes: &[u8]) -> Result<egui::ColorImage, Box<dyn std::error::Error>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = PHOTO_LIMITS.max_dimensions.map(|size| size[0]);
    limits.max_image_height = PHOTO_LIMITS.max_dimensions.map(|size| size[1]);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let photo = reader.decode()?;
    PHOTO_LIMITS
        .validate_dimensions([photo.width(), photo.height()])
        .map_err(|_| "Photo dimensions are outside the allowed bounds")?;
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
