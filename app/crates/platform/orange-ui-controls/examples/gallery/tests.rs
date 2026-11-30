use super::*;

fn context() -> egui::Context {
    let context = egui::Context::default();
    #[cfg(feature = "icons")]
    orange_ui_controls::icons::install(&context);
    context
}

#[test]
fn theme_tile_and_density_apply_to_the_gallery() {
    let mut gallery = Gallery::default();
    let context = context();
    UiTokens::install(&context, ThemeMode::System, Density::Compact);

    let mut frame = |events| {
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(920.0, 760.0),
                )),
                events,
                ..Default::default()
            },
            |ui| gallery.canvas(ui),
        )
    };
    for label in ["Bubblegum", "Appearance options", "Comfy"] {
        let output = frame(vec![]);
        let position = output.shapes.iter().find_map(|clipped| {
            if let egui::Shape::Text(text) = &clipped.shape
                && text.galley.text() == label
            {
                Some(text.pos + text.galley.size() * 0.5)
            } else {
                None
            }
        });
        output.drop_without_applying_deltas();
        let pos = position.expect("appearance control should be visible");
        frame(vec![egui::Event::PointerMoved(pos)]).drop_without_applying_deltas();
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }])
            .drop_without_applying_deltas();
        }
    }
    let tokens = UiTokens::resolve(&context);
    assert_eq!(tokens.density, Density::Comfy);
    assert_eq!(tokens.theme.surface, Theme::BUBBLEGUM.surface);
}

#[test]
fn theme_preview_shows_control_colors_without_switching_palettes() {
    let context = context();
    UiTokens::install(
        &context,
        ThemeMode::Custom(Theme::MONOKAI),
        Density::Compact,
    );
    let output = context.run_ui(egui::RawInput::default(), |ui| {
        let tokens = UiTokens::resolve(&context);
        let _ = theme_tile(ui, tokens, "System", None, false);
        let _ = theme_tile(ui, tokens, "Bubblegum", Some(Theme::BUBBLEGUM), false);
    });
    let fills: std::collections::HashSet<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) => Some(rect.fill),
            egui::Shape::Path(path) => Some(path.fill),
            _ => None,
        })
        .collect();
    for theme in [Theme::LIGHT, Theme::DARK, Theme::BUBBLEGUM] {
        for color in [
            theme.bg_canvas(),
            theme.bg_surface(),
            theme.primary,
            theme.text,
        ] {
            assert!(fills.contains(&color), "missing {color:?} from {theme:?}");
        }
    }
    output.drop_without_applying_deltas();
    assert_eq!(UiTokens::resolve(&context).theme, Theme::MONOKAI);
}

#[test]
fn every_page_shows_its_components_at_narrow_and_wide_widths() {
    for (width, scale) in [(240.0, 2.0), (920.0, 1.5), (1440.0, 1.0)] {
        let mut gallery = Gallery::default();
        let context = context();
        UiTokens::install(&context, ThemeMode::System, Density::Compact);
        let mut labels = std::collections::HashSet::new();
        for page in 0..pages::PAGES.len() {
            gallery.page = page;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 20000.0),
                )),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let output = context.run_ui(input, |ui| gallery.canvas(ui));
            labels.extend(
                output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                        _ => None,
                    }),
            );
            output.drop_without_applying_deltas();
        }
        for label in ENTRIES
            .iter()
            .map(|entry| entry.title)
            .chain(pages::PAGES.iter().map(|page| page.title))
            .chain(["System"])
            .chain(PALETTES.map(orange_ui_controls::theme::ThemePreset::name))
            .chain([
                "Parametric EQ and trumpet spectrum",
                "Sortable track table",
                "Audio files and folders",
                "Video player",
                "Voice messages",
                "Camera",
                "Menus and searchable dropdowns",
                "Profile and presence",
                "Selection controls",
                "Feedback and loading",
                "Tree preview",
                "Motion and corners",
                "Scrollbars",
            ])
        {
            assert!(labels.contains(label), "{label} missing at {width} points");
        }
    }
}

#[test]
fn every_catalog_entry_and_demo_lives_on_exactly_one_page() {
    use pages::Part;
    for entry in ENTRIES {
        let homes = pages::PAGES
            .iter()
            .filter(|page| page.parts.contains(&Part::Entry(entry.id)))
            .count();
        assert_eq!(homes, 1, "{} is on {homes} pages", entry.title);
    }
    let parts: Vec<_> = pages::PAGES.iter().flat_map(|page| page.parts).collect();
    let unique: std::collections::HashSet<_> = parts.iter().collect();
    assert_eq!(unique.len(), parts.len(), "a part is shown on two pages");
    let ids: std::collections::HashSet<_> = pages::PAGES.iter().map(|page| page.id).collect();
    assert_eq!(ids.len(), pages::PAGES.len());
}

