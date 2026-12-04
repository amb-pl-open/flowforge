//! The right-hand task panel: one form per workspace tab.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, RichText, Sense, Stroke, TextEdit, Vec2};

use crate::shell::{kv, section_header};
use crate::{FlowForgeApp, Residuals, Workspace};
use flowforge_backend::{files, BackendMode};
use flowforge_openfoam::pipeline::Task;
use flowforge_openfoam::writer::value_string;
use flowforge_openfoam::Value;
use flowforge_theme as theme;

pub fn task_panel(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let workspace = app.workspace;
    let frame = crate::panel_frame(t.panel);
    egui::Panel::right("ff_task")
        .exact_size(372.0)
        .resizable(true)
        .frame(frame)
        .show(ui, |ui| {
            ui.label(
                RichText::new(workspace.label().to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(t.text_dim),
            );
            ui.label(
                RichText::new(workspace_blurb(workspace))
                    .size(11.0)
                    .color(t.text_faint),
            );
            ui.add_space(2.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match workspace {
                    Workspace::Geometry => geometry(app, ui),
                    Workspace::Mesh => mesh(app, ui),
                    Workspace::Physics => physics(app, ui),
                    Workspace::Boundaries => boundaries(app, ui),
                    Workspace::Solve => solve(app, ui),
                    Workspace::Results => results(app, ui),
                });
        });
}

fn workspace_blurb(workspace: Workspace) -> &'static str {
    match workspace {
        Workspace::Geometry => "Domain, imports and units.",
        Workspace::Mesh => "Generate the mesh and check its quality.",
        Workspace::Physics => "Solver, turbulence and fluid properties.",
        Workspace::Boundaries => "Patch types and values.",
        Workspace::Solve => "Backend, run control and convergence.",
        Workspace::Results => "Post-processing and export.",
    }
}

fn geometry(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    section_header(ui, "CASE");
    let path = app.case_path.clone();
    ui.add(
        TextEdit::singleline(&mut app.case_path)
            .desired_width(f32::INFINITY)
            .hint_text("case folder"),
    );
    ui.horizontal(|ui| {
        if ui.button("Open").clicked() {
            app.open_case(path.clone());
        }
        if ui.button("Save").clicked() {
            app.save_case(None);
        }
        if ui.button("Demo case").clicked() {
            app.load_demo();
        }
    });
    ui.label(crate::muted(
        "Open a case folder containing system/, constant/ and 0/.",
    ));

    section_header(ui, "Domain");
    let (dimensions, vertices) = match &app.case.block_mesh {
        Some(mesh) => {
            let vertices = mesh.vertices();
            if vertices.is_empty() {
                ([0.0f32; 3], 0)
            } else {
                let mut min = [f32::INFINITY; 3];
                let mut max = [f32::NEG_INFINITY; 3];
                for v in &vertices {
                    for axis in 0..3 {
                        min[axis] = min[axis].min(v[axis] as f32);
                        max[axis] = max[axis].max(v[axis] as f32);
                    }
                }
                (
                    [max[0] - min[0], max[1] - min[1], max[2] - min[2]],
                    vertices.len(),
                )
            }
        }
        None => ([0.0; 3], 0),
    };
    kv(ui, "length", &format!("{:.3} m", dimensions[0]));
    kv(ui, "width", &format!("{:.3} m", dimensions[1]));
    kv(ui, "height", &format!("{:.3} m", dimensions[2]));
    kv(ui, "vertices", &vertices.to_string());

    section_header(ui, "Import geometry");
    ui.label(crate::muted(
        "STL surfaces go to constant/triSurface for snappyHexMesh. Export STEP or other CAD \
         to STL first (one file per surface region).",
    ));
    ui.add_space(4.0);
    ui.add(
        TextEdit::singleline(&mut app.stl_path)
            .desired_width(f32::INFINITY)
            .hint_text("/path/to/part.stl"),
    );
    ui.horizontal(|ui| {
        let can_import = !app.case_path.starts_with('(') && !app.stl_path.trim().is_empty();
        if ui
            .add_enabled(can_import, egui::Button::new("Import STL"))
            .on_disabled_hover_text("Open or save the case to a folder, then give an STL path.")
            .clicked()
        {
            match files::import_stl(&app.case_path, &app.stl_path) {
                Ok(message) => {
                    app.log.push(message.clone());
                    app.status = message;
                    let path = std::path::PathBuf::from(&app.case_path);
                    app.surfaces = crate::load_surfaces(&path);
                    app.show_surfaces = !app.surfaces.is_empty();
                    app.hidden_surfaces = crate::zone_surfaces(&app.case).into_iter().collect();
                    if app.case.snappy.is_none() {
                        app.log.push(
                            "This case has no system/snappyHexMeshDict yet; add one to mesh around the STL."
                                .into(),
                        );
                    }
                }
                Err(err) => {
                    app.log.push(err.clone());
                    app.status = err;
                }
            }
        }
    });
    if !app.surfaces.is_empty() {
        section_header(ui, "Surfaces");
        let zones = crate::zone_surfaces(&app.case);
        for surface in &app.surfaces {
            let mut visible = !app.hidden_surfaces.contains(&surface.name);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut visible, &surface.name).changed() {
                    if visible {
                        app.hidden_surfaces.remove(&surface.name);
                    } else {
                        app.hidden_surfaces.insert(surface.name.clone());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let zone = if zones.contains(&surface.name) {
                        "zone · "
                    } else {
                        ""
                    };
                    ui.label(crate::muted(&format!(
                        "{zone}{} triangles",
                        surface.triangles.len()
                    )));
                });
            });
        }
        if !zones.is_empty() {
            ui.label(crate::muted(
                "Zone surfaces (cellZone/faceZone in snappyHexMeshDict) start hidden.",
            ));
        }
    }

    section_header(ui, "Units");
    ui.label(
        RichText::new("Lengths are metres; velocities m/s; pressure m²/s².")
            .size(11.0)
            .color(theme::Tokens::get().text_dim),
    );
}

