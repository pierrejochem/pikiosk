//! Liquid-glass widgets: text helpers, vector icons, button, toggle, slider,
//! segmented control and the floating tab bar.

use egui::{Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};

use crate::glass::{Glass, GlassSystem};

pub const ACCENT: Color32 = Color32::from_rgb(10, 132, 255);
pub const GREEN: Color32 = Color32::from_rgb(52, 199, 89);

/// Everything a widget needs to draw itself.
#[derive(Clone, Copy)]
pub struct Sc<'a> {
    pub gs: &'a GlassSystem,
    /// layout unit: 1.0 on a 720-point-tall screen
    pub u: f32,
    /// page fade (0..1)
    pub alpha: f32,
    /// false while a page is animating out: draw, but don't react
    pub enabled: bool,
}

impl Sc<'_> {
    pub fn white(&self, a: f32) -> Color32 {
        Color32::from_white_alpha((255.0 * a * self.alpha).clamp(0.0, 255.0) as u8)
    }

    pub fn fade(&self, c: Color32) -> Color32 {
        c.gamma_multiply(self.alpha)
    }

    pub fn glass(&self, painter: &Painter, rect: Rect, g: Glass) {
        self.gs.paint(painter, rect, g.opacity(g.opacity * self.alpha));
    }

    fn sense(&self, s: Sense) -> Sense {
        if self.enabled { s } else { Sense::hover() }
    }
}

/// Text with a soft shadow so it stays readable on any wallpaper.
pub fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, size: f32, color: Color32) -> Rect {
    let font = FontId::proportional(size);
    let shadow = Color32::from_black_alpha((color.a() as f32 * 0.22) as u8);
    p.text(pos + vec2(0.0, (size * 0.012).clamp(1.0, 2.5)), align, s, font.clone(), shadow);
    p.text(pos, align, s, font, color)
}

pub fn text_width(p: &Painter, s: &str, size: f32) -> f32 {
    p.layout_no_wrap(s.to_owned(), FontId::proportional(size), Color32::WHITE).size().x
}

// App tiles

fn tile_color(id: &str) -> Color32 {
    const COLORS: [(u8, u8, u8); 6] = [(242, 169, 59), (47, 163, 107), (214, 69, 127), (90, 95, 224), (28, 154, 160), (138, 79, 216)];
    let h = id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = COLORS[h as usize % COLORS.len()];
    Color32::from_rgb(r, g, b)
}

/// Glyph for an app without an icon, picked from keywords in its id and name.
fn tile_glyph(id: &str, name: &str) -> Option<Icon> {
    const WORDS: [(&str, Icon); 14] = [
        ("weather", Icon::Cloud),
        ("cloud", Icon::Cloud),
        ("clock", Icon::Clock),
        ("time", Icon::Clock),
        ("music", Icon::Play),
        ("video", Icon::Play),
        ("media", Icon::Play),
        ("player", Icon::Play),
        ("photo", Icon::Camera),
        ("camera", Icon::Camera),
        ("news", Icon::Globe),
        ("web", Icon::Globe),
        ("setting", Icon::Gear),
        ("sensor", Icon::Thermometer),
    ];
    let hay = format!("{id} {name}").to_lowercase();
    WORDS.iter().find(|(k, _)| hay.contains(k)).map(|(_, i)| *i)
}

