// SPDX-License-Identifier: GPL-3.0-only
//! Strokes of paint, against the same worked out here.

mod common;

use common::{B, S, at, render_with};
use mish_core::effect::Effect;
use mish_core::layer::{Switch, props};
use mish_core::paint::{PAINT, Stroke, Tool};
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::value::BezierPath;
use mish_core::{Command, Id, Keyframe, LayerRef, Time, Value};
use mish_render::{CancelToken, Engine, NoMedia, RenderError, RenderSettings};

const W: u32 = 160;
const H: u32 = 120;
/// The colour of the layer, and how much of it is there.
const BELOW: [f64; 4] = [0.2, 0.4, 0.6, 0.5];
const PAINTED: [f64; 3] = [0.9, 0.3, 0.1];

/// Places in the menu of the effect.
const OVER: u32 = 0;
const INSIDE: u32 = 1;
const ALONE: u32 = 2;

type Own<'a> = &'a [(&'a str, f64)];

/// A layer with an effect that paints.
struct Scene {
    b: B,
    comp: Id,
    at: LayerRef,
    effect: Id,
}

fn paints(b: &mut B, at: LayerRef, blend: u32) -> Id {
    let id = b.p().peek_id();
    let mut props = PropGroup::default();
    props.insert(&["blend".to_owned()], Property::new(Value::Enum(blend)));
    b.ap(Command::AddEffect {
        at,
        index: 0,
        effect: Effect::new(id, PAINT),
        props,
    });
    id
}

impl Scene {
    /// The layer is as large as its composition.
    fn new(blend: u32) -> Scene {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let comp = b.comp(W, H, [0.0; 3]);
        let at = b.solid(comp, BELOW, W, H, [0.0; 2]);
        let effect = paints(&mut b, at, blend);
        Scene {
            b,
            comp,
            at,
            effect,
        }
    }

    /// Another stroke, over the others.
    fn stroke(&mut self, tool: Tool, path: BezierPath, own: Own<'_>) -> Id {
        let id = self.b.p().peek_id();
        let mut all = Stroke::props(tool, path);
        let [r, g, b] = PAINTED;
        if tool == Tool::Brush {
            let color = Property::new(Value::Color([r, g, b, 1.0]));
            all.insert(&[props::COLOR.to_owned()], color);
        }
        for (name, v) in own {
            all.insert(&[(*name).to_owned()], Property::new(Value::Scalar(*v)));
        }
        self.b.ap(Command::AddStroke {
            at: self.at,
            effect: self.effect,
            index: 0,
            stroke: Stroke::new(id, tool),
            props: all,
        });
        id
    }

    fn see(&self, e: &mut Engine, frame: i64) -> (u32, Vec<f32>) {
        let s = RenderSettings {
            transparent: true,
            ..RenderSettings::default()
        };
        render_with(e, self.b.p(), self.comp, frame, &s)
    }

    fn pixel(&self, e: &mut Engine, x: u32, y: u32) -> [f64; 4] {
        let (w, px) = self.see(e, 0);
        at(&px, w, x, y).map(f64::from)
    }
}

/// A line whose places go evenly from vertex to vertex.
fn line(points: &[[f64; 2]], pressure: &[f64]) -> BezierPath {
    let third = |a: [f64; 2], b: [f64; 2]| [(b[0] - a[0]) / 3.0, (b[1] - a[1]) / 3.0];
    let n = points.len();
    let toward = |i: usize, j: usize| third(points[i], points[j.min(n - 1)]);
    BezierPath {
        vertices: points.to_vec(),
        in_tangents: (0..n).map(|i| toward(i, i.saturating_sub(1))).collect(),
        out_tangents: (0..n).map(|i| toward(i, i + 1)).collect(),
        pressure: pressure.to_vec(),
        ..BezierPath::default()
    }
}

/// Two curves, with a hand that lets go in the middle and presses again.
fn curve() -> BezierPath {
    BezierPath {
        vertices: vec![[20.3, 30.1], [90.2, 60.7], [140.4, 95.3]],
        in_tangents: vec![[0.0; 2], [-30.0, 25.0], [-5.0, -50.0]],
        out_tangents: vec![[40.0, -45.0], [30.0, -25.0], [0.0; 2]],
        pressure: vec![1.0, 0.2, 0.8],
        ..BezierPath::default()
    }
}

/// Places on a path close to each other, with the pressure there.
fn places(p: &BezierPath) -> Vec<([f64; 2], f64)> {
    const N: usize = 300;
    let mut out = Vec::new();
    for i in 1..p.vertices.len() {
        let (a, d) = (p.vertices[i - 1], p.vertices[i]);
        let (b, c) = (p.out_tangents[i - 1], p.in_tangents[i]);
        for k in 0..=N {
            let t = k as f64 / N as f64;
            let u = 1.0 - t;
            let at = [0, 1].map(|k| {
                u * u * u * a[k]
                    + 3.0 * u * u * t * (a[k] + b[k])
                    + 3.0 * u * t * t * (d[k] + c[k])
                    + t * t * t * d[k]
            });
            let pressed = p.pressure[i - 1] + (p.pressure[i] - p.pressure[i - 1]) * t;
            out.push((at, pressed));
        }
    }
    out
}

#[track_caller]
fn near(got: [f64; 4], want: [f64; 4], what: &str) {
    let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3);
    assert!(same, "{what}: {got:?}, not {want:?}");
}

#[test]
fn a_stroke_covers_what_is_near_its_line_as_wide_as_it_was_pressed() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let path = curve();
    let all = places(&path);
    for width in [26.0, 5.0] {
        let mut s = Scene::new(ALONE);
        let own = [(props::STROKE_WIDTH, width), (props::SOFTNESS, 0.0)];
        s.stroke(Tool::Brush, path.clone(), &own);
        let (w, px) = s.see(&mut e, 0);
        // How far a place is from the edge, which is where the last of the circles ends.
        let beyond = |x: f64, y: f64| {
            let far = |(p, r): &([f64; 2], f64)| (x - p[0]).hypot(y - p[1]) - r * width / 2.0;
            all.iter().map(far).fold(f64::INFINITY, f64::min)
        };
        let (mut worst, mut count) = (0.0f64, 0);
        for (x, y) in (0..H).flat_map(|y| (0..W).map(move |x| (x, y))) {
            let middle = beyond(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let want = if middle.abs() > 1.0 {
                f64::from(u8::from(middle < 0.0))
            } else {
                count += 1;
                let sub = |v: u32| (f64::from(v) + 0.5) / 8.0;
                let is_in = |i: &u32| {
                    let (x, y) = (f64::from(x) + sub(i % 8), f64::from(y) + sub(i / 8));
                    beyond(x, y) < 0.0
                };
                f64::from((0..64).filter(is_in).count() as u32) / 64.0
            };
            let got = f64::from(at(&px, w, x, y)[3]);
            let off = (got - want).abs();
            assert!(off < 0.12, "{width}, {x} {y}: {got}, not {want}");
            worst = worst.max(off);
        }
        println!("{width}: worst {worst:.4} of {count} pixels at the edge");
        assert!(count > 100);
    }
}

#[test]
fn a_soft_brush_fades_towards_its_edge() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut s = Scene::new(ALONE);
    let own = [(props::STROKE_WIDTH, 60.0), (props::SOFTNESS, 50.0)];
    let level = line(&[[-50.0, 60.0], [210.0, 60.0]], &[1.0; 2]);
    s.stroke(Tool::Brush, level, &own);
    let (w, px) = s.see(&mut e, 0);
    for y in 0..H {
        let far = (f64::from(y) + 0.5 - 60.0).abs();
        // Full until half of the radius, and from there smoothly to nothing.
        let t = ((30.0 - far) / 15.0).clamp(0.0, 1.0);
        let want = t * t * (3.0 - 2.0 * t);
        let got = f64::from(at(&px, w, 80, y)[3]);
        assert!((got - want).abs() < 0.01, "{far}: {got}, not {want}");
    }
}

