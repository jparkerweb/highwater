//! The living picture: what's left is how full it is, and how busy the agents are is how lively.
//! It follows the time of day. Everything is worked out here; nothing is fetched.

use crate::model::{DAY, HOUR, local};
use crate::theme::{SceneKind, Theme, fade, mix};
use chrono::{Datelike, Offset, Timelike};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

pub struct View {
    /// 0 to 1.
    pub left: f32,
    /// 0 to 1: tokens in the last 20 minutes.
    pub burn: f32,
    /// The clock on the wall.
    pub at: i64,
    /// Seconds of animation.
    pub t: f32,
    /// `burn` added up over those seconds. Anything that moves faster with the work runs on
    /// this: `t` times a speed that changes would leap, further the longer the app has run.
    pub worked: f32,
    /// Not live: calm and washed out.
    pub grey: bool,
    pub seed: u32,
}

/// Height of the sun: 1 overhead, 0 at the horizon, below 0 at night. The time zone stands in
/// for the longitude, and 40 degrees north or the season's average for the latitude.
pub fn sun(at: i64) -> f32 {
    let d = local(at);
    let zone = d.offset().fix().local_minus_utc() as f32 / 3600.0;
    let utc = (at.rem_euclid(DAY)) as f32 / HOUR as f32;
    // Whole-hour zones centre on noon; daylight saving shifts them by the summer hour.
    let standard = if (80..=300).contains(&d.ordinal()) { zone - 1.0 } else { zone };
    let hour = (utc + standard).rem_euclid(24.0);
    let tilt = -0.409 * (TAU * (d.ordinal() as f32 + 10.0) / 365.0).cos();
    let lat = 0.65f32;
    lat.sin() * tilt.sin() + lat.cos() * tilt.cos() * ((hour - 12.0) / 24.0 * TAU).cos()
}

/// 0 new, 0.5 full, 1 new again.
pub fn moon(at: i64) -> f32 {
    ((at - 947_182_440) as f64 / (29.530_588 * DAY as f64)).rem_euclid(1.0) as f32
}

