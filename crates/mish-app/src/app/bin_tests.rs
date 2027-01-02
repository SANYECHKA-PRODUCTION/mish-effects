// SPDX-License-Identifier: GPL-3.0-only
//! The buttons that delete a layer, what is in it, and an item of the project, where they lie.

use super::arrange_tests::{A, B, C, COMP, Window, comp, press, select, stack, window};
use super::layout_tests;
use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::i18n::Lang;
use crate::panels::Panel;
use crate::timeline::KeyRef;
use egui::accesskit::Role;
use egui::{Key, Modifiers, Pos2, Rect, Shape, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use mish_anim::drawing::Item;
use mish_core::layer::{Switch, props};
use mish_core::property::path;
use mish_core::{Command, Id, Layer, LayerRef, Time};

fn run(h: &mut Window, c: Command) {
    let s = h.state_mut().session.as_mut().expect("a project");
    assert!(s.apply_in(c, None));
    h.run_steps(2);
}

fn lock(h: &mut Window, layer: Id, on: bool) {
    let at = LayerRef { comp: COMP, layer };
    let switch = Switch::Lock;
    run(h, Command::SetSwitch { at, switch, on });
}

/// The buttons with this name, from the left.
fn places(h: &Window, name: &str) -> Vec<Rect> {
    let all = h.query_all_by_role_and_label(Role::Button, name);
    let mut all: Vec<Rect> = all.map(|n| n.rect()).collect();
    all.sort_by(|a, b| a.left().total_cmp(&b.left()));
    all
}

fn click_at(h: &mut Window, at: Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(1);
    }
    // Longer than a double click.
    h.run_steps(30);
}

fn click(h: &mut Window, name: &str) {
    let all = places(h, name);
    assert_eq!(all.len(), 1, "{name}");
    click_at(h, all[0].center());
}

fn steps(h: &Window) -> usize {
    let s = h.state().session.as_ref().expect("a project");
    s.doc.undo_labels().count()
}

fn undo(h: &mut Window) {
    press(h, Modifiers::COMMAND, Key::Z);
}

/// Where the bins are drawn now.
fn drawn(h: &Window) -> Vec<Rect> {
    let textures = h.ctx.tex_manager();
    let textures = textures.read();
    let named = textures.allocated();
    let own: Vec<egui::TextureId> = named
        .filter(|(_, m)| m.name.starts_with("icon-Bin-"))
        .map(|(id, _)| *id)
        .collect();
    let all = h.output().shapes.iter().filter_map(|s| match &s.shape {
        Shape::Mesh(m) if own.contains(&m.texture_id) => Some(m.calc_bounds()),
        Shape::Rect(r) => {
            let brush = r.brush.as_ref()?;
            own.contains(&brush.fill_texture_id).then_some(r.rect)
        }
        _ => None,
    });
    all.collect()
}

/// What the status bar says.
fn said(h: &Window) -> &str {
    let a = h.state();
    let status = a.session.as_ref().map(|s| s.status.as_str());
    a.notice.as_deref().or(status).unwrap_or_default()
}

/// What has the focus: its name.
fn focused(h: &Window) -> String {
    let all = h.query_all_by(|n| n.is_focused());
    let names: Vec<String> = all.filter_map(|n| n.accesskit_node().label()).collect();
    names.join(" and ")
}

/// Go to the button with this name, as with Tab.
fn go_to(h: &mut Window, name: &str) {
    crate::focus::set_visible(&h.ctx, true);
    h.get_by_role_and_label(Role::Button, name).focus();
    h.run_steps(2);
    assert_eq!(focused(h), name);
}

/// The opacity keyframes of A that are selected, or all there are, by their frames.
fn frames(h: &Window, selected: bool) -> Vec<i64> {
    let rate = comp(h).settings.frame_rate;
    let opacity = path(&[props::TRANSFORM, props::OPACITY]);
    let times: Vec<Time> = if selected {
        let st = &h.state().timelines[&COMP];
        st.keys.iter().map(|k| k.time).collect()
    } else {
        let p = comp(h).layers[&A].props.get(&opacity).expect("opacity");
        p.keys.iter().map(|k| k.time).collect()
    };
    times.into_iter().map(|t| rate.time_to_frame(t)).collect()
}

fn select_keys(h: &mut Window, frames: &[i64]) {
    let rate = comp(h).settings.frame_rate;
    let key = |f: &i64| KeyRef {
        layer: A,
        path: path(&[props::TRANSFORM, props::OPACITY]),
        time: rate.frame_to_time(*f),
    };
    let st = h.state_mut().timelines.entry(COMP).or_default();
    st.keys = frames.iter().map(key).collect();
    h.run_steps(2);
}

