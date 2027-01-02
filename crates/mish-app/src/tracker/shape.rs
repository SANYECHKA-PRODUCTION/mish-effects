// SPDX-License-Identifier: GPL-3.0-only
//! A mask that changes its shape with what it goes around. Shapes that were set by hand stay: from
//! each of them to the next one the shapes between are found from both sides and mixed.

use super::mask::path_at;
use crate::drawing::edit::{has_tangents, is_smooth};
use mish_core::property::Keyframe;
use mish_core::value::BezierPath;
use mish_core::{Property, Time, Value};

/// Into so many pieces every side of a path is cut to be followed.
const PIECES: usize = 12;

/// Which shapes are to be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// All of them from here on, or the next one alone.
    On { back: bool, one: bool },
    /// Those around this one, as far as the next that were set by hand.
    Around,
}

/// A piece of the way: from the shape in its first frame on, to the one in its last frame if that
/// was set by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub frames: Vec<i64>,
    /// Layer times of these.
    pub times: Vec<Time>,
    pub from: BezierPath,
    pub to: Option<BezierPath>,
}

impl Part {
    /// How many times a shape is looked for.
    pub fn steps(&self) -> usize {
        match self.to {
            Some(_) => 2 * self.frames.len().saturating_sub(2),
            None => self.frames.len() - 1,
        }
    }
}

/// The keyframe that stands for a time: the nearest one closer than half a frame.
fn key_near(p: &Property, t: Time, apart: Time) -> Option<&Keyframe> {
    let near = p.keys.iter().filter(|k| (k.time.0 - t.0).abs() < apart.0);
    near.min_by_key(|k| (k.time.0 - t.0).abs())
}

pub fn is_set(p: &Property, t: Time, apart: Time) -> bool {
    key_near(p, t, apart).is_some()
}

fn by_hand(p: &Property, t: Time, apart: Time) -> bool {
    key_near(p, t, apart).is_some_and(|k| !k.found)
}

/// What there is to find of a path. `frames` are all those of the layer with their layer times, and
/// `here` is the one to begin at.
pub fn parts(
    p: &Property,
    frames: &[(i64, Time)],
    here: usize,
    reach: Reach,
    apart: Time,
) -> Vec<Part> {
    let hand = |i: &usize| by_hand(p, frames[*i].1, apart);
    let part = |way: Vec<usize>, held: bool| {
        let (first, last) = (*way.first()?, *way.last()?);
        // From one frame to the next there is nothing between.
        if way.len() < if held { 3 } else { 2 } {
            return None;
        }
        Some(Part {
            frames: way.iter().map(|i| frames[*i].0).collect(),
            times: way.iter().map(|i| frames[*i].1).collect(),
            from: path_at(p, frames[first].1)?,
            to: if held {
                Some(path_at(p, frames[last].1)?)
            } else {
                None
            },
        })
    };
    let onward = |back: bool| -> Vec<usize> {
        if back {
            (0..=here).rev().collect()
        } else {
            (here..frames.len()).collect()
        }
    };
    match reach {
        Reach::On { back, one: true } => {
            let mut way = onward(back);
            way.truncate(2);
            let set = way.get(1).is_some_and(hand);
            (!set)
                .then(|| part(way, false))
                .flatten()
                .into_iter()
                .collect()
        }
        Reach::On { back, one: false } => {
            let mut all = Vec::new();
            let mut way = Vec::new();
            for i in onward(back) {
                way.push(i);
                if way.len() > 1 && hand(&i) {
                    all.extend(part(std::mem::replace(&mut way, vec![i]), true));
                }
            }
            all.extend(part(way, false));
            all
        }
        Reach::Around => {
            let side = |back| {
                let mut way = onward(back);
                if let Some(n) = way.iter().skip(1).position(hand) {
                    way.truncate(n + 2);
                    return part(way, true);
                }
                // As far as it was found before.
                let known = |i: &usize| is_set(p, frames[*i].1, apart);
                let last = way.iter().rposition(known).unwrap_or(0);
                way.truncate(last + 1);
                part(way, false)
            };
            [side(true), side(false)].into_iter().flatten().collect()
        }
    }
}

