//! The race car. The fuel cells along its side are what's left; the wheels, the exhaust, the wind and
//! the circuit going by are how busy the agents are. No fuel, or a reading that isn't live, stops it.

use super::plan::{Country, Going, Plan, going};
use super::{View, hash};
use crate::theme::{Theme, fade, mix};
use eframe::egui::{Color32, Painter, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::TAU;

pub(super) fn paint(p: &Painter, r: Rect, th: &Theme, v: &View, dim: &dyn Fn(Color32) -> Color32, night: f32) {
    let (w, h) = (r.width(), r.height());
    let go = going(v);
    let (first, last) = (58.0, 260.0);
    // The car keeps its shape: it fits the height, or the width if that's tighter.
    let grow = 1.3;
    let k = (h / 100.0).min(w / ((last - first) * grow + 12.0));
    let road = r.bottom() - 14.0 * k;
    let country = Country { p, r, th, dim, rail: road, k };
    let lights = if v.grey { 0.0 } else { night };
    country.circuit(&go, v.seed, lights);

    let u = k * grow;
    // The faster it goes the further forward it runs, which leaves room for the wind behind it.
    let room = ((w / u - (last - first)) / 2.0).max(0.0);
    let ahead = go.gust * (room * 0.55).min(30.0);
    let shake = (go.turn * 3.0).sin() * 0.7 * go.gust;
    let still = Plan { p, origin: pos2(r.center().x + ahead * u, road), mid: (first + last) / 2.0, u, blur: go.gust };
    let body = Plan { origin: still.origin + vec2(0.0, shake * u), ..still };
    // The car takes less of the night than the circuit, so it still stands out.
    let near = |c: Color32| if v.grey { dim(c) } else { mix(dim(c), c, 0.6) };
    let car = Car { road: &still, plan: &body, th, v, dim: &near, go };
    still.wind(r, first, v, go.gust, near(*th.scene.craft));
    car.exhaust();
    car.body();
}

impl Country<'_> {
    fn circuit(&self, go: &Going, seed: u32, lights: f32) {
        let (p, s, r, k, dim) = (self.p, &self.th.scene, self.r, self.k, self.dim);
        let (run, gust) = (go.run, go.gust);
        self.rolls(34.0, 9.0, 40.0, run * 0.1, seed as f32 * 1.7, dim(*s.far));
        let foot = self.rail - 13.0 * k;
        // The grandstand: three rows of people under a roof, with gaps between the stands.
        let stand = dim(mix(*s.far, *s.deep, 0.45));
        let roof = dim(mix(*s.far, *s.deep, 0.7));
        let crowd = [*s.craft, *s.trim, *s.fill, *s.glow].map(|c| dim(mix(c, *s.far, 0.25)));
        for (i, x) in self.marks(230.0, run * 0.4, 160.0) {
            // Wider than a small picture, so everything is trimmed to it.
            let at = |dx: f32, up: f32| pos2((x + dx * k).clamp(r.left(), r.right()), foot - up * k);
            p.rect_filled(Rect::from_min_max(at(0.0, 27.0), at(150.0, 0.0)), 0.0, stand);
            for dx in [4.0, 74.0, 144.0] {
                p.rect_filled(Rect::from_min_max(at(dx, 38.0), at(dx + 2.0, 26.0)), 0.0, roof);
            }
            p.rect_filled(Rect::from_min_max(at(-4.0, 41.0), at(154.0, 37.0)), 0.0, roof);
            for row in 0..3u32 {
                for seat in 0..20u32 {
                    let n = i.wrapping_mul(61).wrapping_add(row * 20 + seat);
                    let along = x + (5.0 + 7.2 * seat as f32 + 1.5 * row as f32) * k;
                    if hash(n, seed) > 0.2 && r.x_range().contains(along) {
                        let up = 10.0 + 6.5 * row as f32;
                        p.circle_filled(pos2(along, foot - up * k), 2.1 * k, crowd[(hash(n, 9) * 3.99) as usize]);
                    }
                }
            }
        }
        // Floodlights, lit after dark.
        let post = dim(mix(*s.deep, *s.far, 0.3));
        for (_, x) in self.marks(190.0, run * 0.7, 40.0) {
            let head = pos2(x, self.rail - 68.0 * k);
            p.line_segment([pos2(x, self.rail), head], Stroke::new((2.2 * k).max(0.6), post));
            let lamp = if lights > 0.2 { *s.glow } else { dim(mix(*s.craft, *s.far, 0.3)) };
            if lights > 0.2 {
                for i in 1..=3 {
                    p.circle_filled(head, 7.0 * i as f32 * k, fade(*s.glow, 0.09 * lights));
                }
            }
            p.rect_filled(Rect::from_center_size(head, vec2(13.0, 5.0) * k), 0.0, lamp);
        }
        // The barrier, in painted boards, and the grass in front of it.
        for (i, x) in self.marks(56.0, run * 0.7, 56.0) {
            let paint = [*s.trim, *s.craft, *s.fill][(i % 3) as usize];
            p.rect_filled(Rect::from_min_max(pos2(x.max(r.left()), foot - 7.0 * k), pos2((x + 56.5 * k).min(r.right()), foot + k)), 0.0, dim(mix(paint, *s.far, 0.15)));
        }
        p.rect_filled(Rect::from_min_max(pos2(r.left(), foot), r.max), 0.0, dim(*s.near));
        // The track, with its kerb along the far side; at speed the stripes run together.
        let kerb = self.rail - 7.0 * k;
        let (red, white) = (dim(*s.fill), dim(*s.craft));
        let smear = mix(red, white, 0.5);
        let blur = 0.7 * gust;
        p.rect_filled(Rect::from_min_max(pos2(r.left(), kerb), pos2(r.right(), kerb + 3.5 * k)), 0.0, mix(white, smear, blur));
        for (_, x) in self.marks(20.0, run, 10.0) {
            p.rect_filled(Rect::from_min_max(pos2(x, kerb), pos2(x + 10.0 * k, kerb + 3.5 * k)), 0.0, mix(red, smear, blur));
        }
        let tar = dim(mix(*s.deep, *s.far, 0.4));
        p.rect_filled(Rect::from_min_max(pos2(r.left(), kerb + 3.5 * k), r.max), 0.0, tar);
        let line = mix(dim(*s.craft), tar, 0.25 + 0.35 * gust);
        for (_, x) in self.marks(46.0, run, 24.0) {
            let dash = Rect::from_min_max(pos2(x, self.rail + 7.0 * k), pos2(x + (22.0 + 14.0 * gust) * k, self.rail + 9.0 * k));
            p.rect_filled(dash, 0.0, line);
        }
    }
}