fn mesh(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    if let Some(summary) = app.case.block_mesh.as_ref().map(|mesh| mesh.summary()) {
        section_header(ui, "Summary");
        kv(ui, "cells", &summary.cells.to_string());
        kv(ui, "blocks", &summary.blocks.to_string());
        kv(ui, "vertices", &summary.vertices.to_string());
        kv(ui, "patches", &summary.patches.len().to_string());

        section_header(ui, "Patches");
        let patches = summary.patches.clone();
        egui::Grid::new("mesh_patch_grid")
            .num_columns(3)
            .striped(true)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                let t = theme::Tokens::get();
                for header in ["name", "type", "faces"] {
                    ui.label(RichText::new(header).size(10.0).color(t.text_faint));
                }
                ui.end_row();
                for patch in &patches {
                    ui.label(RichText::new(&patch.name).size(11.0).color(t.text));
                    ui.label(
                        RichText::new(&patch.patch_type)
                            .size(11.0)
                            .monospace()
                            .color(t.text_dim),
                    );
                    ui.label(
                        RichText::new(patch.face_count.to_string())
                            .size(11.0)
                            .monospace()
                            .color(t.text_dim),
                    );
                    ui.end_row();
                }
            });
    } else {
        ui.label(crate::muted("No constant/blockMeshDict in this case."));
    }

    let t = theme::Tokens::get();
    section_header(ui, "Generate");
    let layout = app.mesh_layout();
    kv(ui, "method", layout.method());
    kv(ui, "backend", app.backend.config.mode.label());
    let steps = app.task_steps(Task::Mesh);
    ui.label(crate::muted(&steps.join(" → ")));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let generate = egui::Button::new(
            RichText::new("Generate mesh")
                .size(12.5)
                .color(Color32::WHITE),
        )
        .fill(t.secondary)
        .min_size(Vec2::new(120.0, 26.0));
        if ui
            .add_enabled(
                !app.is_running() && !layout.mesh_steps().is_empty(),
                generate,
            )
            .clicked()
        {
            app.start_task(Task::Mesh);
        }
        if ui
            .add_enabled(!app.is_running(), egui::Button::new("Check mesh"))
            .clicked()
        {
            app.start_task(Task::CheckMesh);
        }
    });
    if app.backend.config.mode == BackendMode::Demo {
        ui.label(crate::muted(
            "Demo backend: steps are simulated. Pick Local or Remote in Solve to mesh for real.",
        ));
    }

    section_header(ui, "Quality");
    match &app.mesh_report {
        None => {
            ui.label(crate::muted(
                "Run Generate mesh or Check mesh to see checkMesh's report.",
            ));
        }
        Some(report) => {
            let (verdict, colour) = match report.ok {
                Some(true) => ("Mesh OK", t.good),
                Some(false) => ("Failed mesh checks", t.error),
                None => ("No verdict in the log", t.warning),
            };
            ui.label(RichText::new(verdict).size(12.5).strong().color(colour));
            let count = |v: Option<u64>| v.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
            kv(ui, "cells", &count(report.cells));
            kv(ui, "faces", &count(report.faces));
            kv(ui, "points", &count(report.points));
            let metric = |ui: &mut egui::Ui, name: &str, value: Option<f64>, limit: f64| {
                if let Some(value) = value {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).size(11.0).color(t.text_dim));
                        let colour = if value > limit { t.warning } else { t.text };
                        ui.label(
                            RichText::new(format!("{value:.3}"))
                                .size(11.0)
                                .monospace()
                                .color(colour),
                        );
                        ui.label(
                            RichText::new(format!("(guide < {limit})"))
                                .size(10.0)
                                .color(t.text_faint),
                        );
                    });
                }
            };
            metric(
                ui,
                "max non-orthogonality",
                report.max_non_orthogonality,
                70.0,
            );
            metric(ui, "max skewness", report.max_skewness, 4.0);
            metric(ui, "max aspect ratio", report.max_aspect_ratio, 1000.0);
            if let Some(avg) = report.average_non_orthogonality {
                kv(ui, "avg non-orthogonality", &format!("{avg:.2}"));
            }
            for failure in &report.failures {
                ui.label(
                    RichText::new(format!("✖ {failure}"))
                        .size(11.0)
                        .color(t.error),
                );
            }
        }
    }
}