fn gradient(p: &Painter, r: Rect, top: Color32, low: Color32) {
    let mut m = Mesh::default();
    for (pos, c) in [(r.left_top(), top), (r.right_top(), top), (r.right_bottom(), low), (r.left_bottom(), low)] {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Fill between two lines that share their x positions.
fn ribbon(p: &Painter, top: &[Pos2], low: &[Pos2], a: Color32, b: Color32) {
    let mut m = Mesh::default();
    for (t, l) in top.iter().zip(low) {
        m.colored_vertex(*t, a);
        m.colored_vertex(*l, b);
    }
    for i in 0..top.len().saturating_sub(1) as u32 {
        m.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
        m.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
    }
    p.add(m);
}

pub fn paint(p: &Painter, r: Rect, th: &Theme, v: &View) {
    let p = &p.with_clip_rect(p.clip_rect().intersect(r));
    let s = &th.scene;
    let wash = |c: Color32| if v.grey { mix(c, *th.colors.stale, 0.55) } else { c };
    let high = sun(v.at);
    // Night below the horizon, dusk around it, day well above it.
    let day = ((high - 0.02) / 0.22).clamp(0.0, 1.0);
    let night = ((-high - 0.02) / 0.16).clamp(0.0, 1.0);
    let sky = |d: Color32, k: Color32, n: Color32| wash(mix(mix(k, d, day), n, night));
    gradient(p, r, sky(*s.day_top, *s.dusk_top, *s.night_top), sky(*s.day_low, *s.dusk_low, *s.night_low));

    let h = r.height();
    if night > 0.3 {
        for i in 0..26u32 {
            let k = i.wrapping_mul(2_654_435_761).wrapping_add(v.seed * 97);
            let (x, y) = ((k % 997) as f32 / 997.0, (k / 997 % 499) as f32 / 499.0);
            let blink = 0.55 + 0.45 * (v.t * 0.7 + i as f32).sin();
            p.circle_filled(pos2(r.left() + x * r.width(), r.top() + y * h * 0.5), 0.8, fade(*s.craft, night * blink * 0.8));
        }
    }
    let clock = local(v.at);
    let hour = clock.hour() as f32 + clock.minute() as f32 / 60.0;
    if high > -0.05 {
        let x = r.left() + ((hour - 5.0) / 15.0).clamp(0.1, 0.78) * r.width();
        let y = r.top() + h * (0.62 - 0.52 * high.clamp(0.0, 1.0));
        p.circle_filled(pos2(x, y), h * 0.085, wash(*s.glow));
    } else {
        let x = r.left() + (((hour + 6.0) % 24.0) / 12.0).clamp(0.08, 0.78) * r.width();
        let c = pos2(x, r.top() + h * 0.17);
        let radius = h * 0.075;
        // Tonight's real phase: lit from the edge to a line that crosses as the month goes by.
        let phase = moon(v.at);
        let cross = (TAU * phase).cos();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for i in 0..=16 {
            let y = -1.0 + i as f32 / 8.0;
            let limb = (1.0 - y * y).max(0.0).sqrt();
            let (from, to) = if phase < 0.5 { (cross * limb, limb) } else { (-limb, -cross * limb) };
            a.push(c + vec2(from, y) * radius);
            b.push(c + vec2(to, y) * radius);
        }
        let light = wash(mix(*s.craft, *s.glow, 0.3));
        ribbon(p, &a, &b, light, light);
    }
    // Themes that are dark already need less of the night on top.
    let shade = if th.dark { 0.25 } else { 0.42 };
    let dim = |c: Color32| wash(mix(c, *s.night_top, night * shade));
    // Nothing to draw in a box with no room, and the scenes below divide it up.
    if r.width() < 1.0 || r.height() < 1.0 {
        return;
    }
    match th.shape.scene {
        SceneKind::Harbour => harbour(p, r, th, v, &dim, night),
        SceneKind::Campfire => campfire(p, r, th, v, &dim),
        SceneKind::Garden => garden(p, r, th, v, &dim, night),
        SceneKind::Desk => desk(p, r, th, v, &dim, night),
        SceneKind::Kitchen => kitchen(p, r, th, v, &dim, night),
        SceneKind::None => {}
    }
}

fn hills(p: &Painter, r: Rect, base: f32, tall: f32, seed: f32, c: Color32) {
    let n = 40;
    let top: Vec<Pos2> = (0..=n)
        .map(|i| {
            let x = i as f32 / n as f32;
            let y = (x * 5.1 + seed).sin() * 0.5 + (x * 11.3 + seed * 2.0).sin() * 0.25 + 0.62;
            pos2(r.left() + x * r.width(), base - y.max(0.0) * tall)
        })
        .collect();
    let low: Vec<Pos2> = top.iter().map(|t| pos2(t.x, r.bottom())).collect();
    ribbon(p, &top, &low, c, c);
}

fn harbour(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32) {
    let s = &th.scene;
    let (w, h) = (r.width(), r.height());
    let level = r.bottom() - h * (0.1 + 0.52 * v.left);
    let seed = v.seed as f32 * 1.7;
    hills(p, r, r.bottom() - h * 0.63, h * 0.13, seed, dim(*s.far));
    // The sand of the harbour comes out as the water goes down.
    hills(p, r, r.bottom() - h * 0.58, h * 0.05, seed + 2.0, dim(*s.near));
    hills(p, r, r.bottom() - h * 0.3, h * 0.05, seed + 4.0, dim(mix(*s.near, *s.trim, 0.14)));

    // A lighthouse on the far shore, lit after dark.
    let lx = r.right() - w * 0.12;
    let foot = r.bottom() - h * 0.66;
    let tower = |a: f32, b: f32, c: Color32| {
        let half = |t: f32| h * (0.034 - 0.012 * t);
        let y = |t: f32| foot - h * 0.2 * t;
        p.add(Shape::convex_polygon(
            vec![pos2(lx - half(a), y(a)), pos2(lx - half(b), y(b)), pos2(lx + half(b), y(b)), pos2(lx + half(a), y(a))],
            c,
            Stroke::NONE,
        ));
    };
    tower(-0.25, 0.33, dim(*s.craft));
    tower(0.33, 0.66, dim(*s.trim));
    tower(0.66, 1.0, dim(*s.craft));
    let lamp = pos2(lx, foot - h * 0.225);
    p.circle_filled(lamp, h * 0.026, if night > 0.2 { *s.glow } else { dim(*s.trim) });
    if night > 0.2 {
        let sweep = (v.t * 0.5 + seed).sin();
        let end = lamp + vec2(-w * 0.45 * sweep.abs().max(0.2) * sweep.signum(), h * 0.05);
        let mut m = Mesh::default();
        m.colored_vertex(lamp, fade(*s.glow, 0.35 * night));
        m.colored_vertex(end - vec2(0.0, h * 0.1), Color32::TRANSPARENT);
        m.colored_vertex(end + vec2(0.0, h * 0.1), Color32::TRANSPARENT);
        m.add_triangle(0, 1, 2);
        p.add(m);
    }

    let swell = h * (0.008 + 0.04 * v.burn);
    let travel = 0.7 * v.t + 1.9 * v.worked;
    let wave = |x: f32, k: f32| {
        let u = (x - r.left()) / 46.0;
        level + k * h * 0.045
            + swell * ((u * 2.1 + travel + k * 1.7).sin() + 0.5 * (u * 3.7 - travel * 0.7 + seed + k).sin())
    };
    let line = |k: f32| -> Vec<Pos2> {
        let n = (w / 5.0) as usize + 1;
        (0..=n).map(|i| r.left() + w * i as f32 / n as f32).map(|x| pos2(x, wave(x, k))).collect()
    };
    let floor = |l: &[Pos2]| -> Vec<Pos2> { l.iter().map(|q| pos2(q.x, r.bottom())).collect() };
    let back = line(0.0);
    ribbon(p, &back, &floor(&back), fade(dim(*s.fill), 0.75), fade(dim(*s.deep), 0.95));

    // The craft: busier agents get a faster one.
    let bx = r.left() + w * (0.5 + 0.03 * (v.t * 0.21 + seed).sin());
    let slope = (wave(bx + 14.0, 0.5) - wave(bx - 14.0, 0.5)) / 28.0;
    let tilt = slope.atan() * 0.8 - 0.05 * v.burn;
    let resting = v.burn < 0.08;
    // The rowing boat is low and short, so it is drawn larger to read as well as the others.
    let size = h * 0.0125 * if resting { 1.6 } else { 1.0 };
    let at = pos2(bx, wave(bx, 0.5));
    let place = |x: f32, y: f32| at + Vec2::new(x * tilt.cos() - y * tilt.sin(), x * tilt.sin() + y * tilt.cos()) * size;
    let poly = |pts: &[(f32, f32)], c: Color32| {
        let pts = pts.iter().map(|(x, y)| place(*x, *y)).collect();
        p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    };
    let (hull, trim) = (dim(*s.craft), dim(*s.trim));
    let dark = dim(mix(*s.deep, *th.scene.night_top, 0.4));
    if resting {
        // Resting: a moored rowing boat.
        poly(&[(-13.0, -4.0), (14.0, -5.0), (9.0, 3.0), (-9.0, 3.0)], hull);
        poly(&[(-13.0, -4.0), (14.0, -5.0), (13.4, -3.4), (-12.5, -2.4)], trim);
        p.line_segment([place(-5.0, -4.4), place(-15.0, 4.0)], Stroke::new(size * 1.1, dark));
    } else if v.burn < 0.6 {
        // Working: a sailing boat, sails filling with the wind.
        let belly = 1.0 + 3.0 * v.burn + (v.t * 1.3).sin() * 0.6;
        p.line_segment([place(0.0, -4.0), place(0.0, -33.0)], Stroke::new(size * 1.2, dark));
        poly(&[(-1.2, -31.0), (-1.2, -7.0), (-15.0, -7.0), (-10.0 - belly, -15.0)], hull);
        poly(&[(1.2, -29.0), (11.0 + belly, -13.0), (13.0, -7.0), (1.2, -7.0)], trim);
        poly(&[(-16.0, -5.0), (18.0, -6.0), (12.0, 4.0), (-12.0, 4.0)], hull);
        poly(&[(-16.0, -5.0), (18.0, -6.0), (16.9, -4.0), (-15.0, -3.0)], trim);
    } else {
        // Flat out: a steamer with smoke trailing behind.
        for i in 0..7 {
            let age = (v.t * 0.5 + i as f32 / 7.0).fract();
            let puff = place(-3.0 - age * 42.0, -25.0 - age * 13.0);
            p.circle_filled(puff, size * (2.2 + age * 7.0), fade(dim(*s.craft), (1.0 - age) * 0.6));
        }
        poly(&[(-7.0, -24.0), (-1.0, -24.0), (0.0, -12.0), (-8.0, -12.0)], trim);
        poly(&[(-7.0, -24.0), (-1.0, -24.0), (-0.8, -21.5), (-7.2, -21.5)], dark);
        poly(&[(-14.0, -13.0), (10.0, -13.0), (12.0, -5.0), (-15.0, -5.0)], hull);
        for i in 0..4 {
            p.circle_filled(place(-10.0 + i as f32 * 6.0, -9.0), size * 1.3, if night > 0.2 { *s.glow } else { dark });
        }
        poly(&[(-21.0, -5.5), (25.0, -7.0), (17.0, 5.0), (-17.0, 5.0)], dark);
        poly(&[(-21.0, -5.5), (25.0, -7.0), (23.6, -4.6), (-20.2, -3.4)], trim);
    }
    let front = line(1.0);
    ribbon(p, &front, &floor(&front), fade(dim(*s.fill), 0.82), dim(*s.deep));
    p.add(Shape::line(front, Stroke::new(1.0, fade(dim(*s.craft), 0.5))));

    staff(p, r, th, v, dim);
}

/// The tide staff on the quay: twenty points between marks, read where the water meets it.
fn staff(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32) {
    let s = &th.scene;
    let h = r.height();
    let wide = (h * 0.11).clamp(8.0, 20.0);
    let x = r.left() + wide * 0.7;
    let y = |f: f32| r.bottom() - h * (0.1 + 0.52 * f);
    let board = Rect::from_min_max(pos2(x, y(1.0)), pos2(x + wide, r.bottom()));
    p.rect_filled(board.expand2(vec2(1.0, 1.0)), 0.0, dim(mix(*s.deep, *s.night_top, 0.5)));
    p.rect_filled(board, 0.0, dim(*s.craft));
    let ink = dim(mix(*s.deep, *s.night_top, 0.6));
    for i in 0..10 {
        let (a, b) = (y(i as f32 / 10.0), y((i as f32 + 1.0) / 10.0));
        let side = if i % 2 == 0 { x } else { x + wide / 2.0 };
        p.rect_filled(Rect::from_min_max(pos2(side, b), pos2(side + wide / 2.0, a)), 0.0, ink);
    }
    let wet = Rect::from_min_max(pos2(x - 1.0, y(v.left)), board.right_bottom() + vec2(1.0, 0.0));
    p.rect_filled(wet, 0.0, fade(dim(*s.fill), 0.55));
}

fn campfire(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32) {
    let s = &th.scene;
    let (w, h) = (r.width(), r.height());
    let seed = v.seed as f32 * 1.3;
    let ground = r.bottom() - h * 0.2;
    hills(p, r, ground, h * 0.34, seed, dim(*s.far));
    for i in 0..(w / 17.0) as i32 {
        let k = ((i * 7919 + v.seed as i32 * 131) % 100) as f32 / 100.0;
        let (x, tall) = (r.left() + i as f32 * 17.0 + k * 8.0, h * (0.2 + 0.2 * k));
        let sway = (v.t * 0.6 + k * 9.0).sin() * 1.2;
        for (a, b, half) in [(0.0, 0.62, 8.5), (0.38, 1.0, 6.0)] {
            let pts = vec![pos2(x - half, ground + 2.0 - tall * a), pos2(x + sway * b, ground - tall * b), pos2(x + half, ground + 2.0 - tall * a)];
            p.add(Shape::convex_polygon(pts, dim(*s.near), Stroke::NONE));
        }
    }
    let soil = dim(mix(*s.near, *s.trim, 0.3));
    p.rect_filled(Rect::from_min_max(pos2(r.left(), ground), r.max), 0.0, soil);

    // The wood pile: ten logs when full, end on.
    let log = (h * 0.075).min(w * 0.035);
    let logs = v.left * 10.0;
    let (mut n, mut row) = (0, 0);
    while n < 10 {
        let in_row = 4 - row;
        for i in 0..in_row {
            let c = pos2(
                r.left() + w * 0.07 + log * (1.2 + row as f32 + i as f32 * 2.05),
                ground + h * 0.1 - log * (1.0 + row as f32 * 1.78),
            );
            let have = (logs - n as f32).clamp(0.0, 1.0);
            if have > 0.02 {
                p.circle_filled(c, log, dim(*s.trim));
                p.circle_filled(c, log * 0.8 * have.max(0.45), dim(*s.craft));
                p.circle_stroke(c, log * 0.42 * have.max(0.45), Stroke::new(1.0, dim(*s.trim)));
            } else {
                p.circle_stroke(c, log * 0.9, Stroke::new(1.0, fade(dim(*s.craft), 0.45)));
            }
            n += 1;
        }
        row += 1;
    }

    let hearth = pos2(r.left() + w * 0.6, ground + h * 0.08);
    let live = if v.grey { 0.0 } else { v.burn };
    let glow = 0.25 + 0.75 * live;
    for i in 0..6 {
        let k = i as f32 / 6.0;
        let flick = 1.0 + 0.05 * (v.t * 7.0).sin();
        p.circle_filled(hearth - vec2(0.0, h * 0.12), h * (0.75 - k * 0.6) * glow * flick, fade(*s.fill, 0.055));
    }
    let tall = h * (0.1 + 0.55 * live);
    let base = h * (0.09 + 0.09 * live);
    if !v.grey {
        for (k, color, tip) in [(1.0, *s.deep, *s.deep), (0.74, *s.fill, *s.fill), (0.44, *s.glow, *s.craft)] {
            let tip = if k < 0.5 { *s.glow } else { tip };
            flame(p, hearth, base * k, tall * k, 1.6 * v.t + v.worked, seed + k * 5.0, color, tip);
        }
        for i in 0..(2.0 + 9.0 * live) as i32 {
            let age = (0.25 * v.t + 0.3 * v.worked + i as f32 * 0.618).fract();
            let x = hearth.x + ((i as f32 * 2.4).sin() * base + (v.t * 2.0 + i as f32 * 1.7).sin() * 5.0) * (0.4 + age);
            p.circle_filled(pos2(x, hearth.y - tall * 0.6 - age * h * 0.6), 1.3, fade(*s.glow, 1.0 - age));
        }
    }
    for (dx, up) in [(-1.0f32, 0.05f32), (1.0, 0.02)] {
        let a = hearth + vec2(-dx * h * 0.17, h * (0.03 + up));
        let b = hearth + vec2(dx * h * 0.17, h * (0.05 - up));
        p.line_segment([a, b], Stroke::new(h * 0.055, dim(*s.trim)));
        p.circle_filled(b, h * 0.027, dim(*s.craft));
    }
}

/// A number from 0 to 1 that stays the same for the same `i` and seed.
fn hash(i: u32, seed: u32) -> f32 {
    let mut k = i.wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
    k ^= k >> 16;
    k = k.wrapping_mul(0x7feb_352d);
    k ^= k >> 15;
    (k % 1000) as f32 / 1000.0
}

fn garden(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32) {
    let s = &th.scene;
    let (w, h) = (r.width(), r.height());
    let seed = v.seed as f32 * 1.1;
    let ground = r.bottom() - h * 0.2;
    hills(p, r, ground - h * 0.12, h * 0.22, seed, dim(*s.far));
    // The hedge behind the bed.
    hills(p, r, ground + h * 0.02, h * 0.12, seed + 3.0, dim(*s.near));
    p.rect_filled(Rect::from_min_max(pos2(r.left(), ground), r.max), 0.0, dim(mix(*s.near, *s.trim, 0.35)));
    p.rect_filled(Rect::from_min_max(pos2(r.left(), ground), pos2(r.right(), ground + h * 0.03)), 0.0, dim(mix(*s.near, *s.far, 0.4)));

    // The rain barrel: the water inside is what's left.
    let bw = (h * 0.34).min(w * 0.13);
    let bh = h * 0.56;
    let barrel = Rect::from_min_size(pos2(r.left() + w * 0.05, ground + h * 0.1 - bh), vec2(bw, bh));
    let round = (bw * 0.12).min(6.0);
    p.rect_filled(barrel, round, dim(*s.trim));
    let inside = barrel.shrink2(vec2(bw * 0.14, bh * 0.06));
    p.rect_filled(inside, 0.0, dim(mix(*s.trim, *s.night_top, 0.55)));
    let ripple = if v.grey { 0.0 } else { (v.t + 2.0 * v.worked).sin() * h * 0.006 * (0.3 + v.burn) };
    let level = (inside.bottom() - inside.height() * v.left.clamp(0.0, 1.0) + ripple).clamp(inside.top(), inside.bottom());
    if level < inside.bottom() - 0.5 {
        gradient(p, Rect::from_min_max(pos2(inside.left(), level), inside.max), dim(*s.fill), dim(*s.deep));
        p.line_segment([pos2(inside.left(), level), pos2(inside.right(), level)], Stroke::new(1.0, fade(dim(*s.glow), 0.7)));
    }
    for k in [0.18, 0.82] {
        let y = barrel.top() + bh * k;
        p.rect_filled(Rect::from_min_max(pos2(barrel.left() - 1.0, y - h * 0.012), pos2(barrel.right() + 1.0, y + h * 0.012)), 0.0, dim(*s.craft));
    }

    // The flower bed sways with the work.
    let bed = (barrel.right() + w * 0.05, r.right() - w * 0.04);
    let step = (h * 0.26).clamp(9.0, 24.0);
    let count = ((bed.1 - bed.0) / step).max(1.0) as u32;
    let swayed = 0.6 * v.t + 1.6 * v.worked;
    let petals = [*s.glow, *s.craft, mix(*s.glow, *s.craft, 0.5)];
    for i in 0..count {
        let k = hash(i, v.seed);
        let x = bed.0 + (i as f32 + 0.5) * (bed.1 - bed.0) / count as f32;
        let tall = h * (0.16 + 0.2 * k);
        let sway = if v.grey { 0.0 } else { (swayed + k * 9.0).sin() * (1.0 + 3.0 * v.burn) };
        let head = pos2(x + sway, ground + h * 0.04 - tall);
        p.line_segment([pos2(x, ground + h * 0.05), head], Stroke::new((h * 0.012).max(1.0), dim(*s.near)));
        p.circle_filled(pos2(x + sway * 0.4, ground - tall * 0.4), (h * 0.03).max(1.0), dim(mix(*s.near, *s.far, 0.3)));
        let size = (h * 0.035).max(1.5) * (0.8 + 0.4 * k);
        for j in 0..5 {
            let a = TAU * j as f32 / 5.0 + k;
            p.circle_filled(head + vec2(a.cos(), a.sin()) * size, size * 0.8, dim(petals[(i % 3) as usize]));
        }
        p.circle_filled(head, size * 0.7, dim(*s.trim));
    }

    if v.grey {
        return;
    }
    let mid = (bed.0 + bed.1) / 2.0;
    let half = (bed.1 - bed.0) / 2.0;
    let flown = 0.5 * v.t + 2.0 * v.worked;
    let size = (h * 0.02).clamp(1.2, 4.0);
    if night > 0.4 {
        // Fireflies after dark.
        for i in 0..(2.0 + 6.0 * v.burn) as u32 {
            let k = hash(i + 7, v.seed);
            let at = pos2(mid + half * (flown * 0.3 + k * 9.0).sin(), ground - h * (0.25 + 0.2 * (v.t * 0.4 + k * 5.0).sin()));
            p.circle_filled(at, size, fade(*s.glow, 0.4 + 0.6 * (v.t * 2.0 + k * 7.0).sin().abs()));
        }
    } else {
        // Bees: one dozing about when quiet, a busy swarm when the agents are working.
        for i in 0..(1.0 + 7.0 * v.burn).round() as u32 {
            let k = hash(i + 3, v.seed);
            let a = flown + k * TAU;
            let at = pos2(mid + half * 0.9 * (a * 0.7).sin(), ground - h * (0.32 + 0.12 * (a * 1.3 + k).sin()));
            p.circle_filled(at - vec2(0.0, size), size * 0.8, fade(Color32::WHITE, 0.7));
            p.add(Shape::ellipse_filled(at, vec2(size * 1.4, size), dim(*s.glow)));
            p.circle_filled(at, size * 0.45, dim(*s.trim));
        }
    }
    if v.burn > 0.6 {
        // Flat out: the sprinkler comes on.
        let head = pos2(bed.1 - w * 0.02, ground + h * 0.02);
        for i in 0..12 {
            let age = (v.t * 0.8 + i as f32 / 12.0).fract();
            let dir = if i % 2 == 0 { -1.0 } else { -0.6 };
            let at = head + vec2(dir * age * half * 0.9, -h * 0.5 * age * (1.0 - age) * 2.0);
            p.circle_filled(at, size * 0.6, fade(dim(*s.fill), 1.0 - age * 0.6));
        }
        p.rect_filled(Rect::from_center_size(head, vec2(size * 2.0, size * 2.0)), 0.0, dim(*s.craft));
    }
}

/// An inside wall with one window onto the sky that's already painted.
fn wall(p: &Painter, r: Rect, window: Rect, plaster: Color32, frame: Color32) {
    let window = window.intersect(r);
    for part in [
        Rect::from_min_max(r.min, pos2(r.right(), window.top())),
        Rect::from_min_max(pos2(r.left(), window.bottom()), r.max),
        Rect::from_min_max(pos2(r.left(), window.top()), pos2(window.left(), window.bottom())),
        Rect::from_min_max(pos2(window.right(), window.top()), pos2(r.right(), window.bottom())),
    ] {
        p.rect_filled(part, 0.0, plaster);
    }
    let bar = (window.height() * 0.05).clamp(1.0, 4.0);
    p.rect_stroke(window, 0.0, Stroke::new(bar, frame), StrokeKind::Outside);
    p.line_segment([pos2(window.center().x, window.top()), pos2(window.center().x, window.bottom())], Stroke::new(bar * 0.7, frame));
    p.line_segment([pos2(window.left(), window.center().y), pos2(window.right(), window.center().y)], Stroke::new(bar * 0.7, frame));
}

/// Wisps rising from `foot`: more and quicker the busier the agents are.
fn steam(p: &Painter, foot: Pos2, tall: f32, wide: f32, v: &View, c: Color32) {
    if v.grey {
        return;
    }
    let wisps = (1.0 + 3.0 * v.burn).round() as u32;
    let risen = 0.25 * v.t + 0.9 * v.worked;
    for i in 0..wisps {
        let age = (risen + i as f32 / wisps as f32).fract();
        let pts: Vec<Pos2> = (0..=8)
            .map(|j| {
                let u = j as f32 / 8.0;
                let y = foot.y - tall * (age * 0.5 + u * 0.5);
                pos2(foot.x + (i as f32 - (wisps - 1) as f32 / 2.0) * wide * 0.3 + (u * 5.0 + v.t * 1.5 + i as f32).sin() * wide * 0.25, y)
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new((wide * 0.12).max(1.0), fade(c, 0.5 * (1.0 - age)))));
    }
}

fn desk(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32) {
    let s = &th.scene;
    let (w, h) = (r.width(), r.height());
    let window = Rect::from_min_max(pos2(r.left() + w * 0.64, r.top() + h * 0.1), pos2(r.left() + w * 0.92, r.top() + h * 0.56));
    wall(p, r, window, dim(*s.far), dim(*s.trim));
    let top = r.bottom() - h * 0.22;
    p.rect_filled(Rect::from_min_max(pos2(r.left(), top), r.max), 0.0, dim(*s.trim));
    p.rect_filled(Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), top + h * 0.03)), 0.0, dim(mix(*s.trim, *s.craft, 0.4)));

    // The sticky notes: ten sheets when full.
    let note = (h * 0.3).min(w * 0.11);
    let sheet = (h * 0.024).max(0.6);
    let x = r.left() + w * 0.06;
    let pile = v.left.clamp(0.0, 1.0) * 10.0;
    let paper = dim(*s.glow);
    let edge = dim(mix(*s.glow, *s.trim, 0.45));
    if pile < 0.05 {
        p.rect_stroke(Rect::from_min_size(pos2(x, top + h * 0.06 - sheet), vec2(note, sheet)), 0.0, Stroke::new(1.0, fade(paper, 0.5)), StrokeKind::Inside);
    }
    let mut y = top + h * 0.06;
    for i in 0..pile.ceil() as u32 {
        let thick = sheet * (pile - i as f32).clamp(0.0, 1.0);
        let jog = (hash(i, v.seed) - 0.5) * note * 0.06;
        p.rect_filled(Rect::from_min_max(pos2(x + jog, y - thick), pos2(x + jog + note, y)), 0.0, if i % 2 == 0 { edge } else { paper });
        y -= thick;
    }
    if pile >= 0.05 {
        // The top sheet, seen from above, with a scribble on it.
        let face = Rect::from_min_max(pos2(x, y - note * 0.35), pos2(x + note, y));
        p.rect_filled(face, 0.0, paper);
        p.line_segment([face.left_center() + vec2(note * 0.15, 0.0), face.left_center() + vec2(note * 0.7, -note * 0.04)], Stroke::new(1.0, dim(*s.trim)));
    }

    // The monitor: code scrolls by faster the busier the agents are.
    let sh = h * 0.44;
    let sw = (sh * 1.6).min(w * 0.36);
    let screen = Rect::from_min_size(pos2(r.left() + w * 0.42 - sw / 2.0, top - h * 0.08 - sh), vec2(sw, sh));
    let glass = if v.grey { dim(mix(*s.near, *s.deep, 0.5)) } else { dim(*s.deep) };
    if night > 0.2 && !v.grey {
        for i in 0..4 {
            p.circle_filled(screen.center(), sw * (0.6 + i as f32 * 0.2), fade(*s.fill, 0.05 * night));
        }
    }
    p.rect_filled(Rect::from_min_max(pos2(screen.center().x - sw * 0.06, screen.bottom()), pos2(screen.center().x + sw * 0.06, top + 1.0)), 0.0, dim(*s.near));
    p.rect_filled(Rect::from_center_size(pos2(screen.center().x, top), vec2(sw * 0.34, h * 0.025)), 0.0, dim(*s.near));
    p.rect_filled(screen.expand((h * 0.025).max(1.0)), (h * 0.03).min(4.0), dim(*s.near));
    p.rect_filled(screen, 0.0, glass);
    let code = p.with_clip_rect(p.clip_rect().intersect(screen.shrink(sh * 0.06)));
    let row = (sh / 8.0).max(1.0);
    let scroll = if v.grey { 0.0 } else { 0.3 * v.t + 5.0 * v.worked };
    let first = scroll.floor() as i64;
    let inks = [*s.fill, *s.glow, *s.craft].map(|c| if v.grey { dim(c) } else { c });
    // New lines come in at the bottom and the rest move up, like a terminal.
    let base = screen.bottom() - sh * 0.08 - row * 0.2;
    let mut cursor = pos2(screen.left() + sw * 0.08, base);
    for j in 0..10i64 {
        let n = (first - j).rem_euclid(997) as u32;
        let y = base - (j as f32 + scroll.fract()) * row;
        let indent = (hash(n, 1) * 3.0).floor() * sw * 0.06;
        let long = sw * (0.15 + 0.55 * hash(n, 2));
        let a = pos2(screen.left() + sw * 0.08 + indent, y);
        code.line_segment([a, a + vec2(long, 0.0)], Stroke::new((row * 0.4).max(1.0), fade(inks[(n % 3) as usize], 0.85)));
        if j == 0 {
            cursor = a + vec2(long + row * 0.4, 0.0);
        }
    }
    // The cursor blinks at the end of the newest line.
    if !v.grey && (v.t * 2.0).fract() < 0.5 {
        code.rect_filled(Rect::from_min_size(cursor - vec2(0.0, row * 0.4), vec2(row * 0.45, row * 0.8)), 0.0, *s.glow);
    }

    // The mug, steaming when there's work on.
    let mw = (h * 0.15).min(w * 0.06);
    let mug = Rect::from_min_size(pos2(screen.right() + w * 0.05, top + h * 0.04 - mw * 1.1), vec2(mw, mw * 1.1));
    p.circle_stroke(mug.right_center(), mw * 0.3, Stroke::new((mw * 0.14).max(1.0), dim(*s.craft)));
    p.rect_filled(mug, mw * 0.15, dim(*s.craft));
    steam(p, mug.center_top(), (mug.top() - r.top()) * 0.8, mw, v, mix(*s.day_low, Color32::WHITE, 0.5));

    // The desk lamp, lit after dark.
    let foot = pos2(r.right() - w * 0.05, top + h * 0.02);
    let elbow = foot + vec2(-w * 0.03, -h * 0.34);
    let bulb = elbow + vec2(-w * 0.06, h * 0.06);
    let arm = Stroke::new((h * 0.02).max(1.0), dim(*s.near));
    p.line_segment([foot, elbow], arm);
    p.line_segment([elbow, bulb], arm);
    p.rect_filled(Rect::from_center_size(foot, vec2(w * 0.05, h * 0.03)), 0.0, dim(*s.near));
    let shade = h * 0.07;
    if night > 0.2 {
        let mut m = Mesh::default();
        m.colored_vertex(bulb, fade(*s.glow, 0.4 * night));
        m.colored_vertex(pos2(bulb.x - shade * 2.5, top), fade(*s.glow, 0.05));
        m.colored_vertex(pos2(bulb.x + shade * 1.5, top), fade(*s.glow, 0.05));
        m.add_triangle(0, 1, 2);
        p.add(m);
    }
    p.add(Shape::convex_polygon(
        vec![bulb + vec2(-shade, shade * 0.5), bulb + vec2(-shade * 0.2, -shade * 0.6), bulb + vec2(shade * 0.5, -shade * 0.2), bulb + vec2(shade * 0.4, shade * 0.6)],
        dim(*s.craft),
        Stroke::NONE,
    ));
    p.circle_filled(bulb + vec2(-shade * 0.2, shade * 0.4), shade * 0.3, if night > 0.2 { *s.glow } else { dim(*s.trim) });
}

