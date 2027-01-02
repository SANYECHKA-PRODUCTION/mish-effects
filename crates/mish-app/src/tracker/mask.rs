// SPDX-License-Identifier: GPL-3.0-only
//! A mask that goes along with what is inside it: its outline for the tracker, and its path in
//! the frames that were tracked.

use super::Trackers;
use mish_anim::eval::value_at;
use mish_core::drawing::Mask;
use mish_core::layer::props;
use mish_core::property::Keyframe;
use mish_core::value::BezierPath;
use mish_core::{Id, Layer, LayerRef, Property, Time, Value};
use mish_track::{Motion, Warp};

/// Into so many pieces a curve is cut for the outline.
const PIECES: usize = 12;

/// What changes from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// All of the mask by one movement.
    Whole(Motion),
    /// Its shape.
    Shape,
}

impl Default for Change {
    fn default() -> Change {
        Change::Whole(Motion::default())
    }
}

/// How masks are followed: the same for all of them until it is changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    pub change: Change,
    /// Pixels from one frame to the next; by the size of the picture without a number.
    pub reach: Option<f64>,
}

impl Way {
    pub fn reach_in(&self, size: [f64; 2]) -> f64 {
        let usual = (size[0].min(size[1]) / 15.0).clamp(16.0, 160.0).round();
        self.reach.unwrap_or(usual)
    }
}

/// A mask on its way through the frames.
pub struct Moving {
    pub mask: Id,
    pub before: Property,
    pub now: Property,
    /// The frame it was found in last.
    pub last: Time,
}

impl Moving {
    pub fn new(l: &Layer, mask: Id, t: Time) -> Option<(Moving, BezierPath)> {
        let before = l.props.get(&Mask::prop(mask, props::PATH))?.clone();
        let path = path_at(&before, t)?;
        let mut new = Moving {
            mask,
            now: before.clone(),
            before,
            last: t,
        };
        new.put(t, path.clone(), Time(1));
        // The one it goes on from is as right as it was.
        let known = new.before.key_at(t).map(|i| new.before.keys[i].found);
        if let Some(i) = new.now.key_at(t) {
            new.now.keys[i].found = known.unwrap_or(false);
        }
        Some((new, path))
    }

    /// The same for its shape, of which only what is found changes.
    pub fn shape(l: &Layer, mask: Id, t: Time) -> Option<Moving> {
        let before = l.props.get(&Mask::prop(mask, props::PATH))?.clone();
        Some(Moving {
            mask,
            now: before.clone(),
            before,
            last: t,
        })
    }

    /// Its path at a time. The keyframes on the way there were for something else.
    pub fn put(&mut self, t: Time, path: BezierPath, apart: Time) {
        let (a, b) = (self.last.min(t), self.last.max(t));
        let first = self.last;
        let stays = |k: &&Keyframe| {
            let near = (k.time.0 - t.0).abs() < apart.0;
            k.time == first || !(near || k.time > a && k.time < b)
        };
        self.now.keys = self.now.keys.iter().filter(stays).cloned().collect();
        let dims = self.now.temporal_dims();
        let mut key = Keyframe::linear(t, Value::Path(path), dims);
        key.found = true;
        self.now.set_key(key);
        self.last = t;
    }
}

pub fn path_at(p: &Property, t: Time) -> Option<BezierPath> {
    match value_at(p, t) {
        Value::Path(p) => Some(p),
        _ => None,
    }
}

/// Why a mask cannot go along, by the key of the words for it.
pub fn refused(l: &Layer, m: &Mask) -> Option<&'static str> {
    if m.locked {
        return Some("tracker-mask-locked");
    }
    let p = l.props.get(&Mask::prop(m.id, props::PATH))?;
    if p.live_expression().is_some() {
        return Some("tracker-mask-expression");
    }
    let closed = |v: &Value| matches!(v, Value::Path(p) if p.closed && p.vertices.len() > 1);
    let all = p.keys.iter().all(|k| closed(&k.value));
    let open = !all || p.keys.is_empty() && !closed(&p.value);
    open.then_some("tracker-mask-open")
}

