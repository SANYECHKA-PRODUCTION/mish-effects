// SPDX-License-Identifier: GPL-3.0-only
//! A round brush that goes along the masks of a layer: the straight pieces it is drawn in.

use crate::plan::{Key, invert};
use mish_effects::{Along, Brush, OUTLINE, Shape as Line, Style, Way};
use mish_vector::geometry::largest_scale;
use mish_vector::kurbo::{self, Affine, BezPath, PathEl, Point, Shape};
use std::sync::Arc;

/// How far from its line, in pixels, a piece may go.
pub(crate) const FLATNESS: f64 = 0.1;

/// More dabs than this are a whole line.
const DABS: f64 = 100_000.0;

/// So many pixels are painted at most, those that several pieces share counted for each of them.
/// Past that the picture is made smaller, up to [`SMALLEST`] times: a brush that wide has no small
/// parts to lose.
const PAINTED: f64 = 3e8;
const SMALLEST: u32 = 16;

/// A brush on its way, in the space of the layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// Both ends of every piece, how high they are, which is drawn beside, and how far the brush
    /// reaches there. The height of a [`Brush`] is how strong it is. The ends of a dab are the same.
    pub pieces: Arc<[[f32; 8]]>,
    /// The pieces end where they end, and are not round there.
    pub flat: bool,
    /// See [`Brush::softness`].
    pub softness: f64,
    /// From the layer to the picture of the effect: the rows of a 2×3 matrix.
    pub to: [f64; 6],
}

pub(crate) type Piece = [Point; 2];

pub(crate) fn long(p: &Piece) -> f64 {
    p[0].distance(p[1])
}

fn between(p: &Piece, at: f64) -> Point {
    let all = long(p);
    if all > 0.0 {
        p[0].lerp(p[1], at / all)
    } else {
        p[0]
    }
}

/// A path as straight pieces.
fn straight(path: &BezPath, flatness: f64) -> Vec<Piece> {
    let mut out = Vec::new();
    let (mut first, mut last) = (Point::ZERO, Point::ZERO);
    kurbo::flatten(path.iter(), flatness, |el| {
        let to = match el {
            PathEl::MoveTo(p) => {
                (first, last) = (p, p);
                return;
            }
            PathEl::ClosePath => first,
            PathEl::LineTo(p) => p,
            // A flattened path has lines only.
            PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => p,
        };
        if to != last {
            out.push([last, to]);
        }
        last = to;
    });
    out
}

/// The line of a mask for an effect. Its corners are among the points, each in the place of the one
/// nearest to it. None if it has no length.
pub(crate) fn outline(path: &BezPath) -> Option<Line> {
    let all = path.bounding_box();
    let size = all.width().hypot(all.height());
    if !size.is_finite() || size <= 0.0 {
        return None;
    }
    let line = straight(path, FLATNESS.max(size * 1e-6));
    let closed = matches!(path.elements().last(), Some(PathEl::ClosePath));
    let whole: f64 = line.iter().map(long).sum();
    let last = if closed { OUTLINE } else { OUTLINE - 1 };
    let step = whole / last as f64;
    if !(step.is_finite() && step > 0.0) {
        return None;
    }
    let mut points = [[0.0; 2]; OUTLINE];
    let mut next = 0;
    let mut before = 0.0;
    for p in &line {
        let after = before + long(p);
        while next < OUTLINE && next as f64 * step <= after {
            let at = between(p, next as f64 * step - before);
            points[next] = [at.x, at.y];
            next += 1;
        }
        before = after;
    }
    // Adding up may have lost the last ones.
    let end = line.last()?[1];
    points[next..].fill([end.x, end.y]);
    // Where a curve ends and another begins there may be a corner.
    let mut at = 0.0;
    let mut taken = [false; OUTLINE];
    let mut from = Point::ZERO;
    for el in path.elements() {
        let mut one = BezPath::new();
        one.move_to(from);
        let to = match *el {
            PathEl::MoveTo(p) => {
                from = p;
                continue;
            }
            PathEl::ClosePath => break,
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => p,
        };
        one.push(*el);
        at += straight(&one, FLATNESS.max(size * 1e-6))
            .iter()
            .map(long)
            .sum::<f64>();
        from = to;
        let i = (at / step).round() as usize;
        if i > 0 && i < OUTLINE && !std::mem::replace(&mut taken[i], true) {
            points[i] = [to.x, to.y];
        }
    }
    Some(Line { points, closed })
}