#[test]
fn sidebar_search_finds_pages_by_title_keyword_and_section() {
    use orange_ui_controls::tree::TreeView;
    let tree = pages::tree(false);
    assert_eq!(TreeView::match_count(&tree, ""), pages::PAGES.len());
    for (query, expected) in [("password", 1), ("webcam", 1), ("media", 3), ("modal", 1)] {
        assert_eq!(TreeView::match_count(&tree, query), expected, "{query}");
    }
}

#[test]
fn comfy_card_covers_rotary_knobs_and_reserves_height_for_the_next_row() {
    let context = context();
    UiTokens::install(&context, ThemeMode::Dark, Density::Comfy);
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(780.0, 4000.0),
            )),
            ..Default::default()
        },
        |ui| {
            let tokens = UiTokens::resolve(ui.ctx());
            tokens.scope(ui, None, |ui, tokens| {
                let mut gallery = Gallery::default();
                card_grid(ui, 2, 300.0, 2, |ui, index| {
                    gallery.entry(ui, tokens, index)
                });
                ui.label("Next row");
            });
        },
    );
    let text = |label| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => Some((
                    text.galley.mesh_bounds.translate(text.pos.to_vec2()),
                    clipped.clip_rect,
                )),
                _ => None,
            })
            .unwrap_or_else(|| panic!("gallery fixture should paint {label}"))
    };
    let (row, _) = text("Next row");
    for label in [
        "Mix (%)",
        "Trim (dB)",
        "Pan",
        "Phase (°)",
        "C",
        "35.0",
        "-4",
    ] {
        let (bounds, clip) = text(label);
        assert!(clip.contains_rect(bounds), "{label} was clipped");
        assert!(bounds.bottom() < row.top(), "{label} exceeded the card row");
    }
    output.drop_without_applying_deltas();
}

#[test]
fn catalog_ids_are_unique_and_entries_fit_preview_widths() {
    let ids: std::collections::HashSet<_> = ENTRIES.iter().map(|entry| entry.id).collect();
    assert_eq!(ids.len(), ENTRIES.len());
    assert!(ids.contains("1.2.1"));

    let ctx = egui::Context::default();
    for &entry in ENTRIES {
        for width in [140.0, 360.0] {
            for density in [Density::Compact, Density::Comfy] {
                for theme in [
                    Theme::LIGHT,
                    Theme::DARK,
                    Theme::high_contrast_light(),
                    Theme::high_contrast_dark(),
                ] {
                    for state in std::iter::once(State::Normal)
                        .chain(entry.alternate().map(|(_, state)| state))
                    {
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 900.0),
                            )),
                            ..Default::default()
                        };
                        ctx.run_ui(input, |ui| {
                            let bounds = ui.available_rect_before_wrap();
                            UiTokens { theme, density }.scope(ui, None, |ui, tokens| {
                                let response = ui
                                    .scope(|ui| {
                                        catalog::preview(
                                            ui,
                                            tokens,
                                            entry,
                                            state,
                                            bounds.width(),
                                            &mut Fixture::sample(),
                                        )
                                    })
                                    .response;
                                assert!(
                                    response.rect.right() <= bounds.right() + 0.5,
                                    "{} at {width} in {density:?}: {:?} exceeds {bounds:?}",
                                    entry.id,
                                    response.rect
                                );
                            });
                        })
                        .drop_without_applying_deltas();
                    }
                }
            }
        }
    }
}

#[test]
fn profile_theme_switch() {
    let ctx = context();
    let mut gallery = Gallery::default();
    let mut elapsed = Vec::with_capacity(120);
    for i in 0..140 {
        let start = std::time::Instant::now();
        gallery.palette = i % PALETTES.len() + 1;
        UiTokens::install(
            &ctx,
            ThemeMode::Custom(PALETTES[gallery.palette - 1].theme()),
            gallery.density,
        );
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(920.0, 760.0),
                )),
                ..Default::default()
            },
            |ui| gallery.canvas(ui),
        );
        std::hint::black_box(
            ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point),
        );
        output.drop_without_applying_deltas();
        if i >= 20 {
            elapsed.push(start.elapsed().as_micros());
        }
    }
    elapsed.sort_unstable();
    println!(
        "120 palette switches, CPU microseconds: median {}, p95 {}",
        elapsed[60], elapsed[114]
    );
}

#[test]
fn searching_filters_the_single_view_and_enter_jumps_back_to_browsing() {
    let mut gallery = Gallery::default();
    let context = context();
    UiTokens::install(&context, ThemeMode::System, Density::Compact);
    *gallery.search.query_mut() = "webcam".into();
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(920.0, 4000.0),
            )),
            ..Default::default()
        },
        |ui| gallery.canvas(ui),
    );
    let labels: std::collections::HashSet<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    output.drop_without_applying_deltas();
    assert!(labels.contains("Recording, video and camera"));
    assert!(!labels.contains("Sortable table"));
    let capture = pages::index_of("capture");
    gallery.open(capture);
    assert!(!gallery.search.is_searching());
    assert_eq!(gallery.scroll_to, Some(capture));
}
