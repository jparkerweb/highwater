//! The two trains. The coal in the tender is what's left; the wheels, the smoke and the country
//! going by are how busy the agents are. An empty tender or a reading that isn't live stops it.
//!
//! The engines are drawn on a plan 100 units tall, with the top of the rail at 88.

use super::{View, hash, ribbon};
use crate::theme::{Theme, fade, mix};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Line {
    Branch,
    Express,
}

/// Coal is coal, whatever the theme.
const COAL: Color32 = Color32::from_rgb(28, 27, 31);
const SHINE: Color32 = Color32::from_rgb(112, 110, 124);

/// Drawing on the engine's plan.
struct Plan<'a> {
    p: &'a Painter,
    /// Where plan x = `mid`, y = 88 lands.
    origin: Pos2,
    mid: f32,
    /// Points on the screen to one unit of the plan.
    u: f32,
}

impl Plan<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x - self.mid, y - 88.0) * self.u
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, round: f32, c: Color32) {
        self.p.rect_filled(Rect::from_min_max(self.at(x, y), self.at(x + w, y + h)), round * self.u, c);
    }
    fn poly(&self, pts: &[(f32, f32)], c: Color32) {
        let pts = pts.iter().map(|(x, y)| self.at(*x, *y)).collect();
        self.p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    }
    fn dot(&self, x: f32, y: f32, radius: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), radius * self.u, c);
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), wide: f32, c: Color32) {
        self.p.line_segment([self.at(a.0, a.1), self.at(b.0, b.1)], Stroke::new((wide * self.u).max(0.6), c));
    }
    /// The top half of an oval sitting on `y`: domes and roofs.
    fn dome(&self, x: f32, y: f32, half: f32, tall: f32, c: Color32) {
        let pts: Vec<(f32, f32)> = (0..=10).map(|i| PI * i as f32 / 10.0).map(|a| (x - half * a.cos(), y - tall * a.sin())).collect();
        self.poly(&pts, c);
    }
    fn wheel(&self, x: f32, radius: f32, turn: f32, [tyre, face, hub]: [Color32; 3]) {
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
        self.dot(x, y, radius * 0.24, hub);
    }
}

/// How the train is going.
#[derive(Clone, Copy)]
struct Going {
    moving: bool,
    /// Distance covered, in units of the near ground.
    run: f32,
    /// How far the wheels have turned.
    turn: f32,
}

fn going(v: &View) -> Going {
    let live = !v.grey && v.left > 0.0;
    // Distance comes from the work done alone, so easing below the standing point makes nothing jump.
    // A stale reading or an empty tender does put the scenery back to its start.
    let worked = if live { v.worked } else { 0.0 };
    // The driving wheels stay under a turn a second, so their spokes don't seem to run backwards.
    Going { moving: live && v.burn >= 0.08, run: 72.0 * worked, turn: TAU * 0.85 * worked }
}