/// A closed path as a line of so many places on every side, for the tracker.
pub fn line(p: &BezierPath) -> Vec<[f64; 2]> {
    let n = p.vertices.len();
    let place = |i: usize| {
        let (side, t) = (i / PIECES, (i % PIECES) as f64 / PIECES as f64);
        let j = (side + 1) % n;
        let of = weights(t);
        let (a, d) = (p.vertices[side], p.vertices[j]);
        let (go, come) = (p.out_tangents[side], p.in_tangents[j]);
        if go == [0.0; 2] && come == [0.0; 2] {
            // The same way from one to the next on a straight side.
            return [0, 1].map(|x| a[x] + (d[x] - a[x]) * t);
        }
        [0, 1].map(|x| {
            of[0] * a[x] + of[1] * (a[x] + go[x]) + of[2] * (d[x] + come[x]) + of[3] * d[x]
        })
    };
    (0..n * PIECES).map(place).collect()
}

fn weights(t: f64) -> [f64; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
}

/// Two tangents of a side from `a` to `d`, by least squares: those with which it goes closest to
/// `places`, each of which it is to reach at its own time. One that was not there stays away.
fn tangents(
    [a, d]: [[f64; 2]; 2],
    places: &[[f64; 2]],
    times: &[f64],
    there: [bool; 2],
) -> [[f64; 2]; 2] {
    let (mut gg, mut gc, mut cc) = (0.0, 0.0, 0.0);
    let (mut g, mut c) = ([0.0; 2], [0.0; 2]);
    for (p, t) in places.iter().zip(times) {
        let [w0, w1, w2, w3] = weights(*t);
        gg += w1 * w1;
        gc += w1 * w2;
        cc += w2 * w2;
        for x in 0..2 {
            let rest = p[x] - (w0 + w1) * a[x] - (w2 + w3) * d[x];
            g[x] += w1 * rest;
            c[x] += w2 * rest;
        }
    }
    let whole = (gg * cc - gc * gc).max(1e-9);
    match there {
        [true, true] => [
            [0, 1].map(|x| (g[x] * cc - c[x] * gc) / whole),
            [0, 1].map(|x| (c[x] * gg - g[x] * gc) / whole),
        ],
        [true, false] => [g.map(|v| v / gg), [0.0; 2]],
        [false, true] => [[0.0; 2], c.map(|v| v / cc)],
        [false, false] => [[0.0; 2]; 2],
    }
}

/// A place on a side, the way on from there, and how that bends.
fn on_side([a, d]: [[f64; 2]; 2], [go, come]: [[f64; 2]; 2], t: f64) -> [[f64; 2]; 3] {
    let s = 1.0 - t;
    let w = weights(t);
    let of = |x: usize| {
        let (a, b, c, d) = (a[x], a[x] + go[x], d[x] + come[x], d[x]);
        [
            w[0] * a + w[1] * b + w[2] * c + w[3] * d,
            3.0 * (s * s * (b - a) + 2.0 * s * t * (c - b) + t * t * (d - c)),
            6.0 * (s * (c - 2.0 * b + a) + t * (d - 2.0 * c + b)),
        ]
    };
    let (x, y) = (of(0), of(1));
    [0, 1, 2].map(|i| [x[i], y[i]])
}

/// Put the times to where a side is closest to the places; the sum of the squares of how far off
/// it is there. `None` if it does not pass them in their order: it has a loop.
fn pass(
    ends: [[f64; 2]; 2],
    both: [[f64; 2]; 2],
    places: &[[f64; 2]],
    times: &mut [f64],
) -> Option<f64> {
    let (mut sum, mut before) = (0.0, 0.0);
    for (p, t) in places.iter().zip(times) {
        for _ in 0..4 {
            let [at, way, bend] = on_side(ends, both, *t);
            let off = [at[0] - p[0], at[1] - p[1]];
            let to = off[0] * way[0] + off[1] * way[1];
            let speed = way[0] * way[0] + way[1] * way[1] + off[0] * bend[0] + off[1] * bend[1];
            if speed > 1e-9 {
                *t = (*t - to / speed).clamp(0.0, 1.0);
            }
        }
        if *t < before {
            return None;
        }
        before = *t;
        let [at, ..] = on_side(ends, both, *t);
        sum += (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2);
    }
    Some(sum)
}

/// A tangent longer than most of the side makes a loop at its end.
fn is_long(both: [[f64; 2]; 2], places: &[[f64; 2]]) -> bool {
    let apart = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let side: f64 = places.windows(2).map(|p| apart(&p[0], &p[1])).sum();
    both.iter().any(|t| t[0].hypot(t[1]) > 0.8 * side)
}