/// A glossy app tile, used for apps without an icon: gradient-look squircle, soft shadow,
/// top gloss, and a vector glyph (or the first letter when no keyword fits).
pub fn app_tile(p: &Painter, sc: Sc, ib: Rect, id: &str, name: &str) {
    let side = ib.height();
    let r = CornerRadius::same((side * 0.27) as u8);
    let base = tile_color(id);
    let top = base.lerp_to_gamma(Color32::WHITE, 0.28);
    let bottom = base.lerp_to_gamma(Color32::BLACK, 0.22);
    // soft shadow
    for (grow, a) in [(0.06, 0.10), (0.03, 0.14)] {
        p.rect_filled(ib.expand(side * grow).translate(vec2(0.0, side * 0.05)), CornerRadius::same((side * 0.3) as u8), sc.fade(Color32::from_black_alpha((255.0 * a) as u8)));
    }
    // body: dark base, then ever lighter bands over a shrinking top part: a cheap vertical gradient
    p.rect_filled(ib, r, sc.fade(bottom));
    let bands = 16;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let h = side * (1.0 - 0.8 * i as f32 / bands as f32);
        let band = Rect::from_min_size(ib.min, vec2(side, h));
        let col = bottom.lerp_to_gamma(top, t);
        p.rect_filled(band, CornerRadius { nw: r.nw, ne: r.ne, sw: if i == 0 { r.sw } else { 0 }, se: if i == 0 { r.se } else { 0 } }, sc.fade(col));
    }
    // gloss over the top half and a hairline rim
    let gloss = Rect::from_min_size(ib.min + vec2(side * 0.04, side * 0.03), vec2(side * 0.92, side * 0.46));
    p.rect_filled(gloss, CornerRadius::same((side * 0.23) as u8), sc.white(0.16));
    p.rect_stroke(ib, r, Stroke::new((side * 0.02).max(1.0), sc.white(0.35)), egui::StrokeKind::Inside);
    match tile_glyph(id, name) {
        Some(g) => icon(p, g, ib.center(), side * 0.56, sc.white(1.0)),
        None if name.is_empty() => icon(p, Icon::Sparkle, ib.center(), side * 0.56, sc.white(1.0)),
        None => {
            let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            text(p, ib.center(), Align2::CENTER_CENTER, &initial, side * 0.52, sc.white(1.0));
        }
    }
}

// ---------------------------------------------------------------------------
// Icons, drawn as soft two-tone vectors (a translucent fill under a rounded
// stroke) so they scale cleanly and read as glass.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Wifi,
    Ethernet,
    Sliders,
    Clock,
    Thermometer,
    Chip,
    Globe,
    Gear,
    Apps,
    Lock,
    Back,
    Check,
    Backspace,
    Refresh,
    Shield,
    Undo,
    Cloud,
    Play,
    Camera,
    Sparkle,
    Sun,
    Rain,
    Snow,
    Bolt,
    Wind,
}

