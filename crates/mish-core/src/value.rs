// SPDX-License-Identifier: GPL-3.0-only
//! Property values.

use crate::Id;
use serde::{Deserialize, Serialize};

/// A Bezier path (masks, shapes, path properties). Tangents are relative to their vertex.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BezierPath {
    pub vertices: Vec<[f64; 2]>,
    pub in_tangents: Vec<[f64; 2]>,
    pub out_tangents: Vec<[f64; 2]>,
    pub closed: bool,
    /// How far the edge of a mask is soft at each vertex, outwards, or inwards if it is
    /// negative; in between it goes over smoothly. Empty if it is hard all around.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feather: Vec<f64>,
    /// Of a curve that is drawn by its vertices alone: how round it is at each of them, from 0,
    /// a corner, to 1. Its tangents follow from the vertices, see [`BezierPath::settle`]. Empty
    /// if they are set by hand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub round: Vec<f64>,
    /// Of a line that a hand has drawn: how hard it pressed at each vertex, from 0 to 1. In
    /// between it changes evenly. Empty for any other path.
    // Added in schema 25.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<f64>,
}

impl BezierPath {
    pub fn is_well_formed(&self) -> bool {
        self.in_tangents.len() == self.vertices.len()
            && self.out_tangents.len() == self.vertices.len()
            && (self.feather.is_empty() || self.feather.len() == self.vertices.len())
            && self.feather.iter().all(|v| v.is_finite())
            && (self.round.is_empty() || self.round.len() == self.vertices.len())
            && (self.pressure.is_empty() || self.pressure.len() == self.vertices.len())
            && { self.round.iter().chain(&self.pressure) }.all(|v| (0.0..=1.0).contains(v))
            && self
                .vertices
                .iter()
                .chain(&self.in_tangents)
                .chain(&self.out_tangents)
                .flatten()
                .all(|v| v.is_finite())
    }

    /// How far the edge is soft at vertex `i`.
    pub fn feather_at(&self, i: usize) -> f64 {
        self.feather.get(i).copied().unwrap_or(0.0)
    }

    /// Say how far it is soft at vertex `i`.
    pub fn set_feather(&mut self, i: usize, to: f64) {
        self.feather.resize(self.vertices.len(), 0.0);
        if let Some(v) = self.feather.get_mut(i) {
            *v = to;
        }
        if self.feather.iter().all(|v| *v == 0.0) {
            self.feather.clear();
        }
    }

    /// How hard the hand pressed between vertices `i` and `j`, at `t` of the way.
    pub fn pressure_between(&self, i: usize, j: usize, t: f64) -> f64 {
        let at = |i: usize| self.pressure.get(i).copied().unwrap_or(1.0);
        at(i) + (at(j) - at(i)) * t.clamp(0.0, 1.0)
    }

    /// It is drawn by its vertices alone.
    pub fn is_round(&self) -> bool {
        !self.round.is_empty()
    }

    /// Work out the tangents of a curve that is drawn by its vertices alone; any other path stays
    /// as it is. It goes through each vertex as a circle through it and its neighbours would, so
    /// that the vertices of a circle give a circle.
    pub fn settle(&mut self) {
        let n = self.vertices.len();
        if self.round.len() != n || n == 0 {
            return;
        }
        self.in_tangents = vec![[0.0; 2]; n];
        self.out_tangents = vec![[0.0; 2]; n];
        if n < 3 {
            return;
        }
        let v = &self.vertices;
        let step = |i: usize, j: usize| {
            let d = [v[j][0] - v[i][0], v[j][1] - v[i][1]];
            (d, d[0].hypot(d[1]))
        };
        let inner = if self.closed { 0..n } else { 1..n - 1 };
        for i in inner {
            let ((a, la), (b, lb)) = (step((i + n - 1) % n, i), step(i, (i + 1) % n));
            if la <= 0.0 || lb <= 0.0 {
                continue;
            }
            // The nearer neighbour says more about where it goes.
            let way = [0, 1].map(|k| a[k] / la * lb + b[k] / lb * la);
            let long = way[0].hypot(way[1]);
            if long <= 1e-9 * (la + lb) {
                // Straight back: a point.
                continue;
            }
            let way = way.map(|w| w / long);
            let handle = |d: [f64; 2], l: f64| {
                // As an arc has it, whose chord this is. Beyond a half circle it is no arc.
                let cos = ((way[0] * d[0] + way[1] * d[1]) / l).clamp(0.0, 1.0);
                self.round[i] * l * 2.0 / (3.0 * (1.0 + cos))
            };
            let (tin, tout) = (handle(a, la), handle(b, lb));
            self.in_tangents[i] = way.map(|w| -w * tin);
            self.out_tangents[i] = way.map(|w| w * tout);
        }
        if !self.closed {
            // An end mirrors the vertex next to it: the last piece is an arc, too.
            for (end, near) in [(0, 1), (n - 1, n - 2)] {
                let (d, l) = step(end, near);
                if l <= 0.0 {
                    continue;
                }
                let t = match end {
                    0 => self.in_tangents[near],
                    _ => self.out_tangents[near],
                };
                let along = 2.0 * (t[0] * d[0] + t[1] * d[1]) / (l * l);
                let t = [0, 1].map(|k| (t[k] - along * d[k]) * self.round[end]);
                match end {
                    0 => self.out_tangents[0] = t,
                    _ => self.in_tangents[end] = t,
                }
            }
        }
    }

