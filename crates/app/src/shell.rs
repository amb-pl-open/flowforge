//! Top chrome: app bar, ribbon, and the bottom command/status bar.

use egui::{Align, Align2, CornerRadius, FontId, Layout, RichText, Sense, TextEdit, Vec2};

use crate::icons;
use crate::{FlowForgeApp, Icon, Workspace};
use flowforge_theme as theme;

pub fn app_bar(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let frame = egui::Frame::NONE
        .fill(t.app_bar)
        .inner_margin(egui::Margin::symmetric(10, 2));
    egui::Panel::top("ff_appbar")
        .exact_size(38.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                if let Some(logo) = &app.logo {
                    ui.painter().image(
                        logo.id(),
                        icon_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                } else {
                    icons::paint(
                        ui.painter(),
                        Icon::Box3d,
                        icon_rect.center(),
                        18.0,
                        t.accent,
                    );
                }
                ui.label(
                    RichText::new("FlowForge")
                        .strong()
                        .size(15.0)
                        .color(t.app_bar_text),
                );
                ui.add_space(10.0);

                let tab = egui::Frame::NONE
                    .fill(t.panel)
                    .corner_radius(CornerRadius::same(theme::RADIUS as u8))
                    .inner_margin(egui::Margin::symmetric(14, 4));
                tab.show(ui, |ui| {
                    ui.label(RichText::new(&app.case_name).size(12.5).color(t.text));
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let theme_icon = if app.dark { Icon::Sun } else { Icon::Moon };
                    if icon_button(ui, theme_icon, 18.0).clicked() {
                        app.dark = !app.dark;
                        theme::set_dark(app.dark);
                        theme::apply(ui.ctx());
                    }
                    ui.add_space(6.0);
                    let mode = app.backend.config.mode;
                    theme::chip(ui, mode.label(), t.accent_soft, t.accent);
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Help").size(11.0).color(t.app_bar_text),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        app.status =
                            "Help lives in docs/ — architecture, plan and design language.".into();
                    }
                    ui.add_space(4.0);
                    // TODO(update-notification pass): swap for update::current_version()
                    // once that module lands.
                    ui.label(RichText::new("v0.1").size(10.0).color(t.text_faint));
                });
            });
        });
}

pub fn ribbon(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let frame = egui::Frame::NONE
        .fill(t.toolbar)
        .inner_margin(egui::Margin::symmetric(8, 3));
    egui::Panel::top("ff_ribbon")
        .exact_size(100.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for ws in Workspace::ALL {
                    let active = app.workspace == ws;
                    let text = RichText::new(ws.label()).size(12.0).color(if active {
                        t.text
                    } else {
                        t.text_dim
                    });
                    if ui.selectable_label(active, text).clicked() {
                        app.workspace = ws;
                    }
                }
            });

            ui.add_space(3.0);
            let groups = tools_for(app.workspace);
            ui.horizontal(|ui| {
                for (index, (group, tools)) in groups.iter().enumerate() {
                    if index > 0 {
                        ui.add_space(6.0);
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 52.0), Sense::hover());
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.border);
                        ui.add_space(6.0);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            for (label, icon) in tools {
                                if tool_button(ui, *icon, label).clicked() {
                                    ribbon_action(app, group, label);
                                }
                            }
                        });
                        ui.label(RichText::new(*group).size(9.0).color(t.text_faint));
                    });
                }
            });
        });
}

/// Ribbon buttons that map to a real action; the rest point at the task panel.
fn ribbon_action(app: &mut FlowForgeApp, group: &str, label: &str) {
    use flowforge_openfoam::pipeline::Task;
    match label {
        "blockMesh" => app.start_task(Task::Mesh),
        "Snappy" => {
            if app.case.snappy.is_some() {
                app.start_task(Task::Mesh);
            } else {
                app.status = "This case has no system/snappyHexMeshDict.".into();
            }
        }
        "Quality" => app.start_task(Task::CheckMesh),
        "Run" => app.start_run(),
        "Stop" => app.cancel_run(),
        "ParaView" | "Contour" | "Slice" | "Streamlines" => {
            match flowforge_backend::files::open_in_paraview(&app.case_path) {
                Ok(message) => app.status = format!("{label}: {message}"),
                Err(message) => app.status = message,
            }
            app.log.push(app.status.clone());
        }
        _ => app.status = format!("{group} · {label}: use the task panel on the right."),
    }
}

