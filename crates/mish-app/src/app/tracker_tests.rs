// SPDX-License-Identifier: GPL-3.0-only
//! Points followed in the window: a tracker is added, its box is put on a detail, it is
//! followed, and a layer goes along. The picture is a composition whose movement is known.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, solid, the_box, tr};
use super::viewer_tests::gpu;
use crate::panels::Panel;
use crate::tracker::{End, One};
use egui::Modifiers;
use egui_kittest::kittest::Queryable;
use mish_anim::transform::{apply, world_matrix};
use mish_core::drawing::Mask;
use mish_core::layer::props;
use mish_core::project::CompSettings;
use mish_core::property::Keyframe;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::track::Tracker;
use mish_core::value::BezierPath;
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Property, Time, Value};
use mish_track::Lost;
use std::time::{Duration, Instant};

pub(super) const SCENE: Id = Id(20);
pub(super) const FILM: Id = Id(30);
const MOVER: Id = Id(21);
/// Two corners in the scene, from the null that everything in it hangs on.
const SPOTS: [[f64; 2]; 2] = [[-90.0, -30.0], [80.0, 20.0]];

pub(super) fn at(f: i64) -> Time {
    FrameRate::FPS_25.frame_to_time(f)
}

/// Coloured tiles that go, turn and grow, in a composition of its own; below the box in the
/// main one, smaller and turned there.
fn bench() -> Bench {
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let s = b.h.state_mut().session.as_mut().expect("session");
    let mut run = |c: Command| assert!(s.apply_in(c, None), "refused");
    run(Command::AddComp {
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
    });
    let mut mover = Layer::new("Mover", LayerKind::Null, Time::ZERO, at(50));
    let mut key = |name: &str, keys: &[(i64, Value)]| {
        let p = mover.props.get_mut(&tr(name)).expect("there");
        for (f, v) in keys {
            let dims = p.temporal_dims();
            p.set_key(Keyframe::linear(at(*f), v.clone(), dims));
        }
    };
    let place = |x, y| Value::Vec3([x, y, 0.0]);
    key(
        props::POSITION,
        &[
            (0, place(280.0, 170.0)),
            (25, place(381.0, 206.0)),
            (49, place(300.0, 140.0)),
        ],
    );
    key(
        props::ROTATION_Z,
        &[(0, Value::Scalar(0.0)), (49, Value::Scalar(38.0))],
    );
    let size = |v| Value::Vec3([v, v, 100.0]);
    key(props::SCALE, &[(0, size(100.0)), (49, size(125.0))]);
    run(Command::AddLayer {
        comp: SCENE,
        id: MOVER,
        index: 0,
        layer: Box::new(mover),
    });
    // Tiles meet at the spots, in colours that differ.
    let mut id = 40;
    for (n, spot) in SPOTS.iter().enumerate() {
        for (i, [x, y]) in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .iter()
            .enumerate()
        {
            let mut l = solid("Tile", [40, 40], [spot[0] + x * 20.0, spot[1] + y * 20.0]);
            let c = [
                [0.9, 0.2, 0.1],
                [0.1, 0.5, 0.9],
                [0.9, 0.8, 0.2],
                [0.2, 0.7, 0.3],
            ];
            let c = c[(i + n) % 4];
            if let LayerKind::Solid { color, .. } = &mut l.kind {
                *color = [c[0], c[1], c[2], 1.0];
            }
            l.parent = Some(MOVER);
            run(Command::AddLayer {
                comp: SCENE,
                id: Id(id),
                index: 0,
                layer: Box::new(l),
            });
            id += 1;
        }
    }
    let mut film = Layer::new("Film", LayerKind::Comp { item: SCENE }, Time::ZERO, at(50));
    for (name, v) in [
        (props::POSITION, place(60.0, 20.0)),
        (props::SCALE, size(80.0)),
        (props::ROTATION_Z, Value::Scalar(4.0)),
    ] {
        film.props.get_mut(&tr(name)).expect("there").value = v;
    }
    run(Command::AddLayer {
        comp: COMP,
        id: FILM,
        index: 1,
        layer: Box::new(film),
    });
    // Away from the tiles.
    let position = Property::spatial(place(120.0, 300.0));
    b.h.state_mut().show_panel(Panel::Tracker, true);
    b.h.run_steps(4);
    b.measure();
    let s = b.h.state_mut().session.as_mut().expect("session");
    let set = Command::SetProperty {
        at: LayerRef {
            comp: COMP,
            layer: BOX,
        },
        path: tr(props::POSITION),
        prop: position,
    };
    assert!(s.apply_in(set, None));
    b.select(&[FILM]);
    b
}

