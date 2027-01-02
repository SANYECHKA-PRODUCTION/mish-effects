// SPDX-License-Identifier: GPL-3.0-only
//! What bends the picture, against its formulas worked out here. The layer says by its colour
//! where a pixel of it is, so the result says where each of its pixels came from.

mod common;

use common::{B, at, render_with, smooth};
use mish_core::drawing::{Mask, MaskMode};
use mish_core::effect::Effect;
use mish_core::layer::{BlendMode, LayerKind};
use mish_core::mesh::Mesh;
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::value::BezierPath;
use mish_core::{Command, Id, LayerRef, Value};
use mish_render::{Engine, RenderSettings};
use std::f64::consts::{FRAC_PI_2, TAU};

type Own<'a> = &'a [(&'a str, Value)];
type P = [f64; 2];

fn n(v: f64) -> Value {
    Value::Scalar(v)
}

const W: i32 = 64;
const H: i32 = 48;
/// Where the layer lies in a frame of 160 by 120.
const X: i32 = 48;
const Y: i32 = 36;

fn add(b: &mut B, at: LayerRef, kind: &str, values: Own<'_>) {
    let id = b.p().peek_id();
    let mut props = PropGroup::default();
    for (name, v) in values {
        props.insert(&[(*name).to_owned()], Property::new(v.clone()));
    }
    b.ap(Command::AddEffect {
        at,
        index: 0,
        effect: Effect::new(id, kind),
        props,
    });
}

/// Red goes from 0 to 1 across, green from 0 to 1 down.
fn scene(effects: &[(&str, Own<'_>)]) -> (B, Id, LayerRef) {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let inner = b.comp(W as u32, H as u32, [0.0; 3]);
    let end = [f64::from(W), f64::from(H)];
    for i in 0..2 {
        let at = b.solid(inner, [0.0, 0.0, 0.0, 1.0], W as u32, H as u32, [0.0; 2]);
        let (mut to, mut color) = ([0.0; 2], [0.0, 0.0, 0.0, 1.0]);
        (to[i], color[i]) = (end[i], 1.0);
        let own = [
            ("start", Value::Vec2([0.0; 2])),
            ("end", Value::Vec2(to)),
            ("end_color", Value::Color(color)),
        ];
        add(&mut b, at, "gradient", &own);
        let mode = BlendMode::Add;
        b.ap(Command::SetBlendMode { at, mode });
    }
    let c = b.comp(160, 120, [0.0; 3]);
    let kind = LayerKind::Comp { item: inner };
    let l = b.layer(c, kind, [f64::from(X), f64::from(Y)]);
    // The first is added last, for each goes before the others.
    for (kind, values) in effects.iter().rev() {
        add(&mut b, l, kind, values);
    }
    (b, c, l)
}

fn see(e: &mut Engine, b: &B, c: Id, downsample: u32) -> (u32, Vec<f32>) {
    let s = RenderSettings {
        transparent: true,
        downsample,
        ..RenderSettings::default()
    };
    render_with(e, b.p(), c, 0, &s)
}

/// Where the pixel at a place of the frame came from, in pixels of the layer, and how much of
/// it is there.
fn came(px: &[f32], w: u32, x: i32, y: i32) -> (P, f64) {
    let [r, g, _, a] = at(px, w, x as u32, y as u32).map(f64::from);
    let whole = a.max(1e-6);
    let from = [r / whole * f64::from(W), g / whole * f64::from(H)];
    (from, a)
}

/// Where nothing is said about a pixel.
const UNSURE: P = [f64::NAN; 2];

/// Every pixel of the frame came from where `from` says, `None` for a place where nothing is. A
/// few places in it are looked at if it stands for more than one of the layer, as the shader
/// does. Beside the edges of the layer nothing is said.
#[track_caller]
fn check(e: &mut Engine, effects: &[(&str, Own<'_>)], most: f64, from: impl Fn(P) -> Option<P>) {
    let (b, c, _) = scene(effects);
    compare(e, &b, c, most, from);
}

#[track_caller]
fn compare(e: &mut Engine, b: &B, c: Id, most: f64, from: impl Fn(P) -> Option<P>) {
    let (w, px) = see(e, b, c, 1);
    let far = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let (iw, ih) = (f64::from(W), f64::from(H));
    let (mut seen, mut empty, mut worst) = (0, 0, 0.0f64);
    for y in 0..120 {
        for x in 0..160 {
            let p = [f64::from(x - X) + 0.5, f64::from(y - Y) + 0.5];
            let (got, there) = came(&px, w, x, y);
            let around = [[0.5, 0.0], [-0.5, 0.0], [0.0, 0.5], [0.0, -0.5]];
            let beside = around.map(|d| from([p[0] + d[0], p[1] + d[1]]));
            let nothing = |p: Option<P>| match p {
                None => true,
                Some([x, y]) => x < -1.0 || y < -1.0 || x > iw + 1.0 || y > ih + 1.0,
            };
            if from(p).is_none() && beside.into_iter().all(nothing) {
                assert!(there < 1e-3, "{x} {y}: {there} of something");
                empty += 1;
                continue;
            }
            let [Some(a), Some(b), Some(c), Some(d)] = beside else {
                continue;
            };
            let wide = [far(a, b), far(c, d)];
            if wide.iter().any(|w| w.is_nan()) {
                continue;
            }
            // They come out of the middle as the picture gets smaller.
            let places = wide.map(|w| {
                let n = (w - 1e-3).ceil().clamp(1.0, 5.0);
                let gap = (1.0 - 1.0 / w.max(1.0)) / (n - 1.0).max(1.0);
                let one = move |i: i32| (f64::from(i) - (n - 1.0) / 2.0) * gap;
                (0..n as i32).map(one).collect::<Vec<f64>>()
            });
            let [across, down] = &places;
            let all = across
                .iter()
                .flat_map(|x| down.iter().map(move |y| [p[0] + x, p[1] + y]));
            let all: Vec<Option<P>> = all.map(&from).collect();
            if all.iter().copied().all(nothing) {
                assert!(there < 1e-3, "{x} {y}: {there} of something");
                empty += 1;
                continue;
            }
            let inside = |p: &Option<P>| {
                p.is_some_and(|[x, y]| {
                    (1.0..=iw - 1.0).contains(&x) && (1.0..=ih - 1.0).contains(&y)
                })
            };
            if !all.iter().all(inside) {
                continue;
            }
            let sum = |i: usize| all.iter().flatten().map(|p| p[i]).sum::<f64>();
            let n = all.len() as f64;
            let want = [sum(0) / n, sum(1) / n];
            seen += 1;
            assert!(there > 0.999, "{x} {y}: {there} from {want:?}");
            worst = worst.max(far(got, want));
            assert!(far(got, want) < most, "{x} {y}: from {got:?}, not {want:?}");
        }
    }
    println!("{seen} pixels, {empty} empty, worst {worst:.4}");
    assert!(seen > 300, "{seen}");
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

const MIDDLE: P = [32.0, 24.0];

fn from_middle(p: P) -> P {
    [p[0] - MIDDLE[0], p[1] - MIDDLE[1]]
}

fn turned(d: P, by: f64) -> P {
    let (s, c) = by.sin_cos();
    [c * d[0] - s * d[1], s * d[0] + c * d[1]]
}

#[test]
fn a_bulge_brings_the_middle_nearer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for amount in [60.0, -80.0] {
        let own = [
            ("horizontal", n(28.0)),
            ("vertical", n(18.0)),
            ("amount", n(amount)),
        ];
        check(&mut e, &[("bulge", &own)], 0.05, |p| {
            let d = from_middle(p);
            let far = (d[0] / 28.0).powi(2) + (d[1] / 18.0).powi(2);
            let k = 1.0 - amount / 100.0 * (1.0 - far.min(1.0)).powi(2);
            Some([MIDDLE[0] + d[0] * k, MIDDLE[1] + d[1] * k])
        });
    }
}

#[test]
fn a_twirl_turns_the_middle_most() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // More than a whole turn is not the same as what is left of it.
    for angle in [90.0, -200.0, 500.0] {
        let own = [("radius", n(40.0)), ("angle", n(angle))];
        check(&mut e, &[("twirl", &own)], 0.12, |p| {
            let d = from_middle(p);
            let left = (1.0 - d[0].hypot(d[1]) / 40.0).max(0.0);
            let d = turned(d, -f64::to_radians(angle) * left * left);
            Some([MIDDLE[0] + d[0], MIDDLE[1] + d[1]])
        });
    }
}

#[test]
fn a_ball_and_a_bowl() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for amount in [100.0, 40.0, -100.0] {
        let own = [("radius", n(22.0)), ("amount", n(amount))];
        check(&mut e, &[("spherize", &own)], 0.06, |p| {
            let d = from_middle(p);
            let far = d[0].hypot(d[1]) / 22.0;
            if far >= 1.0 {
                return Some(p);
            }
            let over = if amount > 0.0 {
                far.asin() / FRAC_PI_2
            } else {
                (far * FRAC_PI_2).sin()
            };
            let k = mix(far, over, amount.abs() / 100.0) / far;
            Some([MIDDLE[0] + d[0] * k, MIDDLE[1] + d[1] * k])
        });
    }
}

#[test]
fn rings_go_out_from_a_point() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (kind, phase) in [(0, 0.0), (0, 130.0), (1, 40.0)] {
        let own = [
            ("kind", Value::Enum(kind)),
            ("radius", n(45.0)),
            ("width", n(20.0)),
            ("height", n(2.0)),
            ("phase", n(phase)),
        ];
        check(&mut e, &[("ripple", &own)], 0.05, |p| {
            let d = from_middle(p);
            let far = d[0].hypot(d[1]);
            let left = (1.0 - far / 45.0).max(0.0);
            let high = far.min(2.0) * left * left * (3.0 - 2.0 * left);
            let x = TAU * (far / 20.0 - phase / 360.0);
            let way = [d[0] / far, d[1] / far];
            let (out, round) = (x.sin() * high, x.cos() * high * f64::from(kind));
            Some([
                p[0] + way[0] * out - way[1] * round,
                p[1] + way[1] * out + way[0] * round,
            ])
        });
    }
}

#[test]
fn waves_run_through_the_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let shapes: [fn(f64) -> f64; 5] = [
        |t| (TAU * t).sin(),
        |t| 1.0 - 4.0 * ((t + 0.25).rem_euclid(1.0) - 0.5).abs(),
        |t| if t.rem_euclid(1.0) < 0.5 { 1.0 } else { -1.0 },
        |t| 2.0 * t.rem_euclid(1.0) - 1.0,
        |t| {
            let u = 2.0 * (2.0 * t).rem_euclid(1.0) - 1.0;
            let up = if t.rem_euclid(1.0) < 0.5 { 1.0 } else { -1.0 };
            up * (1.0 - u * u).max(0.0).sqrt()
        },
    ];
    for (kind, shape) in shapes.into_iter().enumerate() {
        for direction in [90.0, 25.0] {
            let own = [
                ("kind", Value::Enum(kind as u32)),
                ("height", n(4.0)),
                ("width", n(24.0)),
                ("direction", n(direction)),
                ("phase", n(61.0)),
            ];
            check(&mut e, &[("wave", &own)], 0.12, |p| {
                let d = from_middle(p);
                let (s, c) = f64::to_radians(direction).sin_cos();
                // Clockwise from above, and to its right.
                let (way, side) = ([s, -c], [c, s]);
                let high = 4.0 * shape((d[0] * way[0] + d[1] * way[1]) / 24.0 - 61.0 / 360.0);
                Some([p[0] + side[0] * high, p[1] + side[1] * high])
            });
        }
    }
}

/// An edge that is held stays where it is, and the others move.
#[test]
fn edges_can_be_held() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let edges = [("left", 4), ("top", 5), ("right", 6), ("bottom", 7)];
    let held = |kind: u32| match kind {
        0 => vec![],
        1 => vec!["left", "top", "right", "bottom"],
        2 => vec!["left", "right"],
        3 => vec!["top", "bottom"],
        _ => edges.iter().filter(|x| x.1 == kind).map(|x| x.0).collect(),
    };
    for (effect, high) in [("wave", "height"), ("turbulent_displace", "amount")] {
        for pin in 0..8 {
            let mut own = vec![("pin", Value::Enum(pin)), (high, n(9.0))];
            if effect == "wave" {
                own.extend([("width", n(26.0)), ("direction", n(45.0))]);
            } else {
                own.push(("size", n(20.0)));
            }
            let (b, c, _) = scene(&[(effect, &own)]);
            let (w, px) = see(&mut e, &b, c, 1);
            // How much is there in the row of pixels right inside each edge, and outside.
            let row = |edge: &str, out: i32| -> f64 {
                let along: Vec<(i32, i32)> = match edge {
                    "left" => (0..H).map(|y| (-out, y)).collect(),
                    "right" => (0..H).map(|y| (W - 1 + out, y)).collect(),
                    "top" => (0..W).map(|x| (x, -out)).collect(),
                    _ => (0..W).map(|x| (x, H - 1 + out)).collect(),
                };
                let all = along.iter().map(|(x, y)| came(&px, w, X + x, Y + y).1);
                all.sum::<f64>() / along.len() as f64
            };
            for (edge, _) in edges {
                let (inside, outside) = (row(edge, 0), row(edge, 2));
                let still = inside > 0.9 && outside < 0.05;
                let want = held(pin).contains(&edge);
                assert_eq!(still, want, "{effect} {pin} {edge}: {inside} {outside}");
            }
        }
    }
}

#[test]
fn a_layer_becomes_a_disc_and_a_disc_a_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = (f64::from(W), f64::from(H));
    check(&mut e, &[("polar", &[])], 0.15, |p| {
        let d = from_middle(p);
        let far = d[0].hypot(d[1]);
        // Clockwise from above.
        let turn = (d[0].atan2(-d[1]) / TAU).rem_euclid(1.0);
        // The first and the last pixel lie side by side there.
        if d[1] < 0.0 && d[0].abs() < 2.0 {
            return Some(UNSURE);
        }
        Some([turn * w, far / 24.0 * h])
    });
    let own = [("kind", Value::Enum(1))];
    check(&mut e, &[("polar", &own)], 0.1, |p| {
        let (s, c) = (TAU * p[0] / w).sin_cos();
        let far = p[1] / h * 24.0;
        let there = p[0] > 0.0 && p[1] > 0.0 && p[0] < w && p[1] < h;
        there.then_some([32.0 + s * far, 24.0 - c * far])
    });
    let own = [("kind", Value::Enum(1)), ("amount", n(35.0))];
    check(&mut e, &[("polar", &own)], 0.1, |p| {
        let (s, c) = (TAU * p[0] / w).sin_cos();
        let far = p[1] / h * 24.0;
        let to = [32.0 + s * far, 24.0 - c * far];
        let there = p[0] > 0.0 && p[1] > 0.0 && p[0] < w && p[1] < h;
        there.then(|| [mix(p[0], to[0], 0.35), mix(p[1], to[1], 0.35)])
    });
}