    /// Between vertices `i` and `j`, at `t` of the way.
    pub fn feather_between(&self, i: usize, j: usize, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        let (a, b) = (self.feather_at(i), self.feather_at(j));
        a + (b - a) * t * t * (3.0 - 2.0 * t)
    }
}

/// A colour at a place of a gradient, 0 at its start and 1 at its end. Colours are like those
/// of [`Value::Color`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    pub at: f64,
    pub color: [f64; 4],
}

/// Colours along a line, by their places. Before the first and after the last one their
/// colours go on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub stops: Vec<GradientStop>,
}

impl Gradient {
    pub fn is_well_formed(&self) -> bool {
        let finite = |s: &GradientStop| s.at.is_finite() && s.color.iter().all(|c| c.is_finite());
        !self.stops.is_empty()
            && self.stops.iter().all(finite)
            && self.stops.windows(2).all(|w| w[0].at <= w[1].at)
    }

    /// The colour at place `at`.
    pub fn color_at(&self, at: f64) -> [f64; 4] {
        // The last one of several stops at the same place counts from there on.
        let next = self.stops.partition_point(|s| s.at <= at);
        let before = next.checked_sub(1).and_then(|i| self.stops.get(i));
        match (before, self.stops.get(next)) {
            (Some(a), Some(b)) => {
                let f = (at - a.at) / (b.at - a.at);
                [0, 1, 2, 3].map(|i| a.color[i] + (b.color[i] - a.color[i]) * f)
            }
            (Some(s), None) | (None, Some(s)) => s.color,
            (None, None) => [0.0; 4],
        }
    }
}

/// The value of a property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "v", rename_all = "snake_case")]
pub enum Value {
    Scalar(f64),
    Vec2([f64; 2]),
    Vec3([f64; 3]),
    /// Non-linear RGBA, 0..1 (values outside are allowed for 32-bit work).
    Color([f64; 4]),
    Path(BezierPath),
    Gradient(Gradient),
    Text(String),
    /// Index into a fixed menu (blend mode, light type...).
    Enum(u32),
    /// A layer in the same composition, or none.
    Layer(Option<Id>),
    /// A mask of the same layer, or none. It may be gone, as that of a text on a path may.
    Mask(Option<Id>),
}

/// The kind of a value, fixed for each property.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    Scalar,
    Vec2,
    Vec3,
    Color,
    Path,
    Gradient,
    Text,
    Enum,
    Layer,
    Mask,
}

impl ValueKind {
    /// Number of numeric components, or 0 for kinds that do not interpolate numerically.
    pub fn dims(self) -> usize {
        match self {
            ValueKind::Scalar => 1,
            ValueKind::Vec2 => 2,
            ValueKind::Vec3 => 3,
            ValueKind::Color => 4,
            _ => 0,
        }
    }
}

impl Value {
    pub fn kind(&self) -> ValueKind {
        match self {
            Value::Scalar(_) => ValueKind::Scalar,
            Value::Vec2(_) => ValueKind::Vec2,
            Value::Vec3(_) => ValueKind::Vec3,
            Value::Color(_) => ValueKind::Color,
            Value::Path(_) => ValueKind::Path,
            Value::Gradient(_) => ValueKind::Gradient,
            Value::Text(_) => ValueKind::Text,
            Value::Enum(_) => ValueKind::Enum,
            Value::Layer(_) => ValueKind::Layer,
            Value::Mask(_) => ValueKind::Mask,
        }
    }

    /// Finite numbers and well-formed paths. JSON cannot store NaN, and NaN poisons rendering.
    pub fn is_valid(&self) -> bool {
        match self {
            Value::Path(p) => p.is_well_formed(),
            Value::Gradient(g) => g.is_well_formed(),
            _ => self.components().iter().all(|c| c.is_finite()),
        }
    }

