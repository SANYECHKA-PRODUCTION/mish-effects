// SPDX-License-Identifier: GPL-3.0-only
//! The brush and the eraser the way a user has them: strokes drawn in the viewer, changed and
//! animated there and in the lists, and undone.
//!
//! What is drawn needs a GPU, as the viewer does; without one those tests skip, unless
//! MISH_REQUIRE_GPU=1.

use super::arrange_tests::press;
use super::handle_tests::{BOX, Bench, COMP, OTHER, solid, the_box, tr as transform};
use super::viewer_tests::{gpu, shown_key, wait};
use crate::drawing::Tool;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_anim::drawing::Item;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::paint::{PAINT, Stroke, Tool as Kind};
use mish_core::value::BezierPath;
use mish_core::{Command, Id, LayerRef, Value};
use std::time::Duration;

const NONE: Modifiers = Modifiers::NONE;

fn layer(b: &Bench, id: Id) -> &Layer {
    let s = b.h.state().session.as_ref().expect("session");
    &s.doc.project().comp(COMP).expect("comp").layers[&id]
}

fn undo_steps(b: &Bench) -> usize {
    let s = b.h.state().session.as_ref().expect("session");
    s.doc.undo_labels().count()
}

/// The strokes of the only effect of a layer that paints, the topmost first.
fn strokes(b: &Bench, id: Id) -> Vec<(Item, Stroke)> {
    let l = layer(b, id);
    let paints: Vec<_> = l.effects.iter().filter(|e| e.kind == PAINT).collect();
    assert!(paints.len() <= 1, "each stroke goes to the others");
    let all = paints.into_iter();
    all.flat_map(|e| {
        e.strokes
            .iter()
            .map(|s| (Item::Stroke(e.id, s.id), s.clone()))
    })
    .collect()
}

fn value(b: &Bench, id: Id, item: Item, name: &str) -> Value {
    let p = layer(b, id).props.get(&item.prop(name)).expect("there");
    p.value.clone()
}

fn path(b: &Bench, id: Id, item: Item) -> BezierPath {
    match value(b, id, item, props::PATH) {
        Value::Path(p) => p,
        other => panic!("{other:?}"),
    }
}

