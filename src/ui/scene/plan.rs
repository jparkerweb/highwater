//! What the moving pictures share: a plan to draw a vehicle on, the land going by, the pace and the wind.
//!
//! A plan is 100 units tall, with the wheels standing at 88.

use super::{View, hash, ribbon};
use crate::theme::{Theme, fade, mix};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// Drawing on a vehicle's plan.
pub(super) struct Plan<'a> {
    pub(super) p: &'a Painter,
    /// Where plan x = `mid`, y = 88 lands.
    pub(super) origin: Pos2,
    pub(super) mid: f32,
    /// Points on the screen to one unit of the plan.
    pub(super) u: f32,
    /// How far the spokes blur together, from 0 to 1.
    pub(super) blur: f32,
}

impl Plan<'_> {
    pub(super) fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x - self.mid, y - 88.0) * self.u
    }
    pub(super) fn rect(&self, x: f32, y: f32, w: f32, h: f32, round: f32, c: Color32) {
        self.p.rect_filled(Rect::from_min_max(self.at(x, y), self.at(x + w, y + h)), round * self.u, c);
    }
    pub(super) fn poly(&self, pts: &[(f32, f32)], c: Color32) {
        let pts = pts.iter().map(|(x, y)| self.at(*x, *y)).collect();
        self.p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    }
    pub(super) fn dot(&self, x: f32, y: f32, radius: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), radius * self.u, c);
    }
    pub(super) fn line(&self, a: (f32, f32), b: (f32, f32), wide: f32, c: Color32) {
        self.p.line_segment([self.at(a.0, a.1), self.at(b.0, b.1)], Stroke::new((wide * self.u).max(0.6), c));
    }
    /// The top half of an oval sitting on `y`: domes and roofs.
    pub(super) fn dome(&self, x: f32, y: f32, half: f32, tall: f32, c: Color32) {
        let pts: Vec<(f32, f32)> = (0..=10).map(|i| PI * i as f32 / 10.0).map(|a| (x - half * a.cos(), y - tall * a.sin())).collect();
        self.poly(&pts, c);
    }
    pub(super) fn wheel(&self, x: f32, radius: f32, turn: f32, [tyre, face, hub]: [Color32; 3]) {
        let y = 88.0 - radius;
        self.dot(x, y, radius, tyre);
        self.dot(x, y, radius * 0.74, face);
        // Small wheels spin faster, so they get fewer spokes to keep from seeming to reverse.
        let spokes = if radius < 9.0 { 2 } else { 4 };
        for i in 0..spokes {
            let a = turn + PI * i as f32 / spokes as f32;
            let (dx, dy) = (a.cos() * radius * 0.74, a.sin() * radius * 0.74);
            self.line((x - dx, y - dy), (x + dx, y + dy), radius * 0.13, tyre);
        }
        self.dot(x, y, radius * 0.74, fade(mix(tyre, face, 0.45), 0.6 * self.blur));
        self.dot(x, y, radius * 0.24, hub);
    }

    /// A line of wind, bright at `head` and gone at `tail`, kept inside the picture.
    pub(super) fn streak(&self, r: Rect, head: f32, tail: f32, y: f32, wide: f32, c: Color32) {
        let (h, t) = (self.at(head, y), self.at(tail, y));
        let half = (wide * self.u).max(0.7) / 2.0;
        let x = |x: f32| x.clamp(r.left(), r.right());
        let mut m = Mesh::default();
        m.colored_vertex(pos2(x(h.x), h.y - half), c);
        m.colored_vertex(pos2(x(h.x), h.y + half), c);
        m.colored_vertex(pos2(x(t.x), t.y), Color32::TRANSPARENT);
        m.add_triangle(0, 1, 2);
        self.p.add(m);
    }

    /// Air rushing past the whole picture, and a wake pulled along behind the vehicle.
    pub(super) fn wind(&self, r: Rect, rear: f32, v: &View, gust: f32, c: Color32) {
        if gust <= 0.0 {
            return;
        }
        let (left, right) = (rear - (self.at(rear, 0.0).x - r.left()) / self.u, rear + (r.right() - self.at(rear, 0.0).x) / self.u);
        for i in 0..12u32 {
            let long = (30.0 + 45.0 * hash(i, 21)) * (0.3 + 0.7 * gust);
            let along = ((0.1 * v.t + 1.1 * v.worked) * (0.7 + 0.6 * hash(i, 22)) + hash(i, 23)).fract();
            let head = right - (right - left + 75.0) * along;
            let y = 19.0 + 60.0 * (i as f32 + hash(i, 24)) / 12.0;
            self.streak(r, head, head + long, y, 1.3, fade(c, 0.75 * gust));
        }
        for i in 0..6u32 {
            let flutter = 0.7 + 0.3 * (v.t * 5.0 + 9.0 * v.worked + i as f32 * 2.1).sin();
            let long = (34.0 + 34.0 * hash(i, 31)) * gust * flutter;
            let from = rear + 4.0 - 20.0 * hash(i, 32);
            self.streak(r, from, from - long, 30.0 + 8.0 * (i as f32 + hash(i, 33)), 1.9, fade(c, 0.9 * gust));
        }
    }
}