/// The part of a line from `a` to `b`, counted along it, as pieces or as dabs `step` apart.
fn part_of(line: &[Piece], [a, b]: [f64; 2], step: Option<f64>, out: &mut Vec<Piece>) {
    let mut before = 0.0;
    for p in line {
        let after = before + long(p);
        if after >= a && before <= b {
            match step {
                // They stay where they are while the ends of the part move.
                Some(step) => {
                    let mut n = (before.max(a) / step).ceil();
                    // One where two pieces meet belongs to the first of them.
                    if before > 0.0 && n * step <= before {
                        n += 1.0;
                    }
                    while n * step <= after.min(b) {
                        out.push([between(p, n * step - before); 2]);
                        n += 1.0;
                    }
                }
                None => {
                    let ends = [a.max(before), b.min(after)].map(|v| between(p, v - before));
                    if ends[0] != ends[1] {
                        out.push(ends);
                    }
                }
            }
        }
        before = after;
    }
}

/// The part of a line, from 0 to 1, that is at most so far `around` a picture. None if there is
/// none, or if it cannot be counted with.
pub(crate) fn inside([a, b]: Piece, around: f64, size: [f64; 2]) -> Option<[f64; 2]> {
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (a, b, size) in [(a.x, b.x, size[0]), (a.y, b.y, size[1])] {
        let (least, most) = (-around - a, size + around - a);
        let way = b - a;
        if way == 0.0 && least <= 0.0 && most >= 0.0 {
            continue;
        }
        let ends = [least / way, most / way];
        from = from.max(ends[0].min(ends[1]));
        to = to.min(ends[0].max(ends[1]));
        if !(way.is_finite() && way != 0.0) {
            return None;
        }
    }
    (from <= to).then_some([from, to])
}

impl Stroke {
    /// `paths` are the masks, `trail` where its point has been, with how old each place is, from 0
    /// for now to 1 for the oldest. `to` leads from the layer to the picture of the effect, which has
    /// this `size`. Also how many times smaller the brush is drawn.
    pub(crate) fn new(
        brush: &Brush,
        paths: &[BezPath],
        trail: &[(Point, f64)],
        to: [f64; 6],
        size: [u32; 2],
    ) -> (Stroke, u32) {
        let mut stroke = Stroke {
            pieces: Arc::from([]),
            flat: false,
            softness: brush.softness,
            to,
        };
        let map = Affine::new([to[0], to[3], to[1], to[4], to[2], to[5]]);
        let scale = largest_scale(map);
        let usable = scale.is_finite() && scale > 0.0 && invert(&to).is_some();
        if !usable || brush.width.is_nan() || brush.width <= 0.0 {
            return (stroke, 1);
        }
        let lines = paths.iter().map(|p| {
            let all = p.bounding_box();
            // A path as long as one likes still has only so many pieces.
            let least = all.width().hypot(all.height()) * 1e-6;
            if !least.is_finite() {
                return Vec::new();
            }
            straight(p, (FLATNESS / scale).max(least))
        });
        let mut lines: Vec<Vec<Piece>> = lines.collect();
        if let Way::Scribble { .. } = brush.way {
            lines = lines.iter().map(|l| scribbled(l, &brush.way)).collect();
        }
        if let Way::Trail { .. } = brush.way {
            let one = |w: &[(Point, f64)]| [w[0].0, w[1].0];
            lines = vec![trail.windows(2).map(one).collect()];
        }
        if brush.in_turn {
            lines = vec![lines.concat()];
        }
        let mut pieces = Vec::new();
        let mut high: Vec<[f64; 2]> = Vec::new();
        for line in &lines {
            let all: f64 = line.iter().map(long).sum();
            if !all.is_finite() {
                continue;
            }
            if let Way::Lights { .. } = brush.way {
                lit(line, all, &brush.way, &mut pieces, &mut high);
                continue;
            }
            let [a, b] = brush.part.map(|p| p.clamp(0.0, 1.0));
            // To the end of the last piece, whatever adding up its length has lost.
            let end = |p: f64| if p == 1.0 { f64::INFINITY } else { p * all };
            let part = [end(a.min(b)), end(a.max(b))];
            if part[0] == part[1] {
                continue;
            }
            let step = brush.spacing * brush.width;
            // Closer than that they are no dabs any more.
            let dabs = step * scale >= 0.5 && all / step <= DABS;
            part_of(line, part, dabs.then_some(step), &mut pieces);
        }
        if let Way::Trail { fade, .. } = brush.way {
            // A point that has not moved yet leaves a dab.
            if pieces.is_empty()
                && let Some((p, _)) = trail.last()
            {
                pieces.push([*p; 2]);
            }
            high = faded(&pieces, trail, fade);
        }
        high.resize(pieces.len(), [1.0; 2]);
        // What is out of sight is left out: a mask may be of any size, and the graphics card counts
        // in fewer digits. The rest is painted over and over where the pieces meet.
        let radius = brush.width / 2.0;
        let around = radius * scale + 1.0;
        let [w, h] = size.map(f64::from);
        let mut painted = 0.0;
        let seen = pieces.iter().zip(&high).filter_map(|(p, high)| {
            let [a, b] = p.map(|p| map * p);
            let [from, to] = inside([a, b], around, [w, h])?;
            let long = a.distance(b) * (to - from);
            painted += ((long + 2.0 * around) * 2.0 * around).min(w * h);
            let ends = [p[0].lerp(p[1], from), p[0].lerp(p[1], to)];
            let strong = [from, to].map(|t| high[0] + (high[1] - high[0]) * t);
            Some(piece(ends, strong, [radius; 2]))
        });
        let pieces: Vec<[f32; 8]> = seen.collect();
        stroke.pieces = pieces.into();
        (stroke, shrink_for(painted))
    }