/// From where to where a stroke goes.
#[track_caller]
fn ends(p: &BezierPath, from: [f64; 2], to: [f64; 2]) {
    let (Some(a), Some(b)) = (p.vertices.first(), p.vertices.last()) else {
        panic!("nothing was painted");
    };
    let near = |p: &[f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1.0;
    assert!(near(a, from) && near(b, to), "{a:?} to {b:?}");
    assert!(p.is_well_formed() && !p.closed && p.vertices.len() < 6);
}

/// The colour that is seen at a place of the composition, when the picture is the newest one.
fn seen(b: &mut Bench, x: f64, y: f64) -> [u8; 3] {
    let newest = |a: &super::MishApp| {
        let s = a.session.as_ref().expect("session");
        shown_key(a).is_some_and(|k| k.revision == s.doc.revision())
    };
    assert!(
        wait(&mut b.h, Duration::from_secs(20), newest),
        "no picture"
    );
    // The ring of the brush is no part of it.
    let aside = b.screen(-200.0, -200.0);
    b.h.hover_at(aside);
    b.h.run_steps(2);
    let (at, ppp) = (b.screen(x, y), b.h.ctx.pixels_per_point());
    let img = b.h.render().expect("a picture");
    let p = img.get_pixel((at.x * ppp) as u32, (at.y * ppp) as u32);
    [p[0], p[1], p[2]]
}

#[track_caller]
fn is_near(got: [u8; 3], want: [u8; 3]) {
    let off = got.iter().zip(want).map(|(a, b)| a.abs_diff(b)).max();
    assert!(off <= Some(3), "{got:?}, not {want:?}");
}

/// The box is from (220, 130) to (420, 230) of the composition.
const BOX_COLOR: [u8; 3] = [230, 77, 51];
const BLUE: [f64; 4] = [0.2, 0.4, 0.8, 1.0];

#[test]
fn a_drag_paints_erases_and_is_one_step() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    // Where the picture was before the tool was taken is where the paint goes.
    let (from, to) = (b.screen(240.0, 150.0), b.screen(400.0, 210.0));
    press(&mut b.h, NONE, Key::B);
    assert_eq!(b.h.state().drawing.tool(), Tool::Brush);
    b.h.state_mut().drawing.paint.color = BLUE;
    let before = undo_steps(&b);
    b.drag(from, to, NONE);
    assert_eq!(
        undo_steps(&b),
        before + 1,
        "the effect and the stroke are one step"
    );
    let all = strokes(&b, BOX);
    assert_eq!((all.len(), all[0].1.tool), (1, Kind::Brush));
    assert_eq!(all[0].1.name, "Brush 1");
    ends(&path(&b, BOX, all[0].0), [20.0, 20.0], [180.0, 80.0]);
    assert_eq!(value(&b, BOX, all[0].0, props::COLOR), Value::Color(BLUE));
    is_near(seen(&mut b, 320.0, 180.0), [51, 102, 204]);
    is_near(seen(&mut b, 240.0, 210.0), BOX_COLOR);

    // Another one lies over it in the same effect, and the eraser takes away both and the layer.
    b.drag(b.screen(240.0, 210.0), b.screen(400.0, 150.0), NONE);
    press(&mut b.h, NONE, Key::X);
    assert_eq!(b.h.state().drawing.tool(), Tool::Eraser);
    b.drag(b.screen(320.0, 140.0), b.screen(320.0, 220.0), NONE);
    let all = strokes(&b, BOX);
    let tools: Vec<Kind> = all.iter().map(|s| s.1.tool).collect();
    assert_eq!(tools, [Kind::Eraser, Kind::Brush, Kind::Brush]);
    is_near(seen(&mut b, 320.0, 180.0), [0, 0, 0]);
    is_near(seen(&mut b, 260.0, 158.0), [51, 102, 204]);

    // The last stroke is selected: Delete is about it alone.
    press(&mut b.h, NONE, Key::Delete);
    assert_eq!(strokes(&b, BOX).len(), 2);
    is_near(seen(&mut b, 320.0, 180.0), [51, 102, 204]);
    for left in [3, 2, 1, 0] {
        b.undo();
        assert_eq!(strokes(&b, BOX).len(), left);
    }
    assert!(
        layer(&b, BOX).effects.is_empty(),
        "the effect goes with its stroke"
    );
    is_near(seen(&mut b, 320.0, 180.0), BOX_COLOR);
    // Escape puts the tool down.
    press(&mut b.h, NONE, Key::Escape);
    assert_eq!(b.h.state().drawing.tool(), Tool::Select);
}

#[test]
fn a_click_is_a_dab_and_a_locked_layer_gets_none() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::B);
    b.click(b.screen(320.0, 180.0), NONE);
    let all = strokes(&b, BOX);
    ends(&path(&b, BOX, all[0].0), [100.0, 50.0], [100.0, 50.0]);
    let on = true;
    let at = LayerRef {
        comp: COMP,
        layer: BOX,
    };
    let switch = mish_core::layer::Switch::Lock;
    let s = b.h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(Command::SetSwitch { at, switch, on }, None));
    b.h.run_steps(2);
    b.drag(b.screen(240.0, 150.0), b.screen(400.0, 210.0), NONE);
    assert_eq!(strokes(&b, BOX).len(), 1);
}