/// The outline of a closed path as a line with many corners.
pub fn outline(p: &BezierPath) -> Vec<[f64; 2]> {
    let n = p.vertices.len();
    let mut out = Vec::with_capacity(n * PIECES);
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, d) = (p.vertices[i], p.vertices[j]);
        let (go, come) = (p.out_tangents[i], p.in_tangents[j]);
        if go == [0.0; 2] && come == [0.0; 2] {
            out.push(a);
            continue;
        }
        let (b, c) = (
            [a[0] + go[0], a[1] + go[1]],
            [d[0] + come[0], d[1] + come[1]],
        );
        for k in 0..PIECES {
            let t = k as f64 / PIECES as f64;
            let s = 1.0 - t;
            let of = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            let at = |x: usize| of[0] * a[x] + of[1] * b[x] + of[2] * c[x] + of[3] * d[x];
            out.push([at(0), at(1)]);
        }
    }
    out
}

/// The path where a warp puts it.
pub fn carried(p: &BezierPath, w: &Warp) -> BezierPath {
    let steps = |all: &[[f64; 2]]| {
        let both = p.vertices.iter().zip(all);
        both.map(|(v, d)| w.step(*v, *d)).collect()
    };
    // As soft as it is large there.
    let grown = |v: &[f64; 2]| {
        let (a, b) = (w.step(*v, [1.0, 0.0]), w.step(*v, [0.0, 1.0]));
        (a[0] * b[1] - a[1] * b[0]).abs().sqrt()
    };
    BezierPath {
        vertices: p.vertices.iter().map(|v| w.map(*v)).collect(),
        in_tangents: steps(&p.in_tangents),
        out_tangents: steps(&p.out_tangents),
        closed: p.closed,
        feather: p
            .vertices
            .iter()
            .zip(&p.feather)
            .map(|(v, f)| f * grown(v))
            .collect(),
        // Its tangents went along: it keeps its form.
        ..BezierPath::default()
    }
}

impl Trackers {
    /// The mask of a layer that is worked with.
    pub fn mask<'a>(&self, at: LayerRef, l: &'a Layer) -> Option<&'a Mask> {
        let chosen = self.masks.get(&at);
        let by_id = l.masks.iter().find(|m| Some(&m.id) == chosen);
        by_id
            .or_else(|| l.masks.iter().find(|m| refused(l, m).is_none()))
            .or(l.masks.front())
    }

    pub fn choose_mask(&mut self, at: LayerRef, mask: Id) {
        self.masks.insert(at, mask);
        self.ended = None;
    }

    /// The path of the mask at a layer time, also while it is on its way.
    pub fn mask_path(&self, at: LayerRef, l: &Layer, t: Time) -> Option<BezierPath> {
        if let Some(m) = self.moving(at) {
            return path_at(&m.now, t);
        }
        let m = self.mask(at, l)?;
        path_at(l.props.get(&Mask::prop(m.id, props::PATH))?, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(x: f64) -> BezierPath {
        BezierPath {
            vertices: vec![[x, 0.0], [x + 10.0, 0.0], [x, 10.0]],
            in_tangents: vec![[0.0; 2]; 3],
            out_tangents: vec![[0.0, -4.0], [0.0; 2], [0.0; 2]],
            closed: true,
            ..BezierPath::default()
        }
    }

    #[test]
    fn keyframes_on_the_way_are_replaced_and_others_stay() {
        let mut l = Layer::new("", mish_core::LayerKind::Null, Time(0), Time(1000));
        let id = Id(5);
        let mut p = Property::new(Value::Path(path(0.0)));
        for t in [0, 95, 130, 400] {
            p.set_key(Keyframe::linear(Time(t), Value::Path(path(t as f64)), 1));
        }
        l.masks.push_back(Mask::new(id, "Mask"));
        l.props.insert(&Mask::prop(id, props::PATH), p);
        let (mut m, first) = Moving::new(&l, id, Time(100)).expect("a path");
        for t in [120, 140, 160] {
            m.put(Time(t), path(7.0), Time(10));
        }
        let times: Vec<i64> = m.now.keys.iter().map(|k| k.time.0).collect();
        assert_eq!(times, [0, 95, 100, 120, 140, 160, 400]);
        assert_eq!(path_at(&m.now, Time(100)), Some(first));
        assert_eq!(refused(&l, &l.masks[0]), None);
        l.masks[0].locked = true;
        assert_eq!(refused(&l, &l.masks[0]), Some("tracker-mask-locked"));
    }

    #[test]
    fn an_outline_goes_along_the_curves() {
        let o = outline(&path(0.0));
        assert_eq!(o.len(), PIECES + 2);
        assert_eq!(o[0], [0.0, 0.0]);
        // Of the curve from (0, 0) by (0, -4) to (10, 0), half of the way.
        assert_eq!(o[PIECES / 2], [5.0, -1.5]);
        assert_eq!(o[PIECES..], [[10.0, 0.0], [0.0, 10.0]]);
    }
}