    pub(crate) fn key(&self, k: &mut Key) {
        k.str("stroke");
        k.f64s(&[self.softness, f64::from(u8::from(self.flat))]);
        k.f64s(&self.to);
        k.u64(self.pieces.len() as u64);
        k.bytes(bytemuck::cast_slice(&self.pieces));
    }
}

/// What the graphics card gets for a piece.
pub(crate) fn piece([a, b]: Piece, high: [f64; 2], radius: [f64; 2]) -> [f32; 8] {
    let [[h, i], [r, s]] = [high, radius];
    [a.x, a.y, b.x, b.y, h, i, r, s].map(|v| v as f32)
}

/// How many times smaller a brush is drawn that paints so many pixels, see [`PAINTED`].
pub(crate) fn shrink_for(painted: f64) -> u32 {
    let mut shrink = 1;
    while shrink < SMALLEST && painted / f64::from(shrink * shrink) > PAINTED {
        shrink *= 2;
    }
    shrink
}

/// A number from 0 to 1 for each `i`.
fn random(seed: u32, i: u64) -> f64 {
    let mut h = i.wrapping_add(u64::from(seed).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// The stretches of a line of this length that [`Way::Lights`] lights, and how strong their ends
/// are. One that goes over the end of the line goes on at its beginning.
fn lit(line: &[Piece], whole: f64, way: &Way, pieces: &mut Vec<Piece>, high: &mut Vec<[f64; 2]>) {
    let Way::Lights {
        count,
        long: part,
        from,
        uneven,
        seed,
        tail,
    } = *way
    else {
        return;
    };
    if whole <= 0.0 {
        return;
    }
    let step = 1.0 / f64::from(count.max(1));
    let reach = part.clamp(0.0, 1.0) * step * whole;
    if reach <= 0.0 {
        return;
    }
    // Where each piece begins, to find the ones a light is on.
    let mut starts = Vec::with_capacity(line.len());
    let mut at = 0.0;
    for p in line {
        starts.push(at);
        at += long(p);
    }
    for i in 0..count.max(1) {
        let aside = uneven * (random(seed, i.into()) - 0.5);
        let front = ((f64::from(i) + aside) * step + from).rem_euclid(1.0) * whole;
        // As it is, and once more where the end of the line has cut it.
        for front in [front, front + whole] {
            let (a, b) = ((front - reach).max(0.0), front.min(whole));
            if a >= b {
                continue;
            }
            let strong = |at: f64| 1.0 - tail * ((front - at) / reach).clamp(0.0, 1.0);
            let first = starts.partition_point(|s| *s <= a).saturating_sub(1);
            for (p, start) in line.iter().zip(&starts).skip(first) {
                if *start >= b {
                    break;
                }
                let ends = [a.max(*start), b.min(start + long(p))];
                if ends[0] < ends[1] {
                    pieces.push(ends.map(|v| between(p, v - start)));
                    high.push(ends.map(strong));
                }
            }
        }
    }
}

/// More strokes than this nobody makes by hand: they get farther from each other.
const STROKES: f64 = 4000.0;

/// A line to and fro inside a closed one, as [`Way::Scribble`] says.
fn scribbled(line: &[Piece], way: &Way) -> Vec<Piece> {
    let Way::Scribble {
        angle,
        gap,
        wander,
        round,
        evolution,
        seed,
    } = *way
    else {
        return Vec::new();
    };
    // Turned so that the strokes are level.
    let turn = Affine::rotate(-angle);
    let mut edge: Vec<Piece> = line.iter().map(|p| p.map(|p| turn * p)).collect();
    let (Some(first), Some(last)) = (edge.first(), edge.last()) else {
        return Vec::new();
    };
    // An open one is closed by a straight line.
    if last[1] != first[0] {
        edge.push([last[1], first[0]]);
    }
    let ys = || edge.iter().map(|p| p[0].y);
    let (top, bottom) = (
        ys().fold(f64::INFINITY, f64::min),
        ys().fold(f64::NEG_INFINITY, f64::max),
    );
    if !(top < bottom && (bottom - top).is_finite()) {
        return Vec::new();
    }
    let gap = gap.max((bottom - top) / STROKES);
    let count = ((bottom - top) / gap).ceil().max(1.0) as usize;
    // Where each stroke wanders. It is back after a whole turn.
    let wave = |k: u64| (std::f64::consts::TAU * (evolution + random(seed, k))).sin();
    // Moved before the edge is looked for, so both of its ends stay on that.
    let row = |i: usize| {
        let aside = 0.35 * wander * wave(i as u64 * 2 + 1);
        top + (i as f64 + 0.5 + aside) * gap
    };
    // Where the edge goes through each row, and which way.
    let mut through: Vec<Vec<(f64, i32)>> = vec![Vec::new(); count];
    for [a, b] in &edge {
        let (up, low, way) = if a.y < b.y { (a, b, 1) } else { (b, a, -1) };
        let from = ((up.y - top) / gap - 1.0).floor().max(0.0) as usize;
        for (i, own) in through.iter_mut().enumerate().skip(from) {
            let y = row(i);
            if y < up.y {
                continue;
            }
            // The rows are in order, however they wander.
            if y >= low.y {
                break;
            }
            let t = (y - up.y) / (low.y - up.y);
            own.push((up.x + (low.x - up.x) * t, way));
        }
    }
    // The stretches inside, and which of them go on from one row to the next.
    let mut chains: Vec<Vec<(usize, f64, f64)>> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for (i, own) in through.iter_mut().enumerate() {
        own.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut winding, mut left) = (0, 0.0);
        let mut next = Vec::new();
        for (x, way) in own.iter() {
            if winding == 0 {
                left = *x;
            }
            winding += way;
            if winding != 0 || *x <= left {
                continue;
            }
            let goes_on = open.iter().position(|c| {
                let before = chains[*c].last();
                before.is_some_and(|(_, a, b)| *a < *x && left < *b)
            });
            let chain = match goes_on {
                Some(at) => open.swap_remove(at),
                None => {
                    chains.push(Vec::new());
                    chains.len() - 1
                }
            };
            chains[chain].push((i, left, *x));
            next.push(chain);
        }
        open = next;
    }
    let back = Affine::rotate(angle);
    let mut out = Vec::new();
    for chain in &chains {
        let place = |(i, a, b): &(usize, f64, f64)| {
            let less = wander * (b - a) / 2.0 * (0.5 + 0.5 * wave(*i as u64 * 2));
            let x = if i % 2 == 0 { a + less } else { b - less };
            back * Point::new(x, row(*i))
        };
        let points: Vec<Point> = chain.iter().map(place).collect();
        if points.len() == 1 {
            // Only one row goes through here: across it.
            let (i, a, b) = chain[0];
            out.push([a, b].map(|x| back * Point::new(x, row(i))));
        }
        out.extend(rounded(&points, round));
    }
    out
}

/// A line through these places whose corners are as round as asked.
fn rounded(points: &[Point], round: f64) -> Vec<Piece> {
    const STEPS: usize = 6;
    let mut out = Vec::new();
    let at = |i: usize| points[i.min(points.len() - 1)];
    for i in 1..points.len() {
        let (a, b) = (at(i - 1), at(i));
        if round <= 0.0 {
            out.push([a, b]);
            continue;
        }
        // Where it goes at both ends: along the way between the places on both sides.
        let ways = [
            (b - at(i.saturating_sub(2))) * (0.5 * round),
            (at(i + 1) - a) * (0.5 * round),
        ];
        let mut last = a;
        for k in 1..=STEPS {
            let t = k as f64 / STEPS as f64;
            let (u, v) = (t * t, t * t * t);
            // Straight between them the way is even, not slow at both ends.
            let even = a.lerp(b, t);
            let h = 3.0 * u - 2.0 * v;
            let bent = a.lerp(b, h) + ways[0] * (v - 2.0 * u + t) + ways[1] * (v - u);
            let next = even.lerp(bent, round);
            out.push([last, next]);
            last = next;
        }
    }
    out
}

/// How strong a trail is at both ends of these pieces of it, which are in its order.
fn faded(pieces: &[Piece], trail: &[(Point, f64)], fade: f64) -> Vec<[f64; 2]> {
    let mut at = 0;
    let mut one = |p: &Piece| {
        // The step of the trail that has it. A piece never goes over the end of one.
        let on = |w: &[(Point, f64)]| {
            let whole = w[0].0.distance(w[1].0);
            let own = w[0].0.distance(p[0]) + p[0].distance(w[1].0);
            whole > 0.0 && own <= whole * (1.0 + 1e-9) + 1e-9
        };
        while at + 2 < trail.len() && !on(&trail[at..at + 2]) {
            at += 1;
        }
        let Some([a, b]) = trail.get(at..at + 2) else {
            return [1.0; 2];
        };
        let whole = a.0.distance(b.0).max(1e-12);
        p.map(|p| {
            let t = (a.0.distance(p) / whole).clamp(0.0, 1.0);
            1.0 - fade * (a.1 + (b.1 - a.1) * t)
        })
    };
    pieces.iter().map(&mut one).collect()
}

/// Places at even distances along masks, for what stands on them.
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    /// Where each is on the layer, and the way outwards, one long. Beside a line that is not
    /// closed it is the left side of the way along it.
    pub points: Arc<[[f32; 4]]>,
    /// The place after each on the same mask, or the place itself if there is none.
    pub next: Arc<[u32]>,
    /// See [`Stroke::to`].
    pub to: [f64; 6],
}