fn glass(more: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let mut own = vec![("magnification", n(200.0)), ("size", n(8.0))];
    own.extend_from_slice(more);
    own
}

/// The glass grows with what is seen in it, if it is told to, and lies over the picture as a layer
/// with that mode does.
#[test]
fn a_glass_grows_and_blends() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (link, reach) in [(0, 8.0), (1, 16.0), (2, 16.0)] {
        let own = glass(&[("link", Value::Enum(link))]);
        check(&mut e, &[("magnify", &own)], 0.02, |p| {
            let d = from_middle(p);
            Some(match d[0].hypot(d[1]) {
                far if far > reach + 1.0 => p,
                far if far > reach - 1.0 => UNSURE,
                _ => [MIDDLE[0] + d[0] * 0.5, MIDDLE[1] + d[1] * 0.5],
            })
        });
    }
    // The soft edge grows too, or it does not.
    for (link, soft) in [(1, 4.0), (2, 8.0)] {
        let own = glass(&[
            ("link", Value::Enum(link)),
            ("feather", n(4.0)),
            ("shape", Value::Enum(1)),
        ]);
        let (b, c, _) = scene(&[("magnify", &own)]);
        let (w, px) = see(&mut e, &b, c, 1);
        for i in 0..14 {
            let (x, d) = (X + W / 2 + i, f64::from(i) + 0.5);
            let part = ((16.0 - d) / soft).clamp(0.0, 1.0);
            let want = MIDDLE[0] + mix(d, d * 0.5, part);
            let (got, _) = came(&px, w, x, Y + H / 2);
            assert!(
                (got[0] - want).abs() < 0.1,
                "{link} {i}: {got:?}, not {want}"
            );
        }
    }
    // By the place in the menu, for one colour of the picture and one of the glass.
    type Mode = fn(f64, f64) -> f64;
    let modes: [(u32, Mode); 6] = [
        (2, |b, s| b * s),
        (6, |b, s| b + s),
        (8, |b, s| b + s - b * s),
        (18, |b, s| (b - s).abs()),
        (19, |b, s| b + s - 2.0 * b * s),
        (20, |b, s| b - s),
    ];
    for (mode, made) in modes {
        let own = glass(&[("blend", Value::Enum(mode)), ("opacity", n(60.0))]);
        let (b, c, _) = scene(&[("magnify", &own)]);
        let (w, px) = see(&mut e, &b, c, 1);
        for (x, y) in [(3, 1), (-4, 2), (0, -5)] {
            let d = [f64::from(x) + 0.5, f64::from(y) + 0.5];
            let (got, there) = came(&px, w, X + W / 2 + x, Y + H / 2 + y);
            assert!((there - 1.0).abs() < 1e-3);
            for (i, size) in [f64::from(W), f64::from(H)].into_iter().enumerate() {
                let (below, over) = (0.5 + d[i] / size, 0.5 + d[i] * 0.5 / size);
                let want = mix(below, made(below, over), 0.6);
                let got = got[i] / size;
                assert!(
                    (got - want).abs() < 2e-3,
                    "{mode} {x} {y}: {got}, not {want}"
                );
            }
        }
    }
}

