//! Native cyberpunk presentation. All effects are static and input-transparent.
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(13, 13, 13);
pub const SURFACE: Color32 = Color32::from_rgb(13, 24, 16);
pub const INPUT: Color32 = Color32::from_rgb(8, 14, 11);
pub const SELECTION: Color32 = Color32::from_rgb(16, 39, 25);
pub const TEXT: Color32 = Color32::from_rgb(209, 213, 219);
pub const MUTED: Color32 = Color32::from_rgb(166, 187, 168);
pub const GREEN: Color32 = Color32::from_rgb(0, 255, 0);
pub const MAGENTA: Color32 = Color32::from_rgb(255, 0, 255);
pub const CYAN: Color32 = Color32::from_rgb(0, 255, 255);
pub const YELLOW: Color32 = Color32::from_rgb(255, 215, 0);
pub const RED: Color32 = Color32::from_rgb(255, 0, 0);
// Pure red is retained for danger borders; lighter red keeps small error text
// readable on every dark surface, including selected rows.
pub const ERROR_TEXT: Color32 = Color32::from_rgb(255, 138, 155);
pub const DIVIDER: Color32 = Color32::from_rgb(35, 55, 43);
pub const BORDER: Color32 = Color32::from_rgb(39, 133, 74);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = Color32::from_rgb(12, 23, 15);
    visuals.override_text_color = None;
    visuals.hyperlink_color = CYAN;
    visuals.warn_fg_color = YELLOW;
    visuals.error_fg_color = ERROR_TEXT;
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke = Stroke::new(1.0_f32, CYAN);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 16,
        spread: 1,
        color: Color32::from_rgba_unmultiplied(255, 0, 255, 25),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 12,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 255, 255, 24),
    };
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.expansion = 0.0;
        widget.bg_fill = INPUT;
        widget.weak_bg_fill = SURFACE;
        widget.bg_stroke = Stroke::new(1.0_f32, BORDER);
        widget.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    visuals.widgets.noninteractive.fg_stroke.color = TEXT;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, DIVIDER);
    visuals.widgets.hovered.bg_fill = SELECTION;
    visuals.widgets.hovered.weak_bg_fill = SELECTION;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, GREEN);
    // egui uses active visuals for keyboard focus as well as pointer presses.
    visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, CYAN);
    visuals.widgets.active.fg_stroke.color = CYAN;
    visuals.widgets.open.bg_stroke = Stroke::new(2.0_f32, CYAN);
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    // Keep related controls tight; section spacing is handled by the workspace.
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.interact_size.y = 32.0;
    for font in style.text_styles.values_mut() {
        font.family = FontFamily::Monospace;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::monospace(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::monospace(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, FontId::monospace(23.0));
    style.animation_time = 0.0; // No animated glitch, flicker, or decorative motion.
    ctx.set_style(style);
}

pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(Color32::BLACK).strong())
        .fill(GREEN)
        .stroke(Stroke::new(1.0_f32, GREEN))
}

pub fn button_glow(ui: &egui::Ui, response: &egui::Response) {
    if !response.enabled() {
        return;
    }
    for (spread, alpha) in [(2.0, 22), (4.0, 10)] {
        ui.painter().rect_stroke(
            response.rect.expand(spread),
            0.0,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 255, 0, alpha)),
            egui::StrokeKind::Outside,
        );
    }
    if response.has_focus() {
        // A dark gap separates the cyan ring from the bright green fill.
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            0.0,
            Stroke::new(2.0_f32, BACKGROUND),
            egui::StrokeKind::Outside,
        );
        ui.painter().rect_stroke(
            response.rect.expand(4.0),
            0.0,
            Stroke::new(2.0_f32, CYAN),
            egui::StrokeKind::Outside,
        );
    }
}

pub fn heading_glow(ui: &egui::Ui, response: &egui::Response, text: &str) {
    let font = egui::TextStyle::Heading.resolve(ui.style());
    let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, GREEN));
    let painter = ui.painter().with_clip_rect(response.rect.expand(4.0));
    let origin = response.rect.min;
    for offset in [
        egui::vec2(-2.0, 0.0),
        egui::vec2(2.0, 0.0),
        egui::vec2(0.0, -2.0),
        egui::vec2(0.0, 2.0),
    ] {
        painter.galley_with_override_text_color(
            origin + offset,
            galley.clone(),
            Color32::from_rgba_unmultiplied(0, 255, 0, 16),
        );
    }
    if response.hovered() {
        // Chromatic separation on hover, held still rather than animated.
        painter.galley_with_override_text_color(
            origin + egui::vec2(-1.0, 0.0),
            galley.clone(),
            MAGENTA.gamma_multiply(0.45),
        );
        painter.galley_with_override_text_color(
            origin + egui::vec2(1.0, 0.0),
            galley.clone(),
            CYAN.gamma_multiply(0.45),
        );
    }
    painter.galley_with_override_text_color(origin, galley, GREEN);
}

pub fn scanlines(ui: &egui::Ui) {
    let rect = ui.max_rect().intersect(ui.clip_rect());
    if !rect.is_finite() {
        return;
    }
    let mut y = (rect.top() / 4.0).ceil() * 4.0 + 2.0;
    while y < rect.bottom() {
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(0, 255, 0, 4)),
        );
        y += 4.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(color: Color32) -> f64 {
        let channel = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }
    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn normal_text_meets_aa_on_all_surfaces() {
        for bg in [BACKGROUND, SURFACE, INPUT, SELECTION] {
            // Include the maximum scanline tint in contrast measurements.
            let striped = Color32::from_rgb(
                (f32::from(bg.r()) * 245.0 / 255.0).round() as u8,
                (f32::from(bg.g()) * 245.0 / 255.0 + 10.0).round() as u8,
                (f32::from(bg.b()) * 245.0 / 255.0).round() as u8,
            );
            for surface in [bg, striped] {
                for fg in [TEXT, MUTED, GREEN, MAGENTA, CYAN, YELLOW, ERROR_TEXT] {
                    assert!(
                        contrast(fg, surface) >= 4.5,
                        "Text contrast below AA: {fg:?} on {surface:?}"
                    );
                }
            }
        }
        assert!(contrast(Color32::BLACK, GREEN) >= 4.5);
    }
    #[test]
    fn focus_and_boundaries_are_visible() {
        for bg in [BACKGROUND, SURFACE, INPUT, SELECTION] {
            assert!(contrast(CYAN, bg) >= 3.0);
            assert!(contrast(BORDER, bg) >= 3.0);
        }
        assert!(contrast(RED, SURFACE) >= 3.0);
    }
    #[test]
    fn theme_is_terminal_styled_without_decorative_animation() {
        let ctx = egui::Context::default();
        apply(&ctx);
        assert_eq!(ctx.style().animation_time, 0.0);
        assert_eq!(
            ctx.style().text_styles[&egui::TextStyle::Body].family,
            FontFamily::Monospace
        );
        assert_eq!(ctx.style().visuals.widgets.active.bg_stroke.color, CYAN);
    }
}
