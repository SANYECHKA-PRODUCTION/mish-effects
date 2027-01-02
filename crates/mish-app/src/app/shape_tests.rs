// SPDX-License-Identifier: GPL-3.0-only
//! A mask that changes its shape with what it is around, in the window: it is followed, spoiled,
//! corrected by hand on one frame, and the correction is carried over. How the thing in the
//! picture changes is known: it is itself cut out by a mask with keyframes.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, solid, the_box, tr};
use super::tracker_tests::{FILM, MASK, SCENE, at, click, far, film, mask_path, run, settle};
use super::viewer_tests::gpu;
use crate::i18n::Lang;
use crate::panels::Panel;
use crate::properties::set_command;
use crate::tracker::One;
use crate::tracker::mask::{Change, path_at};
use crate::tracker::shape::{line, put};
use egui_kittest::kittest::Queryable;
use mish_core::drawing::Mask;
use mish_core::layer::props;
use mish_core::project::CompSettings;
use mish_core::property::Keyframe;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::value::BezierPath;
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Property, Time, Value};

/// Six points around a middle, each as far out as it is told, and smooth.
fn round(middle: [f64; 2], far: [f64; 6]) -> BezierPath {
    let place = |i: usize, r: f64| {
        let a = i as f64 / 6.0 * std::f64::consts::TAU;
        [middle[0] + r * a.cos(), middle[1] + r * a.sin()]
    };
    let vertices: Vec<[f64; 2]> = (0..6).map(|i| place(i, far[i])).collect();
    // Along the way from the one before to the next.
    let out = |i: usize| {
        let (a, b) = (vertices[(i + 5) % 6], vertices[(i + 1) % 6]);
        [(b[0] - a[0]) / 6.0, (b[1] - a[1]) / 6.0]
    };
    let out_tangents: Vec<[f64; 2]> = (0..6).map(out).collect();
    BezierPath {
        in_tangents: out_tangents.iter().map(|t| t.map(|v| -v)).collect(),
        out_tangents,
        closed: true,
        vertices,
        ..BezierPath::default()
    }
}

/// How the thing changes.
fn known() -> Property {
    let mut p = Property::new(Value::Path(round([0.0; 2], [1.0; 6])));
    for (f, middle, far) in [
        (0, [250.0, 170.0], [90.0, 80.0, 85.0, 90.0, 75.0, 80.0]),
        (25, [300.0, 185.0], [120.0, 70.0, 110.0, 75.0, 105.0, 70.0]),
        (49, [330.0, 160.0], [80.0, 105.0, 75.0, 110.0, 80.0, 100.0]),
    ] {
        p.set_key(Keyframe::linear(at(f), Value::Path(round(middle, far)), 1));
    }
    p
}

/// A red thing that changes its shape before tiles of other colours, in a composition that is a
/// layer of the main one; a mask on that layer around the thing as it is at first.
fn bench() -> Bench {
    let mut b = Bench::new(vec![(BOX, the_box())]);
    run(
        &mut b,
        Command::AddComp {
            id: SCENE,
            name: "Scene".into(),
            parent: None,
            settings: CompSettings {
                width: 640,
                height: 360,
                duration: Time(2 * FLICKS_PER_SECOND),
                frame_rate: FrameRate::FPS_25,
                ..crate::dialogs::default_comp()
            },
        },
    );
    let mut add =
        |id: u64, size: [u32; 2], place: [f64; 2], c: [f32; 3], path: Option<Property>| {
            let mut l = solid("Tile", size, place);
            if let LayerKind::Solid { color, .. } = &mut l.kind {
                *color = [c[0].into(), c[1].into(), c[2].into(), 1.0];
            }
            let to = LayerRef {
                comp: SCENE,
                layer: Id(id),
            };
            run(
                &mut b,
                Command::AddLayer {
                    comp: SCENE,
                    id: Id(id),
                    index: 0,
                    layer: Box::new(l),
                },
            );
            if let Some(path) = path {
                let mask = Mask::new(Id(1), "Thing");
                let props = Mask::props(round([0.0; 2], [1.0; 6]));
                run(
                    &mut b,
                    Command::AddMask {
                        at: to,
                        index: 0,
                        mask,
                        props,
                    },
                );
                let name = Mask::prop(Id(1), props::PATH);
                run(
                    &mut b,
                    Command::SetProperty {
                        at: to,
                        path: name,
                        prop: path,
                    },
                );
            }
        };
    for i in 0..24 {
        let (x, y) = ((i % 6) as f32, (i / 6) as f32);
        let c = [
            0.1 + 0.05 * x,
            0.35 + 0.12 * y,
            0.75 - 0.1 * ((i * 7 % 5) as f32),
        ];
        let place = [f64::from(x) * 107.0 + 53.0, f64::from(y) * 90.0 + 45.0];
        add(100 + i, [107, 90], place, c, None);
    }
    add(
        90,
        [640, 360],
        [320.0, 180.0],
        [0.85, 0.15, 0.1],
        Some(known()),
    );

    let mut l = Layer::new("Film", LayerKind::Comp { item: SCENE }, Time::ZERO, at(50));
    l.props.get_mut(&tr(props::POSITION)).expect("there").value = Value::Vec3([40.0, 10.0, 0.0]);
    run(
        &mut b,
        Command::AddLayer {
            comp: COMP,
            id: FILM,
            index: 0,
            layer: Box::new(l),
        },
    );
    let first = path_at(&known(), at(0)).expect("a path");
    let (mask, props) = (Mask::new(MASK, "Thing"), Mask::props(first));
    run(
        &mut b,
        Command::AddMask {
            at: film(),
            index: 0,
            mask,
            props,
        },
    );
    b.h.state_mut().show_panel(Panel::Tracker, true);
    b.h.run_steps(4);
    b.measure();
    b.select(&[FILM]);
    b.go_to(0);
    click(&mut b, "Mask");
    b
}

