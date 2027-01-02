// SPDX-License-Identifier: GPL-3.0-only
//! A line that is drawn by hand: a path of few curves near all the places the pointer went through.
//!
//! It is made while the hand still moves. What is behind the last vertex is done and does not
//! change any more, so a line does not wobble where it was drawn long ago.

use kurbo::{CubicBez, ParamCurve, Point, Vec2};
use mish_core::value::BezierPath;

/// How much the pressure between two vertices may be off.
const PRESSURE: f64 = 0.06;

/// A curve through more places than this ends, or every new one would take longer.
const MOST: usize = 200;

/// Where the line turns by more than this, in radians, there is a corner.
const CORNER: f64 = 1.0;

/// A place the pointer went through, and how hard the hand pressed there.
type Place = (Point, f64);

/// A line on its way.
#[derive(Clone, Debug)]
pub struct Hand {
    /// All vertices that are done. The last one is where the open curve begins.
    done: BezierPath,
    /// The places since then, that vertex among them.
    open: Vec<Place>,
    /// Which way the line goes on there, if it is no corner.
    way: Option<Vec2>,
    /// The curve near all of the open places.
    curve: Option<CubicBez>,
    /// How far from a place the line may go.
    near: f64,
}

fn unit(v: Vec2) -> Option<Vec2> {
    let long = v.hypot();
    (long > 0.0 && long.is_finite()).then(|| v / long)
}

/// Which way places go from the first of them: to the first that is not right beside it, for a
/// pointer goes by whole pixels.
fn heading<'a>(mut all: impl Iterator<Item = &'a Place>, near: f64) -> Option<Vec2> {
    let first = all.next()?.0;
    let mut way = None;
    for (p, _) in all {
        way = unit(*p - first).or(way);
        if first.distance(*p) > 4.0 * near {
            break;
        }
    }
    way
}

/// A curve from the first to the last of these places that leaves the one in the direction `out` and
/// comes to the other from `back`, as near to all as it gets. Also how far it is from them.
fn fitted(all: &[Place], out: Vec2, back: Vec2) -> (CubicBez, f64) {
    let (a, d) = (all[0].0, all[all.len() - 1].0);
    // How far along each place is, by its way from the first.
    let mut along = vec![0.0];
    for w in all.windows(2) {
        let last = along[along.len() - 1];
        along.push(last + w[0].0.distance(w[1].0));
    }
    let whole = along[along.len() - 1].max(f64::MIN_POSITIVE);
    for t in &mut along {
        *t /= whole;
    }
    let third = a.distance(d) / 3.0;
    let mut best = (
        CubicBez::new(a, a + out * third, d + back * third, d),
        f64::MAX,
    );
    for _ in 0..4 {
        // The lengths of both tangents that bring the curve nearest to all places.
        let (mut aa, mut ab, mut bb, mut ax, mut bx) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for ((p, _), t) in all.iter().zip(&along) {
            let s = 1.0 - t;
            let (u, v) = (3.0 * s * s * t, 3.0 * s * t * t);
            let plain = a.to_vec2() * (s * s * s + u) + d.to_vec2() * (t * t * t + v);
            let (x, y, rest) = (out * u, back * v, p.to_vec2() - plain);
            aa += x.dot(x);
            ab += x.dot(y);
            bb += y.dot(y);
            ax += x.dot(rest);
            bx += y.dot(rest);
        }
        let det = aa * bb - ab * ab;
        let long = [(ax * bb - bx * ab) / det, (bx * aa - ax * ab) / det];
        // Tangents that point back or go far beyond make loops: a third of the way is the usual.
        let fits = |v: f64| v.is_finite() && v > 0.01 * whole && v < 1.5 * whole;
        let [x, y] = if long.into_iter().all(fits) {
            long
        } else {
            [third; 2]
        };
        let c = CubicBez::new(a, a + out * x, d + back * y, d);
        let far = all
            .iter()
            .zip(&along)
            .map(|((p, _), t)| c.eval(*t).distance(*p));
        let far = far.fold(0.0, f64::max);
        if far >= best.1 {
            break;
        }
        best = (c, far);
        // Each place belongs to the nearest part of the curve: a step of Newton towards it.
        for ((p, _), t) in all.iter().zip(&mut along) {
            let (q, v, w) = (c.eval(*t) - *p, speed(&c, *t), bend(&c, *t));
            let below = v.dot(v) + q.dot(w);
            if below > 0.0 {
                *t = (*t - q.dot(v) / below).clamp(0.0, 1.0);
            }
        }
    }
    best
}