fn physics(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    section_header(ui, "Solver");
    let applications = ["simpleFoam", "pimpleFoam", "icoFoam", "potentialFoam"];
    let previous = app.application.clone();
    ui.horizontal(|ui| {
        ui.label(RichText::new("application").size(11.0).color(t.text_dim));
        egui::ComboBox::from_id_salt("ff_application")
            .selected_text(app.application.clone())
            .show_ui(ui, |ui| {
                for application in applications {
                    ui.selectable_value(&mut app.application, application.to_string(), application);
                }
            });
    });
    if app.application != previous {
        if let Some(control) = &mut app.case.control_dict {
            control.set_application(&app.application);
        }
        app.status = format!("Solver set to {}.", app.application);
    }

    ui.horizontal(|ui| {
        ui.label(RichText::new("end time").size(11.0).color(t.text_dim));
        ui.add(TextEdit::singleline(&mut app.end_time).desired_width(80.0));
        if ui.button("Apply").clicked() {
            match app.end_time.trim().parse::<f64>() {
                Ok(value) => {
                    if let Some(control) = &mut app.case.control_dict {
                        control.set_end_time(value);
                    }
                    app.status = format!("End time set to {value}.");
                }
                Err(_) => app.status = "End time must be a number.".into(),
            }
        }
    });

    section_header(ui, "Turbulence");
    let models = ["laminar", "kEpsilon", "kOmegaSST", "SpalartAllmaras"];
    if app.case.turbulence.is_some() {
        let previous = app.turbulence.clone();
        egui::ComboBox::from_id_salt("ff_turbulence")
            .selected_text(app.turbulence.clone())
            .show_ui(ui, |ui| {
                for model in models {
                    ui.selectable_value(&mut app.turbulence, model.to_string(), model);
                }
            });
        if app.turbulence != previous {
            if let Some(props) = &mut app.case.turbulence {
                props.set_model(&app.turbulence);
            }
            app.status = format!("Turbulence model set to {}.", app.turbulence);
        }
    } else {
        ui.horizontal(|ui| {
            ui.add_enabled_ui(false, |ui| {
                egui::ComboBox::from_id_salt("ff_turbulence")
                    .selected_text(app.turbulence.clone())
                    .show_ui(ui, |ui| {
                        for model in models {
                            ui.selectable_value(&mut app.turbulence, model.to_string(), model);
                        }
                    });
            })
            .response
            .on_hover_text("this case has no constant/turbulenceProperties");
            if ui.button("Create turbulenceProperties").clicked() {
                app.case.turbulence = Some(flowforge_openfoam::TurbulenceProperties {
                    raw: flowforge_openfoam::Dict::new(),
                });
                app.case
                    .turbulence
                    .as_mut()
                    .unwrap()
                    .set_model(&app.turbulence);
                app.status = "Created constant/turbulenceProperties.".into();
            }
        });
    }

    if let Some(decompose) = &mut app.case.decompose_par {
        let mut subdomains = decompose.get_f64("numberOfSubdomains").unwrap_or(1.0) as u32;
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1);
        ui.horizontal(|ui| {
            ui.label(RichText::new("subdomains").size(11.0).color(t.text_dim));
            if ui
                .add(egui::DragValue::new(&mut subdomains).range(1..=256))
                .changed()
            {
                decompose.set_number("numberOfSubdomains", subdomains as f64);
            }
            if subdomains > cores {
                ui.label(
                    RichText::new(format!(
                        "{subdomains} subdomains on {cores} cores — mpirun will oversubscribe"
                    ))
                    .size(10.0)
                    .color(t.text_faint),
                );
            }
        });
    }

    section_header(ui, "Materials");
    ui.horizontal(|ui| {
        ui.label(RichText::new("library").size(11.0).color(t.text_dim));
        egui::ComboBox::from_id_salt("ff_material")
            .selected_text("choose a fluid…")
            .show_ui(ui, |ui| {
                // Kinematic viscosity (m²/s) and density (kg/m³) at 1 atm.
                for (name, nu, rho) in [
                    ("Air, 20 °C", "1.516e-05", "1.204"),
                    ("Air, 35 °C", "1.655e-05", "1.146"),
                    ("Water, 20 °C", "1.004e-06", "998.2"),
                    ("Water, 40 °C", "6.58e-07", "992.2"),
                ] {
                    if ui.selectable_label(false, name).clicked() {
                        app.nu = nu.into();
                        app.rho = rho.into();
                        app.status = format!("{name}: press Apply to write transportProperties.");
                    }
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("nu").size(11.0).color(t.text_dim));
        ui.add(TextEdit::singleline(&mut app.nu).desired_width(80.0));
        ui.label(RichText::new("rho").size(11.0).color(t.text_dim));
        ui.add(TextEdit::singleline(&mut app.rho).desired_width(80.0));
    });
    if ui.button("Apply fluid properties").clicked() {
        if let Some(transport) = &mut app.case.transport {
            transport.set_str("nu", app.nu.trim());
            transport.set_str("rho", app.rho.trim());
        }
        app.status = "Fluid properties written to transportProperties.".into();
    }

    if let Some(schemes) = &app.case.fv_schemes {
        section_header(ui, "Discretisation");
        for category in ["ddtSchemes", "gradSchemes", "divSchemes"] {
            let entries = schemes.schemes(category);
            if let Some((_, scheme)) = entries.first() {
                kv(ui, category, scheme);
            }
        }
    }
}

fn boundaries(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let patches = app.case.patch_names();
    if patches.is_empty() {
        ui.label(crate::muted("No patches found in the 0/ fields."));
        return;
    }

    section_header(ui, "Patch");
    for name in &patches {
        let selected = app.selected_patch.as_deref() == Some(name.as_str());
        if ui
            .selectable_label(selected, RichText::new(name).size(11.5))
            .clicked()
        {
            app.selected_patch = Some(name.clone());
        }
    }

    let Some(patch) = app.selected_patch.clone() else {
        return;
    };

    section_header(ui, "Condition");
    let fields: Vec<String> = app
        .case
        .fields
        .iter()
        .map(|field| field.name.clone())
        .collect();
    ui.horizontal(|ui| {
        ui.label(RichText::new("field").size(11.0).color(t.text_dim));
        egui::ComboBox::from_id_salt("ff_bc_field")
            .selected_text(app.bc_field.clone())
            .show_ui(ui, |ui| {
                for field in &fields {
                    ui.selectable_value(&mut app.bc_field, field.clone(), field);
                }
            });
    });

    const BC_TYPES: [&str; 12] = [
        "fixedValue",
        "zeroGradient",
        "noSlip",
        "slip",
        "inletOutlet",
        "outletInlet",
        "pressureInletOutletVelocity",
        "symmetry",
        "wall",
        "kqRWallFunction",
        "epsilonWallFunction",
        "nutkWallFunction",
    ];

    if let Some(index) = app.case.fields.iter().position(|f| f.name == app.bc_field) {
        let previous = app.case.fields[index]
            .patch_type(&patch)
            .unwrap_or("")
            .to_owned();
        let mut selected = previous.clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("type").size(11.0).color(t.text_dim));
            egui::ComboBox::from_id_salt("ff_bc_type")
                .selected_text(selected.clone())
                .show_ui(ui, |ui| {
                    for bc in BC_TYPES {
                        ui.selectable_value(&mut selected, bc.to_string(), bc);
                    }
                });
        });
        if selected != previous {
            app.case.fields[index].set_patch_type(&patch, &selected);
            app.status = format!("{}/{} → {}.", app.bc_field, patch, selected);
        }

        let current = app.case.fields[index]
            .patch_value(&patch, "value")
            .map(value_string)
            .unwrap_or_else(|| "—".into());
        kv(ui, "value", &current);

        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut app.bc_value).desired_width(150.0));
            if ui.button("Set uniform").clicked() {
                let value = parse_value_text(app.bc_value.trim());
                app.case.fields[index].set_patch_uniform(&patch, "value", value);
                app.status = format!("{}/{} value updated.", app.bc_field, patch);
            }
        });
    }

    section_header(ui, "All fields");
    egui::Grid::new("bc_grid")
        .num_columns(2)
        .striped(true)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            for field in &app.case.fields {
                ui.label(RichText::new(&field.name).size(11.0).color(t.text));
                ui.label(
                    RichText::new(field.patch_type(&patch).unwrap_or("—"))
                        .size(11.0)
                        .monospace()
                        .color(t.text_dim),
                );
                ui.end_row();
            }
        });
}