/// Without a layer to paint on there is a new one, as large as the composition, in the same step.
#[test]
fn with_nothing_selected_a_stroke_makes_a_layer() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    press(&mut b.h, NONE, Key::B);
    b.h.state_mut().drawing.paint.color = BLUE;
    let before = undo_steps(&b);
    b.drag(b.screen(40.0, 40.0), b.screen(300.0, 170.0), NONE);
    assert_eq!(undo_steps(&b), before + 1);
    let [new] = b.selected()[..] else {
        panic!("{:?}", b.selected());
    };
    let l = layer(&b, new);
    assert_eq!(l.name, "Paint 1");
    let clear = LayerKind::Solid {
        color: [0.0; 4],
        width: 640,
        height: 360,
    };
    assert_eq!(l.kind, clear);
    ends(
        &path(&b, new, strokes(&b, new)[0].0),
        [40.0, 40.0],
        [300.0, 170.0],
    );
    is_near(seen(&mut b, 170.0, 105.0), [51, 102, 204]);
    // What is beside the paint is clear, and the next stroke goes on the same layer.
    is_near(seen(&mut b, 400.0, 200.0), BOX_COLOR);
    b.drag(b.screen(500.0, 40.0), b.screen(600.0, 40.0), NONE);
    assert_eq!(strokes(&b, new).len(), 2);
    b.undo();
    b.undo();
    let s = b.h.state().session.as_ref().expect("session");
    assert_eq!(s.doc.project().comp(COMP).expect("comp").layers.len(), 1);
}

/// The stroke is where the pointer went, however the layer lies.
#[test]
fn a_turned_layer_is_painted_where_the_pointer_is() {
    let Some(_turn) = gpu() else { return };
    let mut other = solid("Other", [100, 100], [500.0, 100.0]);
    for (name, v) in [
        (props::SCALE, Value::Vec3([200.0, 100.0, 100.0])),
        (props::ROTATION_Z, Value::Scalar(90.0)),
    ] {
        other.props.get_mut(&transform(name)).expect("there").value = v;
    }
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, other)]);
    b.select(&[OTHER]);
    press(&mut b.h, NONE, Key::B);
    b.h.state_mut().drawing.paint.color = BLUE;
    // Its right is below, twice as far, and its bottom at the left.
    b.drag(b.screen(500.0, 60.0), b.screen(470.0, 160.0), NONE);
    let all = strokes(&b, OTHER);
    ends(&path(&b, OTHER, all[0].0), [30.0, 50.0], [80.0, 80.0]);
    is_near(seen(&mut b, 485.0, 110.0), [51, 102, 204]);
}

/// The path of a stroke gets keyframes like any other property, and is pulled in the viewer.
#[test]
fn a_stroke_is_animated_by_moving_it() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::B);
    b.h.state_mut().drawing.paint.color = BLUE;
    b.drag(b.screen(240.0, 150.0), b.screen(400.0, 150.0), NONE);
    let item = strokes(&b, BOX)[0].0;
    let Item::Stroke(effect, _) = item else {
        panic!("{item:?}");
    };
    // In the list: the layer, its effect and the stroke are opened.
    let st = b.h.state_mut().timelines.get_mut(&COMP).expect("timeline");
    st.expanded.insert(BOX);
    st.open.extend([(BOX, Item::Effect(effect)), (BOX, item)]);
    b.h.run_steps(3);
    let watch = b.h.query_all_by_label("Animate Path").next();
    let watch = watch.expect("a stopwatch").rect().center();
    b.click(watch, NONE);
    b.measure();
    b.select(&[BOX]);
    let st = b.h.state_mut().timelines.get_mut(&COMP).expect("timeline");
    st.items.insert((BOX, item));
    press(&mut b.h, NONE, Key::V);
    b.go_to(20);
    // Between its vertices, so that all of it goes along.
    let steps = undo_steps(&b);
    b.drag(b.screen(290.0, 150.0), b.screen(290.0, 210.0), NONE);
    assert_eq!(undo_steps(&b), steps + 1);
    let keys = |b: &Bench| {
        let p = layer(b, BOX).props.get(&item.prop(props::PATH));
        p.expect("there").keys.len()
    };
    assert_eq!(keys(&b), 2);
    b.go_to(10);
    is_near(seen(&mut b, 290.0, 180.0), [51, 102, 204]);
    is_near(seen(&mut b, 290.0, 150.0), BOX_COLOR);
    b.undo();
    assert_eq!(keys(&b), 1);
    is_near(seen(&mut b, 290.0, 150.0), [51, 102, 204]);
}