pub fn icon(p: &Painter, icon: Icon, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0; // icons are designed on a 24x24 grid
    let w = (2.1 * s).max(1.0);
    let st = Stroke::new(w, color);
    let fill = color.gamma_multiply(0.28);
    let at = |x: f32, y: f32| pos2(c.x + (x - 12.0) * s, c.y + (y - 12.0) * s);
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=24)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / 24.0;
                at(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    };
    // a round dot at every vertex gives the stroke round joins and caps
    let line = |pts: Vec<Pos2>, st: Stroke| {
        if st.width > 2.0 {
            for q in [pts[0], pts[pts.len() - 1]] {
                p.circle_filled(q, st.width * 0.5, st.color);
            }
        }
        p.add(Shape::line(pts, st));
    };
    // filled soft body + outline for convex shapes
    let solid = |pts: Vec<Pos2>| {
        p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
        let mut ring = pts.clone();
        ring.push(pts[0]);
        for q in &pts {
            p.circle_filled(*q, w * 0.5, color);
        }
        p.add(Shape::line(ring, st));
    };
    // fan fill from the centre: fine for star-shaped outlines that convex_polygon would garble
    let fan = |pts: &[Pos2], ctr: Pos2, col: Color32| {
        let mut m = egui::Mesh::default();
        m.colored_vertex(ctr, col);
        for q in pts {
            m.colored_vertex(*q, col);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        p.add(Shape::mesh(m));
    };
    let rrect = |min: Pos2, max: Pos2, r: f32| {
        let rect = Rect::from_min_max(min, max);
        p.rect_filled(rect, CornerRadius::same((r * s) as u8), fill);
        p.rect_stroke(rect, CornerRadius::same((r * s) as u8), st, egui::StrokeKind::Middle);
    };
    use std::f32::consts::PI;
    // cloud outline, scaled by k and moved by (ox, oy) design units
    let cloud = |k: f32, ox: f32, oy: f32| -> Vec<Pos2> {
        let t = |x: f32, y: f32| at(12.0 + (x - 12.0) * k + ox, 12.0 + (y - 12.0) * k + oy);
        let arc_t = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| -> Vec<Pos2> {
            (0..=14)
                .map(|i| {
                    let a = a0 + (a1 - a0) * i as f32 / 14.0;
                    t(cx + r * a.cos(), cy + r * a.sin())
                })
                .collect()
        };
        let mut pts = vec![t(7.0, 19.0)];
        pts.extend(arc_t(7.0, 14.5, 4.5, PI * 0.5, PI * 1.5));
        pts.extend(arc_t(11.5, 10.0, 4.5, PI * 1.2, PI * 1.85));
        pts.extend(arc_t(16.5, 14.0, 4.5, -PI * 0.5, PI * 0.5));
        pts.push(t(7.0, 19.0));
        pts
    };
    match icon {
        Icon::Home => {
            solid(vec![at(5.5, 10.0), at(12.0, 4.5), at(18.5, 10.0), at(18.5, 20.0), at(5.5, 20.0)]);
            line(vec![at(2.8, 11.5), at(12.0, 3.4), at(21.2, 11.5)], st);
            p.add(Shape::convex_polygon(vec![at(10.0, 20.0), at(10.0, 14.5), at(14.0, 14.5), at(14.0, 20.0)], color.gamma_multiply(0.55), Stroke::NONE));
        }
        Icon::Wifi => {
            for (i, r) in [5.5, 10.5, 15.5].into_iter().enumerate() {
                let k = 1.0 - 0.22 * i as f32;
                line(arc(12.0, 19.0, r, -PI * 0.80, -PI * 0.20), Stroke::new(w, color.gamma_multiply(k)));
            }
            p.circle_filled(at(12.0, 18.8), 2.0 * s, color);
        }
        Icon::Ethernet => {
            rrect(at(4.0, 8.0), at(20.0, 20.0), 2.5);
            line(vec![at(8.0, 8.0), at(8.0, 4.0), at(16.0, 4.0), at(16.0, 8.0)], st);
            for x in [8.5, 12.0, 15.5] {
                line(vec![at(x, 12.5), at(x, 16.0)], st);
            }
        }
        Icon::Sliders => {
            for (y, k) in [(6.0, 15.0), (12.0, 8.0), (18.0, 13.0)] {
                p.line_segment([at(3.5, y), at(20.5, y)], Stroke::new(w, color.gamma_multiply(0.55)));
                p.circle_filled(at(k, y), 3.2 * s, fill);
                p.circle_stroke(at(k, y), 3.2 * s, st);
            }
        }
        Icon::Clock => {
            p.circle_filled(at(12.0, 12.0), 8.8 * s, fill);
            p.circle_stroke(at(12.0, 12.0), 8.8 * s, st);
            line(vec![at(12.0, 7.0), at(12.0, 12.0), at(15.8, 14.2)], st);
        }
        Icon::Thermometer => {
            p.circle_filled(at(12.0, 17.5), 4.0 * s, fill);
            rrect(at(9.8, 3.5), at(14.2, 15.0), 2.2);
            p.circle_stroke(at(12.0, 17.5), 4.0 * s, st);
            p.circle_filled(at(12.0, 17.5), 2.0 * s, color);
            line(vec![at(12.0, 9.0), at(12.0, 17.0)], st);
        }
        Icon::Chip => {
            rrect(at(6.0, 6.0), at(18.0, 18.0), 2.5);
            p.rect_filled(Rect::from_min_max(at(9.5, 9.5), at(14.5, 14.5)), CornerRadius::same((1.0 * s) as u8), color.gamma_multiply(0.6));
            for v in [9.5, 14.5] {
                line(vec![at(v, 2.5), at(v, 6.0)], st);
                line(vec![at(v, 18.0), at(v, 21.5)], st);
                line(vec![at(2.5, v), at(6.0, v)], st);
                line(vec![at(18.0, v), at(21.5, v)], st);
            }
        }
        Icon::Globe => {
            p.circle_filled(at(12.0, 12.0), 8.8 * s, fill);
            p.circle_stroke(at(12.0, 12.0), 8.8 * s, st);
            line(vec![at(3.4, 12.0), at(20.6, 12.0)], Stroke::new(w * 0.8, color));
            line(arc(19.0, 12.0, 9.5, PI * 0.72, PI * 1.28), Stroke::new(w * 0.8, color));
            line(arc(5.0, 12.0, 9.5, -PI * 0.28, PI * 0.28), Stroke::new(w * 0.8, color));
        }
        Icon::Apps => {
            for (i, (x, y)) in [(3.5, 3.5), (13.5, 3.5), (3.5, 13.5), (13.5, 13.5)].into_iter().enumerate() {
                let r = Rect::from_min_max(at(x, y), at(x + 7.0, y + 7.0));
                let a = if i == 3 { 0.9 } else { 0.55 };
                p.rect_filled(r, CornerRadius::same((2.2 * s) as u8), color.gamma_multiply(a));
            }
        }
        Icon::Back => {
            line(vec![at(15.0, 5.5), at(8.5, 12.0), at(15.0, 18.5)], Stroke::new(w * 1.15, color));
        }
        Icon::Check => {
            line(vec![at(5.0, 12.5), at(10.0, 17.5), at(19.5, 7.0)], Stroke::new(w * 1.3, color));
        }
        Icon::Backspace => {
            solid(vec![at(21.0, 5.0), at(9.0, 5.0), at(3.0, 12.0), at(9.0, 19.0), at(21.0, 19.0)]);
            line(vec![at(11.8, 9.8), at(16.2, 14.2)], st);
            line(vec![at(16.2, 9.8), at(11.8, 14.2)], st);
        }
        Icon::Refresh => {
            line(arc(12.0, 12.0, 8.0, -PI * 0.15, PI * 1.45), st);
            p.add(Shape::convex_polygon(vec![at(20.8, 3.2), at(21.0, 10.2), at(13.8, 10.0)], color, Stroke::NONE));
        }
        Icon::Shield => {
            solid(vec![at(12.0, 3.0), at(20.0, 6.0), at(20.0, 12.0), at(12.0, 21.0), at(4.0, 12.0), at(4.0, 6.0)]);
            line(vec![at(8.8, 12.0), at(11.0, 14.2), at(15.2, 9.8)], st);
        }
        Icon::Undo => {
            line(arc(12.0, 12.0, 8.5, PI * 1.0, PI * 2.6), st);
            p.add(Shape::convex_polygon(vec![at(2.6, 3.4), at(3.4, 10.4), at(10.4, 9.4)], color, Stroke::NONE));
        }
        Icon::Lock => {
            let mut shackle = vec![at(8.0, 11.0), at(8.0, 8.0)];
            shackle.extend(arc(12.0, 8.0, 4.0, PI, 2.0 * PI));
            shackle.extend([at(16.0, 8.0), at(16.0, 11.0)]);
            line(shackle, st);
            rrect(at(5.0, 11.0), at(19.0, 21.0), 3.0);
            p.circle_filled(at(12.0, 15.2), 1.5 * s, color);
            line(vec![at(12.0, 15.5), at(12.0, 17.8)], st);
        }
        Icon::Gear => {
            for i in 0..8 {
                let (sin, cos) = (i as f32 * PI / 4.0).sin_cos();
                line(vec![at(12.0 + 7.0 * cos, 12.0 + 7.0 * sin), at(12.0 + 9.6 * cos, 12.0 + 9.6 * sin)], Stroke::new(w * 1.5, color));
            }
            p.circle_filled(at(12.0, 12.0), 7.2 * s, fill);
            p.circle_stroke(at(12.0, 12.0), 7.2 * s, st);
            p.circle_filled(at(12.0, 12.0), 2.8 * s, color);
        }
        Icon::Cloud => {
            let pts = cloud(1.0, 0.0, 0.0);
            fan(&pts, at(12.0, 14.0), fill);
            line(pts, st);
        }
        Icon::Sun => {
            p.circle_filled(at(12.0, 12.0), 5.0 * s, fill);
            p.circle_stroke(at(12.0, 12.0), 5.0 * s, st);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * PI / 4.0).sin_cos();
                line(vec![at(12.0 + 8.0 * cos, 12.0 + 8.0 * sin), at(12.0 + 10.6 * cos, 12.0 + 10.6 * sin)], st);
            }
        }
        Icon::Rain | Icon::Snow | Icon::Bolt => {
            let pts = cloud(0.78, 0.0, -3.0);
            fan(&pts, at(12.0, 11.0), fill);
            line(pts, st);
            match icon {
                Icon::Rain => {
                    for x in [8.0, 12.0, 16.0] {
                        line(vec![at(x + 0.8, 17.5), at(x - 0.8, 21.0)], st);
                    }
                }
                Icon::Snow => {
                    for (x, y) in [(8.0, 18.0), (12.0, 20.5), (16.0, 18.0)] {
                        p.circle_filled(at(x, y), 1.4 * s, color);
                    }
                }
                _ => {
                    let bolt = vec![at(13.5, 15.0), at(10.0, 19.0), at(12.6, 19.0), at(10.8, 23.0), at(15.0, 17.8), at(12.4, 17.8), at(14.4, 15.0)];
                    p.add(Shape::convex_polygon(bolt, color, Stroke::NONE));
                }
            }
        }
        Icon::Wind => {
            // three streamers, each ending in a curl
            let mut a = vec![at(3.0, 9.0), at(13.0, 9.0)];
            a.extend(arc(13.0, 6.5, 2.5, PI * 0.5, -PI * 0.9));
            line(a, st);
            let mut b = vec![at(3.0, 14.0), at(17.5, 14.0)];
            b.extend(arc(17.5, 11.5, 2.5, PI * 0.5, -PI * 0.9));
            b.pop();
            line(b, st);
            let mut c = vec![at(6.0, 18.5), at(12.0, 18.5)];
            c.extend(arc(12.0, 21.0, 2.5, -PI * 0.5, PI * 0.9));
            line(c, st);
        }
        Icon::Play => {
            solid(vec![at(8.0, 5.0), at(19.0, 12.0), at(8.0, 19.0)]);
        }
        Icon::Camera => {
            rrect(at(3.0, 7.0), at(21.0, 19.0), 3.0);
            line(vec![at(8.5, 7.0), at(9.8, 4.5), at(14.2, 4.5), at(15.5, 7.0)], st);
            p.circle_stroke(at(12.0, 13.0), 3.4 * s, st);
        }
        Icon::Sparkle => {
            let big = vec![at(11.0, 3.0), at(13.0, 9.5), at(19.5, 11.5), at(13.0, 13.5), at(11.0, 20.0), at(9.0, 13.5), at(2.5, 11.5), at(9.0, 9.5)];
            fan(&big, at(11.0, 11.5), fill);
            let mut ring = big.clone();
            ring.push(big[0]);
            p.add(Shape::line(ring, st));
            p.circle_filled(at(19.0, 5.0), 1.6 * s, color);
            p.circle_filled(at(19.5, 18.5), 1.2 * s, color);
        }
    }
}

