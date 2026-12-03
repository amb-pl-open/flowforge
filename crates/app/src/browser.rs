//! The left case browser: the tree every CAD/CFD user expects.

use egui::RichText;

use crate::{FlowForgeApp, Workspace};
use flowforge_theme as theme;

pub fn panel(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let case_name = app.case_name.clone();
    let fields: Vec<String> = app.case.fields.iter().map(|f| f.name.clone()).collect();
    let patches = app.case.patch_names();
    let summary = app.case.block_mesh.as_ref().map(|b| b.summary());
    let selected_patch = app.selected_patch.clone();

    let mut clicked: Option<String> = None;
    let mut picked_patch: Option<String> = None;

    let frame = crate::panel_frame(t.panel);
    egui::Panel::left("ff_browser")
        .exact_size(240.0)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.label(
                RichText::new("BROWSER")
                    .size(10.0)
                    .strong()
                    .color(t.text_dim),
            );
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&case_name)
                            .strong()
                            .size(12.0)
                            .color(t.accent),
                    );
                    ui.add_space(6.0);

                    section(ui, "system", &t);
                    for name in ["controlDict", "fvSchemes", "fvSolution"] {
                        if item(ui, name, 1, &t).clicked() {
                            clicked = Some(name.to_string());
                        }
                    }

                    section(ui, "constant", &t);
                    for name in ["transportProperties", "blockMeshDict"] {
                        if item(ui, name, 1, &t).clicked() {
                            clicked = Some(name.to_string());
                        }
                    }

                    section(ui, &format!("0 ({} fields)", fields.len()), &t);
                    for name in &fields {
                        if item(ui, name, 1, &t).clicked() {
                            clicked = Some(name.clone());
                        }
                    }

                    section(ui, &format!("patches ({})", patches.len()), &t);
                    for name in &patches {
                        let selected = selected_patch.as_deref() == Some(name.as_str());
                        if ui
                            .selectable_label(
                                selected,
                                RichText::new(format!("  {name}")).size(11.5).color(t.text),
                            )
                            .clicked()
                        {
                            picked_patch = Some(name.clone());
                        }
                    }
                });

            if let Some(summary) = &summary {
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("MESH").size(10.0).strong().color(t.text_dim));
                ui.add_space(2.0);
                crate::shell::kv(ui, "cells", &summary.cells.to_string());
                crate::shell::kv(ui, "blocks", &summary.blocks.to_string());
                crate::shell::kv(ui, "vertices", &summary.vertices.to_string());
                crate::shell::kv(ui, "patches", &summary.patches.len().to_string());
            }
        });

    if let Some(name) = clicked {
        app.status = format!("Selected {name}");
    }
    if let Some(name) = picked_patch {
        app.selected_patch = Some(name);
        app.workspace = Workspace::Boundaries;
    }
}

fn section(ui: &mut egui::Ui, title: &str, t: &theme::Tokens) {
    ui.add_space(5.0);
    ui.label(RichText::new(title).size(10.0).strong().color(t.text_faint));
}

fn item(ui: &mut egui::Ui, text: &str, indent: usize, t: &theme::Tokens) -> egui::Response {
    let padded = format!("{}{}", " ".repeat(indent * 2), text);
    ui.selectable_label(false, RichText::new(padded).size(11.5).color(t.text))
}
