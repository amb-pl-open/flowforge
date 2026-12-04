//! The central 3D viewport: grid, domain box, navigation cube and view controls.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::icons::{self, Icon};
use crate::FlowForgeApp;
use flowforge_theme as theme;

const FACES: [([usize; 4], [f32; 3]); 6] = [
    ([0, 1, 3, 2], [0.0, 0.0, -1.0]),
    ([4, 6, 7, 5], [0.0, 0.0, 1.0]),
    ([0, 4, 5, 1], [0.0, -1.0, 0.0]),
    ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
    ([0, 2, 6, 4], [-1.0, 0.0, 0.0]),
    ([1, 5, 7, 3], [1.0, 0.0, 0.0]),
];

pub fn central(app: &mut FlowForgeApp, ui: &mut egui::Ui) {
    let t = theme::Tokens::get();
    let (min, max) = domain_bounds(app);
    let extent = (max[0] - min[0])
        .max(max[1] - min[1])
        .max(max[2] - min[2])
        .max(0.001);
    let center = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];

    let frame = egui::Frame::NONE.fill(t.viewport_top);
    egui::CentralPanel::default().frame(frame).show(ui, |ui| {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::drag());
        let rect = response.rect;
        painter.rect_filled(rect, CornerRadius::ZERO, t.viewport_top);

        if response.dragged() {
            let delta = response.drag_delta();
            app.yaw -= delta.x * 0.008;
            app.pitch = (app.pitch + delta.y * 0.008).clamp(0.08, 1.45);
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                app.zoom = (app.zoom * (1.0 + scroll * 0.0015)).clamp(0.3, 5.0);
            }
        }

        let scale = rect.width().min(rect.height()) * 0.5 / extent * app.zoom;
        let screen_center = rect.center() + Vec2::new(0.0, rect.height() * 0.04);
        let project = |p: [f32; 3]| {
            let v = view(p, app.yaw, app.pitch);
            Pos2::new(
                screen_center.x + v[0] * scale,
                screen_center.y + v[1] * scale,
            )
        };

        if app.show_grid {
            draw_grid(&painter, &project, &center, extent, &t);
        }
        draw_domain(
            &painter,
            &project,
            min,
            max,
            (center, extent),
            app.yaw,
            app.pitch,
            &t,
            !(app.show_surfaces && !app.surfaces.is_empty()),
        );
        if app.show_surfaces && !app.surfaces.is_empty() {
            draw_surfaces(&painter, &project, app, &t, min, max);
        }
        draw_axes(&painter, rect, app.yaw, app.pitch, &t);
        draw_nav_cube(ui, &painter, rect, &t);

        // Top-left overlay.
        painter.text(
            rect.left_top() + Vec2::new(18.0, 14.0),
            Align2::LEFT_TOP,
            &app.case_name,
            FontId::proportional(13.0),
            t.text,
        );
        painter.text(
            rect.left_top() + Vec2::new(18.0, 33.0),
            Align2::LEFT_TOP,
            format!(
                "Domain  {:.2} × {:.2} × {:.2} m",
                max[0] - min[0],
                max[1] - min[1],
                max[2] - min[2]
            ),
            FontId::proportional(10.5),
            t.text_dim,
        );

        // Bottom-centre view controls.
        draw_view_controls(app, ui, &painter, rect, &t);
        painter.text(
            rect.left_bottom() + Vec2::new(18.0, -14.0),
            Align2::LEFT_BOTTOM,
            "drag to orbit  ·  scroll to zoom",
            FontId::proportional(10.0),
            t.text_faint,
        );
    });
}

