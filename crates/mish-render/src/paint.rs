// SPDX-License-Identifier: GPL-3.0-only
//! The strokes of an effect that paints: the pieces each is drawn in, and where it lies.

use crate::brush::{FLATNESS, Piece, Stroke, inside, long, piece, shrink_for};
use crate::plan::{Key, invert};
use mish_anim::eval::value_at;
use mish_core::effect::Effect;
use mish_core::layer::props;
use mish_core::paint::Tool;
use mish_core::property::{PropGroup, PropNode};
use mish_core::value::BezierPath;
use mish_core::{Layer, Time};
use mish_effects::Painted;
use mish_vector::geometry::largest_scale;
use mish_vector::kurbo::{Affine, CubicBez, ParamCurve, Point};

/// What there is to see of the strokes of an effect at layer time `tau`, the lowest first.
pub(crate) fn painted(
    layer: &Layer,
    e: &Effect,
    tau: Time,
    color: impl Fn([f64; 3]) -> [f64; 3],
) -> Vec<Painted> {
    // There may be thousands: the group they are in is looked for once.
    let inner = |g: &'_ PropGroup, name: &str| match g.0.get(name) {
        Some(PropNode::Group(g)) => g.clone(),
        _ => PropGroup::default(),
    };
    let all = [props::EFFECTS, &e.id.0.to_string(), props::STROKES];
    let all = all
        .iter()
        .fold(layer.props.clone(), |g, name| inner(&g, name));
    let one = |s: &mish_core::paint::Stroke| {
        let own = inner(&all, &s.id.0.to_string());
        let get = |name: &str| match own.0.get(name) {
            Some(PropNode::Prop(p)) => Some(value_at(p, tau)),
            _ => None,
        };
        Painted::new(s, get, &color)
    };
    e.strokes.iter().rev().filter_map(one).collect()
}

/// A curve is drawn in so many pieces at most, however large it is seen.
const STEPS: f64 = 1000.0;

/// Coats begin at multiples of this, so that those that are drawn smaller bring the same pixels
/// together in every part of a picture.
const GRID: f64 = 16.0;

/// A stroke as it is laid over what is below it.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    /// How much of each pixel it covers, in the part of the picture that it can touch.
    pub stroke: Stroke,
    /// That part: left, top, width and height.
    pub rect: [u32; 4],
    /// How many times smaller it is drawn there.
    pub shrink: u32,
    /// Not premultiplied. None if it takes away what is there.
    pub color: Option<[f32; 3]>,
    pub opacity: f32,
}

/// A stroke as straight pieces, with how hard the hand pressed at both ends of each.
fn straight(path: &BezierPath, flatness: f64) -> Vec<(Piece, [f64; 2])> {
    let at = |v: [f64; 2], t: [f64; 2]| Point::new(v[0] + t[0], v[1] + t[1]);
    let mut out = Vec::new();
    for i in 1..path.vertices.len() {
        let (a, b) = (path.vertices[i - 1], path.vertices[i]);
        let (from, to) = (path.out_tangents[i - 1], path.in_tangents[i]);
        let c = CubicBez::new(at(a, [0.0; 2]), at(a, from), at(b, to), at(b, [0.0; 2]));
        let pressed = |t: f64| path.pressure_between(i - 1, i, t);
        // How far a curve leaves its chord follows from how unevenly its corners lie.
        let bent = [
            c.p0.to_vec2() - 2.0 * c.p1.to_vec2() + c.p2.to_vec2(),
            c.p1.to_vec2() - 2.0 * c.p2.to_vec2() + c.p3.to_vec2(),
        ];
        let bent = bent.map(|v| v.hypot()).into_iter().fold(0.0, f64::max);
        let steps = (0.75 * bent / flatness).sqrt().ceil().clamp(1.0, STEPS);
        let mut last = (c.p0, pressed(0.0));
        for k in 1..=steps as usize {
            let t = k as f64 / steps;
            let next = (c.eval(t), pressed(t));
            if next.0 != last.0 {
                out.push(([last.0, next.0], [last.1, next.1]));
            }
            last = next;
        }
    }
    // A hand that did not move leaves a dab.
    if let (true, Some([x, y])) = (out.is_empty(), path.vertices.first()) {
        out.push((
            [Point::new(*x, *y); 2],
            [path.pressure_between(0, 0, 0.0); 2],
        ));
    }
    out
}

