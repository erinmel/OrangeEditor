use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Sense, vec2};
use orange_ui_controls::{
    Density, Divider, ThemeMode, UiTokens,
    components::{PathPicker, switch},
    fields::{Secret, TextField, Validation},
    note::{Note, NoteState, NoteTone},
    pill_segmented,
    theme::Theme,
};

fn input(width: f32, events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))),
        events,
        ..Default::default()
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn split_action_keeps_its_secondary_trigger_inside_a_narrow_panel() {
    Context::default()
        .run_ui(input(108.0, Vec::new()), |ui| {
            use orange_ui_controls::{
                ButtonSpec, ButtonStyle, ButtonTone, Surface, split_button_with_sense,
            };
            let bounds = ui.available_rect_before_wrap();
            let split = split_button_with_sense(
                ui,
                Surface::Card,
                ButtonSpec::new(ButtonStyle::Tonal, ButtonTone::Primary),
                egui::Button::new("Save a copy of the selected project"),
                "Save options",
                Sense::click(),
                |_, _| {},
            );
            let (main, menu, _) = split.inner;
            assert!(bounds.contains_rect(main.rect));
            assert!(bounds.contains_rect(menu.rect));
            assert!(!main.rect.intersects(menu.rect));
        })
        .drop_without_applying_deltas();
}

#[test]
fn decorated_password_field_stays_bounded_when_the_panel_resizes() {
    let ctx = Context::default();
    let mut value = String::from("a long password");
    let mut revealed = false;
    for (width, scale) in [(94.0, 2.0), (420.0, 1.0), (110.0, 1.5)] {
        let mut raw = input(width, Vec::new());
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        ctx.run_ui(raw, |ui| {
            let bounds = ui.available_rect_before_wrap();
            let response = TextField {
                leading: Some("•".into()),
                trailing: Some("*".into()),
                clear_label: Some("Clear password"),
                secret: Some(Secret {
                    revealed: Some(&mut revealed),
                    reveal_label: "Show password",
                    hide_label: "Hide password",
                }),
                ..TextField::default()
            }
            .show(ui, egui::Id::unique("responsive-password"), &mut value);
            assert!(bounds.contains_rect(response.rect));
            assert!(ui.min_rect().right() <= bounds.right());
        })
        .drop_without_applying_deltas();
    }
}

#[test]
fn form_rows_keep_long_dropdowns_and_multiline_fields_inside_the_column() {
    use orange_ui_controls::{
        Surface, TextAreaOptions, form_row, select_sized, text_area_with_options,
    };

    let context = Context::default();
    let id = egui::Id::unique("responsive-form");
    let mut text = "Unwrapped content ".repeat(30);
    let mut selection = 0;
    let long_name = "A very long project name from a shared workspace";
    for (width, scale) in [(440.0, 1.0), (180.0, 1.5), (440.0, 2.0)] {
        let mut frame = input(width, vec![]);
        frame
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        context
            .run_ui(frame, |ui| {
                let bounds = ui.available_rect_before_wrap();
                let combo = form_row(ui, "Project destination", 112.0, |ui, label| {
                    let column = ui.available_rect_before_wrap();
                    let response = select_sized(
                        ui,
                        Surface::Dialog,
                        id.with("project"),
                        &mut selection,
                        long_name,
                        &[(0, long_name)],
                        Some(200.0),
                    )
                    .labelled_by(label);
                    assert!(
                        response.rect.left() >= column.left()
                            && response.rect.right() <= column.right(),
                        "{column:?} vs {:?}",
                        response.rect
                    );
                    response.rect
                });
                let notes = form_row(ui, "Notes", 112.0, |ui, label| {
                    let column = ui.available_rect_before_wrap();
                    text_area_with_options(
                        ui,
                        Surface::Dialog,
                        id.with("notes"),
                        &mut text,
                        "",
                        TextAreaOptions {
                            wrap: false,
                            ..Default::default()
                        },
                    )
                    .labelled_by(label);
                    let painted = ui.min_rect();
                    assert!(
                        painted.right() <= column.right(),
                        "{column:?} vs {painted:?}"
                    );
                    column.left()
                });
                assert_eq!(combo.left(), notes);
                if width > 200.0 {
                    assert!(combo.left() > bounds.left() + 112.0);
                } else {
                    assert_eq!(combo.left(), bounds.left());
                    assert!(combo.top() > bounds.top());
                }
                assert!(ui.min_rect().right() <= bounds.right());
            })
            .drop_without_applying_deltas();
    }
    assert_eq!(selection, 0);
    assert_eq!(text, "Unwrapped content ".repeat(30));
}