/// Masks that cut nothing, by which an effect goes.
fn with_masks(kind: &str, masks: &[(&str, BezierPath)], values: Own<'_>) -> (B, Id, LayerRef) {
    let (mut b, c, l) = scene(&[]);
    let mut own = values.to_vec();
    for (index, (name, path)) in masks.iter().enumerate() {
        let id = b.p().peek_id();
        b.ap(Command::AddMask {
            at: l,
            index,
            mask: Mask {
                mode: MaskMode::None,
                ..Mask::new(id, "m")
            },
            props: Mask::props(path.clone()),
        });
        own.push((name, Value::Mask(Some(id))));
    }
    add(&mut b, l, kind, &own);
    (b, c, l)
}

fn polygon(points: &[P], closed: bool) -> BezierPath {
    BezierPath {
        vertices: points.to_vec(),
        in_tangents: vec![[0.0; 2]; points.len()],
        out_tangents: vec![[0.0; 2]; points.len()],
        closed,
        ..BezierPath::default()
    }
}

/// Many corners around the middle, the first of them so many of `TAU` on, one way or the other.
fn circle(r: f64, first: f64, way: f64) -> BezierPath {
    let one = |i: i32| {
        let (sin, cos) = ((f64::from(i) / 128.0 * way + first) * TAU).sin_cos();
        [MIDDLE[0] + r * cos, MIDDLE[1] + r * sin]
    };
    polygon(&(0..128).map(one).collect::<Vec<_>>(), true)
}

fn rectangle([x0, y0, x1, y1]: [f64; 4]) -> BezierPath {
    polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true)
}