pub fn status_bar(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let frame = egui::Frame::NONE
        .fill(t.timeline)
        .inner_margin(egui::Margin::symmetric(10, 2));
    egui::Panel::bottom("ff_status")
        .exact_size(30.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(">").monospace().color(t.accent));
                let response = ui.add(
                    TextEdit::singleline(&mut app.command)
                        .desired_width(260.0)
                        .hint_text("Type a command…"),
                );
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    let command = app.command.trim().to_owned();
                    if !command.is_empty() {
                        app.status = format!("Unknown command: {command}");
                    }
                    app.command.clear();
                }
                ui.separator();
                ui.label(RichText::new(&app.status).size(11.0).color(t.text_dim));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let state = if app.is_running() { "running" } else { "idle" };
                    theme::chip(
                        ui,
                        &format!("{} · {}", app.backend.config.mode.label(), state),
                        t.accent_soft,
                        t.accent,
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("iter {}", app.residuals.last_iteration))
                            .monospace()
                            .size(10.5)
                            .color(t.text_dim),
                    );
                });
            });
        });
}

pub(crate) fn icon_button(ui: &mut egui::Ui, icon: Icon, size: f32) -> egui::Response {
    let t = theme::Tokens::get();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size + 10.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), t.hover);
    }
    let ink = if response.hovered() { t.accent } else { t.icon };
    icons::paint(ui.painter(), icon, rect.center(), size, ink);
    response
}

pub(crate) fn tool_button(ui: &mut egui::Ui, icon: Icon, label: &str) -> egui::Response {
    let t = theme::Tokens::get();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(56.0, 48.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), t.hover);
    }
    let ink = if response.hovered() { t.accent } else { t.icon };
    icons::paint(
        ui.painter(),
        icon,
        egui::pos2(rect.center().x, rect.top() + 17.0),
        17.0,
        ink,
    );
    ui.painter().text(
        egui::pos2(rect.center().x, rect.bottom() - 9.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.5),
        t.text_dim,
    );
    response
}

pub(crate) fn section_header(ui: &mut egui::Ui, title: &str) {
    let t = theme::Tokens::get();
    ui.add_space(6.0);
    ui.label(
        RichText::new(title.to_uppercase())
            .size(10.0)
            .strong()
            .color(t.text_dim),
    );
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.border);
    ui.add_space(4.0);
}

pub(crate) fn kv(ui: &mut egui::Ui, key: &str, value: &str) {
    let t = theme::Tokens::get();
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(11.5).color(t.text_dim));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(11.5).monospace().color(t.text));
        });
    });
}

fn tools_for(workspace: Workspace) -> Vec<(&'static str, Vec<(&'static str, Icon)>)> {
    match workspace {
        Workspace::Geometry => vec![
            (
                "CREATE",
                vec![
                    ("Import", Icon::Import),
                    ("Plane", Icon::Plane),
                    ("Box", Icon::Box3d),
                ],
            ),
            ("MODIFY", vec![("Scale", Icon::Scale), ("Move", Icon::Move)]),
            (
                "SELECT",
                vec![("Select", Icon::Select), ("Filter", Icon::Filter)],
            ),
        ],
        Workspace::Mesh => vec![
            (
                "GENERATE",
                vec![("blockMesh", Icon::Mesh), ("Snappy", Icon::Grid)],
            ),
            (
                "CONTROL",
                vec![("Refine", Icon::Gear), ("Quality", Icon::Check)],
            ),
            ("INSPECT", vec![("Patches", Icon::Wall)]),
        ],
        Workspace::Physics => vec![
            (
                "MODEL",
                vec![("Solver", Icon::Gear), ("Turbulence", Icon::Wave)],
            ),
            ("FLUID", vec![("Properties", Icon::Drop)]),
            ("TIME", vec![("Controls", Icon::Clock)]),
        ],
        Workspace::Boundaries => vec![
            (
                "PATCHES",
                vec![
                    ("Inlet", Icon::ArrowIn),
                    ("Outlet", Icon::ArrowOut),
                    ("Walls", Icon::Wall),
                ],
            ),
            ("ASSIGN", vec![("Type", Icon::Gear), ("Values", Icon::Edit)]),
        ],
        Workspace::Solve => vec![
            ("RUN", vec![("Run", Icon::Play), ("Stop", Icon::Stop)]),
            (
                "MONITOR",
                vec![("Residuals", Icon::Chart), ("Log", Icon::File)],
            ),
        ],
        Workspace::Results => vec![
            (
                "VIEW",
                vec![
                    ("Contour", Icon::Wave),
                    ("Slice", Icon::Slice),
                    ("Streamlines", Icon::Flow),
                ],
            ),
            ("EXPORT", vec![("ParaView", Icon::Export)]),
        ],
    }
}
