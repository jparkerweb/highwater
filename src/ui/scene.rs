//! The living picture: what's left is how full it is, and how busy the agents are is how lively.
//! It follows the time of day. Everything is worked out here; nothing is fetched.

use crate::model::{DAY, HOUR, local};
use crate::theme::{SceneKind, Theme, fade, mix};
use chrono::{Datelike, Offset, Timelike};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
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
    match th.shape.scene {
        SceneKind::Harbour => harbour(p, r, th, v, &dim, night),
        SceneKind::Campfire => campfire(p, r, th, v, &dim),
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
    let speed = 0.7 + 1.9 * v.burn;
    let wave = |x: f32, k: f32| {
        let u = (x - r.left()) / 46.0;
        level + k * h * 0.045
            + swell * ((u * 2.1 + v.t * speed + k * 1.7).sin() + 0.5 * (u * 3.7 - v.t * speed * 0.7 + seed + k).sin())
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
    let size = h * 0.0125;
    let at = pos2(bx, wave(bx, 0.5));
    let place = |x: f32, y: f32| at + Vec2::new(x * tilt.cos() - y * tilt.sin(), x * tilt.sin() + y * tilt.cos()) * size;
    let poly = |pts: &[(f32, f32)], c: Color32| {
        let pts = pts.iter().map(|(x, y)| place(*x, *y)).collect();
        p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    };
    let (hull, trim) = (dim(*s.craft), dim(*s.trim));
    let dark = dim(mix(*s.deep, *th.scene.night_top, 0.4));
    if v.burn < 0.08 {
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
            flame(p, hearth, base * k, tall * k, v.t * (1.6 + live), seed + k * 5.0, color, tip);
        }
        for i in 0..(2.0 + 9.0 * live) as i32 {
            let age = (v.t * (0.25 + 0.3 * live) + i as f32 * 0.618).fract();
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
}