/// Other tangents of a side, with which it passes closer to all the places across its way there.
fn turned(
    ends: [[f64; 2]; 2],
    both: [[f64; 2]; 2],
    places: &[[f64; 2]],
    times: &[f64],
    there: [bool; 2],
) -> [[f64; 2]; 2] {
    let mut m = [[0.0; 5]; 4];
    for (p, t) in places.iter().zip(times) {
        let [at, way, _] = on_side(ends, both, *t);
        let long = way[0].hypot(way[1]);
        if long < 1e-9 {
            continue;
        }
        let n = [way[1] / long, -way[0] / long];
        let off = n[0] * (p[0] - at[0]) + n[1] * (p[1] - at[1]);
        let [_, w1, w2, _] = weights(*t);
        let row = [w1 * n[0], w1 * n[1], w2 * n[0], w2 * n[1]];
        for i in 0..4 {
            (0..4).for_each(|j| m[i][j] += row[i] * row[j]);
            m[i][4] += row[i] * off;
        }
    }
    for i in 0..4 {
        if !there[i / 2] {
            // This one is not there.
            (0..4).for_each(|j| m[j][i] = 0.0);
            m[i] = [0.0; 5];
        }
        // On a straight side their length says nothing: it stays as it is. And so none of the
        // sums on the diagonal comes to nothing.
        m[i][i] += 1e-3;
    }
    for i in 0..4 {
        for j in 0..4 {
            if i != j {
                let k = m[j][i] / m[i][i];
                (0..5).for_each(|c| m[j][c] -= k * m[i][c]);
            }
        }
    }
    let by = |i: usize| m[i][4] / m[i][i];
    [
        [both[0][0] + by(0), both[0][1] + by(1)],
        [both[1][0] + by(2), both[1][1] + by(3)],
    ]
}

/// The path that lies closest to the places its line went to. Straight sides stay straight, and
/// where it was smooth it stays so.
pub fn laid(p: &BezierPath, line: &[[f64; 2]]) -> BezierPath {
    let n = p.vertices.len();
    let mut new = p.clone();
    new.vertices = (0..n).map(|i| line[i * PIECES]).collect();
    for i in 0..n {
        let j = (i + 1) % n;
        let ends = [new.vertices[i], new.vertices[j]];
        let there = [p.out_tangents[i], p.in_tangents[j]].map(|t| t != [0.0; 2]);
        let places = &line[i * PIECES + 1..(i + 1) * PIECES];
        let mut times: Vec<f64> = (1..PIECES).map(|k| k as f64 / PIECES as f64).collect();
        let mut both = tangents(ends, places, &times, there);
        // Where along the side each place is does not matter, only how far off it.
        let mut off = pass(ends, both, places, &mut times);
        while let Some(now) = off.filter(|_| there != [false; 2]) {
            let other = turned(ends, both, places, &times, there);
            let mut later = times.clone();
            let next = pass(ends, other, places, &mut later);
            // By less than a hundredth it is not worth going on.
            let Some(closer) = next.filter(|n| *n < now * 0.99 && !is_long(other, places)) else {
                break;
            };
            (both, times, off) = (other, later, Some(closer));
        }
        [new.out_tangents[i], new.in_tangents[j]] = both;
    }
    for i in 0..n {
        if has_tangents(p, i) && is_smooth(p, i) {
            let (a, b) = (new.in_tangents[i], new.out_tangents[i]);
            let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
            // Halfway between both, each as long as it is.
            let d = [0, 1].map(|x| b[x] / lb.max(1e-9) - a[x] / la.max(1e-9));
            let long = d[0].hypot(d[1]);
            if long > 1e-6 {
                new.in_tangents[i] = d.map(|v| -v / long * la);
                new.out_tangents[i] = d.map(|v| v / long * lb);
            }
        }
    }
    new
}

