//! FlowForge look and feel.
//!
//! A dark, blue-grey engineering theme in the family of SolidCraft and FanForge,
//! with a light "workbench" variant for people coming from Ansys. Every colour the
//! UI draws comes from [`Tokens`]; nothing downstream uses raw hex.

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, Stroke};

static DARK: AtomicBool = AtomicBool::new(true);

/// The full palette. Both themes fill the same roles so the UI never asks
/// "which theme am I in?".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub app_bar: Color32,
    pub app_bar_text: Color32,
    pub toolbar: Color32,
    pub panel: Color32,
    pub panel_header: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_ink: Color32,
    /// FanForge's warm orange: flow, heat, and the "run" affordance.
    pub secondary: Color32,
    pub secondary_soft: Color32,
    pub good: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub icon: Color32,
    pub icon_fill: Color32,
    pub hover: Color32,
    pub field: Color32,
    pub dialog_bg: Color32,
    pub dialog_border: Color32,
    pub heading_bg: Color32,
    pub subheading_bg: Color32,
    pub timeline: Color32,
    pub timeline_item: Color32,
    pub timeline_marker: Color32,
    pub viewport_top: Color32,
    pub viewport_bottom: Color32,
    pub grid: Color32,
    pub grid_major: Color32,
    pub body: Color32,
    pub body_edge: Color32,
    pub selection: Color32,
    pub rubber_band: Color32,
    pub overlay: Color32,
    pub chip: Color32,
    /// Residual / convergence series, in draw order.
    pub series: [Color32; 6],
}

impl Default for Tokens {
    fn default() -> Self {
        Self::dark()
    }
}

impl Tokens {
    pub const fn light() -> Tokens {
        Tokens {
            app_bar: Color32::from_rgb(42, 46, 54),
            app_bar_text: Color32::from_rgb(230, 234, 242),
            toolbar: Color32::from_rgb(246, 247, 249),
            panel: Color32::from_rgb(250, 251, 252),
            panel_header: Color32::from_rgb(236, 238, 242),
            border: Color32::from_rgb(208, 212, 220),
            text: Color32::from_rgb(38, 42, 50),
            text_dim: Color32::from_rgb(110, 116, 128),
            text_faint: Color32::from_rgb(150, 156, 168),
            accent: Color32::from_rgb(38, 120, 218),
            accent_hover: Color32::from_rgb(30, 104, 196),
            accent_soft: Color32::from_rgb(214, 230, 250),
            accent_ink: Color32::WHITE,
            secondary: Color32::from_rgb(206, 112, 40),
            secondary_soft: Color32::from_rgba_premultiplied(206, 112, 40, 36),
            good: Color32::from_rgb(30, 150, 96),
            warning: Color32::from_rgb(200, 138, 26),
            error: Color32::from_rgb(208, 59, 59),
            icon: Color32::from_rgb(70, 78, 92),
            icon_fill: Color32::from_rgb(178, 196, 222),
            hover: Color32::from_rgb(226, 234, 246),
            field: Color32::WHITE,
            dialog_bg: Color32::from_rgb(250, 251, 252),
            dialog_border: Color32::from_rgb(208, 212, 220),
            heading_bg: Color32::from_rgb(218, 223, 231),
            subheading_bg: Color32::from_rgb(234, 237, 242),
            timeline: Color32::from_rgb(232, 235, 240),
            timeline_item: Color32::WHITE,
            timeline_marker: Color32::from_rgb(70, 76, 88),
            viewport_top: Color32::from_rgb(240, 243, 247),
            viewport_bottom: Color32::from_rgb(203, 210, 221),
            grid: Color32::from_rgb(205, 211, 220),
            grid_major: Color32::from_rgb(176, 184, 196),
            body: Color32::from_rgb(176, 186, 198),
            body_edge: Color32::from_rgb(40, 44, 52),
            selection: Color32::from_rgb(46, 120, 218),
            rubber_band: Color32::from_rgb(30, 120, 230),
            overlay: Color32::from_rgba_premultiplied(255, 255, 255, 235),
            chip: Color32::from_rgb(38, 120, 218),
            series: [
                Color32::from_rgb(208, 59, 59),
                Color32::from_rgb(38, 120, 218),
                Color32::from_rgb(30, 150, 96),
                Color32::from_rgb(206, 112, 40),
                Color32::from_rgb(120, 92, 200),
                Color32::from_rgb(44, 160, 160),
            ],
        }
    }

