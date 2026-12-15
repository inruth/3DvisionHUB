use eframe::egui::{self, Color32};

pub const GREEN: Color32 = Color32::from_rgb(80, 180, 100);
pub const RED: Color32 = Color32::from_rgb(225, 85, 75);
pub const BLUE: Color32 = Color32::from_rgb(90, 160, 235);
pub const ORANGE: Color32 = Color32::from_rgb(230, 160, 60);
pub const GRAY: Color32 = Color32::from_rgb(140, 140, 140);

pub fn apply(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
    });
}

pub fn state_color(state: &str) -> Color32 {
    match state {
        "ok" => GREEN,
        "running" => BLUE,
        "failed" => RED,
        "cancelled" | "interrupted" | "not_run" => ORANGE,
        _ => GRAY,
    }
}

pub fn state_text(state: &str) -> egui::RichText {
    egui::RichText::new(state).color(state_color(state)).strong()
}