#[test]
fn an_outline_becomes_another() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // A circle that grows takes all in it along evenly, and what is around it the less the farther
    // it is. It does not matter where and which way round the other one was drawn, and halfway it
    // is halfway.
    for (first, way, amount) in [(0.0, 1.0, 100.0), (0.375, -1.0, 100.0), (0.0, 1.0, 50.0)] {
        let masks = [
            ("first", circle(8.0, 0.0, 1.0)),
            ("second", circle(16.0, first, way)),
        ];
        let (b, c, _) = with_masks("reshape", &masks, &[("amount", n(amount))]);
        let now = 8.0 + 8.0 * amount / 100.0;
        compare(&mut e, &b, c, 0.05, |p| {
            let d = from_middle(p);
            let far = d[0].hypot(d[1]);
            if (far - now).abs() < 1.0 {
                return Some(UNSURE);
            }
            let less = (now - 8.0) / now * if far > now { (now / far).powi(2) } else { 1.0 };
            Some([p[0] - d[0] * less, p[1] - d[1] * less])
        });
    }
    // A quarter of a turn: the shift takes every point on around the circle.
    let masks = [
        ("first", circle(12.0, 0.0, 1.0)),
        ("second", circle(12.0, 0.0, 1.0)),
    ];
    let (b, c, _) = with_masks("reshape", &masks, &[("shift", n(25.0))]);
    let (w, px) = see(&mut e, &b, c, 1);
    let (got, _) = came(&px, w, X + W / 2, Y + H / 2 + 11);
    assert!(
        (got[0] - MIDDLE[0] - 11.5).abs() < 0.7 && (got[1] - MIDDLE[1]).abs() < 0.7,
        "{got:?}"
    );
    // The corners of a frame go to those of another, and nothing beyond the limit moves.
    let small = rectangle([24.0, 16.0, 40.0, 32.0]);
    let large = rectangle([18.0, 14.0, 48.0, 36.0]);
    let limit = rectangle([10.0, 8.0, 56.0, 42.0]);
    let masks = [("first", small), ("second", large), ("limit", limit)];
    let (b, c, _) = with_masks("reshape", &masks, &[]);
    let (w, px) = see(&mut e, &b, c, 1);
    for (to, from) in [
        ([18.5, 14.5], [24.0, 16.0]),
        ([47.5, 35.5], [40.0, 32.0]),
        ([33.5, 14.5], [32.0, 16.0]),
    ] {
        let (got, _) = came(&px, w, X + to[0] as i32, Y + to[1] as i32);
        let off = (got[0] - from[0]).hypot(got[1] - from[1]);
        assert!(off < 1.0, "{to:?} from {got:?}, not {from:?}");
    }
    for y in 0..H {
        for x in 0..W {
            let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
            if p[0] < 10.0 || p[0] > 56.0 || p[1] < 8.0 || p[1] > 42.0 {
                let (got, _) = came(&px, w, X + x, Y + y);
                let off = (got[0] - p[0]).hypot(got[1] - p[1]);
                assert!(off < 0.02, "{p:?} moved to {got:?}");
            }
        }
    }
    // Without one of the two nothing happens.
    for one in ["first", "second"] {
        let (b, c, _) = with_masks("reshape", &[(one, circle(9.0, 0.0, 1.0))], &[]);
        compare(&mut e, &b, c, 0.02, Some);
    }
}

#[test]
fn a_part_is_pulled_along_a_line() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let part = || ("part", rectangle([12.0, 16.0, 20.0, 24.0]));
    let way = || {
        (
            "way",
            polygon(&[[5.0, 5.0], [25.0, 5.0], [25.0, 17.0]], false),
        )
    };
    // What is in the part arrives whole, and far from it all nothing moves.
    for (amount, by) in [
        (100.0, [20.0, 12.0]),
        (50.0, [16.0, 0.0]),
        (31.25, [10.0, 0.0]),
    ] {
        let own = [("amount", n(amount)), ("reach", n(6.0))];
        let (b, c, _) = with_masks("smear", &[part(), way()], &own);
        compare(&mut e, &b, c, 0.05, |p| {
            let q = [p[0] - by[0], p[1] - by[1]];
            let inside = |a: f64, b: f64, v: f64| v > a + 1.0 && v < b - 1.0;
            if inside(12.0, 20.0, q[0]) && inside(16.0, 24.0, q[1]) {
                return Some(q);
            }
            let beside = p[0] < 5.0 || p[1] < 9.0 || p[0] > 47.0 || p[1] > 43.0;
            Some(if beside { p } else { UNSURE })
        });
    }
    // It turns and grows around its middle on the way.
    let own = [("reach", n(6.0)), ("turn", n(90.0)), ("size", n(150.0))];
    let (b, c, _) = with_masks("smear", &[part(), way()], &own);
    compare(&mut e, &b, c, 0.05, |p| {
        let d = [p[0] - 36.0, p[1] - 32.0];
        let near = d[0].abs() < 5.0 && d[1].abs() < 5.0;
        // Back by a quarter.
        let from = [16.0 + d[1] / 1.5, 20.0 - d[0] / 1.5];
        let beside = p[0] < 3.0 || p[0] > 57.0;
        Some(match near {
            true => from,
            false if beside => p,
            false => UNSURE,
        })
    });
    let (b, c, _) = with_masks("smear", &[part()], &[]);
    compare(&mut e, &b, c, 0.02, Some);
}

/// A slanted line in a picture of 32 by 24, made four times as large.
#[test]
fn a_small_picture_keeps_its_lines() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let run = |e: &mut Engine, kind: &str, values: Own<'_>| {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let inner = b.comp(32, 24, [0.0; 3]);
        b.solid(inner, [0.2, 0.2, 0.2, 1.0], 32, 24, [0.0; 2]);
        let l = b.solid(inner, [0.8, 0.8, 0.8, 1.0], 32, 100, [16.0, 12.0]);
        b.set(
            l,
            mish_core::layer::props::ANCHOR,
            Value::Vec3([0.0, 50.0, 0.0]),
        );
        b.set(l, mish_core::layer::props::ROTATION_Z, n(20.0));
        let c = b.comp(128, 96, [0.0; 3]);
        let l = b.layer(c, LayerKind::Comp { item: inner }, [0.0; 2]);
        add(&mut b, l, kind, values);
        let (w, px) = see(e, &b, c, 1);
        // How far from the line as it would be in a large picture, away from the edges.
        let (sin, cos) = 20f64.to_radians().sin_cos();
        let (mut off, mut most, mut least) = (0.0, 0.0f64, 1.0f64);
        for y in 16..80 {
            for x in 16..112 {
                let d = [f64::from(x) + 0.5 - 64.0, f64::from(y) + 0.5 - 48.0];
                let part = (d[0] * cos + d[1] * sin + 0.5).clamp(0.0, 1.0);
                let got = f64::from(at(&px, w, x, y)[0]);
                off += (got - mix(0.2, 0.8, part)).abs();
                (most, least) = (most.max(got), least.min(got));
            }
        }
        (off / f64::from(64 * 96), most, least)
    };
    let corner = Value::Vec2([0.0; 2]);
    let own = [("scale", n(400.0)), ("center", corner.clone())];
    let (off, most, least) = run(&mut e, "enlarge", &own);
    let plain = [
        ("scale", n(400.0)),
        ("anchor", corner.clone()),
        ("position", corner.clone()),
    ];
    let (usual, ..) = run(&mut e, "transform", &plain);
    println!("{off} against {usual}, from {least} to {most}");
    assert!(off < 0.75 * usual, "{off} against {usual}");
    assert!(most < 0.805 && least > 0.195, "a seam: {least} {most}");
    // As large as it is, without more detail, it is the picture.
    let own = [("scale", n(100.0)), ("detail", n(0.0))];
    check(&mut e, &[("enlarge", &own)], 0.02, Some);
    // A picture that rises evenly does so still, and around it there is nothing.
    let own = [("scale", n(130.0)), ("detail", n(100.0))];
    check(&mut e, &[("enlarge", &own)], 0.05, |p| {
        let d = from_middle(p);
        let q = [MIDDLE[0] + d[0] / 1.3, MIDDLE[1] + d[1] / 1.3];
        let near = |v: f64, end: f64| v.abs().min((v - end).abs()) < 3.0;
        Some(if near(q[0], f64::from(W)) || near(q[1], f64::from(H)) {
            UNSURE
        } else {
            q
        })
    });
}