fn kitchen(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32) {
    let s = &th.scene;
    let (w, h) = (r.width(), r.height());
    let window = Rect::from_min_max(pos2(r.left() + w * 0.04, r.top() + h * 0.08), pos2(r.left() + w * 0.36, r.top() + h * 0.5));
    wall(p, r, window, dim(*s.far), dim(*s.trim));
    let top = r.bottom() - h * 0.28;

    // The shelf of jars on the wall.
    let shelf = Rect::from_min_max(pos2(r.left() + w * 0.62, r.top() + h * 0.3), pos2(r.right() - w * 0.04, r.top() + h * 0.33));
    p.rect_filled(shelf, 0.0, dim(*s.trim));
    let jar = (h * 0.1).min(w * 0.04);
    let jars = [*s.fill, *s.deep, *s.glow];
    let mut x = shelf.left() + jar * 0.5;
    let mut i = 0;
    while x + jar < shelf.right() {
        let tall = jar * (1.0 + 0.4 * hash(i, 21));
        let body = Rect::from_min_max(pos2(x, shelf.top() - tall), pos2(x + jar, shelf.top()));
        p.rect_filled(body, jar * 0.2, dim(mix(*s.far, Color32::WHITE, 0.4)));
        p.rect_filled(Rect::from_min_max(pos2(body.left(), body.top() + tall * 0.35), body.max), jar * 0.2, dim(jars[i as usize % 3]));
        p.rect_filled(Rect::from_min_max(body.left_top() - vec2(0.0, tall * 0.12), body.right_top()), 0.0, dim(*s.craft));
        x += jar * 1.6;
        i += 1;
    }

    // The pendant lamp, lit after dark.
    let lamp = pos2(r.left() + w * 0.48, r.top() + h * 0.2);
    p.line_segment([pos2(lamp.x, r.top()), lamp], Stroke::new(1.0, dim(*s.near)));
    let shade = h * 0.08;
    if night > 0.2 {
        let mut m = Mesh::default();
        m.colored_vertex(lamp, fade(*s.glow, 0.35 * night));
        m.colored_vertex(pos2(lamp.x - shade * 3.0, top), fade(*s.glow, 0.04));
        m.colored_vertex(pos2(lamp.x + shade * 3.0, top), fade(*s.glow, 0.04));
        m.add_triangle(0, 1, 2);
        p.add(m);
    }
    p.add(Shape::convex_polygon(vec![lamp + vec2(-shade * 0.3, 0.0), lamp + vec2(shade * 0.3, 0.0), lamp + vec2(shade, shade * 0.7), lamp + vec2(-shade, shade * 0.7)], dim(*s.trim), Stroke::NONE));
    p.circle_filled(lamp + vec2(0.0, shade * 0.75), shade * 0.25, if night > 0.2 { *s.glow } else { dim(*s.craft) });

    // The counter.
    p.rect_filled(Rect::from_min_max(pos2(r.left(), top), r.max), 0.0, dim(*s.trim));
    p.rect_filled(Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), top + h * 0.04)), 0.0, dim(mix(*s.trim, *s.craft, 0.5)));
    for i in 1..6 {
        let x = r.left() + w * i as f32 / 6.0;
        p.line_segment([pos2(x, top + h * 0.06), pos2(x, r.bottom())], Stroke::new(1.0, dim(mix(*s.trim, *s.night_top, 0.3))));
    }

    // The sandwich: ten fillings when full, eaten from the top.
    let sw = (h * 0.42).min(w * 0.16);
    let board = Rect::from_min_size(pos2(r.left() + w * 0.08, top - h * 0.025), vec2(sw * 1.25, h * 0.025));
    p.rect_filled(board, board.height() * 0.4, dim(mix(*s.trim, *s.craft, 0.25)));
    let x0 = board.center().x - sw / 2.0;
    let bread = dim(mix(*s.glow, *s.trim, 0.3));
    let crust = dim(mix(*s.trim, *s.glow, 0.25));
    let slice = h * 0.045;
    let layer = h * 0.034;
    let fillings = [*s.deep, *s.fill, *s.glow, mix(*s.fill, Color32::WHITE, 0.55)];
    let mut y = board.top();
    p.rect_filled(Rect::from_min_max(pos2(x0, y - slice), pos2(x0 + sw, y)), slice * 0.4, crust);
    p.rect_filled(Rect::from_min_max(pos2(x0 + 1.0, y - slice), pos2(x0 + sw - 1.0, y - slice * 0.3)), slice * 0.3, bread);
    y -= slice;
    let left = v.left.clamp(0.0, 1.0) * 10.0;
    for i in 0..left.ceil() as u32 {
        let thick = layer * (left - i as f32).clamp(0.0, 1.0);
        let c = dim(fillings[i as usize % fillings.len()]);
        // Lettuce and ham hang over the edge a little; the rest sits inside.
        let over = if i % 2 == 0 { sw * 0.05 } else { -sw * 0.02 };
        p.rect_filled(Rect::from_min_max(pos2(x0 - over, y - thick), pos2(x0 + sw + over, y)), thick * 0.4, c);
        y -= thick;
    }
    if left > 0.05 {
        p.rect_filled(Rect::from_min_max(pos2(x0, y - slice * 1.3), pos2(x0 + sw, y)), slice * 0.7, crust);
        p.rect_filled(Rect::from_min_max(pos2(x0 + sw * 0.08, y - slice * 1.1), pos2(x0 + sw * 0.92, y - slice * 0.2)), slice * 0.5, bread);
        y -= slice * 1.3;
        let pick = pos2(x0 + sw * 0.5, y);
        p.line_segment([pick + vec2(0.0, slice), pick - vec2(0.0, h * 0.08)], Stroke::new((h * 0.01).max(1.0), dim(*s.craft)));
        p.circle_filled(pick - vec2(0.0, h * 0.08), (h * 0.02).max(1.0), dim(*s.deep));
    } else {
        // Only crumbs left.
        for i in 0..5 {
            p.circle_filled(pos2(x0 + sw * (0.2 + 0.15 * i as f32), y - 1.0), (h * 0.008).max(0.6), crust);
        }
    }

    // The stove and its pot: it bubbles and steams harder the busier the agents are.
    let stove = Rect::from_min_max(pos2(r.left() + w * 0.52, top - h * 0.02), pos2(r.left() + w * 0.8, top + h * 0.02));
    p.rect_filled(stove, 0.0, dim(*s.near));
    let pw = (h * 0.42).min(w * 0.17);
    let ph = h * 0.22;
    let pot = Rect::from_min_size(pos2(stove.center().x - pw / 2.0, stove.top() - h * 0.03 - ph), vec2(pw, ph));
    // The grate the pot sits on, over the burner.
    let grate = Stroke::new((h * 0.012).max(1.0), dim(mix(*s.near, *s.craft, 0.3)));
    p.line_segment([pos2(pot.left() - pw * 0.05, pot.bottom()), pos2(pot.right() + pw * 0.05, pot.bottom())], grate);
    for x in [pot.left() + pw * 0.05, pot.right() - pw * 0.05] {
        p.line_segment([pos2(x, pot.bottom()), pos2(x, stove.top())], grate);
    }
    if !v.grey {
        let live = 0.3 + 0.7 * v.burn;
        for i in 0..5 {
            let at = pos2(pot.left() + pw * (0.15 + 0.175 * i as f32), stove.top());
            let tall = h * 0.035 * live * (1.0 + 0.3 * (v.t * 6.0 + i as f32 * 1.3).sin());
            flame(p, at, pw * 0.05, tall, 1.6 * v.t + v.worked, i as f32, *s.fill, *s.glow);
        }
    }
    p.rect_filled(pot, pw * 0.08, dim(*s.craft));
    p.rect_filled(Rect::from_min_max(pos2(pot.left(), pot.top() + ph * 0.18), pos2(pot.right(), pot.top() + ph * 0.26)), 0.0, dim(mix(*s.craft, *s.near, 0.25)));
    for dx in [-1.0f32, 1.0] {
        let side = if dx < 0.0 { pot.left() } else { pot.right() };
        p.line_segment([pos2(side, pot.top() + ph * 0.3), pos2(side + dx * pw * 0.12, pot.top() + ph * 0.3)], Stroke::new((h * 0.02).max(1.0), dim(*s.near)));
    }
    let rattle = if v.grey || v.burn < 0.6 { 0.0 } else { (v.t * 18.0).sin() * h * 0.008 };
    let lid = Rect::from_min_max(pos2(pot.left() - pw * 0.04, pot.top() - h * 0.025 + rattle), pos2(pot.right() + pw * 0.04, pot.top() + rattle));
    p.rect_filled(lid, lid.height() * 0.5, dim(mix(*s.craft, *s.near, 0.15)));
    p.circle_filled(lid.center_top(), (h * 0.015).max(0.8), dim(*s.near));
    if !v.grey {
        let boiled = 0.4 * v.t + 2.0 * v.worked;
        for i in 0..(1.0 + 6.0 * v.burn).round() as u32 {
            let age = (boiled + hash(i, 33)).fract();
            let x = pot.left() + pw * (0.1 + 0.8 * hash(i, 34));
            p.circle_stroke(pos2(x, lid.top() - age * h * 0.06), (h * 0.012).max(0.7) * (1.0 + age), Stroke::new(1.0, fade(mix(*s.day_low, Color32::WHITE, 0.6), 1.0 - age)));
        }
    }
    steam(p, lid.center_top(), (lid.top() - r.top()) * 0.85, pw * 0.4, v, mix(*s.day_low, Color32::WHITE, 0.6));
}