/// A stroke that goes over itself is not stronger there, but another one over it is.
#[test]
fn a_stroke_is_as_strong_where_it_crosses_itself() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let own = [
        (props::STROKE_WIDTH, 20.0),
        (props::SOFTNESS, 0.0),
        (props::OPACITY, 50.0),
    ];
    let cross = [
        [20.0, 60.0],
        [140.0, 60.0],
        [140.0, 20.0],
        [80.0, 20.0],
        [80.0, 110.0],
    ];
    let mut s = Scene::new(ALONE);
    s.stroke(Tool::Brush, line(&cross, &[1.0; 5]), &own);
    let mut strong = |s: &Scene, x: u32, want: f64| {
        let got = s.pixel(&mut e, x, 60)[3];
        assert!((got - want).abs() < 1e-3, "{x}: {got}, not {want}");
    };
    strong(&s, 80, 0.5);
    strong(&s, 40, 0.5);
    s.stroke(Tool::Brush, line(&cross[..2], &[1.0; 2]), &own);
    strong(&s, 80, 0.75);
}

/// What one sees over the layer, only where that is, and without it, with each tool.
#[test]
fn paint_goes_with_the_layer_as_it_is_told() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let [r, g, b, a] = BELOW;
    let below = [r * a, g * a, b * a, a];
    let paint = [PAINTED[0], PAINTED[1], PAINTED[2], 1.0];
    let over = |was: [f64; 4], by: f64| [0, 1, 2, 3].map(|i| was[i] * (1.0 - by) + paint[i] * by);
    let less = |was: [f64; 4], by: f64| was.map(|v| v * (1.0 - by));
    let inside = |was: [f64; 4], by: f64| {
        let own = |i: usize| was[i] * (1.0 - by) + paint[i] * was[3] * by;
        [own(0), own(1), own(2), was[3]]
    };
    let level = line(&[[20.0, 60.0], [140.0, 60.0]], &[1.0; 2]);
    for (blend, want) in [
        (OVER, over(less(over(below, 0.8), 0.6), 0.3)),
        (INSIDE, inside(less(inside(below, 0.8), 0.6), 0.3)),
        (ALONE, over(less(over([0.0; 4], 0.8), 0.6), 0.3)),
    ] {
        let mut s = Scene::new(blend);
        for (tool, strong) in [
            (Tool::Brush, 80.0),
            (Tool::Eraser, 60.0),
            (Tool::Brush, 30.0),
        ] {
            let own = [
                (props::STROKE_WIDTH, 30.0),
                (props::SOFTNESS, 0.0),
                (props::OPACITY, strong),
            ];
            s.stroke(tool, level.clone(), &own);
        }
        near(s.pixel(&mut e, 80, 60), want, &format!("painted, {blend}"));
        // Where nobody painted there is the layer, or nothing.
        let plain = if blend == ALONE { [0.0; 4] } else { below };
        near(s.pixel(&mut e, 80, 100), plain, &format!("beside, {blend}"));
    }
}

