// SPDX-License-Identifier: GPL-3.0-only
//! Strokes of paint. A stroke is drawn by its own pass, so there is no shader here.

use crate::draw::BLEND;
use crate::{Area, Category, Description, Pass, Picture, grown, same, union};
use mish_core::paint::{PAINT as KIND, Stroke, Tool};
use mish_core::value::{BezierPath, Value};

/// Wider than this no brush is.
const WIDEST: f64 = 10_000.0;

/// A stroke at one moment. Lengths and places are in pixels of the layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
    pub tool: Tool,
    /// It has a vertex at least.
    pub path: BezierPath,
    pub width: f64,
    /// The part of the brush, from its edge inwards, over which it goes to nothing.
    pub softness: f64,
    pub opacity: f64,
    /// The part of the line that is drawn, from 0 to 1, in either order.
    pub part: [f64; 2],
    /// In the working space, not premultiplied.
    pub color: [f64; 3],
}

impl Painted {
    /// What there is to see of a stroke with the values that `get` has for its properties, by name.
    /// One that it lacks is that of a new stroke. `color` brings a colour into the working space.
    pub fn new(
        stroke: &Stroke,
        get: impl Fn(&str) -> Option<Value>,
        color: impl Fn([f64; 3]) -> [f64; 3],
    ) -> Option<Painted> {
        use mish_core::layer::props;
        let defaults = stroke.tool.defaults();
        let value = |name: &str| {
            let usual = || Some(defaults.iter().find(|(n, _)| *n == name)?.1.value.clone());
            get(name).filter(Value::is_valid).or_else(usual)
        };
        let number = |name: &str, most: f64| match value(name) {
            Some(Value::Scalar(v)) => v.clamp(0.0, most),
            _ => 0.0,
        };
        let part = |name: &str| number(name, 100.0) / 100.0;
        let path = match value(props::PATH) {
            Some(Value::Path(p)) if !p.vertices.is_empty() => p,
            _ => return None,
        };
        let (own, opacity) = match value(props::COLOR) {
            Some(Value::Color([r, g, b, a])) => (color([r, g, b]), a.clamp(0.0, 1.0)),
            _ => ([0.0; 3], 1.0),
        };
        let painted = Painted {
            tool: stroke.tool,
            path,
            width: number(props::STROKE_WIDTH, WIDEST),
            softness: part(props::SOFTNESS),
            opacity: part(props::OPACITY) * opacity,
            part: [props::TRIM_START, props::TRIM_END].map(part),
            color: own,
        };
        let seen = stroke.visible
            && painted.width > 0.0
            && painted.opacity > 0.0
            && painted.part[0] != painted.part[1];
        seen.then_some(painted)
    }

    /// What it can touch of the layer. A curve never leaves the box around its vertices and their
    /// tangents.
    fn area(&self) -> Area {
        let p = &self.path;
        let all = p.vertices.iter().enumerate().flat_map(|(i, v)| {
            let end = |t: [f64; 2]| [v[0] + t[0], v[1] + t[1]];
            [*v, end(p.in_tangents[i]), end(p.out_tangents[i])]
        });
        let none = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let around = all.fold(none, |a, [x, y]| union(a, [x, y, x, y]));
        grown(around, [self.width / 2.0; 2])
    }
}

/// What was painted by hand, each stroke a line that can be changed later. Paint is seen where it was
/// put, also beside the layer: a text has no edge that one sees.
pub static PAINT: Description = Description {
    id: KIND,
    category: Category::Generate,
    params: &[BLEND],
    shader: "",
    covers: |v, area| {
        let lays = |s: &&Painted| s.tool == Tool::Brush;
        let strokes = v.painted().iter().filter(lays);
        let strokes = strokes.map(|s| v.around(s.area()));
        match v.choice(BLEND.id) {
            0 => strokes.fold(area, union),
            1 => area,
            _ => strokes.reduce(union).unwrap_or_default(),
        }
    },
    reads: same,
    passes: |v, _: &Picture| {
        // Without the layer, nothing painted is something else than the layer.
        match v.painted().is_empty() && v.choice(BLEND.id) != 2 {
            true => Vec::new(),
            false => vec![Pass::painting()],
        }
    },
};
