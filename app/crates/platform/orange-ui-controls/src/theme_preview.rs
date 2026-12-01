use crate::{Action, ControlColors, Surface, role_colors};

/// Paints the same miniature interface in each theme. The optional second
/// theme occupies the lower-right side of a diagonal split.
pub fn paint_theme_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    theme: ControlColors,
    other: Option<ControlColors>,
) {
    use egui::{Rect, Stroke, pos2, vec2};
    if rect.width() < 26.0 || rect.height() <= 0.0 || !rect.is_finite() {
        return;
    }
    let draw = |theme: ControlColors, half: Option<f32>| {
        let fill = |bounds: Rect, radius: u8, color| {
            let Some(sign) = half else {
                painter.rect_filled(bounds, radius, color);
                return;
            };
            let distance = |p: egui::Pos2| {
                sign * ((p.x - rect.left()) / rect.width() + (p.y - rect.top()) / rect.height()
                    - 1.0)
            };
            let radius = f32::from(radius).min(bounds.width().min(bounds.height()) * 0.5);
            let mut outline = Vec::with_capacity(16);
            for (index, center) in [
                bounds.left_top() + vec2(radius, radius),
                bounds.right_top() + vec2(-radius, radius),
                bounds.right_bottom() - vec2(radius, radius),
                bounds.left_bottom() + vec2(radius, -radius),
            ]
            .into_iter()
            .enumerate()
            {
                let segments = if radius == 0.0 { 1 } else { 4 };
                for segment in 0..segments {
                    let angle =
                        (index as f32 + segment as f32 / 3.0 - 2.0) * std::f32::consts::FRAC_PI_2;
                    outline.push(center + vec2(angle.cos(), angle.sin()) * radius);
                }
            }
            let mut points = Vec::with_capacity(outline.len() + 1);
            for (&a, &b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
                let (da, db) = (distance(a), distance(b));
                if da >= 0.0 {
                    points.push(a);
                }
                if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                    points.push(a.lerp(b, da / (da - db)));
                }
            }
            if points.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
            }
        };
        let at = |x, y| {
            pos2(
                rect.left() + x * rect.width(),
                rect.top() + y * rect.height() / 53.0,
            )
        };
        let box_at = |l, t, r, b| Rect::from_min_max(at(l, t), at(r, b));
        let (primary, _, on_primary) =
            role_colors(theme, Surface::Panel, Action::Primary, theme.panel);
        let on_secondary =
            crate::theme::ensure_contrast(theme.text, theme.inset, crate::theme::TEXT_CONTRAST);
        fill(rect, 0, theme.panel);
        fill(box_at(0.05, 5.0, 0.25, 48.0), 5, theme.dialog);
        fill(box_at(0.08, 11.0, 0.19, 14.0), 2, primary);
        fill(box_at(0.08, 19.0, 0.20, 21.0), 2, theme.muted_text);
        fill(box_at(0.08, 26.0, 0.16, 28.0), 2, theme.muted_text);
        fill(box_at(0.08, 40.0, 0.17, 43.0), 2, theme.danger);
        fill(box_at(0.29, 5.0, 0.95, 48.0), 5, theme.secondary);
        fill(box_at(0.35, 11.0, 0.65, 14.0), 2, theme.text);
        fill(
            box_at(0.35, 22.0, 0.88, 25.0),
            2,
            theme.slider_idle(Surface::Card),
        );
        fill(box_at(0.35, 22.0, 0.63, 25.0), 2, primary);
        let handle = at(0.63, 23.5);
        fill(
            Rect::from_center_size(handle, vec2(7.0, 7.0)),
            4,
            theme.text,
        );
        fill(box_at(0.35, 32.0, 0.59, 42.0), 5, primary);
        fill(box_at(0.40, 36.0, 0.54, 38.0), 1, on_primary);
        fill(box_at(0.63, 32.0, 0.88, 42.0), 5, theme.inset);
        fill(box_at(0.68, 36.0, 0.83, 38.0), 1, on_secondary);
    };
    if let Some(other) = other {
        draw(theme, Some(-1.0));
        draw(other, Some(1.0));
    } else {
        draw(theme, None);
    }
}