#[test]
fn a_stroke_is_drawn_from_its_start_to_its_end() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // By the length of the line, whatever its vertices are.
    let uneven = line(&[[20.0, 60.0], [30.0, 60.0], [120.0, 60.0]], &[1.0; 3]);
    for [from, to] in [[0.0, 50.0], [50.0, 25.0], [75.0, 100.0]] {
        let mut s = Scene::new(ALONE);
        let own = [
            (props::STROKE_WIDTH, 10.0),
            (props::SOFTNESS, 0.0),
            (props::TRIM_START, from),
            (props::TRIM_END, to),
        ];
        s.stroke(Tool::Brush, uneven.clone(), &own);
        let (w, px) = s.see(&mut e, 0);
        let ends = [f64::min(from, to), f64::max(from, to)].map(|p| 20.0 + p);
        for x in 0..W {
            let there = f64::from(x) + 0.5;
            // Both ends are round.
            let is_in = there > ends[0] - 4.0 && there < ends[1] + 4.0;
            let is_out = there < ends[0] - 6.0 || there > ends[1] + 6.0;
            let got = at(&px, w, x, 60)[3];
            assert!(!is_in || got > 0.9, "{from} {to}, {x}: {got}");
            assert!(!is_out || got == 0.0, "{from} {to}, {x}: {got}");
        }
    }
    // Nothing of it is nothing, and a click is a dab.
    let mut s = Scene::new(ALONE);
    let none = [(props::TRIM_START, 40.0), (props::TRIM_END, 40.0)];
    s.stroke(Tool::Brush, uneven, &none);
    let (_, px) = s.see(&mut e, 0);
    assert!(px.iter().all(|v| *v == 0.0));
    let own = [(props::STROKE_WIDTH, 20.0), (props::SOFTNESS, 0.0)];
    s.stroke(Tool::Brush, line(&[[50.0, 40.0]], &[0.5]), &own);
    let (_, px) = s.see(&mut e, 0);
    let whole: f64 = px.chunks(4).map(|p| f64::from(p[3])).sum();
    assert!(
        (whole - 25.0 * std::f64::consts::PI).abs() < 1.0,
        "{whole} pixels"
    );
}