impl Rail {
    /// So many places on all of these paths, one after the other.
    pub(crate) fn new(paths: &[BezPath], count: usize, to: [f64; 6]) -> Rail {
        let map = Affine::new([to[0], to[3], to[1], to[4], to[2], to[5]]);
        let scale = largest_scale(map);
        let usable = scale.is_finite() && scale > 0.0;
        let lines = paths.iter().filter(|_| usable).filter_map(|p| {
            let all = p.bounding_box();
            let size = all.width().hypot(all.height());
            if !size.is_finite() {
                return None;
            }
            let line = straight(p, (FLATNESS / scale).max(size * 1e-6).max(1e-9));
            let closed = line.first()?[0] == line.last()?[1];
            let out = if closed && p.area() < 0.0 { -1.0 } else { 1.0 };
            Some((line, closed, out))
        });
        let lines: Vec<(Vec<Piece>, bool, f64)> = lines.collect();
        let whole: f64 = lines.iter().flat_map(|l| &l.0).map(long).sum();
        let (mut points, mut next) = (Vec::new(), Vec::new());
        if whole.is_finite() && whole > 0.0 {
            let place = |i: usize| (i as f64 + 0.5) / count as f64 * whole;
            let mut before = 0.0;
            for (line, closed, out) in &lines {
                let first = points.len();
                for p in line {
                    let after = before + long(p);
                    let way = (p[1] - p[0]) / long(p) * *out;
                    while points.len() < count && place(points.len()) < after {
                        let at = between(p, place(points.len()) - before);
                        points.push([at.x, at.y, way.y, -way.x].map(|v| v as f32));
                        next.push(points.len() as u32);
                    }
                    before = after;
                }
                if let Some(last) = next.last_mut().filter(|_| points.len() > first) {
                    *last = if *closed { first } else { points.len() - 1 } as u32;
                }
            }
        }
        Rail {
            points: points.into(),
            next: next.into(),
            to,
        }
    }