/// How the vehicle is going.
#[derive(Clone, Copy)]
pub(super) struct Going {
    /// How hard it is running, from 0 (standing) to 1: the smoke, the wind and the blur.
    pub(super) gust: f32,
    /// Distance covered, in units of the near ground.
    pub(super) run: f32,
    /// How far the wheels have turned.
    pub(super) turn: f32,
}

pub(super) fn going(v: &View) -> Going {
    let live = !v.grey && v.left > 0.0;
    // Distance comes from the work done alone, so easing below the standing point makes nothing jump.
    // A stale reading or an empty load does put the scenery back to its start.
    let worked = if live { v.worked } else { 0.0 };
    // `burn` rarely gets near 1, so a hard-working day already counts as flat out.
    let gust = if live { ((v.burn - 0.08) / 0.62).clamp(0.0, 1.0) } else { 0.0 };
    // At 30 frames a second the sleepers and spokes stay just slow enough not to seem to run backwards.
    Going { gust, run: 150.0 * worked, turn: TAU * 1.4 * worked }
}

/// The land behind the vehicle, measured in the same units.
pub(super) struct Country<'a> {
    pub(super) p: &'a Painter,
    pub(super) r: Rect,
    pub(super) th: &'a Theme,
    pub(super) dim: &'a dyn Fn(Color32) -> Color32,
    pub(super) rail: f32,
    pub(super) k: f32,
}

impl Country<'_> {
    /// A rolling line of land, `up` units above the rail, filled to the bottom.
    pub(super) fn rolls(&self, up: f32, tall: f32, long: f32, run: f32, seed: f32, c: Color32) {
        let r = self.r;
        let n = (r.width() / 6.0) as usize + 2;
        let top: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = r.left() + r.width() * i as f32 / n as f32;
                pos2(x, self.roll(x, up, tall, long, run, seed))
            })
            .collect();
        let low: Vec<Pos2> = top.iter().map(|t| pos2(t.x, r.bottom())).collect();
        ribbon(self.p, &top, &low, c, c);
    }

    pub(super) fn roll(&self, x: f32, up: f32, tall: f32, long: f32, run: f32, seed: f32) -> f32 {
        let at = ((x - self.r.left()) / self.k + run) / long;
        let y = self.rail - (up + tall * (0.65 * (at + seed).sin() + 0.35 * (at * 2.3 + seed * 1.7).sin())) * self.k;
        y.clamp(self.r.top(), self.r.bottom())
    }

    /// The places, `every` units apart, where something standing by the line shows now.
    pub(super) fn marks(&self, every: f32, run: f32, half: f32) -> impl Iterator<Item = (u32, f32)> {
        let (left, k) = (self.r.left(), self.k);
        let first = ((run - half) / every).ceil() as i64;
        let last = ((run + self.r.width() / k + half) / every).floor() as i64;
        (first..=last).map(move |i| (i.rem_euclid(9973) as u32, left + (i as f32 * every - run) * k))
    }
}