#[test]
fn a_stroke_goes_from_one_keyframe_to_the_other() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut s = Scene::new(ALONE);
    let own = [(props::STROKE_WIDTH, 12.0), (props::SOFTNESS, 0.0)];
    let high = line(&[[20.0, 20.0], [140.0, 20.0]], &[1.0; 2]);
    let low = line(&[[20.0, 100.0], [35.0, 100.0], [140.0, 100.0]], &[1.0; 3]);
    let id = s.stroke(Tool::Brush, high.clone(), &own);
    for (t, path) in [(0, high), (S, low)] {
        s.b.ap(Command::SetKey {
            at: s.at,
            path: Stroke::prop(s.effect, id, props::PATH),
            key: Keyframe::linear(Time(t), Value::Path(path), 1),
        });
    }
    for (frame, y) in [(0, 20), (15, 60), (30, 100)] {
        let (w, px) = s.see(&mut e, frame);
        for row in [20, 60, 100] {
            let got = at(&px, w, 80, row)[3];
            let want = if row == y { 1.0 } else { 0.0 };
            assert!((got - want).abs() < 1e-3, "{frame} {row}: {got}");
        }
    }
}

/// Smaller previews show the same, parts of a frame have no seams, and a layer that is turned or is
/// not as large as the paint on it keeps all of that.
#[test]
fn paint_is_the_same_in_every_part_and_at_every_size() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let comp = b.comp(300, 200, [0.1, 0.2, 0.3]);
    let layer = b.solid(comp, [0.0, 1.0, 0.0, 1.0], 90, 60, [100.0, 70.0]);
    b.set(layer, props::ROTATION_Z, Value::Scalar(30.0));
    let effect = paints(&mut b, layer, OVER);
    let mut s = Scene {
        b,
        comp,
        at: layer,
        effect,
    };
    // Far beside the layer, too.
    let long = [[-80.0, 20.0], [150.0, 30.0], [60.0, 90.0]];
    let own = [(props::STROKE_WIDTH, 24.0), (props::SOFTNESS, 60.0)];
    s.stroke(Tool::Brush, line(&long, &[1.0, 0.3, 1.0]), &own);
    let down = line(&[[10.0, 0.0], [10.0, 80.0]], &[1.0; 2]);
    s.stroke(Tool::Eraser, down, &own);
    let settings = |region, downsample| RenderSettings {
        region,
        downsample,
        ..RenderSettings::default()
    };
    let (_, full) = render_with(&mut e, s.b.p(), comp, 0, &settings(None, 1));
    // (-60, 20) of the layer, turned around its corner.
    let beside = at(&full, 300, 38, 57);
    assert!(beside[0] > 0.7 && beside[1] < 0.5, "{beside:?}");
    for n in [1, 2, 4] {
        let (w, whole) = render_with(&mut e, s.b.p(), comp, 0, &settings(None, n));
        for region in [[100, 60, 80, 80], [0, 0, 52, 200], [220, 128, 80, 72]] {
            let part = settings(Some(region), n);
            let (pw, px) = render_with(&mut e, s.b.p(), comp, 0, &part);
            let [x0, y0, _, h] = mish_render::region_pixels([300, 200], Some(region), n);
            for (x, y) in (0..h).flat_map(|y| (0..pw).map(move |x| (x, y))) {
                let (a, b) = (at(&px, pw, x, y), at(&whole, w, x0 + x, y0 + y));
                assert!(common::close(a, b, 1e-3), "{region:?} at 1/{n}, {x} {y}");
            }
        }
        // Each pixel is the mean of those it stands for, but at edges.
        let (mut off, mut count) = (0.0, 0.0);
        for (x, y) in (0..200 / n).flat_map(|y| (0..300 / n).map(move |x| (x, y))) {
            for i in 0..4usize {
                let all = (0..n * n).map(|k| at(&full, 300, x * n + k % n, y * n + k / n)[i]);
                let mean = all.sum::<f32>() / (n * n) as f32;
                off += f64::from((at(&whole, w, x, y)[i] - mean).abs());
                count += 1.0;
            }
        }
        assert!(off / count < 0.004, "1/{n}: {}", off / count);
    }
}

#[test]
fn an_adjustment_layer_paints_over_what_is_below() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut s = Scene::new(OVER);
    let over = s.b.solid(s.comp, [1.0; 4], W, H, [0.0; 2]);
    s.b.ap(Command::SetSwitch {
        at: over,
        switch: Switch::Adjustment,
        on: true,
    });
    s.at = over;
    s.effect = paints(&mut s.b, over, OVER);
    let own = [(props::STROKE_WIDTH, 20.0), (props::SOFTNESS, 0.0)];
    let across = |y: f64| line(&[[0.0, y], [160.0, y]], &[1.0; 2]);
    s.stroke(Tool::Brush, across(30.0), &own);
    s.stroke(Tool::Eraser, across(90.0), &own);
    let [r, g, b, a] = BELOW;
    let paint = [PAINTED[0], PAINTED[1], PAINTED[2], 1.0];
    for (y, want) in [(30, paint), (60, [r * a, g * a, b * a, a]), (90, [0.0; 4])] {
        near(s.pixel(&mut e, 80, y), want, &format!("row {y}"));
    }
}