/// Between a shape found from one end of a part and one found from the other, `part` of the way:
/// at the ends it is the one that was set by hand.
pub fn mixed(a: &BezierPath, b: &BezierPath, part: f64) -> BezierPath {
    let w = part * part * (3.0 - 2.0 * part);
    if a.vertices.len() != b.vertices.len() {
        // Other points: the nearer one.
        return if part < 0.5 { a } else { b }.clone();
    }
    let both = |a: &[[f64; 2]], b: &[[f64; 2]]| {
        let all = a.iter().zip(b);
        all.map(|(a, b)| [0, 1].map(|x| a[x] + (b[x] - a[x]) * w))
            .collect()
    };
    let soft = |p: &BezierPath, i: usize| p.feather.get(i).copied().unwrap_or(0.0);
    let is_soft = !(a.feather.is_empty() && b.feather.is_empty());
    let feather = |i: usize| soft(a, i) + (soft(b, i) - soft(a, i)) * w;
    BezierPath {
        vertices: both(&a.vertices, &b.vertices),
        in_tangents: both(&a.in_tangents, &b.in_tangents),
        out_tangents: both(&a.out_tangents, &b.out_tangents),
        closed: a.closed,
        feather: (0..if is_soft { a.vertices.len() } else { 0 })
            .map(feather)
            .collect(),
        // What was found has tangents of its own.
        ..BezierPath::default()
    }
}

/// Put a shape that was found into the path. One that was set by hand is not touched.
pub fn put(p: &mut Property, t: Time, path: BezierPath, apart: Time) {
    if by_hand(p, t, apart) {
        return;
    }
    let near = |k: &Keyframe| (k.time.0 - t.0).abs() < apart.0;
    p.keys = p.keys.iter().filter(|k| !near(k)).cloned().collect();
    let mut key = Keyframe::linear(t, Value::Path(path), p.temporal_dims());
    key.found = true;
    p.set_key(key);
}