    /// Numeric components (empty for non-numeric kinds).
    pub fn components(&self) -> Vec<f64> {
        match self {
            Value::Scalar(v) => vec![*v],
            Value::Vec2(v) => v.to_vec(),
            Value::Vec3(v) => v.to_vec(),
            Value::Color(v) => v.to_vec(),
            _ => Vec::new(),
        }
    }

    /// Build a numeric value of `kind` from components; missing components are 0.
    pub fn from_components(kind: ValueKind, c: &[f64]) -> Option<Value> {
        let g = |i: usize| c.get(i).copied().unwrap_or(0.0);
        Some(match kind {
            ValueKind::Scalar => Value::Scalar(g(0)),
            ValueKind::Vec2 => Value::Vec2([g(0), g(1)]),
            ValueKind::Vec3 => Value::Vec3([g(0), g(1), g(2)]),
            ValueKind::Color => Value::Color([g(0), g(1), g(2), g(3)]),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(vertices: Vec<[f64; 2]>, closed: bool) -> BezierPath {
        let n = vertices.len();
        let mut p = BezierPath {
            vertices,
            round: vec![1.0; n],
            closed,
            ..BezierPath::default()
        };
        p.settle();
        assert!(p.is_well_formed());
        p
    }

    /// Places on the curve, between every two vertices.
    fn places(p: &BezierPath) -> Vec<[f64; 2]> {
        let n = p.vertices.len();
        let last = if p.closed { n } else { n - 1 };
        let mut out = Vec::new();
        for i in 0..last {
            let j = (i + 1) % n;
            let (a, d) = (p.vertices[i], p.vertices[j]);
            let (b, c) = (p.out_tangents[i], p.in_tangents[j]);
            for t in [0.1, 0.25, 0.5, 0.75, 0.9] {
                let u: f64 = 1.0 - t;
                out.push([0, 1].map(|k| {
                    u.powi(3) * a[k]
                        + 3.0 * u * u * t * (a[k] + b[k])
                        + 3.0 * u * t * t * (d[k] + c[k])
                        + t.powi(3) * d[k]
                }));
            }
        }
        out
    }

    fn on_circle(degrees: &[f64]) -> Vec<[f64; 2]> {
        let at = |a: &f64| {
            [
                5.0 + 100.0 * a.to_radians().cos(),
                100.0 * a.to_radians().sin(),
            ]
        };
        degrees.iter().map(at).collect()
    }

    fn off(p: &BezierPath) -> f64 {
        let far = |q: [f64; 2]| ((q[0] - 5.0).hypot(q[1]) - 100.0).abs();
        places(p).into_iter().map(far).fold(0.0, f64::max)
    }

    #[test]
    fn vertices_of_a_circle_give_a_circle() {
        // Also where they are not spread evenly.
        for all in [
            &[0.0, 90.0, 180.0, 270.0][..],
            &[0.0, 40.0, 130.0, 200.0, 290.0],
        ] {
            let far = off(&round(on_circle(all), true));
            assert!(far < 0.05, "{far} of 100");
        }
        // An open one has arcs at its ends, too.
        let far = off(&round(on_circle(&[0.0, 50.0, 120.0]), false));
        assert!(far < 0.05, "{far} of 100");
    }

    #[test]
    fn corners_and_lines_stay_straight() {
        let mut p = round(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], true);
        p.round = vec![0.0; 3];
        p.settle();
        assert_eq!(p.in_tangents, vec![[0.0; 2]; 3]);
        assert_eq!(p.out_tangents, vec![[0.0; 2]; 3]);
        // On a line it goes evenly, and there and back again is a point.
        let p = round(vec![[0.0, 0.0], [3.0, 0.0], [9.0, 0.0]], false);
        assert_eq!(p.out_tangents[1], [2.0, 0.0]);
        assert!(places(&p).iter().all(|q| q[1] == 0.0));
        let p = round(vec![[0.0, 0.0], [5.0, 0.0], [0.0, 0.0]], false);
        assert_eq!(p.out_tangents[1], [0.0; 2]);
        // Two vertices, or the same one twice, give no direction.
        round(vec![[0.0, 0.0], [5.0, 0.0]], true);
        round(vec![[1.0, 1.0]; 4], true);
        round(Vec::new(), true);
    }

    #[test]
    fn a_path_with_tangents_of_its_own_keeps_them() {
        let mut p = round(on_circle(&[0.0, 90.0, 180.0]), true);
        p.round.clear();
        p.in_tangents[0] = [7.0, 7.0];
        let before = p.clone();
        p.settle();
        assert_eq!(p, before);
        p.round = vec![1.0];
        assert!(!p.is_well_formed());
        p.round = vec![1.0, 2.0, 0.0];
        assert!(!p.is_well_formed());
    }
}
