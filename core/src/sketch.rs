use std::f64::consts::{PI, TAU};

use crate::geometry::Point;

pub fn hash_seed(id: &str) -> u32 {
    id.encode_utf16().fold(0x811c9dc5u32, |h, unit| (h ^ unit as u32).wrapping_mul(0x01000193))
}

/// mulberry32, bit-identical to the JS version so existing seeds draw the same loops.
pub fn seeded_random(seed: u32) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_add(0x6d2b79f5);
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

const LOOP_GAP: f64 = 0.09;
const LOOP_TAIL_SPAN: f64 = TAU * 0.14;
const LOOP_FLARE: f64 = 0.22;
const LOOP_WOBBLE: f64 = 0.035;
const LOOP_STEPS: usize = 140;

/// Open polyline of a hand-drawn marker loop: gap near the start, flared tail, low wobble.
pub fn marker_loop_points(cx: f64, cy: f64, rx: f64, ry: f64, seed: u32) -> Vec<Point> {
    let mut rand = seeded_random(seed);
    let magnitude = 0.06 + rand() * 0.12;
    let tilt = magnitude * if rand() < 0.5 { -1.0 } else { 1.0 };
    let (sin_tilt, cos_tilt) = tilt.sin_cos();
    let p1 = rand() * TAU;
    let p2 = rand() * TAU;
    let gap_center = rand() * TAU;
    let start = gap_center + LOOP_GAP / 2.0 + (rand() - 0.5) * 0.15;
    let end = start + (TAU - LOOP_GAP);
    let tail_start = end - LOOP_TAIL_SPAN;

    (0..=LOOP_STEPS)
        .map(|i| {
            let t = start + (end - start) * (i as f64 / LOOP_STEPS as f64);
            let grow = if t > tail_start {
                let f = (t - tail_start) / (end - tail_start);
                1.0 + LOOP_FLARE * f * f
            } else {
                1.0
            };
            let w = (1.0 + LOOP_WOBBLE * ((t * 2.0 + p1).sin() * 0.6 + (t * 3.0 + p2).sin() * 0.4)) * grow;
            let ex = t.cos() * rx * w;
            let ey = t.sin() * ry * w;
            Point { x: cx + ex * cos_tilt - ey * sin_tilt, y: cy + ex * sin_tilt + ey * cos_tilt }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvedArrow {
    pub control: Point,
    pub head: [Point; 2],
}

const ARROW_CURVE: f64 = 0.30;
const ARROW_HEAD_SPREAD: f64 = PI / 7.0;

/// Quadratic control point bowing left of travel, plus an open V head on the end tangent.
pub fn curved_arrow(x1: f64, y1: f64, x2: f64, y2: f64, stroke_width: f64) -> Option<CurvedArrow> {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = dx.hypot(dy);
    if len < 1e-6 {
        return None;
    }
    let (nx, ny) = (dy / len, -dx / len);
    let control = Point {
        x: (x1 + x2) / 2.0 + nx * len * ARROW_CURVE,
        y: (y1 + y2) / 2.0 + ny * len * ARROW_CURVE,
    };
    let ang = (y2 - control.y).atan2(x2 - control.x);
    let head_len = 10f64.max(stroke_width * 3.0);
    let barb = |a: f64| Point { x: x2 - head_len * a.cos(), y: y2 - head_len * a.sin() };
    Some(CurvedArrow { control, head: [barb(ang - ARROW_HEAD_SPREAD), barb(ang + ARROW_HEAD_SPREAD)] })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelAnchor {
    pub x: f64,
    pub y: f64,
    pub align: HAlign,
    pub baseline: VAlign,
}

/// Places the label box beyond the tail on both axes so it never crosses the shaft.
pub fn arrow_label_anchor(x1: f64, y1: f64, x2: f64, y2: f64, stroke_width: f64, font_size: f64) -> LabelAnchor {
    let (dx, dy) = (x1 - x2, y1 - y2);
    let len = match dx.hypot(dy) {
        l if l == 0.0 => 1.0,
        l => l,
    };
    let (ux, uy) = (dx / len, dy / len);
    let gap = font_size * 0.5 + stroke_width;
    LabelAnchor {
        x: x1 + ux * gap,
        y: y1 + uy * gap,
        align: if ux >= 0.0 { HAlign::Left } else { HAlign::Right },
        baseline: if uy >= 0.0 { VAlign::Top } else { VAlign::Bottom },
    }
}