fn solve(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    section_header(ui, "Backend");
    for mode in [BackendMode::Demo, BackendMode::Local, BackendMode::Remote] {
        ui.horizontal(|ui| {
            if ui
                .radio(app.backend.config.mode == mode, mode.label())
                .clicked()
            {
                app.backend.config.mode = mode;
                app.status = format!("Backend: {}.", mode.label());
            }
            ui.label(
                RichText::new(backend_hint(mode))
                    .size(10.0)
                    .color(t.text_faint),
            );
        });
    }
    if app.backend.config.mode == BackendMode::Remote {
        ui.horizontal(|ui| {
            ui.label(RichText::new("url").size(11.0).color(t.text_dim));
            ui.add(TextEdit::singleline(&mut app.remote_url).desired_width(220.0));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("case").size(11.0).color(t.text_dim));
            ui.add(
                TextEdit::singleline(&mut app.remote_case)
                    .desired_width(220.0)
                    .hint_text("case folder on the server"),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("token").size(11.0).color(t.text_dim));
            ui.add(
                TextEdit::singleline(&mut app.remote_token)
                    .desired_width(220.0)
                    .password(true)
                    .hint_text("optional bearer token"),
            );
        });
        app.backend.config.remote_url = app.remote_url.clone();
        app.backend.config.remote_token = app.remote_token.clone();
    }
    if app.backend.config.mode == BackendMode::Local {
        ui.horizontal(|ui| {
            ui.label(RichText::new("case dir").size(11.0).color(t.text_dim));
            ui.add(TextEdit::singleline(&mut app.case_path).desired_width(220.0));
        });
    }

    section_header(ui, "Run");
    kv(ui, "solver", &app.application);
    if !app.mesh_layout().mesh_steps().is_empty() {
        ui.checkbox(&mut app.mesh_before_solve, "Generate mesh before solving");
    }
    ui.label(crate::muted(&app.task_steps(Task::Solve).join(" → ")));
    match app.backend.config.mode {
        BackendMode::Local => {
            ui.label(crate::muted(
                "Edits are saved to the case folder before the run starts.",
            ));
        }
        BackendMode::Remote => {
            ui.label(crate::muted(
                "Remote runs the case folder already on the server; edits here are not uploaded.",
            ));
        }
        BackendMode::Demo => {}
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let run = egui::Button::new(RichText::new("▶  Run").size(12.5).color(Color32::WHITE))
            .fill(t.secondary)
            .min_size(Vec2::new(96.0, 28.0));
        if ui.add_enabled(!app.is_running(), run).clicked() {
            app.start_run();
        }
        let stop = egui::Button::new("Stop").min_size(Vec2::new(64.0, 28.0));
        if ui.add_enabled(app.is_running(), stop).clicked() {
            app.cancel_run();
        }
    });

    section_header(ui, "Residuals");
    residual_chart(ui, &app.residuals);

    section_header(ui, "Log");
    log_view(ui, &app.log);
}

