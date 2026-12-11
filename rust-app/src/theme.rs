//! Quiet native desktop surfaces with a green brand accent and visible focus.
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(13, 13, 13);
pub const SURFACE: Color32 = Color32::from_rgb(13, 24, 16);
pub const INPUT: Color32 = Color32::from_rgb(8, 14, 11);
pub const SELECTION: Color32 = Color32::from_rgb(16, 39, 25);
pub const TEXT: Color32 = Color32::from_rgb(209, 213, 219);
pub const MUTED: Color32 = Color32::from_rgb(166, 187, 168);
pub const GREEN: Color32 = Color32::from_rgb(0, 255, 0);
pub const CYAN: Color32 = Color32::from_rgb(0, 255, 255);
pub const YELLOW: Color32 = Color32::from_rgb(255, 215, 0);
// Lighter error text stays readable on every dark surface.
pub const ERROR_TEXT: Color32 = Color32::from_rgb(255, 138, 155);
pub const DIVIDER: Color32 = Color32::from_rgb(35, 55, 43);
pub const BORDER: Color32 = Color32::from_rgb(105, 124, 113);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = Color32::from_rgb(12, 23, 15);
    visuals.override_text_color = None;
    visuals.hyperlink_color = GREEN;
    visuals.warn_fg_color = YELLOW;
    visuals.error_fg_color = ERROR_TEXT;
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.menu_corner_radius = egui::CornerRadius::same(8);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 16,
        spread: 1,
        color: Color32::from_black_alpha(80),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(80),
    };
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(8);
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
    visuals.widgets.active.fg_stroke.color = TEXT;
    visuals.widgets.open.bg_stroke = Stroke::new(2.0_f32, CYAN);
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    // Keep related controls tight; section spacing is handled by the workspace.
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.interact_size.y = 32.0;
    for font in style.text_styles.values_mut() {
        font.family = FontFamily::Proportional;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, FontId::proportional(22.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
    style.animation_time = 0.0; // No animated glitch, flicker, or decorative motion.
    ctx.set_style(style);
}

pub fn checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str) -> egui::Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
            &mut visuals.widgets.noninteractive,
        ] {
            widget.corner_radius = egui::CornerRadius::same(2);
        }
        ui.checkbox(checked, label)
    })
    .inner
}

pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(Color32::BLACK).strong())
        .fill(GREEN)
        .stroke(Stroke::new(1.0_f32, GREEN))
}

pub fn primary_focus(ui: &egui::Ui, response: &egui::Response) {
    if !response.enabled() {
        return;
    }
    if response.has_focus() {
        // A dark gap separates the cyan ring from the bright green fill.
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            8.0,
            Stroke::new(2.0_f32, BACKGROUND),
            egui::StrokeKind::Outside,
        );
        ui.painter().rect_stroke(
            response.rect.expand(4.0),
            8.0,
            Stroke::new(2.0_f32, CYAN),
            egui::StrokeKind::Outside,
        );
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
            for fg in [TEXT, MUTED, GREEN, CYAN, YELLOW, ERROR_TEXT] {
                assert!(
                    contrast(fg, bg) >= 4.5,
                    "Text contrast below AA: {fg:?} on {bg:?}"
                );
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
    }
    #[test]
    fn theme_uses_readable_type_and_visible_focus_without_decorative_animation() {
        let ctx = egui::Context::default();
        apply(&ctx);
        assert_eq!(ctx.style().animation_time, 0.0);
        assert_eq!(
            ctx.style().text_styles[&egui::TextStyle::Body].family,
            FontFamily::Proportional
        );
        assert_eq!(ctx.style().visuals.widgets.active.bg_stroke.color, CYAN);
    }
}