pub(super) fn click(b: &mut Bench, label: &str) {
    // The panel is longer than the window is high.
    b.h.get_by_label(label).scroll_to_me();
    b.h.run_steps(3);
    b.h.get_by_label(label).click();
    b.h.run_steps(3);
}

pub(super) fn settle(b: &mut Bench) {
    // Without a graphics card a frame can take seconds. It must only not stand still.
    let mut last = (b.h.state().trackers.progress(), Instant::now());
    while b.h.state().trackers.is_running() {
        let now = b.h.state().trackers.progress();
        if now != last.0 {
            last = (now, Instant::now());
        }
        let still = last.1.elapsed();
        assert!(
            still < Duration::from_secs(60),
            "it stands still at {now:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
        b.h.run_steps(1);
    }
    b.h.run_steps(2);
}

/// A point of a layer in its composition.
fn world(b: &Bench, comp: Id, layer: Id, p: [f64; 2], f: i64) -> [f64; 2] {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(comp).expect("comp");
    let q = apply(&world_matrix(c, layer, at(f)), [p[0], p[1], 0.0]);
    [q[0], q[1]]
}

/// Where a spot is on the film, and in the composition.
fn spot(b: &Bench, n: usize, f: i64) -> [[f64; 2]; 2] {
    let own = world(b, SCENE, MOVER, SPOTS[n], f);
    [own, world(b, COMP, FILM, own, f)]
}

fn trackers(b: &Bench) -> Vec<Tracker> {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers[&FILM].trackers.iter().cloned().collect()
}

pub(super) fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Drag a point of the tracker onto its spot in the current frame.
fn put(b: &mut Bench, n: usize, f: i64) {
    let from = b.at(&format!("Point {} of Track 1", n + 1));
    let to = spot(b, n, f)[1];
    let to = b.screen(to[0], to[1]);
    b.drag(from, to, Modifiers::NONE);
}

/// The largest error of a track, in pixels of the film, relative to where it was put: a hand is
/// not more exact than the screen.
fn worst(b: &Bench, n: usize, put_at: i64) -> f64 {
    let t = trackers(b).remove(0);
    let own = t.points[n].at(at(put_at)).expect("a sample");
    let s = spot(b, n, put_at)[0];
    // Where in the turning scene it was put.
    let c = b.h.state().session.as_ref().expect("session").doc.project();
    let c = c.comp(SCENE).expect("scene");
    let m = crate::handles::Affine2::of(&world_matrix(c, MOVER, at(put_at)));
    let d = m
        .inverse()
        .expect("not flat")
        .linear([own[0] - s[0], own[1] - s[1]]);
    assert!(d[0].hypot(d[1]) < 1.0, "put beside it: {d:?}");
    let from = [SPOTS[n][0] + d[0], SPOTS[n][1] + d[1]];
    let error = |s: &mish_core::track::TrackSample| {
        let f = FrameRate::FPS_25.time_to_frame(s.time);
        far(s.at, world(b, SCENE, MOVER, from, f))
    };
    t.points[n].samples.iter().map(error).fold(0.0, f64::max)
}

#[test]
fn a_layer_is_made_to_follow_two_points_of_a_film() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    b.go_to(10);
    click(&mut b, "Two points");
    assert_eq!(trackers(&b).len(), 1);
    put(&mut b, 0, 10);
    put(&mut b, 1, 10);
    // On to the end, then back to the start.
    click(&mut b, "Track forward");
    settle(&mut b);
    assert_eq!(b.h.state().times.get(&COMP), Some(&49));
    b.go_to(10);
    click(&mut b, "Track backward");
    settle(&mut b);
    let t = trackers(&b).remove(0);
    for n in 0..2 {
        assert_eq!(t.points[n].samples.len(), 50);
        let e = worst(&b, n, 10);
        println!("point {n}: {e:.4} px");
        assert!(e < 0.2, "{e}");
    }

    // The box is selected and so the one to follow. It stays where it is now and goes along.
    b.go_to(30);
    b.select(&[BOX]);
    assert_eq!(b.h.state().trackers.onto, Some(BOX));
    click(&mut b, "Create keyframes");
    let p = b.prop(BOX, props::POSITION);
    assert_eq!(p.keys.len(), 50);
    assert!(far(world(&b, COMP, BOX, [100.0, 50.0], 30), [120.0, 300.0]) < 1e-6);
    // What of the box lies at a place of the tiles stays there.
    let c = b.h.state().session.as_ref().expect("session").doc.project();
    let c = c.comp(COMP).expect("comp");
    let back = crate::handles::Affine2::of(&world_matrix(c, BOX, at(30)));
    let back = back.inverse().expect("not flat");
    let own = [0, 1].map(|n| back.apply(spot(&b, n, 30)[1]));
    for f in 0..50 {
        for (n, own) in own.iter().enumerate() {
            let e = far(world(&b, COMP, BOX, *own, f), spot(&b, n, f)[1]);
            assert!(e < 0.5, "{e} at frame {f}");
        }
    }
    // One step for all of it.
    b.undo();
    assert!(!b.prop(BOX, props::POSITION).is_animated());
    assert!(!b.prop(BOX, props::ROTATION_Z).is_animated());
    assert_eq!(trackers(&b).len(), 1);
    // And one for the way back, one for the way there.
    b.undo();
    assert_eq!(trackers(&b)[0].points[0].samples.len(), 40);
    b.undo();
    assert_eq!(trackers(&b)[0].points[0].samples.len(), 1);
}