#[test]
fn text_area_keeps_its_editor_accessible_with_a_word_counter_and_limit() {
    use orange_ui_controls::{Surface, TextAreaCounter, TextAreaOptions, text_area_with_options};

    let context = Context::default();
    let id = egui::Id::unique("limited-text-area");
    let mut text = String::new();
    let mut draw = |events: Vec<Event>| {
        let first_frame = events.is_empty();
        let mut output = context.run_ui(input(380.0, events), |ui| {
            let response = text_area_with_options(
                ui,
                Surface::Card,
                id,
                &mut text,
                "",
                TextAreaOptions {
                    wrap: false,
                    max_words: Some(1),
                    counter: Some(TextAreaCounter::Words("words")),
                    ..TextAreaOptions::default()
                },
            );
            assert!(response.rect.height() > 30.0);
            assert!(response.rect.is_finite());
            if first_frame {
                response.request_focus();
            }
        });
        output.textures_delta.clear();
        text.clone()
    };

    draw(Vec::new());
    assert_eq!(draw(vec![Event::Text("first".into())]), "first");
    assert_eq!(draw(vec![key(Key::ArrowLeft)]), "first");
    assert_eq!(draw(vec![Event::Text(" second ".into())]), "first");
    assert_eq!(draw(vec![Event::Text("X".into())]), "firsXt");
}

fn luminance(color: egui::Color32) -> f32 {
    let [r, g, b, _] = egui::Rgba::from(color).to_array();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn high_contrast_palettes_keep_text_and_status_inks_above_seven_to_one() {
    for theme in [
        Theme::high_contrast_dark(),
        Theme::high_contrast_light(),
        Theme::MIDNIGHT_CONTRAST,
    ] {
        for surface in [theme.surface, theme.surface_elevated] {
            for ink in [
                theme.text,
                theme.text_muted,
                theme.info,
                theme.tip,
                theme.warning,
                theme.danger,
            ] {
                assert!(contrast(surface, ink) >= 7.0, "{ink:?} on {surface:?}");
            }
            assert!(contrast(surface, theme.focus_ring.color) >= 3.0);
            assert!(contrast(surface, theme.border_strong.color) >= 3.0);
        }
        assert!(contrast(theme.primary, theme.on_primary) >= 7.0);
        assert_eq!(theme.focus_ring.width, 2.0);
        assert_eq!(theme.elevation, egui::Shadow::NONE);
    }
}

#[test]
fn system_palette_follows_host_contrast_mode_and_density_override_stays_local() {
    let ctx = Context::default();
    UiTokens::install(&ctx, ThemeMode::System, Density::Compact);
    for (system_theme, expected) in [
        (egui::Theme::Light, Theme::LIGHT),
        (egui::Theme::Dark, Theme::DARK),
    ] {
        let input = RawInput {
            system_theme: Some(system_theme),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            let tokens = UiTokens::resolve(ui.ctx());
            assert_eq!(tokens.theme.surface, expected.surface);
            tokens.scope(ui, Some(Density::Comfy), |ui, comfy| {
                assert_eq!(comfy.theme.surface, expected.surface);
                assert_eq!(ui.spacing().interact_size.y, Density::Comfy.row_height());
                assert_eq!(UiTokens::resolve(ui.ctx()).density, Density::Compact);
            });
        })
        .drop_without_applying_deltas();
    }
}