// ---------------------------------------------------------------------------

fn press_anim(ui: &Ui, id: Id, r: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(id.with("press"), r.is_pointer_button_down_on(), 0.12)
}

/// Capsule button. `accent` tints the glass.
pub fn button(ui: &mut Ui, sc: Sc, rect: Rect, id: Id, label: &str, accent: Option<Color32>) -> Response {
    let r = ui.interact(rect, id, sc.sense(Sense::click()));
    let press = press_anim(ui, id, &r);
    let hover = ui.ctx().animate_bool_with_time(id.with("hover"), r.hovered(), 0.15);
    let rr = Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.04 * press) + Vec2::splat(sc.u * 4.0 * press));
    let p = ui.painter();
    let mut g = Glass::control(rr.height() * 0.5).highlight(1.0 + 0.4 * hover + 0.6 * press);
    if let Some(c) = accent {
        g = g.tinted(c, 0.55 + 0.1 * press);
    } else {
        g = g.tinted(Color32::WHITE, 0.10 + 0.08 * press);
    }
    sc.glass(p, rr, g);
    text(p, rr.center(), Align2::CENTER_CENTER, label, 19.0 * sc.u, sc.white(1.0));
    r
}

/// iOS-style switch; the knob turns into a clear lens while pressed.
pub fn toggle(ui: &mut Ui, sc: Sc, rect: Rect, id: Id, on: &mut bool) -> Response {
    let mut r = ui.interact(rect, id, sc.sense(Sense::click()));
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(id.with("on"), *on, 0.22);
    let press = press_anim(ui, id, &r);
    let p = ui.painter();
    let track = rect;
    let tint = Color32::from_white_alpha(255).lerp_to_gamma(GREEN, t);
    sc.glass(p, track, Glass::control(track.height() * 0.5).tinted(tint, 0.12 + 0.62 * t).frost(0.6).no_shadow());

    let kh = track.height() - 6.0 * sc.u;
    let kw = kh * 1.45;
    let x0 = track.left() + 3.0 * sc.u + kw * 0.5;
    let x1 = track.right() - 3.0 * sc.u - kw * 0.5;
    let c = pos2(x0 + (x1 - x0) * t, track.center().y);
    let grow = 1.0 + 0.28 * press;
    let knob = Rect::from_center_size(c, vec2(kw * grow, kh * grow));
    let solid = 0.85 * (1.0 - press);
    sc.glass(p, knob, Glass::lens(knob.height() * 0.5).tinted(Color32::WHITE, 0.08 + solid));
    r
}