fn results(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    section_header(ui, "Last run");
    if let Some(success) = app.last_success {
        kv(
            ui,
            "status",
            if success {
                "finished"
            } else {
                "finished with errors"
            },
        );
    }
    kv(ui, "iteration", &app.residuals.last_iteration.to_string());
    for (name, points) in app.residuals.series.iter().take(6) {
        if let Some((_, value)) = points.last() {
            kv(ui, &format!("{name} residual"), &format!("{value:.2e}"));
        }
    }

    section_header(ui, "Solution data");
    ui.horizontal(|ui| {
        if ui
            .add_enabled(app.results_job.is_none(), egui::Button::new("Refresh"))
            .clicked()
        {
            app.refresh_results();
        }
        if app.results_job.is_some() {
            ui.spinner();
        }
    });
    if let Some(err) = &app.results_error {
        ui.label(RichText::new(err).size(11.0).color(t.warning));
    }
    if let Some(scan) = &app.results {
        kv(ui, "time steps", &scan.times.len().to_string());
        if let Some(latest) = &scan.latest {
            kv(ui, "latest", latest);
        }
        if !scan.fields.is_empty() {
            ui.add_space(4.0);
            egui::Grid::new("results_field_grid")
                .num_columns(5)
                .striped(true)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    for header in ["field", "kind", "min", "max", "mean"] {
                        ui.label(RichText::new(header).size(10.0).color(t.text_faint));
                    }
                    ui.end_row();
                    for field in &scan.fields {
                        ui.label(RichText::new(&field.name).size(11.0).color(t.text));
                        let kind = if field.kind == "vector" {
                            "|vector|".to_owned()
                        } else {
                            field.kind.clone()
                        };
                        ui.label(RichText::new(kind).size(10.5).color(t.text_dim));
                        for value in [field.min, field.max, field.mean] {
                            ui.label(
                                RichText::new(format!("{value:.4e}"))
                                    .size(10.5)
                                    .monospace()
                                    .color(t.text_dim),
                            );
                        }
                        ui.end_row();
                    }
                });
        } else if scan.latest.as_deref() == Some("0") || scan.latest.is_none() {
            ui.label(crate::muted(
                "No solved time steps yet: run the solver first.",
            ));
        }
        if !scan.skipped.is_empty() {
            egui::CollapsingHeader::new(format!("{} files not summarised", scan.skipped.len()))
                .id_salt("results_skipped")
                .show(ui, |ui| {
                    for line in &scan.skipped {
                        ui.label(RichText::new(line).size(10.0).color(t.text_faint));
                    }
                });
        }
        kv(ui, "VTK/", if scan.vtk { "written" } else { "not yet" });
    }

    section_header(ui, "Post-processing");
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!app.is_running(), egui::Button::new("Export VTK"))
            .on_hover_text("foamToVTK -latestTime on the selected backend")
            .clicked()
        {
            app.start_task(Task::ExportVtk);
        }
        let local_case = !app.case_path.starts_with('(');
        if ui
            .add_enabled(local_case, egui::Button::new("Open in ParaView"))
            .on_disabled_hover_text("Open a case folder on this machine first.")
            .clicked()
        {
            match files::open_in_paraview(&app.case_path) {
                Ok(message) | Err(message) => {
                    app.log.push(message.clone());
                    app.status = message;
                }
            }
        }
    });
    ui.label(crate::muted(
        "Contours, slices and streamlines: open the case in ParaView. For a remote case, \
         Export VTK writes VTK/ on the server; copy it here to view.",
    ));

    section_header(ui, "Residuals");
    residual_chart(ui, &app.residuals);
}