#[test]
fn composite_controls_fit_narrow_panels_and_keep_intrinsic_width_on_wide_panels() {
    for width in [140.0, 540.0] {
        for density in [Density::Compact, Density::Comfy] {
            Context::default()
                .run_ui(input(width, vec![]), |ui| {
                    let tokens = UiTokens::resolve(ui.ctx());
                    tokens.scope(ui, Some(density), |ui, tokens| {
                        let bounds = ui.available_rect_before_wrap();
                        let label = ui.label("Billing");
                        let pill = pill_segmented(
                            ui,
                            tokens,
                            &label,
                            &mut 0,
                            &[(0, "Annual"), (1, "Monthly"), (2, "Quarterly")],
                        );
                        let switch =
                            switch(ui, tokens, &mut false, "Enable background synchronization");
                        let id = ui.make_persistent_id("password");
                        let text = TextField {
                            label: Some("Password"),
                            secret: Some(Secret {
                                revealed: Some(&mut false),
                                reveal_label: "Show password",
                                hide_label: "Hide password",
                            }),
                            ..TextField::default()
                        }
                        .show(ui, id, &mut String::new());
                        let path = PathPicker {
                            name: "Choose folder",
                            display: "C:/Projects/Audio/Recording/Long folder path",
                            full_selection: "C:/Projects/Audio/Recording/Long folder path",
                            error: Some("Folder unavailable"),
                        }
                        .show(ui, tokens);
                        let note = Note {
                            tone: NoteTone::Warning,
                            title: "Background synchronization paused",
                            body: "Changes sync when your connection is available.",
                            collapse_labels: Some(["Collapse", "Expand"]),
                            dismiss_label: Some("Dismiss"),
                        }
                        .show(ui, tokens, &mut NoteState::default())
                        .unwrap();
                        for rect in [pill.rect, switch.rect, text.rect, path.rect, note.rect] {
                            assert!(
                                rect.right() <= bounds.right() + 0.5,
                                "{density:?} at {width}: {rect:?} exceeds {bounds:?}"
                            );
                        }
                        assert_eq!(switch.rect.height(), density.row_height());
                        assert_eq!(text.rect.height(), density.row_height());
                        assert_eq!(path.rect.height(), density.row_height());
                        if width > 140.0 {
                            assert!(pill.rect.width() < width * 0.7);
                            assert!(switch.rect.width() < width * 0.7);
                        } else {
                            assert!(pill.rect.height() >= 3.0 * density.row_height());
                        }
                    });
                })
                .drop_without_applying_deltas();
        }
    }
}

#[test]
fn controls_support_keyboard_activation_and_pill_arrows() {
    let ctx = Context::default();
    let mut enabled = false;
    let mut selected = 0;
    let mut switch_id = egui::Id::NULL;
    let mut first_segment = egui::Id::NULL;
    for (frame, events) in [vec![], vec![key(Key::Space)], vec![key(Key::ArrowRight)]]
        .into_iter()
        .enumerate()
    {
        let output = ctx.run_ui(input(540.0, events), |ui| {
            let tokens = UiTokens::resolve(ui.ctx());
            tokens.scope(ui, None, |ui, tokens| {
                let response = switch(ui, tokens, &mut enabled, "Enable sync");
                switch_id = response.id;
                let title = ui.label("Period");
                pill_segmented(
                    ui,
                    tokens,
                    &title,
                    &mut selected,
                    &[(0, "Monthly"), (1, "Yearly")],
                );
            });
        });
        if frame == 0 {
            ctx.memory_mut(|memory| memory.request_focus(switch_id));
            // The next Tab from the switch reaches the first radio in its group.
        } else if frame == 1 {
            assert!(enabled);
            // Establish ordinary keyboard focus via the next Tab in a separate pass.
            ctx.run_ui(input(540.0, vec![key(Key::Tab)]), |ui| {
                let tokens = UiTokens::resolve(ui.ctx());
                tokens.scope(ui, None, |ui, tokens| {
                    switch(ui, tokens, &mut enabled, "Enable sync");
                    let title = ui.label("Period");
                    pill_segmented(
                        ui,
                        tokens,
                        &title,
                        &mut selected,
                        &[(0, "Monthly"), (1, "Yearly")],
                    );
                });
            })
            .drop_without_applying_deltas();
            first_segment = ctx.memory(|memory| memory.focused()).unwrap();
        }
        output.drop_without_applying_deltas();
    }
    assert_ne!(first_segment, switch_id);
    assert_eq!(selected, 1);
}