/// The largest distance from the outline in a frame to the real one.
fn off(b: &Bench, f: i64) -> f64 {
    let real = line(&path_at(&known(), at(f)).expect("known"));
    let near = |p: &[f64; 2]| {
        let sides = real.iter().zip(real.iter().cycle().skip(1));
        let to = |(a, b): (&[f64; 2], &[f64; 2])| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let long = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long;
            let t = t.clamp(0.0, 1.0);
            far(*p, [a[0] + d[0] * t, a[1] + d[1] * t])
        };
        sides.map(to).fold(f64::INFINITY, f64::min)
    };
    let now = line(&path_at(&mask_path(b), at(f)).expect("a path"));
    now.iter().map(near).fold(0.0, f64::max)
}

fn worst(b: &Bench) -> f64 {
    let all: Vec<f64> = (0..50).map(|f| off(b, f)).collect();
    println!("{all:.2?}");
    all.into_iter().fold(0.0, f64::max)
}

/// The frames with a keyframe that was set by hand.
fn by_hand(b: &Bench) -> Vec<i64> {
    let p = mask_path(b);
    let hand = p.keys.iter().filter(|k| !k.found);
    hand.map(|k| FrameRate::FPS_25.time_to_frame(k.time))
        .collect()
}

#[test]
fn a_shape_is_followed_and_a_correction_is_carried_over() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let before = mask_path(&b);
    let list = egui::accesskit::Role::ComboBox;
    b.h.get_by_role_and_label(list, "What changes").click();
    b.h.run_steps(3);
    click(&mut b, "The shape itself");
    assert!(
        b.h.query_by_label_contains("goes along with the edge")
            .is_some()
    );
    click(&mut b, "Track forward");
    settle(&mut b);
    assert_eq!(b.h.state().trackers.ended(film(), One::Mask(MASK)), None);
    assert_eq!(mask_path(&b).keys.len(), 50);
    assert_eq!(by_hand(&b), [0]);
    let e = worst(&b);
    println!("followed: {e:.2} px");
    assert!(e < 2.0, "{e}");
    let followed = mask_path(&b);

    // It went wrong on the way, and is made right by hand in one frame of these.
    let mut wrong = followed.clone();
    for f in 10..50 {
        let mut p = path_at(&followed, at(f)).expect("a path");
        for v in &mut p.vertices {
            v[0] += 9.0;
        }
        put(&mut wrong, at(f), p, Time(1));
    }
    let name = Mask::prop(MASK, props::PATH);
    let set = |prop| Command::SetProperty {
        at: film(),
        path: name.clone(),
        prop,
    };
    run(&mut b, set(wrong.clone()));
    assert!(worst(&b) > 6.0);
    b.go_to(30);
    let right = Value::Path(path_at(&known(), at(30)).expect("known"));
    run(
        &mut b,
        set_command(film(), &name, &wrong, at(30), right.clone()),
    );
    assert_eq!(by_hand(&b), [0, 30]);
    let corrected = mask_path(&b);
    click(&mut b, "Carry the correction over");
    settle(&mut b);
    let e = worst(&b);
    println!("corrected: {e:.2} px");
    assert!(e < 2.0, "{e}");
    let now = mask_path(&b);
    assert_eq!(by_hand(&b), [0, 30]);
    assert_eq!((now.keys.len(), &now.keys[30].value), (50, &right));
    assert_eq!(now.keys[0], corrected.keys[0]);

    // One step each.
    b.undo();
    assert_eq!(mask_path(&b), corrected);
    b.undo();
    b.undo();
    assert_eq!(mask_path(&b), followed);
    b.undo();
    assert_eq!(mask_path(&b), before);
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_a_shape() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    let mut b = bench();
    b.h.state_mut().trackers.way.change = Change::Shape;
    let st = b.h.state_mut().timelines.entry(COMP).or_default();
    st.expanded.insert(FILM);
    click(&mut b, "Track forward");
    settle(&mut b);
    // One of them set by hand, as it is.
    let name = Mask::prop(MASK, props::PATH);
    let p = mask_path(&b);
    let v = Value::Path(path_at(&p, at(25)).expect("a path"));
    run(&mut b, set_command(film(), &name, &p, at(25), v));
    for (lang, short) in [(Lang::En, "en"), (Lang::Ru, "ru")] {
        crate::i18n::set_lang(lang);
        for f in [12, 25, 40] {
            b.go_to(f);
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(20));
                b.h.step();
            }
            let img = b.h.render().expect("a picture");
            let file = dir.join(format!("shape-{short}-{f}.png"));
            img.save(file).expect("written");
        }
    }
    crate::i18n::set_lang(Lang::En);
}