/// With nothing to see of its strokes the layer is as it was, and nothing is run for it.
#[test]
fn an_effect_without_strokes_costs_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut s = Scene::new(OVER);
    let id = s.stroke(Tool::Brush, line(&[[1.0, 1.0]], &[1.0]), &[]);
    let hidden = Stroke {
        visible: false,
        ..Stroke::new(id, Tool::Brush)
    };
    s.b.ap(Command::SetStroke {
        at: s.at,
        effect: s.effect,
        stroke: hidden,
    });
    let before = e.stats.effect_passes;
    let [r, g, b, a] = BELOW;
    near(s.pixel(&mut e, 1, 1), [r * a, g * a, b * a, a], "hidden");
    assert_eq!(e.stats.effect_passes, before);
}

/// Hundreds of strokes go to the graphics card in portions, and are given up in the middle when
/// nobody wants them any more.
#[test]
fn many_strokes_are_handed_over_in_portions() {
    if common::engine().is_none() {
        return;
    }
    let mut s = Scene::new(OVER);
    for i in 0..400 {
        let y = f64::from(i % 100) + 5.0;
        let own = [(props::STROKE_WIDTH, 6.0), (props::OPACITY, 20.0)];
        s.stroke(Tool::Brush, line(&[[10.0, y], [20.0, y]], &[1.0; 2]), &own);
    }
    let gpu = mish_gpu::Gpu::new_headless(mish_gpu::AdapterChoice::Auto).expect("gpu");
    let (tx, commands) = std::sync::mpsc::channel();
    let cancel = CancelToken::new();
    let other = cancel.clone();
    // Nobody wants the picture any more when the first portion comes.
    let gpu = gpu.submit_through(move |c| {
        other.cancel();
        tx.send(c).expect("sent");
    });
    let mut stopped = Engine::with_gpu(
        gpu,
        Box::new(|| Err(mish_gpu::GpuError::Lost)),
        std::sync::Arc::new(mish_color::Ocio::new()),
    );
    let settings = RenderSettings::default();
    let got = stopped.render(s.b.p(), s.comp, Time::ZERO, &settings, &NoMedia, &cancel);
    assert!(matches!(got, Err(RenderError::Cancelled)));
    // That one, and what had been recorded since.
    assert!(commands.try_iter().count() <= 2);
    let mut e = common::engine().expect("as before");
    let (w, whole) = s.see(&mut e, 0);
    assert!(e.stats.portions >= 10, "{}", e.stats.portions);
    let strong = at(&whole, w, 15, 50)[0];
    assert!(strong > 0.85, "{strong}: two dozen over each other");
}

/// Run with `cargo test --release -p mish-render --test paint time_of -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn time_of_strokes_in_4k() {
    let mut e = common::engine().expect("a graphics card");
    e.set_cache_budget(0);
    for (count, width) in [
        (1, 60.0),
        (20, 60.0),
        (100, 60.0),
        (100, 400.0),
        (500, 30.0),
    ] {
        let mut b = B::new();
        let comp = b.comp(3840, 2160, [0.0; 3]);
        let at = b.solid(comp, [0.3, 0.5, 0.7, 1.0], 3840, 2160, [0.0; 2]);
        let effect = paints(&mut b, at, OVER);
        let mut s = Scene {
            b,
            comp,
            at,
            effect,
        };
        let mut rng = common::Rng(7);
        for _ in 0..count {
            let from = [rng.unit() * 3000.0, rng.unit() * 1600.0];
            let mut next = || from.map(|v| v + (rng.unit() - 0.3) * 400.0);
            let way = [from, next(), next()];
            let own = [(props::STROKE_WIDTH, width)];
            s.stroke(Tool::Brush, line(&way, &[1.0, 0.5, 1.0]), &own);
        }
        let mut times = Vec::new();
        for _ in 0..30 {
            let (set, go) = (RenderSettings::default(), CancelToken::new());
            let begun = std::time::Instant::now();
            e.render(s.b.p(), comp, Time::ZERO, &set, &NoMedia, &go)
                .expect("render");
            let wait = wgpu::PollType::wait_indefinitely();
            e.gpu().device.poll(wait).expect("done");
            times.push(begun.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let (middle, worst) = (times[15], times[29]);
        println!("{count} strokes {width} wide: {middle:.1} ms, worst {worst:.1}");
    }
}