#[test]
fn divider_keeps_section_gap_and_parent_padding() {
    Context::default()
        .run_ui(input(140.0, vec![]), |ui| {
            UiTokens::resolve(ui.ctx()).scope(ui, None, |ui, tokens| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        let bounds = ui.available_rect_before_wrap();
                        let (before, _) = ui.allocate_exact_size(vec2(30.0, 12.0), Sense::hover());
                        let divider = Divider::Section.show(ui, tokens);
                        let (after, _) = ui.allocate_exact_size(vec2(30.0, 12.0), Sense::hover());
                        assert_eq!(divider.x_range(), bounds.x_range());
                        let expected = tokens.density.spacing().md + 0.5;
                        assert_eq!(divider.center().y - before.bottom(), expected);
                        assert_eq!(after.top() - divider.center().y, expected);
                    });
            });
        })
        .drop_without_applying_deltas();
}

#[test]
fn accesskit_exposes_named_roles_checked_selection_and_note_expansion() {
    use egui::accesskit::Toggled;
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut checked = true;
    let mut password_value = String::from("sample");
    let mut selected = 0;
    let mut note_state = NoteState::default();
    let mut output = ctx.run_ui(input(540.0, vec![]), |ui| {
        UiTokens::resolve(ui.ctx()).scope(ui, None, |ui, tokens| {
            switch(ui, tokens, &mut checked, "Enable sync");
            let label = ui.label("Period");
            pill_segmented(
                ui,
                tokens,
                &label,
                &mut selected,
                &[(0, "Monthly"), (1, "Yearly")],
            );
            let id = ui.make_persistent_id("password");
            TextField {
                label: Some("Password"),
                validation: Validation::Error("Enter a password"),
                secret: Some(Secret {
                    revealed: Some(&mut false),
                    reveal_label: "Show password",
                    hide_label: "Hide password",
                }),
                ..TextField::default()
            }
            .show(ui, id, &mut password_value);
            Note {
                tone: NoteTone::Info,
                title: "Sync",
                body: "Works offline.",
                collapse_labels: Some(["Collapse", "Expand"]),
                dismiss_label: Some("Dismiss"),
            }
            .show(ui, tokens, &mut note_state);
        });
    });
    let update = output.platform_output.accesskit_update.take();
    output.drop_without_applying_deltas();
    let update = update.expect("egui emitted the accessibility tree");
    let node = |label, role| {
        update
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label) && n.role() == role)
            .map(|(_, n)| n)
            .expect("the control appears with a localized name and expected role")
    };
    assert_eq!(
        node("Enable sync", egui::Role::CheckBox).toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        node("Monthly", egui::Role::RadioButton).toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        node("Show password", egui::Role::CheckBox).toggled(),
        Some(Toggled::False)
    );
    let field = node("Password", egui::Role::PasswordInput);
    assert_eq!(field.invalid(), Some(egui::accesskit::Invalid::True));
    assert_eq!(field.description(), Some("Enter a password"));
    assert_eq!(
        node("Collapse", egui::Role::Button).is_expanded(),
        Some(true)
    );
    node("Dismiss", egui::Role::Button);
}