/// The shape at a time is right: it counts as set by hand from now on.
pub fn hold(p: &mut Property, t: Time, apart: Time) {
    let known = key_near(p, t, apart).cloned();
    let key = match known {
        Some(k) => Keyframe { found: false, ..k },
        None => match path_at(p, t) {
            Some(path) => Keyframe::linear(t, Value::Path(path), p.temporal_dims()),
            None => return,
        },
    };
    p.set_key(key);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A circle of four points, with the usual tangents.
    fn round(at: [f64; 2], r: f64) -> BezierPath {
        let k = r * 0.552_284_75;
        let turn = |x: f64, y: f64| [x, y];
        BezierPath {
            vertices: [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
                .map(|(x, y)| [at[0] + x * r, at[1] + y * r])
                .to_vec(),
            in_tangents: vec![turn(0.0, -k), turn(k, 0.0), turn(0.0, k), turn(-k, 0.0)],
            out_tangents: vec![turn(0.0, k), turn(-k, 0.0), turn(0.0, -k), turn(k, 0.0)],
            closed: true,
            ..BezierPath::default()
        }
    }

    fn near(a: &BezierPath, b: &BezierPath, most: f64) {
        for (a, b) in [
            (&a.vertices, &b.vertices),
            (&a.in_tangents, &b.in_tangents),
            (&a.out_tangents, &b.out_tangents),
        ] {
            for (a, b) in a.iter().zip(b) {
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) < most, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_path_is_laid_where_its_line_went() {
        let p = round([50.0, 40.0], 30.0);
        near(&laid(&p, &line(&p)), &p, 1e-9);
        // Stretched, leaned and moved: the tangents go along.
        let to = |v: [f64; 2]| [1.4 * v[0] + 0.3 * v[1] + 5.0, 0.8 * v[1] - 0.1 * v[0]];
        let turn = |v: [f64; 2]| [1.4 * v[0] + 0.3 * v[1], 0.8 * v[1] - 0.1 * v[0]];
        let mut there = p.clone();
        there.vertices = p.vertices.iter().map(|v| to(*v)).collect();
        there.in_tangents = p.in_tangents.iter().map(|v| turn(*v)).collect();
        there.out_tangents = p.out_tangents.iter().map(|v| turn(*v)).collect();
        let gone: Vec<[f64; 2]> = line(&p).into_iter().map(to).collect();
        near(&laid(&p, &gone), &there, 1e-9);

        // The same curve, whose places are somewhere else along it.
        let [a, d] = [p.vertices[0], p.vertices[1]];
        let both = [p.out_tangents[0], p.in_tangents[1]];
        let at = |t: f64| {
            let w = weights(t);
            [0, 1].map(|x| {
                (w[0] + w[1]) * a[x] + w[1] * both[0][x] + w[2] * both[1][x] + (w[2] + w[3]) * d[x]
            })
        };
        let mut slid = line(&p);
        for (k, v) in slid.iter_mut().enumerate().take(PIECES).skip(1) {
            let t = k as f64 / PIECES as f64;
            *v = at(t + 0.3 * t * (1.0 - t));
        }
        near(&laid(&p, &slid), &p, 0.3);

        // A line that wavers keeps it smooth, and straight sides straight.
        let waver = |(i, v): (usize, [f64; 2])| [v[0] + (i as f64 * 1.7).sin(), v[1]];
        let gone: Vec<[f64; 2]> = line(&p).into_iter().enumerate().map(waver).collect();
        let l = laid(&p, &gone);
        assert!((0..4).all(|i| is_smooth(&l, i)));
        let mut sharp = p.clone();
        sharp.in_tangents = vec![[0.0; 2]; 4];
        sharp.out_tangents = vec![[0.0; 2]; 4];
        let gone: Vec<[f64; 2]> = line(&sharp).into_iter().enumerate().map(waver).collect();
        assert!((0..4).all(|i| !has_tangents(&laid(&sharp, &gone), i)));
    }

    #[test]
    fn shapes_set_by_hand_are_the_ends_of_what_is_found() {
        let frames: Vec<(i64, Time)> = (0..20).map(|f| (f, Time(f * 100))).collect();
        let mut p = Property::new(Value::Path(round([0.0; 2], 10.0)));
        let key = |f: i64, found| {
            let v = Value::Path(round([f as f64, 0.0], 10.0));
            let mut k = Keyframe::linear(Time(f * 100), v, 1);
            k.found = found;
            k
        };
        for (f, found) in [(2, false), (3, true), (4, true), (8, false), (9, false)] {
            p.set_key(key(f, found));
        }
        for f in 10..=14 {
            p.set_key(key(f, true));
        }
        let of = |here, reach| -> Vec<(i64, i64, bool)> {
            let all = parts(&p, &frames, here, reach, Time(50));
            all.iter()
                .map(|p| (p.frames[0], p.frames[p.frames.len() - 1], p.to.is_some()))
                .collect()
        };
        let on = |back, one| Reach::On { back, one };
        assert_eq!(of(2, on(false, false)), [(2, 8, true), (9, 19, false)]);
        assert_eq!(
            of(12, on(true, false)),
            [(12, 9, true), (8, 2, true), (2, 0, false)]
        );
        assert_eq!(of(3, on(false, true)), [(3, 4, false)]);
        assert_eq!(of(8, on(false, true)), []);
        // Around one that was found: to the ones by hand, or as far as it was found.
        assert_eq!(of(4, Reach::Around), [(4, 2, true), (4, 8, true)]);
        assert_eq!(of(12, Reach::Around), [(12, 9, true), (12, 14, false)]);
        assert_eq!(of(19, Reach::Around), [(19, 9, true)]);

        // What is found does not touch what was set by hand.
        let shape = round([7.0, 7.0], 3.0);
        put(&mut p, Time(810), shape.clone(), Time(50));
        assert_eq!(
            p.keys[p.key_at(Time(800)).expect("still there")],
            key(8, false)
        );
        assert!(p.key_at(Time(810)).is_none());
        put(&mut p, Time(410), shape, Time(50));
        assert!(p.key_at(Time(400)).is_none() && p.keys[p.key_at(Time(410)).expect("new")].found);
        hold(&mut p, Time(420), Time(50));
        assert!(!p.keys[p.key_at(Time(410)).expect("the same")].found);
        hold(&mut p, Time(600), Time(50));
        assert!(!p.keys[p.key_at(Time(600)).expect("one more")].found);
    }

    #[test]
    fn both_ends_have_their_say() {
        let (a, mut b) = (round([0.0; 2], 10.0), round([8.0, 0.0], 10.0));
        near(&mixed(&a, &b, 0.0), &a, 1e-9);
        near(&mixed(&a, &b, 1.0), &b, 1e-9);
        near(&mixed(&a, &b, 0.5), &round([4.0, 0.0], 10.0), 1e-9);
        b.feather = vec![4.0; 4];
        assert_eq!(mixed(&a, &b, 0.5).feather, vec![2.0; 4]);
        // Another number of points: the nearer one as it is.
        b.vertices.pop();
        assert_eq!(mixed(&a, &b, 0.4), a);
        assert_eq!(mixed(&a, &b, 0.6), b);
    }
}