impl Coat {
    /// `to` leads from the layer to the picture of the effect, which has this `size`. None if there
    /// is nothing of the stroke in it.
    pub(crate) fn new(p: &Painted, to: [f64; 6], size: [u32; 2]) -> Option<Coat> {
        let map = Affine::new([to[0], to[3], to[1], to[4], to[2], to[5]]);
        let scale = largest_scale(map);
        if !(scale.is_finite() && scale > 0.0) || invert(&to).is_none() {
            return None;
        }
        let line = straight(&p.path, FLATNESS / scale);
        let all: f64 = line.iter().map(|(p, _)| long(p)).sum();
        if !all.is_finite() {
            return None;
        }
        // To the end of the last piece, whatever adding up its length has lost.
        let end = |p: f64| if p == 1.0 { f64::INFINITY } else { p * all };
        let [a, b] = p.part;
        let (from, to_end) = (end(a.min(b)), end(a.max(b)));
        let radius = p.width / 2.0;
        let around = radius * scale + 1.0;
        let [w, h] = size.map(f64::from);
        let (mut before, mut painted) = (0.0, 0.0);
        let mut pieces = Vec::new();
        let mut box_of = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for (one, pressed) in &line {
            let whole = long(one);
            let part = |at: f64| {
                if whole > 0.0 {
                    (at - before) / whole
                } else {
                    0.0
                }
            };
            let own = [part(from).max(0.0), part(to_end).min(1.0)];
            let on = before <= to_end && before + whole >= from;
            before += whole;
            let Some(seen) = inside(one.map(|p| map * p), around, [w, h]).filter(|_| on) else {
                continue;
            };
            let [s, t] = [own[0].max(seen[0]), own[1].min(seen[1])];
            if s >= t && whole > 0.0 {
                continue;
            }
            let ends = [s, t].map(|t| one[0].lerp(one[1], t));
            let wide = [s, t].map(|t| radius * (pressed[0] + (pressed[1] - pressed[0]) * t));
            pieces.push(piece(ends, [1.0; 2], wide));
            let ends = ends.map(|p| map * p);
            for p in ends {
                box_of[0] = box_of[0].min(p.x - around);
                box_of[1] = box_of[1].min(p.y - around);
                box_of[2] = box_of[2].max(p.x + around);
                box_of[3] = box_of[3].max(p.y + around);
            }
            let wide = 2.0 * around;
            painted += ((ends[0].distance(ends[1]) + wide) * wide).min(w * h);
        }
        let low = [box_of[0], box_of[1]].map(|v| (v.max(0.0) / GRID).floor() * GRID);
        let high = [box_of[2].min(w), box_of[3].min(h)];
        if pieces.is_empty() || low[0] >= high[0] || low[1] >= high[1] {
            return None;
        }
        let mut own = to;
        own[2] -= low[0];
        own[5] -= low[1];
        Some(Coat {
            stroke: Stroke {
                pieces: pieces.into(),
                flat: false,
                softness: p.softness,
                to: own,
            },
            rect: [low[0], low[1], high[0] - low[0], high[1] - low[1]].map(|v| v.ceil() as u32),
            shrink: shrink_for(painted),
            color: (p.tool == Tool::Brush).then(|| p.color.map(|v| v as f32)),
            opacity: p.opacity as f32,
        })
    }

    /// How many pixels it can touch.
    pub(crate) fn pixels(&self) -> f64 {
        f64::from(self.rect[2]) * f64::from(self.rect[3])
    }

    pub(crate) fn key(&self, k: &mut Key) {
        self.stroke.key(k);
        for n in self.rect.into_iter().chain([self.shrink]) {
            k.u64(n.into());
        }
        k.u64(self.color.is_some().into());
        k.f64s(&self.color.unwrap_or_default().map(f64::from));
        k.f64s(&[self.opacity.into()]);
    }
}