#[test]
fn a_glass_makes_a_part_larger() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (shape, size) in [(0, 250.0), (1, 250.0), (0, 60.0)] {
        let own = [
            ("shape", Value::Enum(shape)),
            ("size", n(15.0)),
            ("magnification", n(size)),
        ];
        check(&mut e, &[("magnify", &own)], 0.02, |p| {
            let d = from_middle(p);
            let far = if shape == 0 {
                d[0].hypot(d[1])
            } else {
                d[0].abs().max(d[1].abs())
            };
            let k = 100.0 / size;
            // Its edge is soft, over a pixel.
            Some(match far {
                far if far > 16.0 => p,
                far if far > 14.0 => UNSURE,
                _ => [MIDDLE[0] + d[0] * k, MIDDLE[1] + d[1] * k],
            })
        });
    }
}

/// The eight numbers that lead from the four corners to where they are pinned, by elimination.
fn seen_by_a_camera(corners: [P; 4], pins: [P; 4]) -> [f64; 8] {
    let mut m = [[0.0f64; 9]; 8];
    for (i, ([x, y], [u, v])) in corners.into_iter().zip(pins).enumerate() {
        m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -x * u, -y * u, u];
        m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -x * v, -y * v, v];
    }
    for i in 0..8 {
        let best = (i..8).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()));
        m.swap(i, best.expect("a row"));
        let row = m[i];
        for (j, other) in m.iter_mut().enumerate().filter(|(j, _)| *j != i) {
            let k = other[i] / row[i];
            assert!(k.is_finite(), "{j}");
            other.iter_mut().zip(row).for_each(|(a, b)| *a -= k * b);
        }
    }
    std::array::from_fn(|i| m[i][8] / m[i][i])
}

#[test]
fn corners_are_put_where_the_pins_are() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = (f64::from(W), f64::from(H));
    let corners = [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]];
    for pins in [
        [[10.0, 5.0], [55.0, -8.0], [-6.0, 50.0], [80.0, 44.0]],
        // Slanted, turned over, and seen from close to one side.
        [[8.0, 0.0], [72.0, 0.0], [-8.0, 48.0], [56.0, 48.0]],
        [[64.0, 0.0], [0.0, 0.0], [64.0, 48.0], [0.0, 48.0]],
        [[0.0, 16.0], [70.0, -20.0], [0.0, 32.0], [70.0, 68.0]],
    ] {
        let names = ["upper_left", "upper_right", "lower_left", "lower_right"];
        let own: Vec<_> = names.into_iter().zip(pins.map(Value::Vec2)).collect();
        // The way back leads from the pins to the corners.
        let [a, b, c, d, f, g, i, j] = seen_by_a_camera(pins, corners);
        let front = i * pins[0][0] + j * pins[0][1] + 1.0;
        check(&mut e, &[("corner_pin", &own)], 0.05, |[x, y]| {
            let k = i * x + j * y + 1.0;
            (k * front > 0.0).then(|| [(a * x + b * y + c) / k, (d * x + f * y + g) / k])
        });
    }
}

#[test]
fn a_wide_lens_bends_and_another_straightens() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let half = 50f64.to_radians();
    for (along, long) in [(0, 64.0), (1, 48.0), (2, 80.0)] {
        for reverse in [0, 1] {
            let own = [
                ("field_of_view", n(100.0)),
                ("along", Value::Enum(along)),
                ("reverse", Value::Enum(reverse)),
            ];
            check(&mut e, &[("lens_distortion", &own)], 0.06, |p| {
                let d = from_middle(p);
                let far = d[0].hypot(d[1]) / (long / 2.0);
                let to = if reverse == 1 {
                    (far * half.tan()).atan() / half
                } else if far * half < FRAC_PI_2 * 0.999 {
                    (far * half).tan() / half.tan()
                } else {
                    return None;
                };
                let k = to / far;
                Some([MIDDLE[0] + d[0] * k, MIDDLE[1] + d[1] * k])
            });
        }
    }
    // One after the other leaves the picture as it was, but for its edges, which get soft twice.
    let bent = [("field_of_view", n(80.0))];
    let back = [("field_of_view", n(80.0)), ("reverse", Value::Enum(1))];
    let (b, c, _) = scene(&[("lens_distortion", &bent), ("lens_distortion", &back)]);
    let (w, px) = see(&mut e, &b, c, 1);
    for (x, y) in (4..W - 4).flat_map(|x| (4..H - 4).map(move |y| (x, y))) {
        let (got, there) = came(&px, w, X + x, Y + y);
        let far = (got[0] - f64::from(x) - 0.5).hypot(got[1] - f64::from(y) - 0.5);
        assert!(there > 0.999 && far < 0.01, "{x} {y}: from {got:?}");
    }
}

/// Noise worked out here moves the places as the shader does.
#[test]
fn turbulence_goes_by_the_noise() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let field = |p: P, first: u32| -> f64 {
        let layer = |i: u32| {
            let by = 2f64.powi(i as i32);
            let aside = 0.37 * f64::from(i);
            let q = [0, 1].map(|k| (p[k] - 5.0) / 30.0 * by + aside);
            smooth([q[0], q[1], 200.0 / 360.0], 3 * 32 + first + i)
        };
        (layer(0) + 0.5 * 0.5 * layer(1)) / 1.25
    };
    // How steep it is, in cells of the noise. Each layer is steeper for what it is laid out in.
    let steep = |p: P, i: usize| -> f64 {
        let layer = |o: u32| {
            let by = 2f64.powi(o as i32);
            let aside = 0.37 * f64::from(o);
            let q = [0, 1].map(|k| (p[k] - 5.0) / 30.0 * by + aside);
            let at = |d: f64| {
                let mut q = [q[0], q[1], 200.0 / 360.0];
                q[i] += d;
                smooth(q, 3 * 32 + o)
            };
            (at(1e-4) - at(-1e-4)) / 2e-4
        };
        (layer(0) + 0.5 * 0.5 * layer(1)) / 1.25 * 0.5
    };
    for kind in 0..5 {
        let own = [
            ("kind", Value::Enum(kind)),
            ("amount", n(7.0)),
            ("size", n(30.0)),
            ("offset", Value::Vec2([5.0, 5.0])),
            ("complexity", n(1.5)),
            ("evolution", n(200.0)),
            ("seed", n(3.0)),
        ];
        check(&mut e, &[("turbulent_displace", &own)], 0.08, |p| {
            let by = match kind {
                0 => [field(p, 0), field(p, 16)],
                1 => [-steep(p, 1), steep(p, 0)],
                2 => [steep(p, 0), steep(p, 1)],
                3 => [field(p, 0), 0.0],
                _ => [0.0, field(p, 0)],
            };
            let by = by.map(|v| v.clamp(-1.0, 1.0) * 7.0);
            Some([p[0] + by[0], p[1] + by[1]])
        });
    }
}