    /// How many times smaller what stands on it is drawn, see [`PAINTED`].
    pub(crate) fn shrink(&self, a: &Along, size: [u32; 2]) -> u32 {
        let scale = largest_scale(Affine::new([
            self.to[0], self.to[3], self.to[1], self.to[4], 0.0, 0.0,
        ]));
        let around = a.width * 0.5 * scale + 1.0;
        let one = (2.0 * a.height * scale + 2.0 * around) * 2.0 * around;
        let one = one.min(size.iter().map(|n| f64::from(*n)).product());
        shrink_for(one * 2.0 * self.points.len() as f64)
    }

    /// The numbers as pieces that stand on it.
    pub(crate) fn stroke(&self, a: &Along, numbers: &[f32]) -> Stroke {
        let high = |v: f32| if a.side == 3 { v } else { v.max(0.0) };
        let up = |i: usize, v: f32| {
            let [x, y, nx, ny] = self.points[i];
            let h = v * a.height as f32;
            [x + nx * h, y + ny * h]
        };
        let radius = (a.width / 2.0) as f32;
        let piece = |(i, v): (usize, f32), (j, w): (usize, f32)| {
            let ([x, y], [z, u]) = (up(i, v), up(j, w));
            [x, y, z, u, v, w, radius, radius]
        };
        let sides: &[f32] = match a.side {
            0 => &[1.0, -1.0],
            2 => &[-1.0],
            _ => &[1.0],
        };
        let mut pieces = Vec::new();
        for (i, v) in numbers.iter().enumerate().take(self.points.len()) {
            let v = high(*v);
            let next = self.next[i] as usize;
            let after = high(numbers.get(next).copied().unwrap_or(0.0));
            if a.style == Style::Bars {
                let low = if a.side == 0 { -v } else { 0.0 };
                let top = if a.side == 2 { -v } else { v };
                pieces.push(piece((i, low), (i, top)));
                continue;
            }
            for s in sides {
                match a.style {
                    Style::Line if next != i => pieces.push(piece((i, v * s), (next, after * s))),
                    Style::Line => {}
                    _ => pieces.push(piece((i, v * s), (i, v * s))),
                }
            }
        }
        Stroke {
            pieces: pieces.into(),
            flat: a.style == Style::Bars,
            softness: a.softness,
            to: self.to,
        }
    }