#[test]
fn a_layer_is_deleted_with_the_button_in_its_row() {
    let mut h = window();
    select(&mut h, &[A]);
    let before = steps(&h);
    // Only this one, for it is not selected; and what is selected stays so.
    click(&mut h, "Delete: B");
    assert_eq!(stack(&h), "[A] C");
    assert_eq!(said(&h), "Deleted: B. Undo brings it all back");
    assert_eq!(steps(&h), before + 1);
    undo(&mut h);
    assert_eq!(stack(&h), "[A] B C");
    assert_eq!(said(&h), "Undone: Delete Layer");

    // One of the selected ones takes the others along.
    select(&mut h, &[A, C]);
    click(&mut h, "Delete: C");
    assert_eq!(stack(&h), "B");
    assert_eq!(said(&h), "Deleted: A, C. Undo brings it all back");
    undo(&mut h);
    assert_eq!(stack(&h), "A B C");

    // It is about the layer, also while something in it is selected: the key is about that.
    select(&mut h, &[A]);
    let opacity = path(&[props::TRANSFORM, props::OPACITY]);
    let time = comp(&h).layers[&A]
        .props
        .get(&opacity)
        .expect("opacity")
        .keys[0]
        .time;
    let key = KeyRef {
        layer: A,
        path: opacity,
        time,
    };
    let st = h.state_mut().timelines.entry(COMP).or_default();
    st.keys.insert(key);
    h.run_steps(2);
    click(&mut h, "Delete: A");
    assert_eq!(stack(&h), "B C");
    assert!(h.state().timelines[&COMP].keys.is_empty());
    undo(&mut h);
    assert_eq!(stack(&h), "A B C");
}

/// The rows move up after the first click: the second one must not take the next layer.
#[test]
fn a_double_click_deletes_one_layer() {
    let mut h = window();
    // A frame takes a quarter of a second here.
    let slow = |o: &mut egui::Options| o.input_options.max_double_click_delay = 2.0;
    h.ctx.options_mut(slow);
    let at = places(&h, "Delete: A")[0].center();
    h.hover_at(at);
    for name in ["Delete: A", "Delete: B"] {
        // The next row has come under the pointer in between.
        h.run_steps(2);
        assert!(places(&h, name)[0].contains(at), "{name}");
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.run_steps(1);
        }
    }
    assert_eq!(stack(&h), "B C");
    h.run_steps(30);
    click_at(&mut h, at);
    assert_eq!(stack(&h), "C");
}

#[test]
fn a_locked_layer_is_not_deleted() {
    let mut h = window();
    lock(&mut h, B, true);
    let bin = h.get_by_role_and_label(Role::Button, "Delete: B");
    assert!(bin.accesskit_node().is_disabled());
    let (at, before) = (bin.rect().center(), steps(&h));
    click_at(&mut h, at);
    assert_eq!((stack(&h), steps(&h)), ("A B C".into(), before));
    // It says why, and what it would do.
    h.hover_at(at);
    h.run_steps(60);
    assert!(h.query_by_label("The layer is locked").is_some());

    // Among others that are selected it stays, and stays selected.
    select(&mut h, &[A, B]);
    click(&mut h, "Delete: A");
    assert_eq!(stack(&h), "[B] C");
    undo(&mut h);
    lock(&mut h, B, false);
    click(&mut h, "Delete: B");
    assert_eq!(stack(&h), "A C");
}