/// By another layer: each half of it says something else. And by the layer itself.
#[test]
fn a_map_moves_the_picture() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // What the two colours say: red, green, blue, alpha, luminance, lightness, saturation, hue.
    let colors = [[0.8, 0.2, 0.4, 1.0], [0.1, 0.5, 0.9, 1.0]];
    let says = |c: [f64; 4], kind: u32| -> f64 {
        let [r, g, b, a] = c;
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        match kind {
            0 => r,
            1 => g,
            2 => b,
            3 => a,
            4 => 0.2126 * r + 0.7152 * g + 0.0722 * b,
            5 => (high + low) / 2.0,
            6 => (high - low) / (1.0 - (high + low - 1.0).abs()),
            7 if high == r => ((g - b) / (high - low) / 6.0).rem_euclid(1.0),
            7 => ((r - g) / (high - low) + 4.0) / 6.0,
            _ => 0.5,
        }
    };
    for (across, down) in [(0, 1), (2, 3), (4, 5), (6, 7), (8, 0)] {
        let (mut b, c, l) = scene(&[]);
        let map = b.comp(8, 6, [0.0; 3]);
        b.solid(map, colors[0], 4, 6, [0.0, 0.0]);
        b.solid(map, colors[1], 4, 6, [4.0, 0.0]);
        let other = b.layer(c, LayerKind::Comp { item: map }, [0.0, 0.0]);
        b.ap(Command::SetSwitch {
            at: other,
            switch: mish_core::layer::Switch::Visible,
            on: false,
        });
        let own = [
            ("map", Value::Layer(Some(other.layer))),
            ("horizontal_by", Value::Enum(across)),
            ("horizontal", n(12.0)),
            ("vertical_by", Value::Enum(down)),
            ("vertical", n(-8.0)),
        ];
        add(&mut b, l, "displacement_map", &own);
        let (w, px) = see(&mut e, &b, c, 1);
        let mut seen = 0;
        for y in 12..H - 12 {
            for x in 0..W {
                // Where the halves meet they are mixed.
                if (x - W / 2).abs() < 6 {
                    continue;
                }
                let color = colors[usize::from(x > W / 2)];
                let by = |kind, most: f64| (2.0 * says(color, kind) - 1.0) * most;
                let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
                let want = [p[0] - by(across, 12.0), p[1] - by(down, -8.0)];
                if !(1.0..f64::from(W) - 1.0).contains(&want[0]) {
                    continue;
                }
                let (got, there) = came(&px, w, X + x, Y + y);
                let far = (got[0] - want[0]).hypot(got[1] - want[1]);
                assert!(
                    there > 0.999 && far < 0.01,
                    "{across} {down}, {x} {y}: {got:?}, not {want:?}"
                );
                seen += 1;
            }
        }
        assert!(seen > 600, "{seen}");
    }
    // By itself, and what goes out at one edge comes in at the other.
    let own = [("horizontal", n(20.0)), ("vertical_by", Value::Enum(8))];
    check(&mut e, &[("displacement_map", &own)], 0.02, |p| {
        // Beside the layer its edge goes on.
        let red = p[0].clamp(0.5, f64::from(W) - 0.5) / f64::from(W);
        Some([p[0] - (2.0 * red - 1.0) * 20.0, p[1]])
    });
    let own = [
        ("horizontal_by", Value::Enum(3)),
        ("horizontal", n(10.0)),
        ("vertical_by", Value::Enum(8)),
        ("wrap", Value::Enum(1)),
    ];
    let (b, c, _) = scene(&[("displacement_map", &own)]);
    let (w, px) = see(&mut e, &b, c, 1);
    for x in 0..W {
        let (got, there) = came(&px, w, X + x, Y + 20);
        let want = f64::from((x - 10).rem_euclid(W)) + 0.5;
        assert!(
            there > 0.999 && (got[0] - want).abs() < 0.01,
            "{x}: {got:?}"
        );
    }
}

/// The shapes as they are drawn on paper: where a place of a layer goes whose sides lie at -1 and 1.
fn drawn_as(kind: u32, b: f64, half: P, [x, y]: P) -> P {
    let hill = |v: f64| if v.abs() < 1.0 { 1.0 - v * v } else { 0.0 };
    let end = x.clamp(-1.0, 1.0);
    let swing = (std::f64::consts::PI * end).sin();
    match kind {
        0 => {
            // Around a point below, or above. The middle of the arc is as far up as its ends are down.
            let r = 2.0 * half[0] / (b * std::f64::consts::PI);
            let turn = x * half[0] / r;
            let out = r - y * half[1];
            let high = r - r * (half[0] / r).cos();
            let at = [out * turn.sin(), r - out * turn.cos() - high / 2.0];
            [at[0] / half[0], at[1] / half[1]]
        }
        1 => [x, mix(y, y + b * hill(x), (y + 1.0) / 2.0)],
        2 => [x, mix(y - b * hill(x), y, (y + 1.0) / 2.0)],
        3 => [x, y - b * hill(x)],
        4 => [x, y * (1.0 + 0.9 * b * hill(x))],
        5 => [x, y - 0.5 * b * swing],
        6 => [x, y - 0.4 * b * swing * hill(y)],
        7 => [x, y * (1.0 - 0.8 * b * swing)],
        8 => [x, y - b * (FRAC_PI_2 * end).sin()],
        9 => [
            x * (1.0 + 0.35 * b * hill(y)),
            y * (1.0 + 0.35 * b * hill(x)),
        ],
        10 => [
            x * (1.0 - 0.35 * b * hill(y)),
            y * (1.0 + 0.35 * b * hill(x)),
        ],
        // A shell: its open end goes out by a half in the middle, and is wider by a half.
        11 => {
            let to = mix(y, y + 0.5 * b * hill(x), (y + 1.0) / 2.0);
            let open = (to.clamp(-1.0, 1.5) + 1.0) / 2.0;
            [x * (1.0 + 0.5 * b * open * open), to]
        }
        _ => {
            let [x, y] = drawn_as(11, b, half, [x, -y]);
            [x, -y]
        }
    }
}