    pub const fn dark() -> Tokens {
        Tokens {
            app_bar: Color32::from_rgb(28, 31, 38),
            app_bar_text: Color32::from_rgb(222, 226, 232),
            toolbar: Color32::from_rgb(37, 41, 49),
            panel: Color32::from_rgb(39, 43, 52),
            panel_header: Color32::from_rgb(47, 52, 62),
            border: Color32::from_rgb(63, 69, 82),
            text: Color32::from_rgb(222, 226, 232),
            text_dim: Color32::from_rgb(148, 155, 168),
            text_faint: Color32::from_rgb(108, 116, 130),
            accent: Color32::from_rgb(58, 136, 238),
            accent_hover: Color32::from_rgb(88, 158, 248),
            accent_soft: Color32::from_rgb(42, 70, 110),
            accent_ink: Color32::WHITE,
            secondary: Color32::from_rgb(232, 144, 80),
            secondary_soft: Color32::from_rgba_premultiplied(232, 144, 80, 42),
            good: Color32::from_rgb(96, 204, 116),
            warning: Color32::from_rgb(236, 170, 70),
            error: Color32::from_rgb(240, 100, 96),
            icon: Color32::from_rgb(208, 214, 226),
            icon_fill: Color32::from_rgb(86, 112, 150),
            hover: Color32::from_rgb(54, 61, 74),
            field: Color32::from_rgb(30, 34, 41),
            dialog_bg: Color32::from_rgb(59, 68, 83),
            dialog_border: Color32::from_rgb(72, 83, 99),
            heading_bg: Color32::from_rgb(38, 44, 55),
            subheading_bg: Color32::from_rgb(48, 55, 68),
            timeline: Color32::from_rgb(33, 37, 45),
            timeline_item: Color32::from_rgb(52, 58, 70),
            timeline_marker: Color32::from_rgb(170, 178, 192),
            viewport_top: Color32::from_rgb(46, 52, 64),
            viewport_bottom: Color32::from_rgb(46, 52, 64),
            grid: Color32::from_rgb(59, 65, 76),
            grid_major: Color32::from_rgb(73, 79, 90),
            body: Color32::from_rgb(152, 156, 162),
            body_edge: Color32::from_rgb(16, 16, 18),
            selection: Color32::from_rgb(92, 160, 255),
            rubber_band: Color32::from_rgb(92, 160, 255),
            overlay: Color32::from_rgba_premultiplied(34, 38, 46, 240),
            chip: Color32::from_rgb(59, 101, 168),
            series: [
                Color32::from_rgb(240, 100, 96),
                Color32::from_rgb(88, 158, 248),
                Color32::from_rgb(96, 204, 116),
                Color32::from_rgb(232, 144, 80),
                Color32::from_rgb(168, 132, 240),
                Color32::from_rgb(80, 200, 200),
            ],
        }
    }

    /// The tokens of the current theme.
    pub fn get() -> Tokens {
        if is_dark() {
            Tokens::dark()
        } else {
            Tokens::light()
        }
    }

    /// A residual series colour by index.
    pub fn series(&self, i: usize) -> Color32 {
        self.series[i % self.series.len()]
    }
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

/// Corner radius used across panels, buttons and windows.
pub const RADIUS: f32 = 6.0;

fn visuals(t: &Tokens, dark: bool) -> egui::Visuals {
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = t.panel;
    v.window_fill = t.panel;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.panel_header;
    v.override_text_color = Some(t.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.inactive.bg_fill = t.panel_header;
    v.widgets.inactive.weak_bg_fill = t.panel_header;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.hovered.bg_fill = t.hover;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.active.bg_fill = t.accent_soft;
    v.widgets.active.weak_bg_fill = t.accent_soft;
    v.widgets.open.weak_bg_fill = t.panel_header;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.window_corner_radius = egui::CornerRadius::same(RADIUS as u8);
    v.menu_corner_radius = egui::CornerRadius::same(RADIUS as u8);
    v
}

/// Install the theme on an egui context.
pub fn apply(ctx: &egui::Context) {
    let dark = is_dark();
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.set_visuals(visuals(&Tokens::get(), dark));
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(7.0, 5.0);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        s.spacing.interact_size.y = 22.0;
        s.visuals.window_corner_radius = egui::CornerRadius::same(RADIUS as u8);
    });
}

/// A filled label chip (used for statuses and step numbers).
pub fn chip(ui: &mut egui::Ui, text: &str, fill: Color32, ink: Color32) {
    let t = Tokens::get();
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(11.0),
        ink,
    );
    let pad = egui::vec2(8.0, 3.0);
    let (rect, _) =
        ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(RADIUS as u8), fill);
    ui.painter().galley(
        rect.min + pad,
        galley,
        ink,
    );
    let _ = t;
}