/// Horizontal slider for a value in 0..1; the thumb becomes a lens while dragged.
pub fn slider(ui: &mut Ui, sc: Sc, rect: Rect, id: Id, value: &mut f32) -> Response {
    let mut r = ui.interact(rect, id, sc.sense(Sense::click_and_drag()));
    let thumb_w = 38.0 * sc.u;
    let left = rect.left() + thumb_w * 0.5;
    let right = rect.right() - thumb_w * 0.5;
    if (r.dragged() || r.clicked())
        && let Some(pos) = r.interact_pointer_pos()
    {
        let v = ((pos.x - left) / (right - left)).clamp(0.0, 1.0);
        if v != *value {
            *value = v;
            r.mark_changed();
        }
    }
    let active = ui.ctx().animate_bool_with_time(id.with("drag"), r.is_pointer_button_down_on(), 0.14);
    let p = ui.painter();
    let cy = rect.center().y;
    let th = 7.0 * sc.u;
    let track = Rect::from_min_max(pos2(left, cy - th * 0.5), pos2(right, cy + th * 0.5));
    let cr = CornerRadius::same((th * 0.5) as u8);
    p.rect_filled(track, cr, sc.white(0.22));
    let x = left + (right - left) * *value;
    p.rect_filled(Rect::from_min_max(track.min, pos2(x, track.max.y)), cr, sc.fade(Color32::from_white_alpha(235)));

    let kh = 26.0 * sc.u * (1.0 + 0.35 * active);
    let kw = thumb_w * (1.0 + 0.35 * active);
    let knob = Rect::from_center_size(pos2(x, cy), vec2(kw, kh));
    sc.glass(p, knob, Glass::lens(kh * 0.5).tinted(Color32::WHITE, 0.08 + 0.85 * (1.0 - active)));
    r
}

