//! Crisp vector glyphs drawn natively with the egui painter (no image crops).

use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy)]
pub enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
    User,
    Play,
    Info,
    Radio,
    Refresh,
    Logo,
}

fn at(rect: Rect, fx: f32, fy: f32) -> Pos2 {
    egui::pos2(rect.left() + rect.width() * fx, rect.top() + rect.height() * fy)
}

fn stroke_line(p: &Painter, a: Pos2, b: Pos2, width: f32, color: Color32) {
    p.line_segment([a, b], Stroke::new(width, color));
    p.circle_filled(a, width * 0.5, color);
    p.circle_filled(b, width * 0.5, color);
}

impl Glyph {
    pub fn paint(self, p: &Painter, rect: Rect, color: Color32) {
        match self {
            Glyph::Minimize => {
                stroke_line(p, at(rect, 0.16, 0.5), at(rect, 0.84, 0.5), 2.2, color);
            }
            Glyph::Maximize => {
                let r = Rect::from_min_max(at(rect, 0.16, 0.16), at(rect, 0.84, 0.84));
                p.rect_stroke(r, CornerRadius::same(1), Stroke::new(2.1, color), StrokeKind::Middle);
            }
            Glyph::Restore => {
                let back = Rect::from_min_max(at(rect, 0.32, 0.14), at(rect, 0.86, 0.68));
                let front = Rect::from_min_max(at(rect, 0.14, 0.32), at(rect, 0.68, 0.86));
                p.rect_stroke(back, CornerRadius::same(1), Stroke::new(2.0, color), StrokeKind::Middle);
                p.rect_stroke(front, CornerRadius::same(1), Stroke::new(2.0, color), StrokeKind::Middle);
            }
            Glyph::Close => {
                stroke_line(p, at(rect, 0.20, 0.20), at(rect, 0.80, 0.80), 2.2, color);
                stroke_line(p, at(rect, 0.80, 0.20), at(rect, 0.20, 0.80), 2.2, color);
            }
            Glyph::User => {
                // head
                p.circle_filled(at(rect, 0.5, 0.29), rect.width() * 0.19, color);
                // shoulders (rounded-top block)
                let body = Rect::from_min_max(at(rect, 0.16, 0.56), at(rect, 0.84, 0.92));
                let rad = (body.width() * 0.46).round().clamp(0.0, 255.0) as u8;
                p.rect_filled(
                    body,
                    CornerRadius { nw: rad, ne: rad, sw: 3, se: 3 },
                    color,
                );
            }
            Glyph::Play => {
                // Slightly rounded play triangle (dark on the lavender Play button).
                let pts = vec![at(rect, 0.20, 0.10), at(rect, 0.88, 0.50), at(rect, 0.20, 0.90)];
                p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
            Glyph::Info => {
                // Filled circle with a cut-out "i".
                p.circle_filled(rect.center(), rect.width() * 0.5, color);
                let bg = Color32::from_rgb(21, 23, 31);
                p.circle_filled(at(rect, 0.5, 0.29), rect.width() * 0.065, bg);
                stroke_line(p, at(rect, 0.5, 0.44), at(rect, 0.5, 0.72), rect.width() * 0.13, bg);
            }
            Glyph::Radio => {
                p.circle_filled(rect.center(), rect.width() * 0.10, color);
                for radius_f in [0.32_f32, 0.58] {
                    for side in [-1.0_f32, 1.0_f32] {
                        let radius = rect.width() * radius_f;
                        let a0 = if side > 0.0 { -0.92 } else { std::f32::consts::PI - 0.92 };
                        let a1 = if side > 0.0 { 0.92 } else { std::f32::consts::PI + 0.92 };
                        let mut prev: Option<Pos2> = None;
                        for i in 0..=16 {
                            let t = i as f32 / 16.0;
                            let a = a0 + (a1 - a0) * t;
                            let pt = egui::pos2(
                                rect.center().x + radius * a.cos(),
                                rect.center().y + radius * a.sin(),
                            );
                            if let Some(last) = prev {
                                p.line_segment([last, pt], Stroke::new(2.0, color));
                            }
                            prev = Some(pt);
                        }
                    }
                }
            }
            Glyph::Refresh => {
                // Circular arrow (open ring + arrow head).
                let c = rect.center();
                let rad = rect.width() * 0.33;
                let w = 1.9;
                let mut prev: Option<Pos2> = None;
                for i in 0..=28 {
                    let a = (-50.0_f32).to_radians() + (280.0_f32).to_radians() * (i as f32 / 28.0);
                    let pt = egui::pos2(c.x + rad * a.cos(), c.y + rad * a.sin());
                    if let Some(last) = prev {
                        p.line_segment([last, pt], Stroke::new(w, color));
                    }
                    prev = Some(pt);
                }
                let a_end = 230.0_f32.to_radians();
                let (sa, ca) = a_end.sin_cos();
                let end = egui::pos2(c.x + rad * ca, c.y + rad * sa);
                let tx = -sa;
                let ty = ca;
                let head = rad * 0.52;
                let p1 = egui::pos2(end.x - head * tx + head * 0.72 * ca, end.y - head * ty + head * 0.72 * sa);
                let p2 = egui::pos2(end.x - head * tx - head * 0.72 * ca, end.y - head * ty - head * 0.72 * sa);
                p.line_segment([p1, end], Stroke::new(w, color));
                p.line_segment([p2, end], Stroke::new(w, color));
            }
            Glyph::Logo => {
                // Stylised white banner mark (pole + two waving flags), drawn as vectors.
                let w = rect.width();
                let color_main = color;
                // pole
                stroke_line(p, at(rect, 0.055, 0.955), at(rect, 0.49, 0.13), w * 0.085, color_main);
                // top finial
                p.circle_filled(at(rect, 0.52, 0.085), w * 0.055, color_main);
                // main upper flag
                let big = vec![
                    at(rect, 0.47, 0.135),
                    at(rect, 0.66, 0.115),
                    at(rect, 0.72, 0.24),
                    at(rect, 0.70, 0.42),
                    at(rect, 0.61, 0.585),
                    at(rect, 0.36, 0.615),
                    at(rect, 0.425, 0.44),
                    at(rect, 0.44, 0.27),
                ];
                p.add(Shape::convex_polygon(big, color_main, Stroke::NONE));
                // small crest cut-out
                p.circle_filled(at(rect, 0.56, 0.335), w * 0.042, Color32::from_rgb(11, 12, 19));
                // lower-right flag
                let small = vec![
                    at(rect, 0.60, 0.565),
                    at(rect, 0.80, 0.50),
                    at(rect, 0.97, 0.475),
                    at(rect, 0.885, 0.625),
                    at(rect, 0.875, 0.79),
                    at(rect, 0.70, 0.825),
                    at(rect, 0.61, 0.725),
                ];
                p.add(Shape::convex_polygon(small, color_main, Stroke::NONE));
                // soften the join between flags
                p.circle_filled(at(rect, 0.63, 0.56), w * 0.075, color_main);
            }
        }
    }
}
