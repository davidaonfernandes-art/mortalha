//! Ícones vetoriais desenhados com o painter (sem fontes de ícones).

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    News,
    Settings,
    Logs,
    Refresh,
    Folder,
    Copy,
    Minimize,
    Close,
    Check,
    Alert,
    Play,
    Download,
    Trash,
    ChevronRight,
    Sparkles,
    Clock,
    DownloadCloud,
}

fn p(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y)
}

fn poly(painter: &Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke, closed: bool) {
    let mut v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(rect, x, y)).collect();
    if closed {
        if let Some(&first) = v.first() {
            v.push(first);
        }
    }
    painter.add(Shape::line(v, stroke));
}

pub fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32, width: f32) {
    let s = Stroke::new(width, color);
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    match icon {
        Icon::Home => {
            poly(painter, rect, &[(0.08, 0.52), (0.5, 0.12), (0.92, 0.52)], s, false);
            poly(
                painter,
                rect,
                &[(0.22, 0.44), (0.22, 0.88), (0.78, 0.88), (0.78, 0.44)],
                s,
                false,
            );
            poly(painter, rect, &[(0.42, 0.88), (0.42, 0.64), (0.58, 0.64), (0.58, 0.88)], s, false);
        }
        Icon::News => {
            painter.rect_stroke(
                Rect::from_min_max(p(rect, 0.16, 0.12), p(rect, 0.84, 0.88)),
                egui::CornerRadius::same(2),
                s,
                egui::StrokeKind::Middle,
            );
            for y in [0.34, 0.52, 0.70] {
                let x2 = if y > 0.6 { 0.58 } else { 0.7 };
                painter.line_segment([p(rect, 0.3, y), p(rect, x2, y)], s);
            }
        }
        Icon::Settings => {
            let r = w.min(h);
            painter.circle_stroke(c, r * 0.17, s);
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32) / 8.0 + 0.3927;
                let (sn, cs) = a.sin_cos();
                let d = vec2(cs, sn);
                painter.line_segment([c + d * r * 0.27, c + d * r * 0.42], s);
            }
        }
        Icon::Logs => {
            painter.rect_stroke(
                Rect::from_min_max(p(rect, 0.1, 0.14), p(rect, 0.9, 0.86)),
                egui::CornerRadius::same(2),
                s,
                egui::StrokeKind::Middle,
            );
            poly(painter, rect, &[(0.27, 0.36), (0.44, 0.5), (0.27, 0.64)], s, false);
            painter.line_segment([p(rect, 0.52, 0.66), p(rect, 0.72, 0.66)], s);
        }
        Icon::Refresh => {
            let r = w.min(h) * 0.34;
            let mut pts = Vec::new();
            let start = -0.6f32;
            let end = 4.6f32;
            let n = 30;
            for i in 0..=n {
                let a = start + (end - start) * (i as f32) / (n as f32);
                pts.push(c + vec2(a.cos(), a.sin()) * r);
            }
            painter.add(Shape::line(pts.clone(), s));
            // ponta da seta no início do arco
            let a = start;
            let dir = vec2(-a.sin(), a.cos()) * -1.0;
            let tip = c + vec2(a.cos(), a.sin()) * r;
            let normal = vec2(dir.y, -dir.x);
            let back = tip - dir * (w * 0.2);
            painter.line_segment([tip, back + normal * (w * 0.16)], s);
            painter.line_segment([tip, back - normal * (w * 0.16)], s);
        }
        Icon::Folder => {
            poly(
                painter,
                rect,
                &[
                    (0.1, 0.3),
                    (0.4, 0.3),
                    (0.48, 0.4),
                    (0.9, 0.4),
                    (0.9, 0.82),
                    (0.1, 0.82),
                ],
                s,
                true,
            );
        }
        Icon::Copy => {
            let r1 = Rect::from_min_max(p(rect, 0.14, 0.14), p(rect, 0.66, 0.66));
            let r2 = Rect::from_min_max(p(rect, 0.34, 0.34), p(rect, 0.86, 0.86));
            painter.rect_stroke(r1, egui::CornerRadius::same(2), s, egui::StrokeKind::Middle);
            painter.rect_stroke(r2, egui::CornerRadius::same(2), s, egui::StrokeKind::Middle);
        }
        Icon::Minimize => {
            painter.line_segment([p(rect, 0.2, 0.5), p(rect, 0.8, 0.5)], s);
        }
        Icon::Close => {
            painter.line_segment([p(rect, 0.22, 0.22), p(rect, 0.78, 0.78)], s);
            painter.line_segment([p(rect, 0.78, 0.22), p(rect, 0.22, 0.78)], s);
        }
        Icon::Check => {
            poly(painter, rect, &[(0.16, 0.54), (0.4, 0.78), (0.84, 0.24)], s, false);
        }
        Icon::Alert => {
            poly(
                painter,
                rect,
                &[(0.5, 0.12), (0.9, 0.84), (0.1, 0.84)],
                s,
                true,
            );
            painter.line_segment([p(rect, 0.5, 0.38), p(rect, 0.5, 0.6)], s);
            painter.circle_filled(p(rect, 0.5, 0.72), (w * 0.045).max(1.0), color);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(rect, 0.24, 0.14), p(rect, 0.88, 0.5), p(rect, 0.24, 0.86)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Download => {
            painter.line_segment([p(rect, 0.5, 0.1), p(rect, 0.5, 0.66)], s);
            poly(painter, rect, &[(0.28, 0.46), (0.5, 0.68), (0.72, 0.46)], s, false);
            poly(painter, rect, &[(0.12, 0.82), (0.12, 0.9), (0.88, 0.9), (0.88, 0.82)], s, false);
        }
        Icon::Trash => {
            painter.line_segment([p(rect, 0.14, 0.26), p(rect, 0.86, 0.26)], s);
            poly(painter, rect, &[(0.38, 0.26), (0.4, 0.12), (0.6, 0.12), (0.62, 0.26)], s, false);
            poly(
                painter,
                rect,
                &[(0.22, 0.26), (0.28, 0.9), (0.72, 0.9), (0.78, 0.26)],
                s,
                false,
            );
            painter.line_segment([p(rect, 0.42, 0.4), p(rect, 0.43, 0.76)], s);
            painter.line_segment([p(rect, 0.58, 0.4), p(rect, 0.57, 0.76)], s);
        }
        Icon::ChevronRight => {
            poly(painter, rect, &[(0.36, 0.18), (0.7, 0.5), (0.36, 0.82)], s, false);
        }
        Icon::Sparkles => {
            for (cx, cy, sc) in [(0.5, 0.48, 1.0), (0.18, 0.2, 0.5), (0.82, 0.78, 0.45)] {
                let cc = p(rect, cx, cy);
                let r = w * 0.36 * sc;
                let pts = vec![
                    cc + vec2(0.0, -r),
                    cc + vec2(r * 0.22, -r * 0.22),
                    cc + vec2(r, 0.0),
                    cc + vec2(r * 0.22, r * 0.22),
                    cc + vec2(0.0, r),
                    cc + vec2(-r * 0.22, r * 0.22),
                    cc + vec2(-r, 0.0),
                    cc + vec2(-r * 0.22, -r * 0.22),
                ];
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
        }
        Icon::Clock => {
            let r = w.min(h) * 0.38;
            painter.circle_stroke(c, r, s);
            painter.line_segment([c, c + vec2(0.0, -r * 0.62)], s);
            painter.line_segment([c, c + vec2(r * 0.48, r * 0.2)], s);
        }
        Icon::DownloadCloud => {
            painter.circle_stroke(c + vec2(0.0, -h * 0.08), w * 0.36, s);
            painter.line_segment([p(rect, 0.5, 0.42), p(rect, 0.5, 0.8)], s);
            poly(painter, rect, &[(0.34, 0.66), (0.5, 0.82), (0.66, 0.66)], s, false);
        }
    }
}