#[test]
fn context_menu_opens_from_keyboard_and_arrows_skip_disabled_choices() {
    use orange_ui_controls::menu::{MenuItem, MenuLayout, MenuTrigger, show as menu};
    let ctx = Context::default();
    let mut triggered = None;
    let mut trigger_id = egui::Id::NULL;
    for (frame, events) in [
        vec![],
        vec![key(Key::Enter)],
        vec![],
        vec![key(Key::ArrowDown)],
        vec![key(Key::Space)],
    ]
    .into_iter()
    .enumerate()
    {
        ctx.run_ui(input(540.0, events), |ui| {
            let tokens = UiTokens::resolve(ui.ctx());
            let trigger = ui.button("Actions");
            trigger_id = trigger.id;
            let items = [
                MenuItem {
                    id: 0,
                    label: "Copy",
                    icon: None,
                    shortcut: None,
                    enabled: true,
                },
                MenuItem {
                    id: 1,
                    label: "Delete",
                    icon: None,
                    shortcut: None,
                    enabled: false,
                },
                MenuItem {
                    id: 2,
                    label: "Rename",
                    icon: None,
                    shortcut: None,
                    enabled: true,
                },
            ];
            triggered = menu(
                ui,
                tokens,
                &trigger,
                MenuTrigger::Context,
                MenuLayout::List,
                &items,
            );
        })
        .drop_without_applying_deltas();
        if frame == 0 {
            ctx.memory_mut(|memory| memory.request_focus(trigger_id));
        }
    }
    assert_eq!(triggered, Some(2));
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(trigger_id));
}

fn focus_key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn tabs_tree_and_toolbar_each_offer_one_tab_stop() {
    use egui::{Key, Modifiers};
    use orange_ui_controls::{
        layout::ToolbarFocus,
        tabs::{Tab, TabEvent, TabStyle},
        tree::{TreeNode, TreeView},
    };

    for group in 0..3 {
        let ctx = egui::Context::default();
        let mut selected = 0;
        let mut frame = |key: Option<(Key, Modifiers)>| {
            let mut before = None;
            let mut after = None;
            ctx.run_ui(
                egui::RawInput {
                    events: key
                        .map(|(key, mods)| focus_key(key, mods))
                        .into_iter()
                        .collect(),
                    ..Default::default()
                },
                |ui| {
                    before = Some(ui.button("Before").id);
                    let id = ui.make_persistent_id("one-entry");
                    match group {
                        0 => {
                            if let Some(TabEvent::Select(tab)) = TabStyle::TonalPill.show(
                                ui,
                                id,
                                orange_ui_controls::UiTokens::resolve(ui.ctx()),
                                selected,
                                ["First", "Second", "Third"].into_iter().enumerate().map(
                                    |(id, label)| Tab {
                                        id,
                                        label,
                                        badge: None,
                                        icon: None,
                                        close_label: Some("Close"),
                                    },
                                ),
                            ) {
                                selected = tab;
                            }
                        }
                        1 => {
                            let nodes = [TreeNode::branch(
                                0,
                                "Branch",
                                vec![TreeNode::leaf(1, "One"), TreeNode::leaf(2, "Two")],
                            )];
                            TreeView::new("one-entry-tree").show(
                                ui,
                                &nodes,
                                None,
                                "",
                                &Default::default(),
                            );
                        }
                        _ => {
                            ui.horizontal(|ui| {
                                let mut focus = ToolbarFocus::new(ui, id, 3);
                                let commands = ["First", "Second", "Third"].map(|label| {
                                    ui.add(egui::Button::new(label).sense(focus.sense(true)))
                                });
                                focus.finish(ui, &commands);
                            });
                        }
                    }
                    after = Some(ui.button("After").id);
                },
            )
            .drop_without_applying_deltas();
            (ctx.memory(|memory| memory.focused()), before, after)
        };
        frame(None);
        let (focused, before, _) = frame(Some((Key::Tab, Modifiers::NONE)));
        assert_eq!(focused, before, "group {group}");
        let (entry, _, after) = frame(Some((Key::Tab, Modifiers::NONE)));
        assert!(
            entry.is_some() && entry != before && entry != after,
            "group {group}"
        );
        let (moved, _, _) = frame(Some((
            if group == 1 {
                Key::ArrowDown
            } else {
                Key::ArrowRight
            },
            Modifiers::NONE,
        )));
        assert!(
            moved.is_some() && moved != entry && moved != after,
            "group {group}"
        );
        let (focused, _, after) = frame(Some((Key::Tab, Modifiers::NONE)));
        assert_eq!(focused, after, "group {group} did not leave with one Tab");
        frame(Some((Key::Tab, Modifiers::SHIFT)));
        let (focused, _, _) = frame(None);
        assert_eq!(
            focused, moved,
            "group {group} did not reenter the last item"
        );
    }
}