fn domain_bounds(app: &FlowForgeApp) -> ([f32; 3], [f32; 3]) {
    let Some(mesh) = &app.case.block_mesh else {
        return ([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
    };
    let vertices = mesh.vertices();
    if vertices.is_empty() {
        return ([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            min[axis] = min[axis].min(vertex[axis] as f32);
            max[axis] = max[axis].max(vertex[axis] as f32);
        }
    }
    (min, max)
}

fn view(p: [f32; 3], yaw: f32, pitch: f32) -> [f32; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let x1 = p[0] * cy - p[1] * sy;
    let y1 = p[0] * sy + p[1] * cy;
    let z1 = p[2];
    let screen_y = y1 * sp - z1 * cp;
    let depth = y1 * cp + z1 * sp;
    [x1, screen_y, depth]
}

fn corner(index: usize, min: [f32; 3], max: [f32; 3]) -> [f32; 3] {
    [
        if index & 1 == 0 { min[0] } else { max[0] },
        if index & 2 == 0 { min[1] } else { max[1] },
        if index & 4 == 0 { min[2] } else { max[2] },
    ]
}

fn draw_grid(
    painter: &egui::Painter,
    project: &impl Fn([f32; 3]) -> Pos2,
    center: &[f32; 3],
    extent: f32,
    t: &theme::Tokens,
) {
    let step = (extent / 8.0).max(0.1);
    let n = 10;
    let z = center[2] - extent * 0.5;
    for i in -n..=n {
        let major = i % 5 == 0;
        let color = if major { t.grid_major } else { t.grid };
        let stroke = Stroke::new(if major { 1.0 } else { 0.7 }, color);
        let along_x = [
            [center[0] - n as f32 * step, center[1] + i as f32 * step, z],
            [center[0] + n as f32 * step, center[1] + i as f32 * step, z],
        ];
        let along_y = [
            [center[0] + i as f32 * step, center[1] - n as f32 * step, z],
            [center[0] + i as f32 * step, center[1] + n as f32 * step, z],
        ];
        painter.line_segment([project(along_x[0]), project(along_x[1])], stroke);
        painter.line_segment([project(along_y[0]), project(along_y[1])], stroke);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_domain(
    painter: &egui::Painter,
    project: &impl Fn([f32; 3]) -> Pos2,
    min: [f32; 3],
    max: [f32; 3],
    _center: ([f32; 3], f32),
    yaw: f32,
    pitch: f32,
    t: &theme::Tokens,
    fill_faces: bool,
) {
    let corners: Vec<[f32; 3]> = (0..8).map(|i| corner(i, min, max)).collect();
    let light = [0.3, 0.5, 0.8];

    if fill_faces {
        for (indices, normal) in FACES {
            let normal_view = view(normal, yaw, pitch);
            if normal_view[2] <= 0.0 {
                continue;
            }
            let dot = (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2])
                .clamp(0.0, 1.0);
            let shade = 0.52 + 0.48 * dot;
            let fill = shade_color(t.body, shade);
            let points: Vec<Pos2> = indices.iter().map(|&i| project(corners[i])).collect();
            painter.add(egui::Shape::convex_polygon(
                points,
                fill,
                Stroke::new(1.0, t.body_edge),
            ));
        }
    }

    // Edges on top for a crisp wireframe.
    let edges = [
        (0, 1),
        (1, 3),
        (3, 2),
        (2, 0),
        (4, 5),
        (5, 7),
        (7, 6),
        (6, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (a, b) in edges {
        painter.line_segment(
            [project(corners[a]), project(corners[b])],
            Stroke::new(1.4, t.body_edge),
        );
    }
}

fn draw_surfaces(
    painter: &egui::Painter,
    project: &impl Fn([f32; 3]) -> Pos2,
    app: &FlowForgeApp,
    t: &theme::Tokens,
    min: [f32; 3],
    max: [f32; 3],
) {
    let light = [0.3, 0.5, 0.8];
    let extent = (max[0] - min[0])
        .max(max[1] - min[1])
        .max(max[2] - min[2])
        .max(0.001);
    let max_edge = extent * 0.06;
    let mut faces: Vec<(f32, [Pos2; 3], Color32)> = Vec::new();
    for surface in &app.surfaces {
        if surface.name.to_ascii_lowercase().contains("blade") && !app.show_blades {
            continue;
        }
        let color = surface_color(&surface.name, t);
        for triangle in &surface.triangles {
            let mut inside = true;
            for vertex in triangle {
                for axis in 0..3 {
                    let margin = (max[axis] - min[axis]).max(0.001) * 0.1;
                    if vertex[axis] < min[axis] - margin || vertex[axis] > max[axis] + margin {
                        inside = false;
                    }
                }
            }
            if !inside {
                continue;
            }
            let p0 = triangle[0];
            let p1 = triangle[1];
            let p2 = triangle[2];
            let edge = |a: [f32; 3], b: [f32; 3]| {
                ((a[0] - b[0]) * (a[0] - b[0])
                    + (a[1] - b[1]) * (a[1] - b[1])
                    + (a[2] - b[2]) * (a[2] - b[2]))
                    .sqrt()
            };
            if edge(p0, p1).max(edge(p1, p2)).max(edge(p2, p0)) > max_edge {
                continue;
            }
            let a = project(p0);
            let b = project(p1);
            let c = project(p2);
            let screen_area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if screen_area <= 0.0 {
                continue;
            }
            let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let normal = cross(u, v);
            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if length <= 1e-12 {
                continue;
            }
            let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
            if view(normal, app.yaw, app.pitch)[2] <= 0.0 {
                continue;
            }
            let dot = (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2])
                .abs()
                .clamp(0.0, 1.0);
            let centroid = [
                (p0[0] + p1[0] + p2[0]) / 3.0,
                (p0[1] + p1[1] + p2[1]) / 3.0,
                (p0[2] + p1[2] + p2[2]) / 3.0,
            ];
            let depth = view(centroid, app.yaw, app.pitch)[2];
            faces.push((depth, [a, b, c], shade_color(color, 0.55 + 0.45 * dot)));
        }
    }
    faces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    // One plain triangle mesh, painted far to near. Per-polygon shapes are feathered for
    // anti-aliasing, and on small or thin triangles the feathering throws long spikes.
    let mut mesh = egui::Mesh::default();
    for (_, points, color) in faces {
        let base = mesh.vertices.len() as u32;
        for point in points {
            mesh.colored_vertex(point, color);
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    if !mesh.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
}

fn surface_color(name: &str, t: &theme::Tokens) -> Color32 {
    let name = name.to_ascii_lowercase();
    if name.contains("blade") {
        t.secondary
    } else if name.contains("hub") {
        t.accent
    } else if name.contains("shroud") {
        t.text_dim
    } else if name.contains("bell") {
        t.secondary
    } else if name.contains("plate") {
        t.border
    } else if name.contains("motor") {
        t.text_faint
    } else {
        t.text
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn shade_color(base: Color32, factor: f32) -> Color32 {
    let scale = |c: u8| ((c as f32 * factor).clamp(0.0, 255.0)) as u8;
    Color32::from_rgba_unmultiplied(scale(base.r()), scale(base.g()), scale(base.b()), 210)
}

fn draw_axes(painter: &egui::Painter, rect: Rect, yaw: f32, pitch: f32, _t: &theme::Tokens) {
    let origin = rect.left_bottom() + Vec2::new(48.0, -56.0);
    let len = 26.0;
    let axes = [
        ([1.0, 0.0, 0.0], Color32::from_rgb(225, 70, 60), "X"),
        ([0.0, 1.0, 0.0], Color32::from_rgb(80, 190, 80), "Y"),
        ([0.0, 0.0, 1.0], Color32::from_rgb(70, 130, 240), "Z"),
    ];
    for (dir, color, label) in axes {
        let v = view(dir, yaw, pitch);
        let end = origin + Vec2::new(v[0], v[1]) * len;
        painter.line_segment([origin, end], Stroke::new(1.6, color));
        painter.text(
            end,
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.0),
            color,
        );
    }
}

fn draw_nav_cube(ui: &mut egui::Ui, painter: &egui::Painter, rect: Rect, t: &theme::Tokens) {
    let center = rect.right_top() + Vec2::new(-74.0, 78.0);
    let scale = 17.0;
    let yaw = 0.72;
    let pitch = 0.56;
    let project = |p: [f32; 3]| {
        let v = view(p, yaw, pitch);
        Pos2::new(center.x + v[0] * scale, center.y + v[1] * scale)
    };
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| corner(i, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0]))
        .collect();
    let labels = ["BACK", "TOP", "BOTTOM", "FRONT", "LEFT", "RIGHT"];
    for (face_index, (indices, normal)) in FACES.iter().enumerate() {
        let normal_view = view(*normal, yaw, pitch);
        if normal_view[2] <= 0.0 {
            continue;
        }
        let points: Vec<Pos2> = indices.iter().map(|&i| project(corners[i])).collect();
        let fill = if face_index % 2 == 0 {
            t.panel_header
        } else {
            t.field
        };
        painter.add(egui::Shape::convex_polygon(
            points.clone(),
            fill,
            Stroke::new(1.0, t.border),
        ));
        let centroid = egui::pos2(
            points.iter().map(|p| p.x).sum::<f32>() / points.len() as f32,
            points.iter().map(|p| p.y).sum::<f32>() / points.len() as f32,
        );
        painter.text(
            centroid,
            Align2::CENTER_CENTER,
            labels[face_index],
            FontId::proportional(7.0),
            t.text_dim,
        );
    }

    let nav_rect = Rect::from_center_size(center, Vec2::splat(96.0));
    if ui
        .interact(nav_rect, ui.scope_id().with("ff_navcube"), Sense::click())
        .clicked()
    {
        // The caller resets the view through the control cluster; a click here is a no-op hint.
    }
}

fn draw_view_controls(
    app: &mut FlowForgeApp,
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    t: &theme::Tokens,
) {
    let bar = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - 46.0),
        Vec2::new(196.0, 30.0),
    );
    painter.rect_filled(bar, CornerRadius::same(theme::RADIUS as u8), t.panel);
    painter.rect_stroke(
        bar,
        CornerRadius::same(theme::RADIUS as u8),
        Stroke::new(1.0, t.border),
        egui::StrokeKind::Middle,
    );

    let buttons = [
        ("fit", Icon::Select, "Fit view"),
        ("iso", Icon::Box3d, "Isometric view"),
        ("top", Icon::Plane, "Top view"),
        ("grid", Icon::Grid, "Toggle grid"),
    ];
    let start = bar.center().x - 3.0 * 26.0 - 13.0;
    for (index, (id, icon, tooltip)) in buttons.iter().enumerate() {
        let center = Pos2::new(start + index as f32 * 52.0 + 26.0, bar.center().y);
        let button = Rect::from_center_size(center, Vec2::splat(26.0));
        let response = ui
            .interact(button, ui.scope_id().with(*id), Sense::click())
            .on_hover_text(*tooltip);
        if response.hovered() {
            painter.rect_filled(button, CornerRadius::same(4), t.hover);
        }
        icons::paint(
            painter,
            *icon,
            button.center(),
            15.0,
            if response.hovered() { t.accent } else { t.icon },
        );
        if response.clicked() {
            match *id {
                "fit" => app.reset_view(),
                "iso" => {
                    app.yaw = 0.62;
                    app.pitch = 0.52;
                }
                "top" => {
                    app.yaw = 0.0;
                    app.pitch = 1.45;
                }
                "grid" => app.show_grid = !app.show_grid,
                _ => {}
            }
        }
    }
}