fn speed(c: &CubicBez, t: f64) -> Vec2 {
    let s = 1.0 - t;
    ((c.p1 - c.p0) * (s * s) + (c.p2 - c.p1) * (2.0 * s * t) + (c.p3 - c.p2) * (t * t)) * 3.0
}

fn bend(c: &CubicBez, t: f64) -> Vec2 {
    let (a, b) = ((c.p2 - c.p1) - (c.p1 - c.p0), (c.p3 - c.p2) - (c.p2 - c.p1));
    (a * (1.0 - t) + b * t) * 6.0
}

impl Hand {
    /// A line that begins here. It goes at most `near` from the places it is led through.
    pub fn new(at: [f64; 2], pressure: f64, near: f64) -> Hand {
        let pressure = pressure.clamp(0.0, 1.0);
        Hand {
            done: BezierPath {
                vertices: vec![at],
                in_tangents: vec![[0.0; 2]],
                out_tangents: vec![[0.0; 2]],
                pressure: vec![pressure],
                ..BezierPath::default()
            },
            open: vec![(Point::new(at[0], at[1]), pressure)],
            way: None,
            curve: None,
            near,
        }
    }

    /// The hand goes on to another place.
    pub fn go(&mut self, to: [f64; 2], pressure: f64) {
        let (to, pressure) = (Point::new(to[0], to[1]), pressure.clamp(0.0, 1.0));
        let Some(last) = self.open.last_mut() else {
            return;
        };
        // One that stands still may press harder.
        if last.0.distance(to) < self.near / 2.0 {
            last.1 = last.1.max(pressure);
            if let ([_], Some(p)) = (&self.open[..], self.done.pressure.last_mut()) {
                *p = p.max(pressure);
            }
            return;
        }
        self.open.push((to, pressure));
        if let Some(c) = self.fit() {
            self.curve = Some(c);
            return;
        }
        // Too much for one curve: what there was of it is done, and another one begins.
        self.open.pop();
        self.end();
        self.open.push((to, pressure));
        self.curve = self.fit();
    }

    /// One curve near all open places, if there is one.
    fn fit(&self) -> Option<CubicBez> {
        let all = &self.open;
        let (first, last) = (all.first()?, all.last()?);
        let chord = unit(last.0 - first.0);
        let out = heading(all.iter(), self.near).or(chord)?;
        let back = heading(all.iter().rev(), self.near).or(chord.map(|v| -v))?;
        let turned = |way: Vec2| way.cross(out).atan2(way.dot(out)).abs() > CORNER;
        let (curve, far) = fitted(all, self.way.filter(|w| !turned(*w)).unwrap_or(out), back);
        if all.len() == 2 {
            return Some(curve);
        }
        let whole: f64 = all.windows(2).map(|w| w[0].0.distance(w[1].0)).sum();
        let mut gone = 0.0;
        let uneven = all.windows(2).any(|w| {
            gone += w[0].0.distance(w[1].0);
            let even = first.1 + (last.1 - first.1) * gone / whole;
            (w[1].1 - even).abs() > PRESSURE
        });
        (far <= self.near && !uneven && all.len() <= MOST).then_some(curve)
    }

    /// The open curve becomes a part of what is done.
    fn end(&mut self) {
        let (Some(c), Some(last)) = (self.curve.take(), self.open.last().copied()) else {
            return;
        };
        add(&mut self.done, &c, last.1);
        self.way = unit(c.p3 - c.p2);
        self.open = vec![last];
    }

    /// The line until now.
    pub fn path(&self) -> BezierPath {
        let mut path = self.done.clone();
        if let (Some(c), Some(last)) = (&self.curve, self.open.last()) {
            add(&mut path, c, last.1);
        }
        path
    }
}