/// It is drawn where the pointer is and where something is selected, always at the same place,
/// and nothing else moves for it.
#[test]
fn a_button_comes_and_goes_without_moving_anything() {
    let mut h = window();
    h.state_mut().timelines.entry(COMP).or_default().choose([]);
    h.state_mut().project.selected.clear();
    h.hover_at(Pos2::new(700.0, 300.0));
    h.run_steps(3);
    // The one in the bar is there always.
    let bar = places(&h, "Delete")[0];
    let in_rows = |h: &Window| {
        let all = drawn(h).into_iter().filter(|r| !bar.contains_rect(*r));
        all.collect::<Vec<Rect>>()
    };
    assert_eq!(drawn(&h).len(), 1);
    let rest = |h: &Window| {
        let names = ["A", "B", "C"].map(|n| h.get_by_role_and_label(Role::Row, n).rect());
        let more = ["Shy: B", "Lock: B"];
        (
            names,
            more.map(|n| h.get_by_role_and_label(Role::CheckBox, n).rect()),
        )
    };
    let before = rest(&h);
    let b = places(&h, "Delete: B")[0];
    h.hover_at(before.0[1].center());
    h.run_steps(3);
    let now = in_rows(&h);
    assert!(now.len() == 1 && b.contains_rect(now[0]), "{now:?} at {b}");
    for r in before.0.iter().chain(&before.1) {
        assert!(!r.intersects(b), "{r} under {b}");
    }
    select(&mut h, &[A, C]);
    h.run_steps(2);
    assert_eq!(in_rows(&h).len(), 3);
    assert_eq!(rest(&h), before);
    // All of them in a column.
    let all = ["A", "B", "C"].map(|n| places(&h, &format!("Delete: {n}"))[0].left());
    assert!(all.iter().all(|x| *x == b.left()), "{all:?}");
    // Reached with Tab it is seen as well.
    select(&mut h, &[A]);
    h.hover_at(Pos2::new(700.0, 300.0));
    h.run_steps(3);
    assert_eq!(in_rows(&h).len(), 1);
    h.get_by_role_and_label(Role::Button, "Delete: C").focus();
    h.run_steps(3);
    assert_eq!(in_rows(&h).len(), 2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(stack(&h), "[A] B");
}

/// The layer that the text example is opened with, as it is now.
fn own(h: &Window, layer: Id) -> Layer {
    let c = h.state().active_comp.expect("a composition");
    let c = layout_tests::project(h).comp(c).expect("the composition");
    c.layers[&layer].clone()
}

/// A text with a mask, an animator with two selectors and effects, all of it open.
fn dressed() -> (Window, Id) {
    let size = vec2(1440.0, 1500.0);
    let mut h = layout_tests::window(size, Lang::En, "text", None, "");
    layout_tests::dressed(&mut h);
    layout_tests::unfold(&mut h);
    let c = h.state().active_comp.expect("a composition");
    let chosen = &h.state().timelines[&c].selected;
    let layer = *chosen.first().expect("the title");
    (h, layer)
}

/// How many masks, animators, selectors and effects there are.
fn parts(l: &Layer) -> [usize; 4] {
    let selectors = l.animators.iter().map(|a| a.selectors.len()).sum();
    [l.masks.len(), l.animators.len(), selectors, l.effects.len()]
}

#[test]
fn what_is_in_a_layer_is_deleted_with_the_buttons_in_their_rows() {
    let (mut h, layer) = dressed();
    let c = h.state().active_comp.expect("a composition");
    let all = own(&h, layer);
    let [masks, animators, selectors, effects] = parts(&all);
    assert!(masks > 0 && animators > 0 && selectors > 1 && effects > 1);
    // Nothing of it is selected, only the layer.
    h.state_mut().timelines.entry(c).or_default().clear_parts();
    h.run_steps(2);
    let of = |item: Item| {
        let name = crate::items::name(&all, item).expect("a name");
        format!("Delete: {name}")
    };
    let a = &all.animators[0];
    for (item, left) in [
        (
            Item::Mask(all.masks[0].id),
            [masks - 1, animators, selectors, effects],
        ),
        (
            Item::Animator(a.selectors[1].id),
            [masks, animators, selectors - 1, effects],
        ),
        (
            Item::Effect(all.effects[0].id),
            [masks, animators, selectors, effects - 1],
        ),
        (
            Item::Animator(a.id),
            [masks, animators - 1, selectors - a.selectors.len(), effects],
        ),
    ] {
        let name = of(item);
        // Into view, and not selected any more.
        let st = h.state_mut().timelines.entry(c).or_default();
        st.choose_items(layer, [item]);
        h.run_steps(2);
        h.state_mut().timelines.entry(c).or_default().clear_parts();
        h.run_steps(2);
        let before = steps(&h);
        let at = places(&h, &name);
        // In the timeline at the left, and not the effect in its panel.
        click_at(&mut h, at[0].center());
        assert_eq!(parts(&own(&h, layer)), left, "{name}");
        assert_eq!(steps(&h), before + 1, "{name}");
        let gone = name.replace("Delete: ", "Deleted: ");
        assert!(said(&h).starts_with(&gone), "{name}: {}", said(&h));
        assert!(h.state().timelines[&c].selected.contains(&layer), "{name}");
        undo(&mut h);
        assert_eq!(own(&h, layer), all, "{name}");
    }

    // All that are selected go with one of them.
    let st = h.state_mut().timelines.entry(c).or_default();
    let two: Vec<Item> = all.effects.iter().map(|e| Item::Effect(e.id)).collect();
    st.choose_items(layer, two.iter().copied());
    h.run_steps(3);
    let at = places(&h, &of(two[0]));
    click_at(&mut h, at[0].center());
    assert_eq!(own(&h, layer).effects.len(), 0);
    undo(&mut h);
    assert_eq!(own(&h, layer), all);

    // A mask can be locked by itself.
    let mask = all.masks[0].clone();
    let name = of(Item::Mask(mask.id));
    let at = LayerRef { comp: c, layer };
    let mut locked = mask;
    locked.locked = true;
    let id = locked.id;
    run(&mut h, Command::SetMask { at, mask: locked });
    let st = h.state_mut().timelines.entry(c).or_default();
    st.choose_items(layer, [Item::Mask(id)]);
    h.run_steps(3);
    let bin = h.get_by_role_and_label(Role::Button, &name);
    assert!(bin.accesskit_node().is_disabled());
    let place = bin.rect().center();
    click_at(&mut h, place);
    assert!(own(&h, layer).masks.iter().any(|m| m.id == id));
    h.hover_at(place);
    h.run_steps(60);
    assert!(h.query_by_label("The mask is locked.").is_some());
}

#[test]
fn a_shape_is_deleted_with_the_button_in_its_row() {
    let size = vec2(1440.0, 1500.0);
    let mut h = layout_tests::window(size, Lang::En, "shapes", None, "");
    let c = h.state().active_comp.expect("a composition");
    let layers = layout_tests::project(&h)
        .comp(c)
        .expect("it")
        .layers
        .clone();
    let (layer, l) = layers
        .iter()
        .find(|(_, l)| !l.shapes.is_empty())
        .expect("shapes");
    h.state_mut()
        .timelines
        .entry(c)
        .or_default()
        .choose([*layer]);
    layout_tests::unfold(&mut h);
    let name = format!("Delete: {}", l.shapes[0].name);
    let at = places(&h, &name);
    click_at(&mut h, at.first().expect("a button").center());
    assert_eq!(own(&h, *layer).shapes.len(), l.shapes.len() - 1);
    undo(&mut h);
    assert_eq!(own(&h, *layer), *l);
}

#[test]
fn an_effect_is_deleted_with_the_button_at_its_name() {
    let (mut h, layer) = dressed();
    let c = h.state().active_comp.expect("a composition");
    h.state_mut().timelines.entry(c).or_default().clear_parts();
    let dock = &mut h.state_mut().dock;
    let tab = dock.find_tab(&Panel::EffectControls).expect("the panel");
    dock.set_active_tab(tab).expect("it opens");
    h.run_steps(4);
    let all = own(&h, layer);
    let second = &all.effects[1];
    let name = format!("Delete: {}", crate::effects::name(second));
    // There may be one in the timeline too, which is below the panel.
    let at = places(&h, &name);
    let at = at.iter().min_by(|a, b| a.top().total_cmp(&b.top()));
    let at = *at.expect("a button");
    // Beside the one that resets it, not on it.
    let reset = crate::i18n::tr_in(Lang::En, "effects-reset");
    let reset = places(&h, &format!("{reset}: {}", crate::effects::name(second)));
    assert!(
        reset.len() == 1 && reset[0].right() <= at.left(),
        "{reset:?} {at}"
    );
    click_at(&mut h, at.center());
    let now = own(&h, layer);
    assert_eq!(now.effects.len(), all.effects.len() - 1);
    assert!(now.effects.iter().all(|e| e.id != second.id));
    undo(&mut h);
    assert_eq!(own(&h, layer), all);

    let lock = Command::SetSwitch {
        at: LayerRef { comp: c, layer },
        switch: Switch::Lock,
        on: true,
    };
    run(&mut h, lock);
    for bin in h.query_all_by_role_and_label(Role::Button, &name) {
        assert!(bin.accesskit_node().is_disabled());
    }
}

/// The button in the bar does what the key does: with keyframes selected it takes those, and
/// without anything it does nothing.
#[test]
fn the_button_in_the_bar_deletes_what_is_selected() {
    let mut h = window();
    h.state_mut().timelines.entry(COMP).or_default().choose([]);
    h.run_steps(2);
    let bin = h.get_by_role_and_label(Role::Button, "Delete");
    assert!(bin.accesskit_node().is_disabled());
    let at = bin.rect().center();
    let before = steps(&h);
    click_at(&mut h, at);
    assert_eq!(steps(&h), before);

    select(&mut h, &[A, B]);
    let opacity = path(&[props::TRANSFORM, props::OPACITY]);
    let keys = |h: &Window| {
        let p = comp(h).layers[&A].props.get(&opacity);
        p.expect("opacity")
            .keys
            .iter()
            .map(|k| k.time)
            .collect::<Vec<_>>()
    };
    let times = keys(&h);
    let st = h.state_mut().timelines.entry(COMP).or_default();
    st.keys = times[..1]
        .iter()
        .map(|t| KeyRef {
            layer: A,
            path: opacity.clone(),
            time: *t,
        })
        .collect();
    h.run_steps(2);
    click_at(&mut h, at);
    assert_eq!(keys(&h), times[1..]);
    assert_eq!(said(&h), "Deleted: one keyframe. Undo brings it all back");
    assert_eq!(steps(&h), before + 1);
    click_at(&mut h, at);
    assert_eq!(stack(&h), "C");
    undo(&mut h);
    undo(&mut h);
    assert_eq!((stack(&h).as_str(), keys(&h)), ("A B C", times));

    // It is about the timeline, also after something was chosen in the project.
    select(&mut h, &[C]);
    let main = h.get_by_role_and_label(Role::ListItem, "Main").rect();
    click_at(&mut h, main.center());
    assert!(h.state().on_items() && h.state().project.selected.contains(&COMP));
    click_at(&mut h, at);
    assert!(!h.state().dialog.is_open());
    assert_eq!(stack(&h), "A B");
}

#[test]
fn an_item_of_the_project_is_deleted_with_the_button_in_its_row() {
    let mut h = window();
    let add = |h: &mut Window, name: &str| {
        let id = layout_tests::project(h).peek_id();
        let add = Command::AddFootage {
            id,
            name: name.into(),
            parent: None,
            footage: mish_core::project::Footage::file(format!("/nowhere/{name}")),
        };
        run(h, add);
        id
    };
    let one = add(&mut h, "one.png");
    let two = add(&mut h, "two.png");
    let has = |h: &Window, id: Id| layout_tests::project(h).items.contains_key(&id);
    // No layer shows it: it goes at once, and the other one stays selected.
    h.state_mut().project.choose([one]);
    h.run_steps(2);
    click(&mut h, "Delete: two.png");
    assert!(!h.state().dialog.is_open() && has(&h, one) && !has(&h, two));
    assert!(h.state().project.selected.contains(&one));
    assert_eq!(said(&h), "1 item deleted. Undo brings them back");
    undo(&mut h);
    assert!(has(&h, two));
    // Selected, both go.
    h.state_mut().project.choose([one, two]);
    h.run_steps(2);
    click(&mut h, "Delete: two.png");
    assert!(!has(&h, one) && !has(&h, two));
    undo(&mut h);

    // A layer shows this one: it is asked first.
    let id = layout_tests::project(&h).peek_id();
    let end = comp(&h).settings.duration;
    let kind = mish_core::LayerKind::Footage { item: one };
    let shows = Command::AddLayer {
        comp: COMP,
        id,
        index: 0,
        layer: Box::new(Layer::new("shows it", kind, mish_core::Time::ZERO, end)),
    };
    run(&mut h, shows);
    h.state_mut().project.selected.clear();
    h.run_steps(2);
    let before = steps(&h);
    assert_eq!(stack(&h), "shows it A B C");
    let at = places(&h, "Delete: one.png");
    // In the list of the project, which is above the timeline.
    let top = at.iter().min_by(|a, b| a.top().total_cmp(&b.top()));
    let top = top.expect("a button").center();
    click_at(&mut h, top);
    assert!(matches!(&h.state().dialog, Dialog::DeleteItems(d) if d.items == 1 && d.layers == 1));
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(has(&h, one));
    click_at(&mut h, top);
    h.get_by_role_and_label(Role::Button, "Delete All").click();
    h.run_steps(3);
    assert!(!has(&h, one));
    assert_eq!((stack(&h).as_str(), steps(&h)), ("A B C", before + 1));
    undo(&mut h);
    assert!(has(&h, one));
}

/// It offers Undo, and that would be about something else after the next change. What is wrong
/// with that one is said as well.
#[test]
fn what_was_deleted_is_said_until_something_else_is_done() {
    let mut h = window();
    click(&mut h, "Delete: B");
    assert!(said(&h).starts_with("Deleted: B"));
    // Looking around changes nothing.
    select(&mut h, &[C]);
    assert!(said(&h).starts_with("Deleted: B"));
    let lock = h.get_by_role_and_label(Role::CheckBox, "Lock: C").rect();
    click_at(&mut h, lock.center());
    assert!(comp(&h).layers[&C].switches.lock);
    assert_eq!(said(&h), "");

    click(&mut h, "Delete: A");
    assert!(said(&h).starts_with("Deleted: A"));
    let at = LayerRef {
        comp: COMP,
        layer: A,
    };
    let s = h.state_mut().session.as_mut().expect("a project");
    assert!(!s.apply_in(Command::RemoveLayer { at }, None), "it is gone");
    h.run_steps(2);
    assert_eq!(said(&h), "No layer #2 in composition #1");

    // The same with the items of the project.
    let id = layout_tests::project(&h).peek_id();
    let folder = |id: Id| Command::AddFolder {
        id,
        name: "Plates".into(),
        parent: None,
    };
    run(&mut h, folder(id));
    click(&mut h, "Delete: Plates");
    assert!(said(&h).starts_with("1 item deleted"), "{}", said(&h));
    let id = layout_tests::project(&h).peek_id();
    run(&mut h, folder(id));
    assert_eq!(said(&h), "");
}

/// A keyframe that Undo moved back is still the one that is selected, and one that is not there
/// does not keep the others from being deleted.
#[test]
fn keyframes_are_deleted_after_undo() {
    let mut h = window();
    select(&mut h, &[A]);
    select_keys(&mut h, &[10]);
    press(&mut h, Modifiers::ALT, Key::ArrowRight);
    assert_eq!(
        (frames(&h, false), frames(&h, true)),
        (vec![11, 20], vec![11])
    );
    undo(&mut h);
    assert_eq!(
        (frames(&h, false), frames(&h, true)),
        (vec![10, 20], vec![10])
    );
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(frames(&h, true), [11]);
    undo(&mut h);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(frames(&h, false), [20]);
    assert!(frames(&h, true).is_empty());
    undo(&mut h);

    // One that is there, and one that is not.
    select_keys(&mut h, &[10, 77]);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(frames(&h, false), [20]);
    assert_eq!(said(&h), "Deleted: one keyframe. Undo brings it all back");
    undo(&mut h);

    // None that is there: the layer, which is selected too, is not meant.
    for cut in [false, true] {
        select_keys(&mut h, &[77]);
        let before = steps(&h);
        let a = if cut { Action::Cut } else { Action::Delete };
        h.state_mut().run(a);
        h.run_steps(2);
        assert_eq!(
            (stack(&h).as_str(), steps(&h)),
            ("[A] B C", before),
            "{a:?}"
        );
        assert!(frames(&h, true).is_empty(), "{a:?}");
    }
}

/// What Undo and Redo take away is not selected any more: it stopped everything that is done
/// with the selection.
#[test]
fn nothing_that_is_gone_is_selected() {
    let chosen = |h: &Window| h.state().timelines[&COMP].selected.clone();
    for a in [Action::Delete, Action::Cut, Action::SplitLayer] {
        let mut h = window();
        h.state_mut().run(Action::NewSolid);
        h.run_steps(3);
        assert_eq!(chosen(&h).len(), 1);
        let time = h.state_mut().times.entry(COMP).or_default();
        *time = 30;
        undo(&mut h);
        assert!(chosen(&h).is_empty() && !h.state().enabled(Action::Delete));
        // Another one is added to the selection, as a click with the primary key does.
        let row = h.get_by_role_and_label(Role::Row, "B");
        row.click_modifiers(Modifiers::COMMAND);
        h.run_steps(3);
        assert_eq!(stack(&h), "A [B] C");
        assert!(h.state().enabled(a));
        h.state_mut().run(a);
        h.run_steps(3);
        let now = stack(&h);
        if a == Action::SplitLayer {
            assert_eq!(comp(&h).layers.len(), 4, "{now}");
        } else {
            assert_eq!(now, "A C", "{a:?}");
        }
    }

    // Redo takes it away again, and what is in it.
    let (mut h, layer) = dressed();
    let c = h.state().active_comp.expect("a composition");
    let mask = own(&h, layer).masks[0].id;
    let st = h.state_mut().timelines.entry(c).or_default();
    st.choose_items(layer, [Item::Mask(mask)]);
    h.run_steps(2);
    press(&mut h, Modifiers::NONE, Key::Delete);
    undo(&mut h);
    let st = h.state_mut().timelines.entry(c).or_default();
    st.choose_items(layer, [Item::Mask(mask)]);
    h.run_steps(2);
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert!(own(&h, layer).masks.is_empty());
    let st = &h.state().timelines[&c];
    assert!(st.items.is_empty() && st.selected.contains(&layer));
}

/// The keys that do something with the selection wait until the name is there.
#[test]
fn nothing_is_done_to_a_layer_while_its_name_is_typed() {
    let mut h = window();
    select(&mut h, &[B]);
    press(&mut h, Modifiers::NONE, Key::F2);
    assert!(h.ctx.text_edit_focused());
    h.event(egui::Event::Text("Sky".into()));
    h.run_steps(2);
    let before = steps(&h);
    let cmd = Modifiers::COMMAND;
    for (m, key) in [
        (cmd, Key::D),
        (cmd, Key::B),
        (cmd, Key::L),
        (cmd | Modifiers::SHIFT, Key::H),
        (cmd | Modifiers::SHIFT, Key::C),
    ] {
        press(&mut h, m, key);
        assert_eq!(steps(&h), before, "{key:?}");
        assert!(
            h.ctx.text_edit_focused() && !h.state().dialog.is_open(),
            "{key:?}"
        );
    }
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(stack(&h), "A [Sky] C");
    press(&mut h, cmd, Key::D);
    assert_eq!(comp(&h).layers.len(), 4);
}

/// A finger comes down where there was nothing to see: only a button that was drawn before is
/// pressed.
#[test]
fn a_tap_at_the_end_of_a_row_does_not_delete_it() {
    let mut h = window();
    h.state_mut().timelines.entry(COMP).or_default().choose([]);
    h.state_mut().project.selected.clear();
    h.run_steps(2);
    let tap = |h: &mut Window, at: Pos2| {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        // It is there and pressed in the same frame, as the system says it.
        let came = [egui::Event::PointerMoved(at), button(true)];
        h.input_mut().events.extend(came);
        h.run_steps(1);
        let left = [button(false), egui::Event::PointerGone];
        h.input_mut().events.extend(left);
        h.run_steps(30);
    };
    for name in ["Delete: B", "Delete: Main"] {
        let at = places(&h, name)[0].center();
        tap(&mut h, at);
        assert_eq!(stack(&h), "A B C", "{name}");
        assert!(!h.state().dialog.is_open(), "{name}");
        assert!(layout_tests::project(&h).comp(COMP).is_some(), "{name}");
    }
    // On the name it selects the layer, and then there is a button.
    let row = h.get_by_role_and_label(Role::Row, "B").rect().center();
    tap(&mut h, row);
    assert_eq!(stack(&h), "A [B] C");
    let at = places(&h, "Delete: B")[0].center();
    tap(&mut h, at);
    assert_eq!(stack(&h), "A C");
}

/// The focus goes to the row that moves up, or to the one above the last; held down, the key
/// does not go through the list.
#[test]
fn the_focus_goes_on_to_the_next_row() {
    let mut h = window();
    select(&mut h, &[]);
    go_to(&mut h, "Delete: A");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(
        (stack(&h).as_str(), focused(&h)),
        ("B C", "Delete: B".into())
    );
    // It is drawn there.
    let b = places(&h, "Delete: B")[0];
    assert!(drawn(&h).iter().any(|r| b.contains_rect(*r)));
    undo(&mut h);

    go_to(&mut h, "Delete: C");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(
        (stack(&h).as_str(), focused(&h)),
        ("A B", "Delete: B".into())
    );
    undo(&mut h);

    // One that cannot be deleted has the focus on its name.
    lock(&mut h, B, true);
    go_to(&mut h, "Delete: A");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!((stack(&h).as_str(), focused(&h)), ("B C", "B".into()));
    undo(&mut h);
    lock(&mut h, B, false);

    go_to(&mut h, "Delete: A");
    for _ in 0..5 {
        h.event(egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
    }
    assert_eq!(
        (stack(&h).as_str(), focused(&h)),
        ("B C", "Delete: B".into())
    );
}

#[test]
fn the_focus_goes_on_among_parts_and_effects() {
    let (mut h, layer) = dressed();
    let c = h.state().active_comp.expect("a composition");
    let all = own(&h, layer);
    // The only mask: then the next group of properties has it.
    let mask = crate::items::name(&all, Item::Mask(all.masks[0].id)).expect("a name");
    let st = h.state_mut().timelines.entry(c).or_default();
    st.choose_items(layer, [Item::Mask(all.masks[0].id)]);
    h.run_steps(2);
    go_to(&mut h, &format!("Delete: {mask}"));
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(own(&h, layer).masks.is_empty());
    assert_eq!(focused(&h), "Text");

    let dock = &mut h.state_mut().dock;
    let tab = dock.find_tab(&Panel::EffectControls).expect("the panel");
    dock.set_active_tab(tab).expect("it opens");
    h.state_mut()
        .timelines
        .entry(c)
        .or_default()
        .expanded
        .clear();
    h.run_steps(4);
    let [one, two] = [0, 1].map(|i| crate::effects::name(&all.effects[i]));
    go_to(&mut h, &format!("Delete: {one}"));
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(own(&h, layer).effects.len(), all.effects.len() - 1);
    assert_eq!(focused(&h), format!("Delete: {two}"));

    // The last one comes back while something is being written: that goes on.
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(own(&h, layer).effects.is_empty());
    let search = crate::i18n::tr_in(Lang::En, "timeline-search");
    h.get_by_role_and_label(Role::TextInput, search).focus();
    h.run_steps(2);
    h.state_mut().run(Action::Undo);
    h.run_steps(3);
    assert_eq!(own(&h, layer).effects.len(), 1);
    assert_eq!(focused(&h), search);
}

/// Thousands of items are in the list, and only those in view have a button. After a question
/// the focus is where it was, or on the next one.
#[test]
fn items_out_of_view_have_no_button() {
    let mut h = window();
    let s = h.state_mut().session.as_mut().expect("a project");
    let first = s.doc.project().peek_id();
    for n in 0..400 {
        let add = Command::AddFootage {
            id: Id(first.0 + n),
            name: format!("{n:03}.png"),
            parent: None,
            footage: mish_core::project::Footage::file(format!("/nowhere/{n}.png")),
        };
        assert!(s.apply_in(add, None));
    }
    h.run_steps(3);
    let rows = h.query_all_by_role(Role::ListItem).count();
    let bins = h.query_all_by_role(Role::Button).filter(|n| {
        let label = n.accesskit_node().label().unwrap_or_default();
        label.starts_with("Delete: ") && label.ends_with(".png")
    });
    let bins = bins.count();
    assert!(rows > 400 && (5..40).contains(&bins), "{bins} of {rows}");

    let end = comp(&h).settings.duration;
    let kind = mish_core::LayerKind::Footage { item: first };
    let id = layout_tests::project(&h).peek_id();
    let shows = Command::AddLayer {
        comp: COMP,
        id,
        index: 0,
        layer: Box::new(Layer::new("shows it", kind, Time::ZERO, end)),
    };
    run(&mut h, shows);
    for (answer, then) in [
        ("Cancel", "Delete: 000.png"),
        ("Delete All", "Delete: 001.png"),
    ] {
        go_to(&mut h, "Delete: 000.png");
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert!(
            matches!(h.state().dialog, Dialog::DeleteItems(_)),
            "{answer}"
        );
        h.get_by_role_and_label(Role::Button, answer).click();
        h.run_steps(4);
        assert_eq!(focused(&h), then, "{answer}");
    }
}

/// Pictures to look at, into the folder `MISH_LOOK`: the button on rows that are selected,
/// locked and under the pointer, in the timeline, the Effect Controls and the project.
#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_the_buttons() {
    use crate::theme::Theme;
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    let themes = [
        ("dark", Theme::Graphite),
        ("light", Theme::Light),
        ("loud", Theme::Zine),
    ];
    // The bar where there is the least room for it.
    let dark = Some(Theme::Graphite);
    let mut h = layout_tests::window(layout_tests::SMALL, Lang::De, "text", dark, "");
    let img = h.render().expect("a picture");
    img.save(dir.join("smallest-window-de.png"))
        .expect("written");
    for (shade, theme) in themes {
        for scale in [1.0, 1.5] {
            let size = vec2(1440.0, 900.0);
            let save = |h: &mut Window, name: &str| {
                let img = h.render().expect("a picture");
                let file = format!("{name}-{shade}-{}.png", scale * 100.0);
                img.save(dir.join(file)).expect("written");
            };
            let large = |h: &mut Window, size: egui::Vec2| {
                h.state_mut().settings.scale = scale;
                for _ in 0..12 {
                    std::thread::sleep(std::time::Duration::from_millis(12));
                    h.set_size(size / h.ctx.zoom_factor());
                    h.step();
                }
            };
            let point = |h: &mut Window, role: Role, name: &str| {
                let all = h.query_all_by_role_and_label(role, name);
                let at = all
                    .map(|n| n.rect())
                    .min_by(|a, b| a.left().total_cmp(&b.left()));
                h.hover_at(at.expect("there").center());
                h.run_steps(3);
            };

            // The title selected, the layer below it locked, the pointer on another one.
            let mut h = layout_tests::window(size, Lang::En, "text", Some(theme), "");
            large(&mut h, size);
            let c = h.state().active_comp.expect("a composition");
            let p = layout_tests::project(&h).comp(c).expect("it");
            let names: Vec<(Id, String)> = p
                .layers_in_order()
                .map(|(id, l)| (id, l.name.clone()))
                .collect();
            let lock = Command::SetSwitch {
                at: LayerRef {
                    comp: c,
                    layer: names[1].0,
                },
                switch: Switch::Lock,
                on: true,
            };
            run(&mut h, lock);
            let st = h.state_mut().timelines.entry(c).or_default();
            st.choose([names[0].0, names[1].0]);
            st.expanded.clear();
            h.run_steps(2);
            point(&mut h, Role::Row, &names[2].1);
            save(&mut h, "layers");
            point(&mut h, Role::Button, &format!("Delete: {}", names[2].1));
            h.run_steps(60);
            save(&mut h, "layers-on-the-button");
            point(&mut h, Role::Button, &format!("Delete: {}", names[1].1));
            h.run_steps(60);
            save(&mut h, "layers-locked");
            let item = layout_tests::project(&h).items[&c].name.clone();
            point(&mut h, Role::ListItem, &item);
            save(&mut h, "project");

            let size = vec2(1440.0, 900.0 * scale + 500.0);
            let mut h =
                layout_tests::window(size, Lang::En, "text", Some(theme), "effect-controls");
            layout_tests::dressed(&mut h);
            layout_tests::unfold(&mut h);
            large(&mut h, size);
            let chosen = &h.state().timelines[&c].selected;
            let layer = *chosen.first().expect("the title");
            let all = own(&h, layer);
            let item = Item::Mask(all.masks[0].id);
            let st = h.state_mut().timelines.entry(c).or_default();
            st.choose_items(layer, [item]);
            h.run_steps(3);
            let a = crate::items::name(&all, Item::Animator(all.animators[0].id));
            point(&mut h, Role::Row, a.expect("a name"));
            save(&mut h, "parts");
            let st = h.state_mut().timelines.entry(c).or_default();
            st.choose_items(layer, [Item::Effect(all.effects[0].id)]);
            h.run_steps(3);
            point(&mut h, Role::Row, crate::effects::name(&all.effects[0]));
            save(&mut h, "effects");
        }
    }
}