/// The brush gets wider and softer with the keys and with a drag, and a stroke has what it had then.
#[test]
fn the_tip_is_changed_by_keys_and_by_hand() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::B);
    press(&mut b.h, NONE, Key::Equals);
    press(&mut b.h, Modifiers::SHIFT, Key::Minus);
    let tip = b.h.state().drawing.paint.brush;
    assert_eq!((tip.width, tip.softness), (22.0, 10.0));
    let before = undo_steps(&b);
    let at = b.screen(300.0, 180.0);
    // To the right by 15 pixels of the layer, and up by 40 points.
    b.drag(
        at,
        at + egui::vec2(15.0 * b.scale.x, -40.0),
        Modifiers::COMMAND,
    );
    let tip = b.h.state().drawing.paint.brush;
    assert_eq!((tip.width, tip.softness), (52.0, 30.0));
    assert_eq!(undo_steps(&b), before, "nothing was painted");
    b.click(at, NONE);
    let item = strokes(&b, BOX)[0].0;
    assert_eq!(
        value(&b, BOX, item, props::STROKE_WIDTH),
        Value::Scalar(52.0)
    );
    assert_eq!(value(&b, BOX, item, props::SOFTNESS), Value::Scalar(30.0));
    // The eraser has a tip of its own.
    assert_eq!(b.h.state().drawing.paint.eraser.width, 20.0);
}

/// The keys are where they are on any keyboard: these are B and X of a Russian one.
#[test]
fn the_tools_are_taken_on_a_russian_keyboard() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    for (place, typed, tool) in [(Key::B, "и", Tool::Brush), (Key::X, "ч", Tool::Eraser)] {
        for pressed in [true, false] {
            b.h.event(Event::Key {
                // What egui makes of a letter that it has no name for.
                key: place,
                physical_key: Some(place),
                pressed,
                repeat: false,
                modifiers: NONE,
            });
        }
        b.h.event(Event::Text(typed.into()));
        b.h.run_steps(3);
        assert_eq!(b.h.state().drawing.tool(), tool);
    }
}

/// Strokes stand below their effect, and are hidden, copied and put in another order there.
#[test]
fn strokes_are_in_the_list_of_their_effect() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::B);
    for y in [150.0, 180.0, 210.0] {
        b.drag(b.screen(240.0, y), b.screen(400.0, y), NONE);
    }
    press(&mut b.h, NONE, Key::V);
    let names = |b: &Bench| -> Vec<String> {
        let all = strokes(b, BOX).into_iter();
        all.map(|s| s.1.name).collect()
    };
    assert_eq!(names(&b), ["Brush 3", "Brush 2", "Brush 1"]);
    let Item::Stroke(effect, _) = strokes(&b, BOX)[0].0 else {
        panic!("a stroke");
    };
    let st = b.h.state_mut().timelines.get_mut(&COMP).expect("timeline");
    st.expanded.insert(BOX);
    st.open.insert((BOX, Item::Effect(effect)));
    b.h.run_steps(3);
    let hide = b.h.query_all_by_label("Visible: Brush 2").next();
    let hide = hide.expect("an eye").rect().center();
    b.click(hide, NONE);
    assert!(!strokes(&b, BOX)[1].1.visible);
    // The last one is still selected.
    press(&mut b.h, Modifiers::ALT, Key::ArrowDown);
    assert_eq!(names(&b), ["Brush 2", "Brush 3", "Brush 1"]);
    press(&mut b.h, Modifiers::COMMAND, Key::D);
    assert_eq!(names(&b), ["Brush 2", "Brush 4", "Brush 3", "Brush 1"]);
}