pub(super) fn paint(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32, line: Line) {
    let (w, h) = (r.width(), r.height());
    let go = going(v);
    // From the engine's first buffer to its last, on the plan.
    let (first, last) = match line {
        Line::Branch => (78.0, 262.0),
        Line::Express => (66.0, 310.0),
    };
    // The train keeps its shape: it fits the height, or the width if that's tighter.
    let grow = 1.18;
    let k = (h / 100.0).min(w / ((last - first) * grow + 12.0));
    let rail = r.bottom() - 12.0 * k;
    let country = Country { p, r, th, dim, rail, k };
    match line {
        Line::Branch => country.branch(go.run, v.seed),
        Line::Express => country.express(go.run, v.seed),
    }
    country.track(go.run);

    let plan = Plan { p, origin: pos2(r.center().x, rail), mid: (first + last) / 2.0, u: k * grow };
    // The headlamp's beam runs out to the edge of the picture.
    let (lamp_x, lamp_y) = match line {
        Line::Branch => (247.0, 59.0),
        Line::Express => (294.0, 55.0),
    };
    if night > 0.2 && !v.grey && v.left > 0.0 {
        let lamp = plan.at(lamp_x, lamp_y);
        if lamp.x < r.right() {
            let spread = (r.right() - lamp.x) * 0.16;
            p.add(Shape::convex_polygon(
                vec![lamp, pos2(r.right(), lamp.y - spread), pos2(r.right(), (lamp.y + spread).min(r.bottom()))],
                fade(*th.scene.glow, 0.22 * night),
                Stroke::NONE,
            ));
        }
    }
    let bob = if go.moving { (go.turn * 2.0).sin() * 0.5 } else { 0.0 };
    let body = Plan { origin: plan.origin + vec2(0.0, bob * plan.u), ..plan };
    // The train takes less of the night than the land, so a dark engine still stands out.
    let near = |c: Color32| if v.grey { dim(c) } else { mix(dim(c), c, 0.6) };
    let engine = Engine { plan: &body, th, v, dim: &near, night, go };
    match line {
        Line::Branch => engine.branch(),
        Line::Express => engine.express(),
    }
    engine.smoke(match line {
        Line::Branch => (231.0, 38.0),
        Line::Express => (272.0, 32.0),
    });
}

/// The land behind the line, measured in the same units as the train.
struct Country<'a> {
    p: &'a Painter,
    r: Rect,
    th: &'a Theme,
    dim: &'a dyn Fn(Color32) -> Color32,
    rail: f32,
    k: f32,
}