#[test]
fn one_point_makes_a_null_that_goes_with_it() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    click(&mut b, "One point");
    put(&mut b, 0, 0);
    for n in 1..=3 {
        click(&mut b, "Track one frame forward");
        settle(&mut b);
        assert_eq!(trackers(&b)[0].points[0].samples.len(), n + 1);
    }
    assert!(worst(&b, 0, 0) < 0.2);
    click(&mut b, "Create keyframes");
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    // Above the film, as every new layer is above the selected one.
    let place = c.order.iter().position(|id| *id == FILM).expect("there");
    let null = c.order[place - 1];
    assert_eq!(c.layers[&null].kind, LayerKind::Null);
    for f in 0..=3 {
        let e = far(world(&b, COMP, null, [0.0; 2], f), spot(&b, 0, f)[1]);
        assert!(e < 1.0, "{e} at frame {f}");
    }
    assert!(!b.prop(null, props::ROTATION_Z).is_animated());
}

#[test]
fn nothing_to_hold_on_to_is_said_and_boxes_are_pulled() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    click(&mut b, "One point");
    // On the black beside the tiles.
    let from = b.at("Point 1 of Track 1");
    b.drag(from, b.screen(520.0, 320.0), Modifiers::NONE);
    click(&mut b, "Track forward");
    settle(&mut b);
    let at_film = LayerRef {
        comp: COMP,
        layer: FILM,
    };
    let end =
        b.h.state()
            .trackers
            .ended(at_film, One::Tracker(0))
            .cloned();
    let plain = End::Lost {
        frame: 0,
        point: 0,
        why: Lost::Plain,
    };
    assert_eq!(end, Some(plain));
    assert_eq!(trackers(&b)[0].points[0].samples.len(), 1);

    let before = trackers(&b)[0].points[0].clone();
    let corner = b.at("Detail box of point 1 (3)");
    let middle = b.at("Point 1 of Track 1");
    b.drag(corner, middle + (corner - middle) * 2.0, Modifiers::NONE);
    let after = trackers(&b)[0].points[0].clone();
    for i in 0..2 {
        let k = after.feature[i] / before.feature[i];
        assert!((k - 2.0).abs() < 0.1, "{k}");
    }
    assert_eq!(after.samples, before.samples);
    b.undo();
    assert_eq!(trackers(&b)[0].points[0], before);

    click(&mut b, "Delete “Track 1”");
    assert!(trackers(&b).is_empty());
    b.undo();
    assert_eq!(trackers(&b).len(), 1);
}