/// The place that `to` brings to `p`, looked for from many places.
fn undone(to: impl Fn(P) -> Option<P>, p: P) -> Option<P> {
    let mut starts = vec![p];
    for i in 0..9 {
        starts.push([f64::from(i % 3) - 1.0, f64::from(i / 3) - 1.0]);
    }
    let mut found: Vec<P> = Vec::new();
    for mut q in starts {
        for _ in 0..12 {
            let Some(at) = to(q) else { break };
            let off = [at[0] - p[0], at[1] - p[1]];
            if off[0].hypot(off[1]) < 1e-10 {
                if q[0].abs().max(q[1].abs()) <= 1.0 {
                    return Some(q);
                }
                found.push(q);
                break;
            }
            let h = 1e-6;
            let (Some(a), Some(b)) = (to([q[0] + h, q[1]]), to([q[0], q[1] + h])) else {
                break;
            };
            let (a, b) = (
                [(a[0] - at[0]) / h, (a[1] - at[1]) / h],
                [(b[0] - at[0]) / h, (b[1] - at[1]) / h],
            );
            let whole = a[0] * b[1] - a[1] * b[0];
            if whole.abs() < 1e-9 {
                break;
            }
            q[0] -= (b[1] * off[0] - b[0] * off[1]) / whole;
            q[1] -= (a[0] * off[1] - a[1] * off[0]) / whole;
        }
    }
    // The nearest to the layer: beyond its sides a formula may come back.
    let far = |q: &P| q[0].abs().max(q[1].abs());
    found.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)))
}

#[test]
fn a_layer_is_bent_into_shapes() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let half = [f64::from(W) / 2.0, f64::from(H) / 2.0];
    let lean = |p: P, by: [f64; 2]| -> Option<P> {
        // Across, then down: a door that turns, seen by a camera.
        let mut p = p;
        for i in 0..2 {
            let c = 0.6 * by[i];
            let near = 1.0 - c * p[i];
            if near < 1e-3 {
                return None;
            }
            let side = p[1 - i] * (1.0 - c * c).sqrt() / near;
            let mut q = [side; 2];
            q[i] = (p[i] - c) / near;
            p = q;
        }
        Some(p)
    };
    let run = |e: &mut Engine, kind: u32, down: bool, b: f64, by: [f64; 2]| {
        let own = [
            ("kind", Value::Enum(kind)),
            ("axis", Value::Enum(down.into())),
            ("bend", n(b * 100.0)),
            ("horizontal", n(by[0] * 100.0)),
            ("vertical", n(by[1] * 100.0)),
        ];
        let to = |p: P| {
            let at = match down {
                false => drawn_as(kind, b, half, p),
                true => {
                    let [y, x] = drawn_as(kind, b, [half[1], half[0]], [p[1], p[0]]);
                    [x, y]
                }
            };
            lean(at, by)
        };
        println!("{kind} {down} {b} {by:?}");
        // Nothing of the layer is farther out than its edges go, with some room.
        let mut most = [0.0f64; 2];
        for i in -20..=20 {
            let t = f64::from(i) / 20.0;
            for at in [[t, -1.0], [t, 1.0], [-1.0, t], [1.0, t]].map(to) {
                let at = at.expect("in front of the camera");
                most = [0, 1].map(|i| most[i].max(at[i].abs() + 0.2));
            }
        }
        check(e, &[("bend", &own)], 0.02, |p| {
            let p = [p[0] / half[0] - 1.0, p[1] / half[1] - 1.0];
            if p[0].abs() > most[0] || p[1].abs() > most[1] {
                return None;
            }
            let q = undone(to, p)?;
            Some([(q[0] + 1.0) * half[0], (q[1] + 1.0) * half[1]])
        });
    };
    for kind in 0..13 {
        for b in [0.5, -0.7] {
            run(&mut e, kind, false, b, [0.0; 2]);
        }
        run(&mut e, kind, true, 0.4, [0.0; 2]);
    }
    run(&mut e, 3, false, 0.0, [0.5, 0.0]);
    run(&mut e, 5, false, 0.6, [-0.4, 0.7]);
}

/// At half and quarter size the picture is bent in the same places, and a new effect that is
/// set to nothing leaves it alone.
#[test]
fn a_preview_is_bent_as_the_whole_is() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let some: [(&str, Vec<(&str, Value)>); 7] = [
        (
            "bulge",
            vec![("horizontal", n(30.0)), ("vertical", n(20.0))],
        ),
        ("twirl", vec![("radius", n(40.0)), ("angle", n(60.0))]),
        (
            "ripple",
            vec![("radius", n(60.0)), ("width", n(40.0)), ("height", n(4.0))],
        ),
        ("wave", vec![("width", n(50.0)), ("height", n(5.0))]),
        (
            "turbulent_displace",
            vec![("amount", n(8.0)), ("size", n(50.0))],
        ),
        ("lens_distortion", vec![("field_of_view", n(70.0))]),
        ("bend", vec![("bend", n(30.0))]),
    ];
    for (kind, own) in &some {
        let (b, c, _) = scene(&[(kind, own)]);
        let (w, whole) = see(&mut e, &b, c, 1);
        let (hw, half) = see(&mut e, &b, c, 2);
        let (mut worst, mut seen) = (0.0f64, 0);
        for y in (Y / 2 + 4)..((Y + H) / 2 - 4) {
            for x in (X / 2 + 4)..((X + W) / 2 - 4) {
                let (a, _) = came(&half, hw, x, y);
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
                let all = four.map(|(i, j)| came(&whole, w, 2 * x + i, 2 * y + j).0);
                let b = [0, 1].map(|i| all.iter().map(|p| p[i]).sum::<f64>() / 4.0);
                worst = worst.max((a[0] - b[0]).hypot(a[1] - b[1]));
                seen += 1;
            }
        }
        println!("{kind}: {seen} pixels, worst {worst:.3}");
        assert!(worst < 0.4, "{kind}: {worst}");
    }
    let (b, c, _) = scene(&[]);
    let (_, plain) = see(&mut e, &b, c, 1);
    for (kind, id) in [
        ("bulge", "amount"),
        ("twirl", "angle"),
        ("spherize", "amount"),
        ("ripple", "height"),
        ("wave", "height"),
        ("polar", "amount"),
        ("magnify", "opacity"),
        ("turbulent_displace", "amount"),
        ("lens_distortion", "field_of_view"),
        ("bend", "bend"),
    ] {
        let (b, c, _) = scene(&[(kind, &[(id, n(0.0))])]);
        assert_eq!(see(&mut e, &b, c, 1).1, plain, "{kind}");
    }
    let (b, c, _) = scene(&[("corner_pin", &[])]);
    assert_eq!(see(&mut e, &b, c, 1).1, plain, "a new corner pin");
}