/// Segmented control with a sliding lens. Returns true when the selection changed.
pub fn segmented(ui: &mut Ui, sc: Sc, rect: Rect, id: Id, labels: &[&str], selected: &mut usize) -> bool {
    let n = labels.len().max(1);
    let seg_w = rect.width() / n as f32;
    let mut changed = false;
    for i in 0..n {
        let seg = Rect::from_min_size(pos2(rect.left() + seg_w * i as f32, rect.top()), vec2(seg_w, rect.height()));
        if ui.interact(seg, id.with(i), sc.sense(Sense::click())).clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
    }
    let pos = ui.ctx().animate_value_with_time(id.with("sel"), *selected as f32, 0.28);
    let p = ui.painter();
    sc.glass(p, rect, Glass::control(rect.height() * 0.5).frost(0.7));
    let inset = 4.0 * sc.u;
    let pill = Rect::from_min_size(pos2(rect.left() + seg_w * pos + inset, rect.top() + inset), vec2(seg_w - 2.0 * inset, rect.height() - 2.0 * inset));
    sc.glass(p, pill, Glass::lens(pill.height() * 0.5).tinted(Color32::WHITE, 0.22).no_shadow());
    for (i, l) in labels.iter().enumerate() {
        let c = pos2(rect.left() + seg_w * (i as f32 + 0.5), rect.center().y);
        let near = 1.0 - (pos - i as f32).abs().min(1.0);
        text(p, c, Align2::CENTER_CENTER, l, 17.0 * sc.u, sc.white(0.72 + 0.28 * near));
    }
    changed
}