#[test]
fn a_track_can_be_stopped_and_does_not_undo_an_edit() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    click(&mut b, "One point");
    put(&mut b, 0, 0);
    let begin = |b: &mut Bench| {
        click(b, "Track forward");
        let start = Instant::now();
        while b
            .h
            .state()
            .trackers
            .progress()
            .is_some_and(|[done, _]| done == 0)
        {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "it does not begin"
            );
            std::thread::sleep(Duration::from_millis(2));
            b.h.step();
        }
    };
    // Deleted meanwhile: what is found has no place any more.
    begin(&mut b);
    let at_film = LayerRef {
        comp: COMP,
        layer: FILM,
    };
    let s = b.h.state_mut().session.as_mut().expect("session");
    let none = Command::SetTrackers {
        at: at_film,
        trackers: Vec::new(),
    };
    assert!(s.apply_in(none, None));
    settle(&mut b);
    assert!(trackers(&b).is_empty());
    assert!(b.h.state().notice.is_some());
    b.undo();
    assert_eq!(trackers(&b)[0].points[0].samples.len(), 1);

    // Stopped: what there is stays, and nothing is called an error.
    b.go_to(0);
    begin(&mut b);
    b.h.state().trackers.stop();
    settle(&mut b);
    let samples = trackers(&b)[0].points[0].samples.len();
    assert!(samples > 1, "{samples}");
    assert_eq!(b.h.state().trackers.ended(at_film, One::Tracker(0)), None);

    // Of a locked layer nothing is changed.
    let s = b.h.state_mut().session.as_mut().expect("session");
    let lock = Command::SetSwitch {
        at: at_film,
        switch: mish_core::layer::Switch::Lock,
        on: true,
    };
    assert!(s.apply_in(lock, None));
    b.go_to(0);
    click(&mut b, "Track forward");
    assert!(!b.h.state().trackers.is_running());
}

#[test]
fn a_lost_point_is_shown_where_it_was_lost() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    // From one frame to the next the tiles are gone from the picture.
    let mut away = Property::spatial(Value::Vec3([280.0, 170.0, 0.0]));
    for (f, x) in [(0, 280.0), (7, 294.0), (8, 3000.0)] {
        let dims = away.temporal_dims();
        away.set_key(Keyframe::linear(at(f), Value::Vec3([x, 170.0, 0.0]), dims));
    }
    let s = b.h.state_mut().session.as_mut().expect("session");
    let jump = Command::SetProperty {
        at: LayerRef {
            comp: SCENE,
            layer: MOVER,
        },
        path: tr(props::POSITION),
        prop: away,
    };
    assert!(s.apply_in(jump, None));
    b.h.run_steps(3);
    click(&mut b, "One point");
    put(&mut b, 0, 0);
    click(&mut b, "Track forward");
    settle(&mut b);
    let film = LayerRef {
        comp: COMP,
        layer: FILM,
    };
    let end = b.h.state().trackers.ended(film, One::Tracker(0)).cloned();
    let gone = End::Lost {
        frame: 8,
        point: 0,
        why: Lost::Gone,
    };
    assert_eq!(end, Some(gone));
    // What was found before stays, and the frame is the one that is spoken of.
    assert_eq!(trackers(&b)[0].points[0].samples.len(), 8);
    assert_eq!(b.h.state().times.get(&COMP), Some(&8));
}