/// A mesh pulled about, over the layer.
fn pulled(across: u32, down: u32, far: f64) -> Mesh {
    let mut m = Mesh::even(across, down, [f64::from(W), f64::from(H)]);
    for (n, node) in m.nodes.iter_mut().enumerate() {
        let k = n as f64;
        node.at[0] += far * (k * 1.7).sin();
        node.at[1] += far * (k * 2.3).cos();
        let (sin, cos) = (0.5 * (k * 0.9).sin()).sin_cos();
        for h in [
            &mut node.left,
            &mut node.right,
            &mut node.up,
            &mut node.down,
        ] {
            *h = [h[0] * cos - h[1] * sin, h[0] * sin + h[1] * cos];
        }
    }
    m
}

/// Where a place of the frame comes from, found by going over the whole mesh. Nowhere if the mesh
/// does not have it. A little around the layer it goes on.
fn on_mesh(m: &Mesh) -> impl Fn(P) -> Option<P> + use<> {
    let m = m.clone();
    let cells = [f64::from(m.across), f64::from(m.down)];
    let n = 24;
    let part = move |i: i32, k: usize| cells[k] * (f64::from(i) * 1.2 / f64::from(n) - 0.1);
    let all = (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j)));
    let known: Vec<(P, P)> = all
        .map(|(i, j)| [part(i, 0), part(j, 1)])
        .map(|on| (on, m.place(on).0))
        .collect();
    move |p| {
        // The nearest of many places, then steps to where it is exactly.
        let far = |at: P| (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2);
        let near = known.iter().min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        let mut on = near?.0;
        for _ in 0..12 {
            let (at, [x, y]) = m.place(on);
            if far(at) < 1e-18 {
                return Some([
                    on[0] / cells[0] * f64::from(W),
                    on[1] / cells[1] * f64::from(H),
                ]);
            }
            let d = [p[0] - at[0], p[1] - at[1]];
            let whole = x[0] * y[1] - x[1] * y[0];
            on = [
                on[0] + (d[0] * y[1] - d[1] * y[0]) / whole,
                on[1] + (x[0] * d[1] - x[1] * d[0]) / whole,
            ];
        }
        None
    }
}

#[test]
fn a_mesh_takes_every_pixel_where_its_surface_goes() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (across, down, far) in [(1, 1, 9.0), (4, 3, 4.0), (9, 7, 1.5)] {
        let m = pulled(across, down, far);
        let own = [("mesh", Value::Mesh(m.clone()))];
        let whole = on_mesh(&m);
        // Where the picture gets smaller a pixel looks at a few places. Of those beyond the line to
        // the next cell it knows the way there, but not how that cell is bent.
        let inside = |p: P| {
            let at = whole(p)?;
            let cells = [f64::from(across), f64::from(down)];
            let on = [
                at[0] / f64::from(W) * cells[0],
                at[1] / f64::from(H) * cells[1],
            ];
            let [x, y] = m.place(on).1;
            let size = (x[0] * y[1] - x[1] * y[0]).abs();
            // How much of a cell the pixels beside this one are away.
            let far = [
                (y[0].abs() + y[1].abs()) / size,
                (x[0].abs() + x[1].abs()) / size,
            ];
            let beside = (0..2).any(|k| {
                let line = on[k].round();
                line > 0.0 && line < cells[k] && (on[k] - line).abs() < far[k]
            });
            Some(if beside { UNSURE } else { at })
        };
        check(&mut e, &[("mesh_warp", &own)], 0.002, inside);
        check(&mut e, &[("mesh_warp", &own)], 0.03, &whole);
    }
    // Moved as a whole, also a part of a pixel, and turned around its corner.
    let even = Mesh::even(3, 2, [f64::from(W), f64::from(H)]);
    let (sin, cos) = 0.3f64.sin_cos();
    for map in [
        [1.0, 0.0, 10.25, 0.0, 1.0, -7.5],
        [cos, -sin, 12.0, sin, cos, -4.0],
        [0.3, 0.0, 20.0, 0.0, 0.4, 10.0],
    ] {
        let m = even.mapped(map);
        let own = [("mesh", Value::Mesh(m.clone()))];
        let whole = map[0] * map[4] - map[1] * map[3];
        check(&mut e, &[("mesh_warp", &own)], 0.004, |[x, y]| {
            let (x, y) = (x - map[2], y - map[5]);
            Some([
                (x * map[4] - y * map[1]) / whole,
                (y * map[0] - x * map[3]) / whole,
            ])
        });
    }
}

#[test]
fn twelve_points_bend_the_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = (f64::from(W), f64::from(H));
    let own = [
        ("upper_left", Value::Vec2([-6.0, 5.0])),
        ("upper_edge_left", Value::Vec2([w / 3.0, -14.0])),
        ("upper_edge_right", Value::Vec2([w * 0.6, 12.0])),
        ("right_edge_upper", Value::Vec2([w + 9.0, h * 0.4])),
        ("lower_right", Value::Vec2([w - 5.0, h + 7.0])),
        ("lower_edge_left", Value::Vec2([w * 0.3, h - 8.0])),
        ("left_edge_lower", Value::Vec2([-11.0, h * 0.7])),
    ];
    let at = |id: &str, x: f64, y: f64| {
        let set = own.iter().find(|(n, _)| *n == id).map(|(_, v)| v);
        match set {
            Some(Value::Vec2(p)) => *p,
            _ => [w * x, h * y],
        }
    };
    let (a, b) = (1.0 / 3.0, 2.0 / 3.0);
    let corners = [
        at("upper_left", 0.0, 0.0),
        at("upper_right", 1.0, 0.0),
        at("lower_left", 0.0, 1.0),
        at("lower_right", 1.0, 1.0),
    ];
    let mut m = Mesh::even(1, 1, [w, h]);
    let way = |from: P, to: P| [to[0] - from[0], to[1] - from[1]];
    for (node, at) in m.nodes.iter_mut().zip(corners) {
        node.at = at;
    }
    m.nodes[0].right = way(corners[0], at("upper_edge_left", a, 0.0));
    m.nodes[1].left = way(corners[1], at("upper_edge_right", b, 0.0));
    m.nodes[1].down = way(corners[1], at("right_edge_upper", 1.0, a));
    m.nodes[3].up = way(corners[3], at("right_edge_lower", 1.0, b));
    m.nodes[3].left = way(corners[3], at("lower_edge_right", b, 1.0));
    m.nodes[2].right = way(corners[2], at("lower_edge_left", a, 1.0));
    m.nodes[2].up = way(corners[2], at("left_edge_lower", 0.0, b));
    m.nodes[0].down = way(corners[0], at("left_edge_upper", 0.0, a));
    check(&mut e, &[("bezier_warp", &own)], 0.002, on_mesh(&m));
}