#[test]
fn a_virtual_tree_can_reach_and_check_its_last_offscreen_row() {
    use egui::{Key, Modifiers};
    use orange_ui_controls::tree::{TreeEvent, TreeNode, TreeView};

    let ctx = egui::Context::default();
    let nodes = (0..10_000)
        .map(|id| TreeNode::leaf(id, "Item").checked(false))
        .collect::<Vec<_>>();
    let frame = |key: Option<Key>| {
        let mut events = Vec::new();
        ctx.run_ui(
            egui::RawInput {
                events: key
                    .map(|key| focus_key(key, Modifiers::NONE))
                    .into_iter()
                    .collect(),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(380.0, 250.0),
                )),
                ..Default::default()
            },
            |ui| {
                events = TreeView::new("large-tree")
                    .show_virtualized(ui, &nodes, None, 180.0)
                    .events;
            },
        )
        .drop_without_applying_deltas();
        events
    };
    frame(None);
    frame(Some(Key::Tab));
    frame(Some(Key::End));
    let events = frame(Some(Key::Space));
    assert_eq!(events, [TreeEvent::Checked(9_999, true)]);
}

#[test]
fn an_open_lazy_branch_requests_its_children() {
    use orange_ui_controls::tree::{TreeEvent, TreeNode, TreeView};

    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let nodes = [
            TreeNode::lazy(1, "Open branch"),
            TreeNode::lazy(2, "Closed branch").default_open(false),
        ];
        let response = TreeView::new("lazy-tree").show(ui, &nodes, None, "", &Default::default());
        assert_eq!(response.events, [TreeEvent::LoadChildren(1)]);
    })
    .drop_without_applying_deltas();
}

#[test]
fn split_action_opens_with_down_and_moves_focus_into_its_menu() {
    use egui::{Key, Modifiers};
    use orange_ui_controls::{ButtonSpec, ButtonStyle, ButtonTone, Surface};

    let ctx = egui::Context::default();
    let frame = |key: Option<Key>, focus_menu: bool| {
        let mut activated = false;
        ctx.run_ui(
            egui::RawInput {
                events: key
                    .map(|key| focus_key(key, Modifiers::NONE))
                    .into_iter()
                    .collect(),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(380.0, 250.0),
                )),
                ..Default::default()
            },
            |ui| {
                let (_, menu, selected) = orange_ui_controls::split_button_with_sense(
                    ui,
                    Surface::Panel,
                    ButtonSpec::new(ButtonStyle::Tonal, ButtonTone::Neutral),
                    egui::Button::new("Save"),
                    "Save options",
                    egui::Sense::click(),
                    |ui, keyboard| {
                        let action = ui.button("Save As");
                        if keyboard {
                            action.request_focus();
                        }
                        action.clicked()
                    },
                )
                .inner;
                if focus_menu {
                    menu.request_focus();
                }
                activated = selected == Some(true);
            },
        )
        .drop_without_applying_deltas();
        activated
    };
    assert!(!frame(None, true));
    assert!(!frame(Some(Key::ArrowDown), false));
    assert!(frame(Some(Key::Enter), false));
}