/// A curve after the last vertex of a path.
fn add(path: &mut BezierPath, c: &CubicBez, pressure: f64) {
    let pair = |v: Vec2| [v.x, v.y];
    if let Some(out) = path.out_tangents.last_mut() {
        *out = pair(c.p1 - c.p0);
    }
    path.vertices.push([c.p3.x, c.p3.y]);
    path.in_tangents.push(pair(c.p2 - c.p3));
    path.out_tangents.push([0.0; 2]);
    path.pressure.push(pressure);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::bezier;
    use kurbo::{ParamCurveNearest, Shape};

    fn drawn(places: &[[f64; 2]], near: f64) -> Hand {
        let mut h = Hand::new(places[0], 1.0, near);
        for p in &places[1..] {
            h.go(*p, 1.0);
        }
        h
    }

    /// The farthest that a place is from the line.
    fn far(places: &[[f64; 2]], path: &BezierPath) -> f64 {
        let line = bezier(path);
        let one = |p: &[f64; 2]| {
            let p = Point::new(p[0], p[1]);
            let all = line.segments().map(|s| s.nearest(p, 1e-6).distance_sq);
            all.fold(f64::INFINITY, f64::min).sqrt()
        };
        places.iter().map(one).fold(0.0, f64::max)
    }

    /// Loops and waves, by whole pixels as a mouse goes.
    fn scrawl() -> Vec<[f64; 2]> {
        let at = |i: u32| {
            let t = f64::from(i) / 40.0;
            [
                300.0 + 40.0 * t + 120.0 * (1.3 * t).sin(),
                200.0 + 90.0 * (2.1 * t).cos(),
            ]
        };
        (0..400).map(|i| at(i).map(f64::round)).collect()
    }

    #[test]
    fn a_line_is_near_the_hand_with_few_vertices() {
        let places = scrawl();
        for near in [1.0, 3.0] {
            let path = drawn(&places, near).path();
            assert!(path.is_well_formed());
            let (off, n) = (far(&places, &path), path.vertices.len());
            println!("{near}: {n} vertices, {off:.2} off");
            assert!(off < 1.5 * near, "{off}");
            assert!(n < 60, "{n} vertices for {} places", places.len());
            // No loops of its own: as long as the way of the hand, or a little shorter.
            let steps = places.windows(2);
            let way: f64 = steps
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum();
            let long = bezier(&path).perimeter(1e-3);
            assert!(long < 1.02 * way && long > 0.85 * way, "{long} of {way}");
        }
    }

    #[test]
    fn what_was_drawn_does_not_change_any_more() {
        let places = scrawl();
        let mut h = Hand::new(places[0], 1.0, 1.0);
        let mut before = h.path();
        for p in &places[1..] {
            h.go(*p, 1.0);
            let now = h.path();
            // All but the curve that was open.
            let kept = before.vertices.len().saturating_sub(2);
            assert_eq!(now.vertices[..kept], before.vertices[..kept]);
            assert_eq!(now.in_tangents[..kept], before.in_tangents[..kept]);
            assert_eq!(now.out_tangents[..kept], before.out_tangents[..kept]);
            assert_eq!(now.vertices.last(), Some(p), "it is where the pointer is");
            before = now;
        }
    }

    #[test]
    fn corners_stay_and_curves_go_on_smoothly() {
        let mut places: Vec<[f64; 2]> = (0..=50).map(|i| [f64::from(i) * 4.0, 0.0]).collect();
        places.extend((1..=50).map(|i| [200.0, f64::from(i) * 4.0]));
        let path = drawn(&places, 1.0).path();
        let corner = |v: &[f64; 2]| (v[0] - 200.0).hypot(v[1]) < 4.5;
        assert!(path.vertices.iter().any(corner), "{:?}", path.vertices);
        assert!(far(&places, &path) < 1.5);
        // Around a circle there is none.
        let round = |i: u32| {
            let a = f64::from(i) * 0.05;
            [100.0 * a.cos(), 100.0 * a.sin()]
        };
        let path = drawn(&(0..120).map(round).collect::<Vec<_>>(), 0.5).path();
        for i in 1..path.vertices.len() - 1 {
            let [a, b] = [path.in_tangents[i], path.out_tangents[i]].map(|v| Vec2::new(v[0], v[1]));
            let turn = (-a).cross(b).atan2((-a).dot(b)).abs();
            assert!(turn < 1e-6, "vertex {i} turns by {turn}");
        }
    }

    #[test]
    fn the_pressure_is_kept_and_a_still_hand_leaves_a_dab() {
        let hard = |x: f64| 0.5 + 0.5 * (x / 30.0).sin();
        let mut h = Hand::new([0.0, 0.0], hard(0.0), 1.0);
        for i in 1..=150 {
            let x = f64::from(i) * 2.0;
            h.go([x, 0.0], hard(x));
        }
        let path = h.path();
        assert!(path.is_well_formed());
        for i in 1..path.vertices.len() {
            for t in [0.0, 0.3, 0.6, 1.0] {
                let (a, b) = (path.vertices[i - 1][0], path.vertices[i][0]);
                let want = hard(a + (b - a) * t);
                let got = path.pressure_between(i - 1, i, t);
                assert!((got - want).abs() < 0.12, "{got}, not {want}");
            }
        }
        let mut h = Hand::new([5.0, 5.0], 0.2, 1.0);
        h.go([5.1, 5.0], 0.9);
        h.go([5.0, 5.2], 0.4);
        let dab = h.path();
        assert_eq!((dab.vertices.len(), dab.pressure[0]), (1, 0.9));
    }
}