/// A file, through the media helper: its frames are cut from a picture that stands still, so
/// that every one of them is known to the pixel.
#[test]
fn a_film_from_a_file_is_followed_at_its_own_speed() {
    let _turn = super::viewer_tests::gpu_turn();
    if !super::scenario::ready() {
        return;
    }
    let dir = super::scenario::Folder::new("mish-tracked-film");
    let clip = dir.join("moving.mp4");
    // The picture goes 3 to the left and 2 up with every frame. Two squares meet in the
    // middle of the first one, where a new point is.
    let made = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("color=c=0x404040:s=640x360:r=25:d=1,format=gbrp,drawbox=x=220:y=130:w=40:h=40:c=white:t=fill,drawbox=x=260:y=170:w=40:h=40:c=0xa0a0a0:t=fill,crop=320:180:100+3*n:80+2*n")
        .args(["-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p"])
        .arg(&clip)
        .status();
    assert!(made.is_ok_and(|s| s.success()));

    let (mut b, comp, film) = opened(clip, "moving.mp4");
    let s = b.h.state_mut().session.as_mut().expect("session");
    let c = s.doc.project().comp(comp).expect("comp");
    let whole = c.layers[&film].clone();
    // Twice as slow, and what is done to the layer is not in what is looked at.
    let mut l = whole.clone();
    l.stretch = mish_core::layer::Stretch { num: 2, den: 1 };
    l.props.get_mut(&tr(props::OPACITY)).expect("there").value = Value::Scalar(0.0);
    let place = LayerRef { comp, layer: film };
    let run = [
        Command::RemoveLayer { at: place },
        Command::AddLayer {
            comp,
            id: film,
            index: 0,
            layer: Box::new(l),
        },
    ];
    for c in run {
        assert!(s.apply_in(c, None));
    }
    let tl = b.h.state_mut().timelines.entry(comp).or_default();
    tl.selected = [film].into();
    b.h.state_mut().show_panel(Panel::Tracker, true);
    b.h.run_steps(4);
    click(&mut b, "One point");
    click(&mut b, "Track forward");
    settle(&mut b);
    let s = b.h.state().session.as_ref().expect("session");
    let l = &s.doc.project().comp(comp).expect("comp").layers[&film];
    let point = &l.trackers[0].points[0];
    let first = point.samples[0].at;
    assert_eq!(b.h.state().trackers.ended(place, One::Tracker(0)), None);
    // Every frame is shown twice, and 25 frames of the composition show the first 13.
    assert_eq!(point.samples.len(), 25);
    for (f, s) in point.samples.iter().enumerate() {
        let n = (f / 2) as f64;
        let e = far(s.at, [first[0] - 3.0 * n, first[1] - 2.0 * n]);
        assert!(e < 0.2, "{e} at frame {f}");
    }

    // Now the film is held by the point, which goes to the middle, and no edge is seen.
    click(&mut b, "Hold the picture");
    click(&mut b, "Create keyframes");
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(comp).expect("comp");
    let own = c.layers[&film].trackers[0].points[0].clone();
    for f in 0..25 {
        let sample = own.samples[f as usize].at;
        let e = far(world(&b, comp, film, sample, f), [160.0, 90.0]);
        assert!(e < 1e-6, "{e} at frame {f}");
        let m = crate::handles::Affine2::of(&world_matrix(c, film, at(f)));
        let back = m.inverse().expect("not flat");
        for corner in [[0.0, 0.0], [320.0, 0.0], [0.0, 180.0], [320.0, 180.0]] {
            let q = back.apply(corner);
            assert!((0.0..=320.0).contains(&q[0]) && (0.0..=180.0).contains(&q[1]));
        }
    }
    let notice = b.h.state().notice.clone().expect("said");
    assert!(notice.contains("enlarged to"), "{notice}");
    b.undo();
    let s = b.h.state().session.as_ref().expect("session");
    let l = &s.doc.project().comp(comp).expect("comp").layers[&film];
    let position = l.props.get(&tr(props::POSITION)).expect("position");
    assert!(!position.is_animated());
    assert_eq!(l.trackers[0].points[0].samples.len(), 25);
}

/// Around both groups of tiles, from the null they hang on.
const AROUND: [[f64; 2]; 4] = [
    [-130.0, -70.0],
    [110.0, -40.0],
    [125.0, 60.0],
    [-120.0, 25.0],
];
pub(super) const MASK: Id = Id(70);

pub(super) fn film() -> LayerRef {
    LayerRef {
        comp: COMP,
        layer: FILM,
    }
}

fn film_layer(b: &Bench) -> &Layer {
    let s = b.h.state().session.as_ref().expect("session");
    &s.doc.project().comp(COMP).expect("comp").layers[&FILM]
}

pub(super) fn run(b: &mut Bench, c: Command) {
    let s = b.h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(c, None), "refused");
    b.h.run_steps(3);
}

/// A mask on the film around the tiles as they are in frame `f`, in the panel.
fn masked(f: i64) -> Bench {
    let mut b = bench();
    let vertices: Vec<[f64; 2]> = AROUND
        .iter()
        .map(|p| world(&b, SCENE, MOVER, *p, f))
        .collect();
    let path = BezierPath {
        in_tangents: vec![[0.0; 2]; vertices.len()],
        out_tangents: vec![[0.0; 2]; vertices.len()],
        closed: true,
        vertices,
        ..BezierPath::default()
    };
    run(
        &mut b,
        Command::AddMask {
            at: film(),
            index: 0,
            mask: Mask::new(MASK, "Tiles"),
            props: Mask::props(path),
        },
    );
    b.go_to(f);
    click(&mut b, "Mask");
    b
}