fn backend_hint(mode: BackendMode) -> &'static str {
    match mode {
        BackendMode::Demo => "synthetic solver, no install",
        BackendMode::Local => "this machine",
        BackendMode::Remote => "HTTP service",
    }
}

pub(crate) fn residual_chart(ui: &mut egui::Ui, residuals: &Residuals) {
    let t = theme::Tokens::get();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 190.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), t.field);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, t.border),
        egui::StrokeKind::Middle,
    );

    if residuals.series.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No residual data yet — run the solver.",
            FontId::proportional(11.0),
            t.text_faint,
        );
        return;
    }

    let plot = rect.shrink2(Vec2::new(36.0, 16.0));
    let x_max = residuals.last_iteration.max(1) as f32;
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for (_, points) in &residuals.series {
        for (_, value) in points {
            // An exact or near-zero residual (a field that did not need solving) would
            // stretch the axis down to the clamp; it is drawn at the bottom instead.
            if *value < 1e-10 {
                continue;
            }
            let log = value.log10();
            low = low.min(log);
            high = high.max(log);
        }
    }
    if !low.is_finite() {
        low = -6.0;
        high = 0.0;
    }
    let low = low.floor() - 1.0;
    let high = high.ceil();
    let span = (high - low).max(1.0);

    let map = |iteration: u64, value: f64| -> Pos2 {
        let fx = iteration as f32 / x_max;
        let fy = ((value.max(1e-12).log10().max(low) - low) / span) as f32;
        Pos2::new(
            plot.left() + fx * plot.width(),
            plot.bottom() - fy * plot.height(),
        )
    };

    let mut decade = low;
    while decade <= high {
        let y = plot.bottom() - ((decade - low) / span) as f32 * plot.height();
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(0.5, t.grid),
        );
        painter.text(
            Pos2::new(plot.left() - 4.0, y),
            Align2::RIGHT_CENTER,
            format!("1e{}", decade as i32),
            FontId::monospace(8.0),
            t.text_faint,
        );
        decade += 1.0;
    }
    painter.text(
        Pos2::new(plot.left(), plot.bottom() + 2.0),
        Align2::LEFT_TOP,
        "0",
        FontId::monospace(8.0),
        t.text_faint,
    );
    painter.text(
        Pos2::new(plot.right(), plot.bottom() + 2.0),
        Align2::RIGHT_TOP,
        format!("{}", x_max as u64),
        FontId::monospace(8.0),
        t.text_faint,
    );

    for (index, (name, points)) in residuals.series.iter().enumerate() {
        let color = t.series(index);
        let mut previous: Option<Pos2> = None;
        for (iteration, value) in points {
            let point = map(*iteration, *value);
            if let Some(prev) = previous {
                painter.line_segment([prev, point], Stroke::new(1.5, color));
            }
            previous = Some(point);
        }
        let legend_y = plot.top() + 8.0 + index as f32 * 12.0;
        painter.line_segment(
            [
                Pos2::new(plot.left() + 6.0, legend_y),
                Pos2::new(plot.left() + 18.0, legend_y),
            ],
            Stroke::new(2.0, color),
        );
        painter.text(
            Pos2::new(plot.left() + 22.0, legend_y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(9.0),
            t.text_dim,
        );
    }
}

fn log_view(ui: &mut egui::Ui, log: &[String]) {
    let t = theme::Tokens::get();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), t.field);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, t.border),
        egui::StrokeKind::Middle,
    );
    let line_height = 12.0;
    let visible = (rect.height() / line_height) as usize;
    let tail: Vec<&String> = log.iter().rev().take(visible).rev().collect();
    for (index, line) in tail.iter().enumerate() {
        let clipped: String = line.chars().take(72).collect();
        painter.text(
            Pos2::new(
                rect.left() + 6.0,
                rect.top() + 4.0 + index as f32 * line_height,
            ),
            Align2::LEFT_TOP,
            clipped,
            FontId::monospace(9.0),
            t.text_dim,
        );
    }
}

fn parse_value_text(text: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.starts_with('(') && trimmed.ends_with(')') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut values = Vec::new();
        let mut ok = true;
        for part in inner.split_whitespace() {
            match part.parse::<f64>() {
                Ok(value) => values.push(Value::Number(value, part.to_string())),
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        if ok && !values.is_empty() {
            return Value::List(values);
        }
    }
    if let Ok(value) = trimmed.parse::<f64>() {
        return Value::Number(value, trimmed.to_string());
    }
    Value::Word(trimmed.to_string())
}
