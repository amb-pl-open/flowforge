//! Small vector icons drawn with the painter, so the UI needs no image assets.

use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Box3d,
    Plane,
    Grid,
    Mesh,
    Wave,
    Wall,
    Play,
    Stop,
    Chart,
    Folder,
    File,
    Gear,
    Sun,
    Moon,
    Import,
    Export,
    Check,
    Drop,
    ArrowIn,
    ArrowOut,
    Edit,
    Slice,
    Flow,
    Select,
    Clock,
    Filter,
    Scale,
    Move,
}

pub fn paint(painter: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let s = size;
    let h = size * 0.5;
    let stroke = Stroke::new((s * 0.085).max(1.0), color);
    let p = |x: f32, y: f32| center + Vec2::new(x * h, y * h);
    let line = |a: Pos2, b: Pos2| painter.line_segment([a, b], stroke);
    let poly = |pts: Vec<Pos2>| {
        painter.add(Shape::convex_polygon(pts, Color32::TRANSPARENT, stroke));
    };

    match icon {
        Icon::Box3d => {
            let top = vec![p(-0.75, -0.15), p(0.0, -0.6), p(0.75, -0.15), p(0.0, 0.3)];
            poly(top);
            line(p(-0.75, -0.15), p(-0.75, 0.4));
            line(p(0.75, -0.15), p(0.75, 0.4));
            line(p(0.0, 0.3), p(0.0, 0.8));
            line(p(-0.75, 0.4), p(0.0, 0.8));
            line(p(0.75, 0.4), p(0.0, 0.8));
        }
        Icon::Plane => {
            poly(vec![
                p(-0.75, -0.3),
                p(0.15, -0.65),
                p(0.8, 0.1),
                p(-0.1, 0.45),
            ]);
        }
        Icon::Grid => {
            for i in -1..=1 {
                line(p(-0.75, i as f32 * 0.45), p(0.75, i as f32 * 0.45));
                line(p(i as f32 * 0.45, -0.75), p(i as f32 * 0.45, 0.75));
            }
        }
        Icon::Mesh => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-0.75, -0.6), p(0.75, 0.6)),
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
            line(p(-0.75, -0.6), p(0.75, 0.6));
            line(p(0.75, -0.6), p(-0.75, 0.6));
        }
        Icon::Wave => {
            let mut prev = p(-0.8, 0.0);
            for i in 1..=16 {
                let x = -0.8 + 1.6 * i as f32 / 16.0;
                let y = (i as f32 * 0.9).sin() * 0.42;
                let cur = p(x, y);
                line(prev, cur);
                prev = cur;
            }
        }
        Icon::Wall => {
            line(p(-0.8, -0.35), p(0.8, -0.35));
            line(p(-0.8, 0.35), p(0.8, 0.35));
            for i in 0..5 {
                let x = -0.7 + i as f32 * 0.35;
                line(p(x, 0.35), p(x + 0.22, -0.35));
            }
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(-0.45, -0.65), p(0.65, 0.0), p(-0.45, 0.65)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(
                egui::Rect::from_center_size(center, Vec2::splat(s * 0.55)),
                egui::CornerRadius::same(1),
                color,
            );
        }
        Icon::Chart => {
            line(p(-0.75, -0.7), p(-0.75, 0.7));
            line(p(-0.75, 0.7), p(0.8, 0.7));
            let mut prev = p(-0.6, 0.35);
            for i in 1..=6 {
                let cur = p(-0.6 + i as f32 * 0.22, 0.35 - (i as f32 * 0.16).min(0.8));
                line(prev, cur);
                prev = cur;
            }
        }
        Icon::Folder => {
            poly(vec![
                p(-0.8, -0.55),
                p(-0.25, -0.55),
                p(-0.05, -0.35),
                p(0.8, -0.35),
                p(0.8, 0.6),
                p(-0.8, 0.6),
            ]);
        }
        Icon::File => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-0.55, -0.8), p(0.55, 0.8)),
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
            line(p(0.15, -0.8), p(0.55, -0.4));
            line(p(0.15, -0.8), p(0.15, -0.4));
            line(p(0.15, -0.4), p(0.55, -0.4));
        }
        Icon::Gear => {
            painter.circle_stroke(center, s * 0.26, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = Vec2::new(a.cos(), a.sin());
                line(center + d * s * 0.3, center + d * s * 0.44);
            }
        }
        Icon::Sun => {
            painter.circle_stroke(center, s * 0.22, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = Vec2::new(a.cos(), a.sin());
                line(center + d * s * 0.32, center + d * s * 0.46);
            }
        }
        Icon::Moon => {
            painter.circle_filled(center, s * 0.36, color);
            painter.circle_filled(
                center + Vec2::new(s * 0.18, -s * 0.12),
                s * 0.3,
                Color32::TRANSPARENT,
            );
            // Draw a dark cut-out using the panel colour is not available here; outline instead.
            painter.circle_stroke(center, s * 0.36, stroke);
        }
        Icon::Import => {
            line(p(0.0, -0.7), p(0.0, 0.25));
            line(p(-0.4, -0.1), p(0.0, 0.3));
            line(p(0.4, -0.1), p(0.0, 0.3));
            line(p(-0.7, 0.55), p(0.7, 0.55));
        }
        Icon::Export => {
            line(p(0.0, 0.7), p(0.0, -0.25));
            line(p(-0.4, 0.1), p(0.0, -0.3));
            line(p(0.4, 0.1), p(0.0, -0.3));
            line(p(-0.7, 0.7), p(0.7, 0.7));
        }
        Icon::Check => {
            line(p(-0.6, 0.0), p(-0.15, 0.5));
            line(p(-0.15, 0.5), p(0.65, -0.45));
        }
        Icon::Drop => {
            let pts = vec![p(0.0, -0.75), p(0.42, 0.05), p(0.0, 0.7), p(-0.42, 0.05)];
            poly(pts);
        }
        Icon::ArrowIn => {
            line(p(-0.8, 0.0), p(0.45, 0.0));
            line(p(0.05, -0.4), p(0.45, 0.0));
            line(p(0.05, 0.4), p(0.45, 0.0));
            line(p(0.75, -0.6), p(0.75, 0.6));
        }
        Icon::ArrowOut => {
            line(p(0.4, 0.0), p(-0.7, 0.0));
            line(p(-0.3, -0.4), p(-0.7, 0.0));
            line(p(-0.3, 0.4), p(-0.7, 0.0));
            line(p(-0.8, -0.6), p(-0.8, 0.6));
        }
        Icon::Edit => {
            line(p(-0.6, 0.6), p(0.45, -0.55));
            line(p(0.3, -0.7), p(0.6, -0.4));
            line(p(-0.6, 0.6), p(-0.3, 0.5));
        }
        Icon::Slice => {
            poly(vec![
                p(-0.75, -0.4),
                p(0.15, -0.7),
                p(0.8, 0.1),
                p(-0.1, 0.4),
            ]);
            line(p(-0.45, -0.55), p(0.45, 0.25));
        }
        Icon::Flow => {
            for k in 0..3 {
                let off = (k as f32 - 1.0) * 0.35;
                let mut prev = p(-0.8, off);
                for i in 1..=10 {
                    let x = -0.8 + 1.6 * i as f32 / 10.0;
                    let y = off + (i as f32 * 0.7).sin() * 0.12;
                    let cur = p(x, y);
                    line(prev, cur);
                    prev = cur;
                }
            }
        }
        Icon::Select => {
            let rect = egui::Rect::from_min_max(p(-0.7, -0.6), p(0.45, 0.45));
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.add(Shape::convex_polygon(
                vec![
                    p(0.2, 0.2),
                    p(0.8, 0.35),
                    p(0.45, 0.5),
                    p(0.55, 0.8),
                    p(0.35, 0.55),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Clock => {
            painter.circle_stroke(center, s * 0.4, stroke);
            line(center, center + Vec2::new(0.0, -s * 0.24));
            line(center, center + Vec2::new(s * 0.18, s * 0.05));
        }
        Icon::Filter => {
            poly(vec![
                p(-0.75, -0.55),
                p(0.75, -0.55),
                p(0.2, 0.05),
                p(0.2, 0.7),
                p(-0.2, 0.45),
                p(-0.2, 0.05),
            ]);
        }
        Icon::Scale => {
            line(p(-0.8, 0.0), p(0.8, 0.0));
            line(p(-0.5, -0.3), p(-0.8, 0.0));
            line(p(-0.5, 0.3), p(-0.8, 0.0));
            line(p(0.5, -0.3), p(0.8, 0.0));
            line(p(0.5, 0.3), p(0.8, 0.0));
        }
        Icon::Move => {
            line(p(-0.8, 0.0), p(0.8, 0.0));
            line(p(0.0, -0.8), p(0.0, 0.8));
            line(p(-0.55, -0.25), p(-0.8, 0.0));
            line(p(-0.55, 0.25), p(-0.8, 0.0));
            line(p(0.55, -0.25), p(0.8, 0.0));
            line(p(0.55, 0.25), p(0.8, 0.0));
            line(p(-0.25, -0.55), p(0.0, -0.8));
            line(p(0.25, -0.55), p(0.0, -0.8));
            line(p(-0.25, 0.55), p(0.0, 0.8));
            line(p(0.25, 0.55), p(0.0, 0.8));
        }
    }
}