pub(super) fn mask_path(b: &Bench) -> Property {
    let path = Mask::prop(MASK, props::PATH);
    film_layer(b).props.get(&path).expect("a path").clone()
}

/// The largest distance of a corner from where the tiles took it.
fn behind(b: &Bench) -> f64 {
    let mut worst: f64 = 0.0;
    for k in &mask_path(b).keys {
        let Value::Path(p) = &k.value else {
            panic!("not a path")
        };
        let f = FrameRate::FPS_25.time_to_frame(k.time);
        for (v, own) in p.vertices.iter().zip(AROUND) {
            worst = worst.max(far(*v, world(b, SCENE, MOVER, own, f)));
        }
    }
    worst
}

#[test]
fn a_mask_goes_with_what_is_inside_it() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = masked(20);
    let before = mask_path(&b);
    click(&mut b, "Track forward");
    settle(&mut b);
    let one = One::Mask(MASK);
    assert_eq!(b.h.state().trackers.ended(film(), one), None);
    assert_eq!(mask_path(&b).keys.len(), 30);
    let e = behind(&b);
    println!("forward: {e:.3} px");
    assert!(e < 0.5, "{e}");

    // The other way from the same frame; what was found stays.
    b.go_to(20);
    click(&mut b, "Track backward");
    settle(&mut b);
    assert_eq!(mask_path(&b).keys.len(), 50);
    let e = behind(&b);
    println!("both ways: {e:.3} px");
    assert!(e < 0.5, "{e}");

    // Each way is one step to undo.
    b.undo();
    assert_eq!(mask_path(&b).keys.len(), 30);
    b.undo();
    assert_eq!(mask_path(&b), before);
}

#[test]
fn a_mask_that_cannot_go_along_says_why() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = masked(0);
    let lock = |locked| {
        let mut mask = Mask::new(MASK, "Tiles");
        mask.locked = locked;
        Command::SetMask { at: film(), mask }
    };
    run(&mut b, lock(true));
    b.h.get_by_label("The mask is locked.");
    click(&mut b, "Track forward");
    assert!(!b.h.state().trackers.is_running());
    run(&mut b, lock(false));

    // Edited meanwhile: what is found has no place any more.
    click(&mut b, "Track forward");
    assert!(b.h.state().trackers.is_running());
    let mut other = mask_path(&b);
    if let Value::Path(p) = &mut other.value {
        p.vertices[0][0] -= 5.0;
    }
    let set = Command::SetProperty {
        at: film(),
        path: Mask::prop(MASK, props::PATH),
        prop: other.clone(),
    };
    run(&mut b, set);
    settle(&mut b);
    assert_eq!(mask_path(&b), other);
    assert!(b.h.state().notice.is_some());

    // The tiles are gone from one frame to the next.
    let mut away = Property::spatial(Value::Vec3([280.0, 170.0, 0.0]));
    for (f, x) in [(0, 280.0), (7, 294.0), (8, 3000.0)] {
        let dims = away.temporal_dims();
        away.set_key(Keyframe::linear(at(f), Value::Vec3([x, 170.0, 0.0]), dims));
    }
    let jump = Command::SetProperty {
        at: LayerRef {
            comp: SCENE,
            layer: MOVER,
        },
        path: tr(props::POSITION),
        prop: away,
    };
    run(&mut b, jump);
    b.go_to(0);
    click(&mut b, "Track forward");
    settle(&mut b);
    let end = b.h.state().trackers.ended(film(), One::Mask(MASK)).cloned();
    assert!(matches!(end, Some(End::Lost { frame: 8, .. })), "{end:?}");
    assert_eq!(mask_path(&b).keys.len(), 8);
    assert_eq!(b.h.state().times.get(&COMP), Some(&8));
}

/// A window with a composition of a film from a file, and the only layer in it.
pub(super) fn opened(clip: std::path::PathBuf, name: &str) -> (Bench, Id, Id) {
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let dropped = std::sync::Arc::new(super::scenario::Dropped(clip));
    b.h.input_mut().dropped_files.push(dropped);
    b.h.step();
    super::scenario::wait(&mut b.h, Duration::from_secs(30), |a| {
        let s = a.session.as_ref();
        !a.jobs.busy() && s.is_some_and(|s| s.doc.project().items.len() == 2)
    });
    b.h.get_by_label(name).click_secondary();
    b.h.run_steps(3);
    click(&mut b, "New Composition from Footage");
    let comp = b.h.state().active_comp.expect("open");
    let s = b.h.state().session.as_ref().expect("session");
    let film = s.doc.project().comp(comp).expect("comp").order[0];
    (b, comp, film)
}