impl Country<'_> {
    /// A rolling line of land, `up` units above the rail, filled to the bottom.
    fn rolls(&self, up: f32, tall: f32, long: f32, run: f32, seed: f32, c: Color32) {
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

    fn roll(&self, x: f32, up: f32, tall: f32, long: f32, run: f32, seed: f32) -> f32 {
        let at = ((x - self.r.left()) / self.k + run) / long;
        let y = self.rail - (up + tall * (0.65 * (at + seed).sin() + 0.35 * (at * 2.3 + seed * 1.7).sin())) * self.k;
        y.clamp(self.r.top(), self.r.bottom())
    }

    /// The places, `every` units apart, where something standing by the line shows now.
    fn marks(&self, every: f32, run: f32, half: f32) -> impl Iterator<Item = (u32, f32)> {
        let (left, k) = (self.r.left(), self.k);
        let first = ((run - half) / every).ceil() as i64;
        let last = ((run + self.r.width() / k + half) / every).floor() as i64;
        (first..=last).map(move |i| (i.rem_euclid(9973) as u32, left + (i as f32 * every - run) * k))
    }

    fn branch(&self, run: f32, seed: u32) {
        let (s, k, dim) = (&self.th.scene, self.k, self.dim);
        let lean = seed as f32 * 1.7;
        self.rolls(33.0, 11.0, 34.0, run * 0.1, lean, dim(*s.far));
        self.rolls(17.0, 4.0, 42.0, run * 0.35, lean + 2.0, dim(*s.near));
        let leaf = dim(mix(*s.near, *s.deep, 0.4));
        let trunk = dim(mix(*s.trim, *s.deep, 0.55));
        for (i, x) in self.marks(78.0, run * 0.35, 16.0) {
            let size = 6.0 + 4.0 * hash(i, seed);
            let foot = self.roll(x, 17.0, 4.0, 42.0, run * 0.35, lean + 2.0);
            let head = pos2(x, foot - (size + 5.0) * k);
            self.p.line_segment([pos2(x, foot + 2.0 * k), head], Stroke::new((2.0 * k).max(0.6), trunk));
            self.p.circle_filled(head, size * k, leaf);
            self.p.circle_filled(head + vec2(size * 0.6, size * 0.4) * k, size * 0.65 * k, leaf);
        }
        // The fence along the line.
        let post = dim(mix(*s.craft, *s.near, 0.15));
        for (_, x) in self.marks(20.0, run, 1.0) {
            self.p.line_segment([pos2(x, self.rail - 13.0 * k), pos2(x, self.rail - 3.0 * k)], Stroke::new((1.6 * k).max(0.6), post));
        }
        self.p.hline(self.r.x_range(), self.rail - 10.0 * k, Stroke::new((1.2 * k).max(0.5), post));
    }

    fn express(&self, run: f32, seed: u32) {
        // One stretch of the range, as (along, height above the rail); it repeats.
        const RANGE: [(f32, f32); 11] = [
            (0.0, 18.0), (46.0, 60.0), (76.0, 32.0), (112.0, 68.0), (158.0, 22.0), (196.0, 44.0),
            (228.0, 28.0), (276.0, 64.0), (318.0, 30.0), (338.0, 42.0), (360.0, 18.0),
        ];
        let (s, r, k, dim) = (&self.th.scene, self.r, self.k, self.dim);
        let run_far = run * 0.1 + seed as f32 * 37.0;
        let height = |at: f32| {
            let at = at.rem_euclid(360.0);
            let i = RANGE.iter().position(|(x, _)| *x > at).unwrap_or(RANGE.len() - 1).max(1);
            let ((x0, y0), (x1, y1)) = (RANGE[i - 1], RANGE[i]);
            y0 + (y1 - y0) * (at - x0) / (x1 - x0)
        };
        let y = |up: f32| (self.rail - up * k).max(r.top());
        // Every turn of the range that shows, plus the two edges, so peaks stay sharp.
        let end = run_far + r.width() / k;
        let mut turns = vec![run_far, end];
        let mut tile = (run_far / 360.0).floor() * 360.0;
        while tile < end {
            turns.extend(RANGE[..10].iter().map(|(x, _)| tile + x).filter(|x| *x > run_far && *x < end));
            tile += 360.0;
        }
        turns.sort_by(f32::total_cmp);
        let top: Vec<Pos2> = turns.iter().map(|at| pos2(r.left() + (at - run_far) * k, y(height(*at)))).collect();
        let low: Vec<Pos2> = top.iter().map(|t| pos2(t.x, r.bottom())).collect();
        ribbon(self.p, &top, &low, dim(*s.far), dim(*s.far));
        // Snow on the three high tops, lying along their two slopes.
        for i in [1, 3, 7] {
            let (peak, up) = RANGE[i];
            for (_, x) in self.marks(360.0, run_far - peak, 14.0) {
                let cap = |(nx, ny): (f32, f32)| pos2(x + (nx - peak) * 0.27 * k, y(up + (ny - up) * 0.27));
                let (a, b) = (cap(RANGE[i - 1]), cap(RANGE[i + 1]));
                let dip = pos2(x, a.y.max(b.y) + 2.0 * k);
                self.p.add(Shape::convex_polygon(vec![pos2(x, y(up)), b, dip, a], dim(*s.craft), Stroke::NONE));
            }
        }
        self.rolls(12.0, 4.0, 46.0, run * 0.35, seed as f32, dim(*s.near));
        let pine = dim(mix(*s.near, *s.deep, 0.55));
        for (i, x) in self.marks(34.0, run * 0.35, 12.0) {
            if hash(i, seed + 3) < 0.35 {
                continue;
            }
            let tall = 13.0 + 11.0 * hash(i, seed);
            let foot = self.roll(x, 12.0, 4.0, 46.0, run * 0.35, seed as f32) + 3.0 * k;
            for (from, to, half) in [(0.0, 0.7, 8.0), (0.35, 1.0, 6.0)] {
                let pts = vec![pos2(x - half * k, foot - tall * from * k), pos2(x, foot - tall * to * k), pos2(x + half * k, foot - tall * from * k)];
                self.p.add(Shape::convex_polygon(pts, pine, Stroke::NONE));
            }
        }
    }

    /// Ballast, sleepers and the rail.
    fn track(&self, run: f32) {
        let (s, r, k, dim) = (&self.th.scene, self.r, self.k, self.dim);
        let ballast = dim(mix(mix(*s.trim, *s.deep, 0.5), *s.far, 0.6));
        self.p.rect_filled(Rect::from_min_max(pos2(r.left(), self.rail), r.max), 0.0, ballast);
        let sleeper = dim(mix(*s.trim, *s.deep, 0.75));
        for (_, x) in self.marks(12.0, run, 5.0) {
            let tie = Rect::from_min_max(pos2(x, self.rail + 1.5 * k), pos2(x + 5.0 * k, self.rail + 5.5 * k));
            self.p.rect_filled(tie, 0.0, sleeper);
        }
        self.p.hline(r.x_range(), self.rail + k, Stroke::new((2.0 * k).max(0.8), dim(mix(*s.craft, *s.deep, 0.2))));
    }
}