struct Car<'a> {
    /// The plan the wheels stand on, and the one that shakes with the engine.
    road: &'a Plan<'a>,
    plan: &'a Plan<'a>,
    th: &'a Theme,
    v: &'a View,
    dim: &'a dyn Fn(Color32) -> Color32,
    go: Going,
}

impl Car<'_> {
    /// Ticking over, a faint puff; flat out, a flame and a long cloud off the back tyres.
    fn exhaust(&self) {
        let (v, gust, s) = (self.v, self.go.gust, &self.th.scene);
        if v.grey || v.left <= 0.0 {
            return;
        }
        let smoke = (self.dim)(mix(*s.craft, *s.deep, 0.15));
        // Always as many puffs, so none moves when the pace changes.
        const PUFFS: u32 = 16;
        for i in 0..PUFFS {
            let age = (0.25 * v.t + 0.55 * v.worked + i as f32 / PUFFS as f32).fract();
            let odd = hash(i, 5);
            let x = 74.0 - (12.0 + 105.0 * gust) * age;
            let y = 77.0 + 6.0 * gust - (9.0 + (8.0 + 22.0 * odd) * gust) * age;
            let size = 1.2 + 1.5 * age + gust * (1.5 + 8.0 * age);
            self.road.dot(x, y, size, fade(smoke, (0.22 + 0.4 * gust) * (1.0 - age)));
        }
        let hot = mix(*s.glow, Color32::from_rgb(255, 106, 20), 0.6);
        let flicker = 0.8 + 0.2 * (v.t * 11.0 + 9.0 * v.worked).sin();
        for (long, half, c) in [(34.0, 4.0, hot), (18.0, 2.2, *s.glow)] {
            self.plan.poly(&[(76.0, 73.0 - half), (76.0, 73.0 + half), (76.0 - long * gust * flicker, 73.0)], fade(c, (gust * 1.6).min(1.0)));
        }
    }

    fn body(&self) {
        let (s, plan, dim) = (&self.th.scene, self.plan, self.dim);
        let paint = dim(*s.fill);
        let shade = dim(mix(*s.fill, *s.deep, 0.35));
        let black = dim(mix(*s.deep, Color32::BLACK, 0.35));
        let second = dim(*s.trim);
        let white = dim(*s.craft);

        // Rear wing, floor and front wing.
        plan.poly(&[(68.0, 50.0), (74.0, 50.0), (86.0, 72.0), (78.0, 72.0)], black);
        plan.rect(59.0, 44.0, 24.0, 5.0, 1.0, second);
        plan.rect(58.0, 41.0, 4.0, 17.0, 1.0, second);
        plan.rect(76.0, 79.0, 170.0, 4.0, 1.0, black);
        // Engine cover, sidepod and nose.
        plan.poly(&[(78.0, 64.0), (134.0, 43.0), (145.0, 43.0), (152.0, 60.0), (152.0, 80.0), (78.0, 80.0)], paint);
        plan.poly(&[(92.0, 60.0), (134.0, 44.5), (137.0, 47.5), (96.0, 62.5)], second);
        plan.rect(141.0, 43.0, 5.0, 8.0, 1.0, black);
        // The driver, sunk into the cockpit.
        plan.dot(159.0, 53.5, 7.0, white);
        plan.rect(159.5, 51.0, 7.5, 4.0, 1.5, black);
        plan.poly(&[(148.0, 57.0), (172.0, 57.0), (258.0, 77.0), (258.0, 81.0), (148.0, 81.0)], paint);
        plan.line((172.0, 57.0), (177.0, 49.0), 1.6, black);
        plan.line((177.0, 49.0), (150.0, 46.0), 1.6, black);
        plan.poly(&[(203.0, 64.6), (212.0, 66.7), (232.0, 81.0), (221.0, 81.0)], second);
        plan.rect(236.0, 80.0, 24.0, 4.0, 1.0, second);
        plan.rect(256.0, 73.0, 4.0, 11.0, 1.0, second);
        plan.rect(103.0, 60.0, 93.0, 21.0, 3.0, shade);
        self.cells();

        for (x, radius) in [(89.0, 16.0), (213.0, 14.5)] {
            self.wheel(x, radius, black, white, second);
        }
    }

    /// Ten fuel cells in the side of the car, spent from the front; one part used is part filled.
    fn cells(&self) {
        let (s, plan, dim) = (&self.th.scene, self.plan, self.dim);
        let fuel = if self.v.grey { dim(*s.glow) } else { *s.glow };
        let empty = dim(mix(*s.deep, Color32::BLACK, 0.45));
        plan.rect(105.0, 62.0, 89.0, 17.0, 2.0, empty);
        let full = self.v.left.clamp(0.0, 1.0) * 10.0;
        for i in 0..10 {
            let x = 107.0 + 8.6 * i as f32;
            let have = (full - i as f32).clamp(0.0, 1.0);
            plan.rect(x, 64.0, 7.2, 13.0, 0.8, mix(empty, dim(*s.craft), 0.16));
            if have > 0.02 {
                let tall = 13.0 * have.max(0.12);
                plan.rect(x, 77.0 - tall, 7.2, tall, 0.8, fuel);
                plan.rect(x + 1.2, 77.0 - tall, 1.4, tall, 0.0, mix(fuel, Color32::WHITE, 0.5));
            }
        }
    }

    fn wheel(&self, x: f32, radius: f32, tyre: Color32, rim: Color32, band: Color32) {
        let (plan, y, turn) = (self.road, 88.0 - radius, self.go.turn);
        plan.dot(x, y, radius, tyre);
        plan.p.circle_stroke(plan.at(x, y), radius * 0.78 * plan.u, Stroke::new((1.3 * plan.u).max(0.6), band));
        plan.dot(x, y, radius * 0.56, rim);
        for i in 0..5 {
            let a = turn + TAU * i as f32 / 5.0;
            let hole = |b: f32, far: f32| plan.at(x + (a + b).cos() * radius * far, y + (a + b).sin() * radius * far);
            plan.p.add(Shape::convex_polygon(vec![hole(0.0, 0.14), hole(-0.38, 0.48), hole(0.38, 0.48)], tyre, Stroke::NONE));
        }
        plan.dot(x, y, radius * 0.56, fade(mix(tyre, rim, 0.5), 0.6 * plan.blur));
        plan.dot(x, y, radius * 0.13, band);
    }
}
