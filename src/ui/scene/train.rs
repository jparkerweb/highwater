//! The two trains. The coal piled on the flat wagon is what's left; the wheels, the smoke, the wind
//! and the country going by are how busy the agents are. No coal, or a reading that isn't live,
//! stops the train.
//!
//! The engines are drawn on a plan 100 units tall, with the top of the rail at 88.

use super::plan::{Country, Going, Plan, going};
use super::{View, hash, ribbon};
use crate::theme::{Theme, fade, mix};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Line {
    Branch,
    Express,
}

/// Coal is coal, whatever the theme.
const COAL: Color32 = Color32::from_rgb(28, 27, 31);
const SHINE: Color32 = Color32::from_rgb(112, 110, 124);

pub(super) fn paint(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32, line: Line) {
    let (w, h) = (r.width(), r.height());
    let go = going(v);
    // From the engine's first buffer to its last, on the plan.
    let (first, last) = match line {
        Line::Branch => (78.0, 262.0),
        Line::Express => (78.0, 310.0),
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
    country.track(go.run, go.gust);

    let u = k * grow;
    // The faster it goes the further forward it runs, which leaves room for the wind behind it.
    let room = ((w / u - (last - first)) / 2.0).max(0.0);
    let ahead = go.gust * (room * 0.55).min(30.0);
    let plan = Plan { p, origin: pos2(r.center().x + ahead * u, rail), mid: (first + last) / 2.0, u, blur: go.gust };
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
    let bob = (go.turn * 2.0).sin() * 1.1 * go.gust;
    let body = Plan { origin: plan.origin + vec2(0.0, bob * plan.u), ..plan };
    // The train takes less of the night than the land, so a dark engine still stands out.
    let near = |c: Color32| if v.grey { dim(c) } else { mix(dim(c), c, 0.6) };
    let engine = Engine { plan: &body, th, v, dim: &near, night, go };
    // All of this goes behind the train, so none of it hides the coal.
    plan.wind(r, first, v, go.gust, near(*th.scene.craft));
    engine.smoke(match line {
        Line::Branch => (231.0, 38.0),
        Line::Express => (272.0, 32.0),
    });
    engine.dust(first + 6.0);
    match line {
        Line::Branch => engine.branch(),
        Line::Express => engine.express(),
    }
}

impl Country<'_> {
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
        // Telegraph poles close to the line, which whip past at speed.
        let pole = dim(mix(*s.deep, *s.far, 0.3));
        for (_, x) in self.marks(130.0, run, 6.0) {
            let top = self.rail - 50.0 * k;
            self.p.line_segment([pos2(x, top), pos2(x, self.rail)], Stroke::new((2.0 * k).max(0.6), pole));
            for up in [3.0, 8.0] {
                self.p.line_segment([pos2(x - 5.0 * k, top + up * k), pos2(x + 5.0 * k, top + up * k)], Stroke::new((1.3 * k).max(0.5), pole));
            }
        }
    }

    /// Ballast, sleepers and the rail. At speed the sleepers smear together.
    fn track(&self, run: f32, gust: f32) {
        let (s, r, k, dim) = (&self.th.scene, self.r, self.k, self.dim);
        let ballast = dim(mix(mix(*s.trim, *s.deep, 0.5), *s.far, 0.6));
        self.p.rect_filled(Rect::from_min_max(pos2(r.left(), self.rail), r.max), 0.0, ballast);
        let sleeper = mix(dim(mix(*s.trim, *s.deep, 0.75)), ballast, 0.55 * gust);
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
    /// A flat wagon with the coal stacked on it: ten lumps when full, and an outline for each one gone.
    fn wagon(&self, x0: f32, x1: f32, bed: Color32, stripe: Color32, wheel: [Color32; 3]) {
        const DECK: f32 = 71.0;
        const LUMP: f32 = 7.3;
        let (s, plan, dim) = (&self.th.scene, self.plan, self.dim);
        let (black, u) = (dim(*s.deep), plan.u);
        for x in [x0 + 2.0, x1 - 4.0] {
            plan.rect(x, DECK - 9.0, 2.0, 9.0, 0.0, black);
        }
        plan.rect(x0 + 3.0, DECK + 5.0, x1 - x0 - 6.0, 3.0, 0.0, black);
        plan.rect(x0, DECK, x1 - x0, 6.0, 0.8, bed);
        plan.rect(x0, DECK + 2.2, x1 - x0, 1.6, 0.0, stripe);
        for x in [x0 + 9.0, x0 + 23.0, x1 - 23.0, x1 - 9.0] {
            plan.wheel(x, 6.0, self.go.turn * 1.9, wheel);
        }

        let lumps = self.v.left.clamp(0.0, 1.0) * 10.0;
        let (coal, shine) = (dim(COAL), dim(SHINE));
        // Dark outlines on a day sky, pale ones on a night sky.
        let gone = fade(dim(mix(*s.deep, *s.craft, if self.th.dark { 1.0 } else { self.night })), 0.5);
        let mut n = 0u32;
        for row in 0..4u32 {
            for i in 0..4 - row {
                let x = (x0 + x1) / 2.0 + LUMP * (i as f32 * 2.0 - (3 - row) as f32);
                let y = DECK - LUMP * (1.0 + row as f32 * 1.732);
                // Corners on a circle, a little out of step, so every lump is rough but still convex.
                let corners = |size: f32| -> Vec<Pos2> {
                    (0..8).map(|c| TAU * (c as f32 + 0.6 * hash(n * 8 + c, 11)) / 8.0).map(|a| plan.at(x + size * a.cos(), y + size * a.sin())).collect()
                };
                let have = (lumps - n as f32).clamp(0.0, 1.0);
                if have > 0.02 {
                    // A lump part gone sits on the ones below it, and never gets too small to see.
                    let size = LUMP * (0.45 + 0.55 * have);
                    let sink = vec2(0.0, (LUMP - size) * u);
                    let sunk = |q: Pos2| q + sink;
                    let edge = Stroke::new((0.8 * u).max(0.6), shine);
                    plan.p.add(Shape::convex_polygon(corners(size).into_iter().map(sunk).collect(), coal, edge));
                    let facet = [(-0.55, -0.1), (-0.1, -0.62), (0.3, -0.3), (-0.12, 0.02)];
                    let facet = facet.iter().map(|(a, b)| sunk(plan.at(x + a * size, y + b * size))).collect();
                    plan.p.add(Shape::convex_polygon(facet, shine, Stroke::NONE));
                } else {
                    plan.p.add(Shape::closed_line(corners(LUMP * 0.92), Stroke::new((0.8 * u).max(0.6), gone)));
                }
                n += 1;
            }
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
        let flicker = 0.8 + 0.2 * (self.v.t * 9.0).sin() * (0.4 + 0.6 * self.go.gust);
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

    /// Standing, a thin wisp straight up; flat out, a thick plume the length of the train.
    fn smoke(&self, chimney: (f32, f32)) {
        let (v, gust) = (self.v, self.go.gust);
        if v.grey || v.left <= 0.0 {
            return;
        }
        let s = &self.th.scene;
        let (lit, under) = ((self.dim)(*s.craft), (self.dim)(mix(*s.craft, *s.deep, 0.38)));
        let by = |slow: f32, fast: f32| slow + (fast - slow) * gust;
        // Always as many puffs, so none moves when the pace changes.
        const PUFFS: u32 = 18;
        let risen = 0.2 * v.t + 0.5 * v.worked;
        let puffs: Vec<(f32, f32, f32, f32)> = (0..PUFFS)
            .map(|i| {
                let age = (risen + i as f32 / PUFFS as f32).fract();
                let odd = hash(i, 5);
                let x = chimney.0 - by(9.0, 235.0) * age;
                // The puffs stop short of the top of the picture.
                let y = chimney.1 - 1.0 - (chimney.1 - 24.0) * age.powf(by(1.0, 0.5)) + by(0.0, 9.0) * (odd - 0.5) * age;
                (x, y, by(1.2, 4.0) + by(2.6, 9.0) * age.sqrt() * (0.75 + 0.5 * odd), by(0.4, 0.95) * (1.0 - age * age))
            })
            .collect();
        for (x, y, size, thick) in &puffs {
            self.plan.dot(*x, y + size * 0.3, *size, fade(under, thick * gust * 0.8));
        }
        for (x, y, size, thick) in &puffs {
            self.plan.dot(*x, *y, size * 0.88, fade(lit, *thick));
        }
    }

    /// Dust thrown up from the ballast behind the last wheels.
    fn dust(&self, from: f32) {
        let gust = self.go.gust;
        if gust <= 0.0 {
            return;
        }
        let s = &self.th.scene;
        let c = (self.dim)(mix(mix(*s.trim, *s.deep, 0.3), *s.craft, 0.6));
        for i in 0..8u32 {
            let age = (0.3 * self.v.t + 0.9 * self.v.worked + i as f32 / 8.0).fract();
            let up = (2.0 + 9.0 * hash(i, 41)) * age.sqrt();
            self.plan.dot(from - 58.0 * gust * age, 87.0 - up, 1.5 + 5.5 * age, fade(c, 0.7 * gust * (1.0 - age)));
        }
    }

    /// A tank engine with brass lining.
    fn branch(&self) {
        let (s, plan, dim) = (&self.th.scene, self.plan, self.dim);
        let paint = dim(*s.fill);
        let shade = dim(mix(*s.fill, *s.deep, 0.45));
        let black = dim(*s.deep);
        let red = dim(*s.trim);
        let brass = dim(mix(*s.glow, *s.trim, 0.18));
        let wheel = [black, red, brass];
        let turn = self.go.turn;

        self.wagon(80.0, 146.0, paint, brass, wheel);
        plan.rect(146.0, 73.0, 9.0, 3.0, 0.0, black);

        // Cab, boiler and smokebox.
        plan.rect(154.0, 45.0, 30.0, 33.0, 0.0, paint);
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

        self.wagon(80.0, 154.0, body, red, wheel);
        plan.rect(154.0, 73.0, 9.0, 3.0, 0.0, black);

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

    #[test]
    fn a_hard_days_work_is_flat_out_but_never_without_coal() {
        let at = |left: f32, burn: f32, grey: bool| going(&View { left, burn, at: 0, t: 0.0, worked: 1.0, grey, seed: 4 }).gust;
        assert!(at(0.6, 0.4, false) > 0.4 && at(0.6, 0.7, false) > 0.99);
        assert_eq!((at(0.0, 1.0, false), at(0.6, 1.0, true)), (0.0, 0.0));
    }

    /// Easing to a stop or away from one must leave the country and the wheels where they are.
    #[test]
    fn starting_and_stopping_does_not_jump() {
        let at = |burn: f32| going(&View { left: 0.6, burn, at: 0, t: 36_000.0, worked: 9_000.0, grey: false, seed: 4 });
        let (standing, moving) = (at(0.079), at(0.081));
        assert!(standing.gust == 0.0 && moving.gust > 0.0 && moving.gust < 0.01);
        assert_eq!((standing.run, standing.turn), (moving.run, moving.turn));
    }
}