/// A still picture seen by a hand that shakes by whole pixels, so that all of it is known.
#[test]
fn a_shaking_film_is_stabilized() {
    let _turn = super::viewer_tests::gpu_turn();
    if !super::scenario::ready() {
        return;
    }
    let dir = super::scenario::Folder::new("mish-shaken-film");
    let clip = dir.join("shaken.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("testsrc2=s=1000x600:r=25:d=0.04,loop=loop=39:size=1:start=0,setpts=N/25/TB,format=gbrp,crop=640:360:x='180+round(8*sin(n*2.1))':y='120+round(6*cos(n*1.7))'")
        .args(["-r", "25", "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p"])
        .arg(&clip)
        .status();
    assert!(made.is_ok_and(|s| s.success()));
    let (mut b, comp, film) = opened(clip, "shaken.mp4");
    let place = LayerRef { comp, layer: film };
    let tl = b.h.state_mut().timelines.entry(comp).or_default();
    tl.selected = [film].into();
    b.h.state_mut().show_panel(Panel::Tracker, true);
    b.h.run_steps(4);
    let shake = |f: i64| {
        let n = f as f64;
        [
            (8.0 * (n * 2.1).sin()).round(),
            (6.0 * (n * 1.7).cos()).round(),
        ]
    };
    // A thing of the picture in the composition: the camera goes right, and it goes left.
    let thing = |b: &Bench, f: i64| {
        let [x, y] = shake(f);
        world(b, comp, film, [320.0 - x, 180.0 - y], f)
    };
    let layer = |b: &Bench| {
        let s = b.h.state().session.as_ref().expect("session");
        s.doc.project().comp(comp).expect("comp").layers[&film].clone()
    };
    let before = layer(&b);

    click(&mut b, "Whole picture");
    click(&mut b, "Camera stands");
    click(&mut b, "Stabilize");
    assert!(b.h.state().trackers.is_running());
    settle(&mut b);
    assert_eq!(b.h.state().trackers.ended(place, One::Film), None);
    let notice = b.h.state().notice.clone().expect("said");
    assert!(notice.contains("enlarged to 10"), "{notice}");
    let to = thing(&b, 0);
    let worst = |b: &Bench| (0..40).map(|f| far(thing(b, f), to)).fold(0.0, f64::max);
    let e = worst(&b);
    println!("what is left of the shaking: {e:.3} px");
    assert!(e < 0.3, "{e}");

    // With other numbers the film is not looked at again, and it begins from how it was.
    let once = layer(&b);
    click(&mut b, "Smooth movement");
    click(&mut b, "Stabilize");
    assert!(!b.h.state().trackers.is_running());
    assert_ne!(layer(&b), once);
    let quick = |f: i64| {
        let [a, c, d] = [0, 1, 2].map(|i| thing(&b, f + i));
        far([a[0] + d[0], a[1] + d[1]], c.map(|v| 2.0 * v))
    };
    let e = (0..38).map(quick).fold(0.0, f64::max);
    println!("jumps: {e:.3} px");
    assert!(e < 0.6, "{e}");
    click(&mut b, "Camera stands");
    click(&mut b, "Stabilize");
    assert_eq!(layer(&b), once);
    b.undo();
    b.undo();
    assert_eq!(layer(&b), once);
    b.undo();
    assert_eq!(layer(&b), before);

    // Stopped, it leaves everything as it is.
    let mut other = before.clone();
    other.stretch = mish_core::layer::Stretch { num: 2, den: 1 };
    let s = b.h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(Command::RemoveLayer { at: place }, None));
    let add = Command::AddLayer {
        comp,
        id: film,
        index: 0,
        layer: Box::new(other.clone()),
    };
    assert!(s.apply_in(add, None));
    let tl = b.h.state_mut().timelines.entry(comp).or_default();
    tl.selected = [film].into();
    b.h.run_steps(3);
    click(&mut b, "Stabilize");
    assert!(b.h.state().trackers.is_running());
    click(&mut b, "Stop tracking");
    settle(&mut b);
    assert_eq!(layer(&b), other);
}