/// Floating tab bar with icon + label per item and a sliding glass selection.
pub fn tab_bar(ui: &mut Ui, sc: Sc, rect: Rect, id: Id, items: &[(Icon, &str)], selected: &mut usize) {
    let n = items.len().max(1);
    let inset = 6.0 * sc.u;
    let item_w = (rect.width() - 2.0 * inset) / n as f32;
    for i in 0..n {
        let r = Rect::from_min_size(pos2(rect.left() + inset + item_w * i as f32, rect.top()), vec2(item_w, rect.height()));
        if ui.interact(r, id.with(i), sc.sense(Sense::click())).clicked() {
            *selected = i;
        }
    }
    let pos = ui.ctx().animate_value_with_time(id.with("sel"), *selected as f32, 0.32);
    let p = ui.painter();
    sc.glass(p, rect, Glass::panel(rect.height() * 0.5).frost(0.55));
    let pill = Rect::from_min_size(
        pos2(rect.left() + inset + item_w * pos, rect.top() + inset),
        vec2(item_w, rect.height() - 2.0 * inset),
    );
    sc.glass(p, pill, Glass::lens(pill.height() * 0.5).tinted(Color32::WHITE, 0.20).no_shadow());
    for (i, (ic, label)) in items.iter().enumerate() {
        let cx = rect.left() + inset + item_w * (i as f32 + 0.5);
        let near = 1.0 - (pos - i as f32).abs().min(1.0);
        let col = sc.white(0.70 + 0.30 * near);
        icon(p, *ic, pos2(cx, rect.center().y - 9.0 * sc.u), 24.0 * sc.u, col);
        text(p, pos2(cx, rect.center().y + 15.0 * sc.u), Align2::CENTER_CENTER, label, 14.0 * sc.u, col);
    }
}

/// Small rounded "status pill".
pub fn pill(ui: &Ui, sc: Sc, right_center: Pos2, label: &str, color: Color32) -> Rect {
    let p = ui.painter();
    let size = 15.0 * sc.u;
    let w = text_width(p, label, size) + 26.0 * sc.u;
    let rect = Rect::from_min_size(pos2(right_center.x - w, right_center.y - 14.0 * sc.u), vec2(w, 28.0 * sc.u));
    sc.glass(p, rect, Glass::control(rect.height() * 0.5).tinted(color, 0.55).frost(0.5).no_shadow());
    text(p, rect.center(), Align2::CENTER_CENTER, label, size, sc.white(1.0));
    rect
}