    pub(crate) fn key(&self, k: &mut Key) {
        k.str("rail");
        k.f64s(&self.to);
        k.u64(self.points.len() as u64);
        k.bytes(bytemuck::cast_slice(&self.points));
        k.bytes(bytemuck::cast_slice(&self.next));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: Brush = Brush {
        mask: None,
        in_turn: true,
        width: 4.0,
        softness: 0.0,
        spacing: 0.0,
        part: [0.0, 1.0],
        way: Way::Masks,
    };
    const AS_IT_IS: [f64; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    /// Two squares of 40 and 80 around.
    fn squares() -> Vec<BezPath> {
        [10.0, 20.0]
            .map(|s| kurbo::Rect::new(5.0, 5.0, 5.0 + s, 5.0 + s).to_path(0.1))
            .into()
    }

    fn drawn(brush: Brush, to: [f64; 6]) -> (f64, usize) {
        let (s, shrink) = Stroke::new(&brush, &squares(), &[], to, [100, 100]);
        assert_eq!(shrink, 1);
        let all = s
            .pieces
            .iter()
            .map(|[a, b, c, d, ..]| f64::from((c - a).hypot(d - b)));
        (all.sum(), s.pieces.len())
    }

    #[test]
    fn a_part_of_the_line_is_as_long_as_it_should_be() {
        for part in [[0.0, 1.0], [0.0, 0.25], [0.3, 0.9], [0.9, 0.3], [0.5, 1.0]] {
            for in_turn in [true, false] {
                let long = f64::abs(part[1] - part[0]) * 120.0;
                let got = drawn(
                    Brush {
                        part,
                        in_turn,
                        ..LINE
                    },
                    AS_IT_IS,
                )
                .0;
                assert!(
                    (got - long).abs() < 1e-3,
                    "{part:?} {in_turn}: {got}, not {long}"
                );
            }
        }
        assert_eq!(
            drawn(
                Brush {
                    part: [0.4; 2],
                    ..LINE
                },
                AS_IT_IS
            )
            .1,
            0
        );
        // One after the other: a third is the small one alone, or a third of each.
        let third = Brush {
            part: [0.0, 1.0 / 3.0],
            ..LINE
        };
        assert_eq!(drawn(third, AS_IT_IS).1, 4);
        assert_eq!(
            drawn(
                Brush {
                    in_turn: false,
                    ..third
                },
                AS_IT_IS
            )
            .1,
            4
        );
    }

    #[test]
    fn dabs_are_evenly_apart_and_stay_where_they_are() {
        // Every 6 of the 120, both ends of the line among them.
        let dabs = Brush {
            spacing: 1.5,
            ..LINE
        };
        assert_eq!(drawn(dabs, AS_IT_IS), (0.0, 21));
        let of = |part| Stroke::new(&Brush { part, ..dabs }, &squares(), &[], AS_IT_IS, [100; 2]).0;
        let (all, some) = (of([0.0, 1.0]), of([0.21, 0.6]));
        // From 25.2 to 72: the dabs at 30, 36 and so on to 72.
        assert_eq!(some.pieces[..], all.pieces[5..13]);
        // Closer than half a pixel they are a line.
        assert!(
            drawn(
                Brush {
                    spacing: 0.1,
                    ..LINE
                },
                AS_IT_IS
            )
            .0 > 119.0
        );
    }

    #[test]
    fn only_what_is_seen_is_drawn() {
        let far = |x: f64| drawn(LINE, [1.0, 0.0, x, 0.0, 1.0, 0.0]).1;
        assert_eq!(far(0.0), 8);
        assert_eq!(far(-1000.0), 0);
        // The right sides, and those that lead to them.
        assert_eq!(far(-20.0), 3);
        // A line through everything is cut to what is near.
        let mut far = BezPath::new();
        far.move_to((-1e12, 50.0));
        far.line_to((1e12, 50.0));
        let (s, _) = Stroke::new(&LINE, &[far], &[], AS_IT_IS, [100; 2]);
        assert_eq!(s.pieces.len(), 1);
        let ends = s.pieces[0];
        assert!(
            (-4.0..0.0).contains(&ends[0]) && (100.0..104.0).contains(&ends[2]),
            "{ends:?}"
        );
        for bad in [f64::NAN, f64::INFINITY, 0.0] {
            assert_eq!(drawn(LINE, [bad, 0.0, 0.0, 0.0, bad, 0.0]).1, 0);
        }
    }

    #[test]
    fn places_on_masks_look_outwards_whichever_way_they_go() {
        let ring = kurbo::Circle::new((50.0, 50.0), 20.0).to_path(0.01);
        for path in [ring.clone(), ring.reverse_subpaths()] {
            let r = Rail::new(&[path], 32, AS_IT_IS);
            assert_eq!(r.points.len(), 32);
            for [x, y, nx, ny] in r.points.iter() {
                let out = [(x - 50.0) / 20.0, (y - 50.0) / 20.0];
                assert!((out[0] - nx).hypot(out[1] - ny) < 0.12, "{r:?}");
            }
            // Around, and to the beginning again.
            assert_eq!((r.next[0], r.next[31]), (1, 0));
        }
    }

    #[test]
    fn places_are_shared_between_masks_and_do_not_join_them() {
        // Around the first is a third of the way.
        let r = Rail::new(&squares(), 12, AS_IT_IS);
        assert_eq!(r.next[..], [1, 2, 3, 0, 5, 6, 7, 8, 9, 10, 11, 4]);
        let mut open = BezPath::new();
        open.move_to((0.0, 0.0));
        open.line_to((8.0, 0.0));
        let r = Rail::new(&[open], 4, AS_IT_IS);
        assert_eq!(r.points[1], [3.0, 0.0, 0.0, -1.0]);
        assert_eq!(r.next[..], [1, 2, 3, 3]);
        for bad in [f64::NAN, f64::INFINITY, 0.0] {
            let to = [bad, 0.0, 0.0, 0.0, bad, 0.0];
            assert!(Rail::new(&squares(), 4, to).points.is_empty());
        }
        assert!(Rail::new(&[], 4, AS_IT_IS).points.is_empty());
    }

    #[test]
    fn a_very_wide_brush_is_drawn_smaller() {
        let circle = kurbo::Circle::new((2000.0, 1000.0), 900.0).to_path(0.1);
        let of = |width| {
            Stroke::new(
                &Brush { width, ..LINE },
                std::slice::from_ref(&circle),
                &[],
                AS_IT_IS,
                [3840, 2160],
            )
            .1
        };
        assert_eq!(of(100.0), 1);
        assert!(of(5000.0) > 1);
    }
}