#[allow(clippy::too_many_arguments)]
fn flame(p: &Painter, foot: Pos2, half: f32, tall: f32, t: f32, seed: f32, low: Color32, tip: Color32) {
    let n = 14;
    let mut m = Mesh::default();
    for i in 0..=n {
        let u = i as f32 / n as f32;
        let wide = half * ((u * PI * 0.92 + 0.35).sin().max(0.0) * (1.0 - u * 0.55)) * if i == n { 0.0 } else { 1.0 };
        let sway = u * u * half * (0.75 * (t * 2.3 + u * 3.0 + seed).sin() + 0.4 * (t * 4.1 + u * 5.0).sin());
        let y = foot.y - u * tall * (1.0 + 0.08 * (t * 3.7 + seed).sin());
        let c = mix(low, tip, u);
        m.colored_vertex(pos2(foot.x + sway - wide, y), c);
        m.colored_vertex(pos2(foot.x + sway + wide, y), c);
    }
    for i in 0..n as u32 {
        m.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
        m.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_sky_knows_day_from_night() {
        let midnight = crate::model::day_start(crate::model::now());
        assert!(sun(midnight + 12 * HOUR) > 0.2);
        assert!(sun(midnight + HOUR) < -0.2);
        // 21 January 2000 was a full moon.
        assert!((moon(948_430_800) - 0.5).abs() < 0.04);
    }

    /// Every point a shape is drawn through; for a circle or rectangle, the corners of its bounds.
    fn points(s: &Shape) -> Vec<Pos2> {
        match s {
            Shape::Vec(v) => v.iter().flat_map(points).collect(),
            Shape::Mesh(m) => m.vertices.iter().map(|v| v.pos).collect(),
            Shape::Path(p) => p.points.clone(),
            Shape::LineSegment { points, .. } => points.to_vec(),
            Shape::Circle(c) => vec![c.center - Vec2::splat(c.radius), c.center + Vec2::splat(c.radius)],
            Shape::Rect(r) => vec![r.rect.min, r.rect.max],
            other => {
                let b = other.visual_bounding_rect();
                vec![b.min, b.max]
            }
        }
    }

    /// The shapes one scene paints into `r`.
    fn drawn(th: &Theme, r: Rect, v: &View) -> Vec<Shape> {
        let ctx = eframe::egui::Context::default();
        ctx.begin_pass(Default::default());
        let p = Painter::new(ctx.clone(), eframe::egui::LayerId::background(), Rect::EVERYTHING);
        paint(&p, r, th, v);
        let mut out = ctx.end_pass();
        out.textures_delta.clear();
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    /// Hours in, a little more work must nudge the picture, not fling it on.
    #[test]
    fn a_change_of_pace_does_not_leap() {
        let shelf = crate::theme::Shelf::load();
        let noon = crate::model::day_start(crate::model::now()) + 12 * HOUR;
        let r = Rect::from_min_size(pos2(30.0, 40.0), vec2(320.0, 96.0));
        for kind in [SceneKind::Harbour, SceneKind::Campfire, SceneKind::Garden, SceneKind::Desk, SceneKind::Kitchen] {
            let mut th = (*shelf.get("tide-table")).clone();
            th.shape.scene = kind;
            let at = |burn: f32| {
                let v = View { left: 0.6, burn, at: noon, t: 36_000.0, worked: 9_000.0, grey: false, seed: 4 };
                drawn(&th, r, &v).iter().flat_map(points).collect::<Vec<_>>()
            };
            let (before, after) = (at(0.35), at(0.351));
            assert_eq!(before.len(), after.len(), "{kind:?}");
            let far = before.iter().zip(&after).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(far < 1.0, "{kind:?} jumps {far} points");
        }
    }

    #[test]
    fn every_scene_draws_cleanly_at_any_size_and_state() {
        let shelf = crate::theme::Shelf::load();
        let noon = crate::model::day_start(crate::model::now()) + 12 * HOUR;
        let sizes = [vec2(214.0, 58.0), vec2(320.0, 96.0), vec2(620.0, 190.0), vec2(1400.0, 128.0), vec2(40.0, 12.0)];
        for kind in [SceneKind::Harbour, SceneKind::Campfire, SceneKind::Garden, SceneKind::Desk, SceneKind::Kitchen] {
            for base in ["tide-table", "campfire"] {
                let mut th = (*shelf.get(base)).clone();
                th.shape.scene = kind;
                let mut sky = th.clone();
                sky.shape.scene = SceneKind::None;
                for size in sizes {
                    let r = Rect::from_min_size(pos2(30.0, 40.0), size);
                    let room = r.expand(size.min_elem());
                    for (left, burn, at, grey) in [
                        (1.0, 0.0, noon, false), (0.0, 1.0, noon, false), (0.5, 0.35, noon - 12 * HOUR, false),
                        (0.03, 0.7, noon + 7 * HOUR, false), (0.66, 0.9, noon, true),
                    ] {
                        let v = View { left, burn, at, t: 3.7, worked: 3.7 * burn, grey, seed: 4 };
                        let shapes = drawn(&th, r, &v);
                        let what = format!("{kind:?} on {base} at {size:?}, left {left}, burn {burn}");
                        assert!(shapes.len() > drawn(&sky, r, &v).len() + 3, "{what} draws nothing past the sky");
                        for q in shapes.iter().flat_map(points) {
                            assert!(q.x.is_finite() && q.y.is_finite(), "{what} has a point at {q:?}");
                            assert!(room.contains(q), "{what} reaches {q:?}, far outside {r:?}");
                        }
                    }
                }
                // A box with no room draws no scene over the sky, and neither hangs nor panics.
                for size in [vec2(0.0, 0.0), vec2(100.0, 0.0), vec2(0.0, 50.0), vec2(100.0, -5.0)] {
                    let r = Rect::from_min_size(pos2(30.0, 40.0), size);
                    let v = View { left: 0.5, burn: 0.5, at: noon, t: 1.0, worked: 0.5, grey: false, seed: 4 };
                    assert_eq!(drawn(&th, r, &v).len(), drawn(&sky, r, &v).len(), "{kind:?} on {base} draws into a {size:?} box");
                }
                // What's left and how busy both show in the picture.
                let r = Rect::from_min_size(pos2(30.0, 40.0), vec2(320.0, 96.0));
                let at = |left: f32, burn: f32| drawn(&th, r, &View { left, burn, at: noon, t: 3.7, worked: 3.7 * burn, grey: false, seed: 4 });
                assert!(at(1.0, 0.3) != at(0.2, 0.3), "{kind:?} on {base} looks the same full and nearly empty");
                assert!(at(0.6, 0.0) != at(0.6, 1.0), "{kind:?} on {base} looks the same idle and flat out");
                // Not live: the new scenes stand still, whatever the clock or the work.
                if matches!(kind, SceneKind::Garden | SceneKind::Desk | SceneKind::Kitchen) {
                    let still = |t: f32, burn: f32| drawn(&th, r, &View { left: 0.6, burn, at: noon, t, worked: t * burn, grey: true, seed: 4 });
                    assert!(still(1.0, 0.0) == still(9.0, 0.0), "{kind:?} on {base} moves while greyed");
                    assert!(still(1.0, 0.0) == still(1.0, 1.0), "{kind:?} on {base} follows the work while greyed");
                }
            }
        }
    }
}