struct Engine<'a> {
    plan: &'a Plan<'a>,
    th: &'a Theme,
    v: &'a View,
    dim: &'a dyn Fn(Color32) -> Color32,
    night: f32,
    go: Going,
}

impl Engine<'_> {
    /// The heap above the tender's rim: its height is what's left.
    fn coal(&self, x0: f32, x1: f32, rim: f32, full: f32) {
        let left = self.v.left.clamp(0.0, 1.0);
        if left <= 0.0 {
            return;
        }
        // Never so flat that a little coal can't be seen.
        let tall = full * (0.15 + 0.85 * left);
        let wide = x1 - x0;
        let at = |u: f32, up: f32| self.plan.at(x0 + u * wide, rim - up * tall);
        let top: Vec<Pos2> = [
            (0.0, 0.0), (0.0, 0.55), (0.12, 0.8), (0.24, 0.7), (0.38, 0.97), (0.52, 0.82),
            (0.66, 1.0), (0.8, 0.74), (0.9, 0.84), (1.0, 0.55), (1.0, 0.0),
        ]
        .iter()
        .map(|(u, up)| at(*u, *up))
        .collect();
        let low: Vec<Pos2> = top.iter().map(|t| pos2(t.x, self.plan.at(x0, rim).y)).collect();
        let black = (self.dim)(COAL);
        ribbon(self.plan.p, &top, &low, black, black);
        // A rim of light, so the heap reads against a dark night.
        self.plan.p.add(Shape::line(top, Stroke::new((0.9 * self.plan.u).max(0.6), (self.dim)(SHINE))));
        for (u, up) in [(0.18, 0.5), (0.34, 0.72), (0.5, 0.42), (0.68, 0.74), (0.82, 0.4), (0.6, 0.2), (0.28, 0.24)] {
            let a = at(u, up);
            let s = self.plan.u;
            self.plan.p.add(Shape::convex_polygon(vec![a, a + vec2(5.0, -2.5) * s, a + vec2(7.0, 1.5) * s], (self.dim)(SHINE), Stroke::NONE));
        }
    }

    /// Window and lamp light: warm once it gets dark.
    fn pane(&self) -> Color32 {
        let s = &self.th.scene;
        if self.night > 0.2 && !self.v.grey { *s.glow } else { (self.dim)(mix(*s.day_top, *s.craft, 0.6)) }
    }

    fn fire(&self, x: f32, y: f32) {
        if self.v.grey || self.v.left <= 0.0 {
            return;
        }
        let flicker = 0.8 + 0.2 * (self.v.t * 9.0).sin() * if self.go.moving { 1.0 } else { 0.4 };
        let hot = mix(*self.th.scene.glow, Color32::from_rgb(255, 106, 20), 0.75);
        self.plan.rect(x, y, 10.0, 6.0, 1.5, fade(hot, flicker));
    }

    /// The side rod, turning with the driving wheels.
    fn rod(&self, from: f32, to: f32, radius: f32) {
        let turn = self.go.turn;
        let (dx, dy) = (turn.cos() * 3.0, turn.sin() * 3.0);
        let y = 88.0 - radius + dy;
        let steel = (self.dim)(mix(*self.th.scene.craft, *self.th.scene.deep, 0.15));
        self.plan.line((from + dx, y), (to + dx, y), 2.6, steel);
        self.plan.dot(from + dx, y, 1.6, steel);
        self.plan.dot(to + dx, y, 1.6, steel);
    }

    fn smoke(&self, chimney: (f32, f32)) {
        let v = self.v;
        if v.grey || v.left <= 0.0 {
            return;
        }
        let steam = (self.dim)(*self.th.scene.craft);
        if !self.go.moving {
            // Standing: one lazy puff.
            let age = (v.t * 0.2).fract();
            self.plan.dot(chimney.0 - 8.0 * age, chimney.1 - 3.0 - (chimney.1 - 24.0) * age, 2.5 + 5.0 * age, fade(steam, 0.75 * (1.0 - age)));
            return;
        }
        // Always as many puffs, so none moves when the pace changes: busier only makes them thicker.
        const PUFFS: u32 = 6;
        let thick = 0.55 + 0.45 * v.burn;
        let risen = 0.35 * v.t + 0.6 * v.worked;
        for i in 0..PUFFS {
            let age = (risen + i as f32 / PUFFS as f32).fract();
            // The puffs stop short of the top of the picture.
            let (x, y) = (chimney.0 - 100.0 * age, chimney.1 - 1.0 - (chimney.1 - 23.0) * age.sqrt());
            self.plan.dot(x, y, 3.0 + 6.0 * age, fade(steam, 0.9 * thick * (1.0 - age * age)));
        }
    }

    /// A green tank engine with brass lining and a three-axle tender.
    fn branch(&self) {
        let (s, plan, dim) = (&self.th.scene, self.plan, self.dim);
        let green = dim(*s.fill);
        let shade = dim(mix(*s.fill, *s.deep, 0.45));
        let black = dim(*s.deep);
        let red = dim(*s.trim);
        let brass = dim(mix(*s.glow, *s.trim, 0.18));
        let wheel = [black, red, brass];
        let turn = self.go.turn;

        // Tender.
        self.coal(83.0, 143.0, 55.0, 25.0);
        plan.poly(&[(80.0, 56.0), (146.0, 56.0), (144.0, 78.0), (82.0, 78.0)], green);
        plan.rect(78.0, 54.0, 70.0, 4.0, 1.5, shade);
        for (x, y, w, h) in [(86.0, 61.5, 54.0, 1.3), (86.0, 72.5, 54.0, 1.3), (86.0, 61.5, 1.3, 12.0), (138.7, 61.5, 1.3, 12.0)] {
            plan.rect(x, y, w, h, 0.0, brass);
        }
        plan.rect(79.0, 77.0, 68.0, 3.0, 0.0, black);
        for x in [94.0, 114.0, 134.0] {
            plan.wheel(x, 6.5, turn * 1.4, wheel);
        }
        plan.rect(146.0, 73.0, 9.0, 3.0, 0.0, black);

        // Cab, boiler and smokebox.
        plan.rect(154.0, 45.0, 30.0, 33.0, 0.0, green);
        plan.dome(169.5, 46.0, 18.5, 7.0, shade);
        plan.rect(161.0, 50.0, 15.0, 12.0, 2.0, self.pane());
        plan.rect(183.0, 54.0, 55.0, 20.0, 4.0, dim(mix(*s.fill, *s.craft, 0.07)));
        plan.rect(236.0, 53.0, 11.0, 22.0, 3.0, black);
        for x in [198.0, 220.0] {
            plan.rect(x - 0.8, 54.0, 1.6, 20.0, 0.0, brass);
        }
        plan.dome(211.0, 54.0, 7.0, 9.0, brass);
        plan.rect(227.0, 42.0, 8.0, 12.0, 0.0, black);
        plan.rect(225.0, 39.0, 12.0, 4.0, 0.5, black);
        plan.dot(247.0, 59.0, 3.0, self.pane());
        plan.rect(154.0, 74.0, 96.0, 5.0, 0.0, red);
        plan.poly(&[(250.0, 75.0), (262.0, 87.0), (244.0, 87.0)], black);
        self.fire(170.0, 68.0);
        plan.wheel(170.0, 8.5, turn * 1.2, wheel);
        plan.wheel(196.0, 10.5, turn, wheel);
        plan.wheel(220.0, 10.5, turn, wheel);
        plan.wheel(241.0, 5.5, turn * 1.8, wheel);
        self.rod(196.0, 220.0, 10.5);
    }

    /// A long black express engine on red wheels.
    fn express(&self) {
        let (s, plan, dim) = (&self.th.scene, self.plan, self.dim);
        let body = dim(*s.fill);
        let black = dim(*s.deep);
        let red = dim(*s.trim);
        let steel = dim(mix(*s.craft, *s.fill, 0.45));
        let wheel = [red, black, dim(*s.craft)];
        let turn = self.go.turn;

        // Tender.
        self.coal(72.0, 150.0, 51.0, 24.0);
        plan.rect(68.0, 52.0, 86.0, 25.0, 0.0, body);
        plan.rect(66.0, 50.0, 90.0, 4.0, 0.0, black);
        plan.rect(68.0, 68.0, 86.0, 3.0, 0.0, red);
        for x in [76.0, 146.0] {
            plan.dot(x, 60.0, 1.2, dim(*s.craft));
        }
        plan.rect(70.0, 77.0, 82.0, 3.0, 0.0, black);
        for x in [81.0, 97.0, 126.0, 142.0] {
            plan.wheel(x, 6.5, turn * 1.8, wheel);
        }
        plan.rect(154.0, 72.0, 9.0, 3.0, 0.0, black);

        // Cab, boiler and smokebox.
        plan.rect(162.0, 40.0, 32.0, 37.0, 0.0, body);
        plan.dome(178.0, 43.0, 20.0, 8.0, black);
        for x in [168.0, 180.0] {
            plan.rect(x, 46.0, 9.0, 12.0, 0.0, self.pane());
        }
        plan.rect(194.0, 49.0, 87.0, 23.0, 0.0, dim(mix(*s.fill, *s.craft, 0.06)));
        plan.rect(194.0, 52.0, 87.0, 2.5, 0.0, steel);
        for x in [220.0, 248.0] {
            plan.rect(x - 1.0, 49.0, 2.0, 23.0, 0.0, red);
        }
        plan.dome(236.0, 49.0, 8.0, 7.0, black);
        plan.poly(&[(266.0, 49.0), (267.5, 34.0), (276.5, 34.0), (278.0, 49.0)], black);
        plan.rect(279.0, 47.0, 14.0, 27.0, 4.0, black);
        plan.dot(294.0, 55.0, 3.6, self.pane());
        plan.rect(162.0, 72.0, 134.0, 5.0, 0.0, red);
        plan.poly(&[(293.0, 73.0), (310.0, 88.0), (288.0, 88.0)], black);
        plan.line((294.0, 75.0), (300.0, 87.0), 1.0, steel);
        plan.line((299.0, 76.0), (306.0, 87.0), 1.0, steel);
        self.fire(178.0, 65.0);
        plan.wheel(176.0, 6.5, turn * 1.8, wheel);
        for x in [204.0, 231.0, 258.0] {
            plan.wheel(x, 12.0, turn, wheel);
        }
        plan.wheel(283.0, 5.5, turn * 2.1, wheel);
        self.rod(204.0, 258.0, 12.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_work_done_takes_the_train_further() {
        let after = |worked: f32| going(&View { left: 0.6, burn: 0.5, at: 0, t: 0.0, worked, grey: false, seed: 4 });
        assert!(after(2.0).run > after(1.0).run && after(2.0).turn > after(1.0).turn);
    }

    /// Easing to a stop or away from one must leave the country and the wheels where they are.
    #[test]
    fn starting_and_stopping_does_not_jump() {
        let at = |burn: f32| going(&View { left: 0.6, burn, at: 0, t: 36_000.0, worked: 9_000.0, grey: false, seed: 4 });
        let (standing, moving) = (at(0.079), at(0.081));
        assert!(!standing.moving && moving.moving);
        assert_eq!((standing.run, standing.turn), (moving.run, moving.turn));
    }
}
