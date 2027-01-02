// SPDX-License-Identifier: GPL-3.0-only
//! The mesh of an effect in the viewer: nodes and handles are dragged, get keyframes, and a mesh gets
//! other cells in the controls.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, the_box};
use super::viewer_tests::gpu;
use crate::i18n::trf;
use egui::{Key, Modifiers, Vec2};
use egui_kittest::kittest::Queryable as _;
use mish_core::effect::Effect;
use mish_core::mesh::Mesh;
use mish_core::property::Property;
use mish_core::{Id, Value};

/// The box is 200 by 100 and its corner lies here in the composition.
const CORNER: [f64; 2] = [220.0, 130.0];

impl Bench {
    /// The box gets the effect that is found by this name, as a person does it.
    fn warp(&mut self, name: &str) -> Id {
        self.select(&[BOX]);
        let find = Modifiers::COMMAND | Modifiers::SHIFT;
        self.h.key_press_modifiers(find, Key::F);
        self.h.run_steps(3);
        self.h.event(egui::Event::Text(name.into()));
        self.h.run_steps(2);
        self.h.key_press(Key::Enter);
        self.h.run_steps(5);
        let s = self.h.state().session.as_ref().expect("open");
        let l = &s.doc.project().comp(COMP).expect("there").layers[&BOX];
        assert_eq!(l.effects.len(), 1, "{name}");
        l.effects[0].id
    }

    fn param(&self, effect: Id, name: &str) -> Property {
        let s = self.h.state().session.as_ref().expect("open");
        let l = &s.doc.project().comp(COMP).expect("there").layers[&BOX];
        let p = l.props.get(&Effect::prop(effect, name));
        p.cloned().expect("a parameter")
    }

    fn mesh(&self, effect: Id) -> Mesh {
        match self.param(effect, "mesh").value {
            Value::Mesh(m) => m,
            other => panic!("{other:?} is no mesh"),
        }
    }

    /// Drags what has this label by so many pixels of the composition.
    fn pull(&mut self, label: &str, n: i64, name: &str, by: [f64; 2], m: Modifiers) {
        let label = trf(label, &[("n", n.into()), ("name", name.into())]);
        let from = self.at(&label);
        let way = Vec2::new(by[0] as f32, by[1] as f32) * self.scale;
        self.drag(from, from + way, m);
    }

    fn handles(&self, name: &str) -> usize {
        let of = |label: &str, n: i64| {
            let label = trf(label, &[("n", n.into()), ("name", name.into())]);
            self.h.query_all_by_label(&label).count()
        };
        let ways = [
            "a11y-mesh-left",
            "a11y-mesh-right",
            "a11y-mesh-up",
            "a11y-mesh-down",
        ];
        ways.iter()
            .map(|w| (1..=25).map(|n| of(w, n)).sum::<usize>())
            .sum()
    }
}

#[track_caller]
fn near(got: [f64; 2], want: [f64; 2]) {
    let off = (got[0] - want[0]).hypot(got[1] - want[1]);
    assert!(off < 0.5, "{got:?}, not {want:?}");
}

#[test]
fn a_mesh_is_pulled_in_the_viewer() {
    let Some(_turn) = gpu() else {
        return;
    };
    let name = "Mesh Warp";
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let id = b.warp("mesh warp");
    let before = b.mesh(id);
    assert_eq!(before, Mesh::even(4, 4, [200.0, 100.0]));
    // Its nodes are where the layer is, in place of the handles that scale it.
    for (n, x, y) in [(1, 0.0, 0.0), (13, 100.0, 50.0), (25, 200.0, 100.0)] {
        let args = [("n", n.into()), ("name", name.into())];
        let there = b.at(&trf("a11y-mesh-node", &args));
        let want = b.screen(CORNER[0] + x, CORNER[1] + y);
        assert!((there - want).length() < 1.0, "{n}: {there}, not {want}");
    }
    assert_eq!(b.h.query_all_by_label("Resize Box (left)").count(), 0);
    assert_eq!(b.handles(name), 0, "no node is chosen");

    b.pull("a11y-mesh-node", 13, name, [30.0, -20.0], Modifiers::NONE);
    let now = b.mesh(id);
    near(now.nodes[12].at, [130.0, 30.0]);
    assert_eq!(now.nodes[12].left, before.nodes[12].left);
    assert!((0..25).all(|n| n == 12 || now.nodes[n] == before.nodes[n]));
    b.assert_value(BOX, mish_core::layer::props::POSITION, &[320.0, 180.0, 0.0]);

    // It is chosen and has its four handles. One turns the other, and with Alt it does not.
    assert_eq!(b.handles(name), 4);
    let third = 50.0 / 3.0;
    b.pull("a11y-mesh-right", 13, name, [-third, 20.0], Modifiers::NONE);
    let turned = b.mesh(id);
    near(turned.nodes[12].right, [0.0, 20.0]);
    near(turned.nodes[12].left, [0.0, -third]);
    b.pull("a11y-mesh-down", 13, name, [15.0, 0.0], Modifiers::ALT);
    let corner = b.mesh(id);
    near(corner.nodes[12].down, [15.0, 25.0 / 3.0]);
    assert_eq!(corner.nodes[12].up, turned.nodes[12].up);

    // A step back each.
    b.undo();
    assert_eq!(b.mesh(id), turned);
    b.undo();
    assert_eq!(b.mesh(id), now);
    b.undo();
    assert_eq!(b.mesh(id), before);
}

#[test]
fn nodes_are_chosen_and_go_together() {
    let Some(_turn) = gpu() else {
        return;
    };
    let name = "Mesh Warp";
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let id = b.warp("mesh warp");
    let before = b.mesh(id);
    for (n, m) in [(7, Modifiers::NONE), (8, Modifiers::SHIFT)] {
        let args = [("n", n.into()), ("name", name.into())];
        let there = b.at(&trf("a11y-mesh-node", &args));
        b.click(there, m);
    }
    assert_eq!(b.handles(name), 8);
    b.pull("a11y-mesh-node", 8, name, [0.0, 10.0], Modifiers::NONE);
    let now = b.mesh(id);
    for n in [6, 7] {
        let [x, y] = before.nodes[n].at;
        near(now.nodes[n].at, [x, y + 10.0]);
    }
    assert_eq!(now.nodes[8], before.nodes[8]);
    // Another one is dragged alone.
    b.pull("a11y-mesh-node", 19, name, [5.0, 5.0], Modifiers::NONE);
    let next = b.mesh(id);
    assert_eq!(next.nodes[6], now.nodes[6]);
    near(next.nodes[18].at, [155.0, 80.0]);
}

#[test]
fn a_mesh_has_keyframes_and_gets_other_cells_at_all_of_them() {
    let Some(_turn) = gpu() else {
        return;
    };
    let name = "Mesh Warp";
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let id = b.warp("mesh warp");
    let watch = trf(
        "a11y-stopwatch",
        &[("name", crate::i18n::tr("effect-mesh_warp-mesh").into())],
    );
    b.h.get_by_label(&watch).click();
    b.h.run_steps(3);
    b.go_to(20);
    b.pull("a11y-mesh-node", 13, name, [0.0, 20.0], Modifiers::NONE);
    let p = b.param(id, "mesh");
    assert_eq!(p.keys.len(), 2);
    // Half way between them its nodes are, too.
    b.go_to(10);
    let args = [("n", 13.into()), ("name", name.into())];
    let there = b.at(&trf("a11y-mesh-node", &args));
    let want = b.screen(CORNER[0] + 100.0, CORNER[1] + 60.0);
    assert!((there - want).length() < 1.0, "{there}, not {want}");

    let across = format!(
        "{}: {}",
        crate::i18n::tr("effect-mesh_warp-mesh"),
        crate::i18n::tr("mesh-across")
    );
    b.h.get_by_label(&across).click();
    b.h.run_steps(3);
    b.h.get_by_label("8").click();
    b.h.run_steps(3);
    let p = b.param(id, "mesh");
    let cells = |v: &Value| match v {
        Value::Mesh(m) => (m.across, m.down, m.is_well_formed()),
        other => panic!("{other:?}"),
    };
    assert_eq!(p.keys.len(), 2);
    assert!(p.keys.iter().all(|k| cells(&k.value) == (8, 4, true)));
    let Value::Mesh(m) = &p.keys[1].value else {
        panic!("a mesh");
    };
    near(m.nodes[m.index(4, 2)].at, [100.0, 70.0]);
    b.undo();
    let p = b.param(id, "mesh");
    assert!(p.keys.iter().all(|k| cells(&k.value) == (4, 4, true)));
}

#[test]
fn a_corner_of_the_bezier_warp_takes_its_handles_along() {
    let Some(_turn) = gpu() else {
        return;
    };
    let name = "Bezier Warp";
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let id = b.warp("bezier warp");
    let now = |b: &Bench, param: &str| match b.param(id, param).value {
        Value::Vec2(at) => at,
        other => panic!("{other:?}"),
    };
    assert_eq!(b.handles(name), 8, "all of them at once");
    b.pull("a11y-mesh-node", 1, name, [-30.0, -40.0], Modifiers::NONE);
    near(now(&b, "upper_left"), [-30.0, -40.0]);
    near(now(&b, "upper_edge_left"), [200.0 / 3.0 - 30.0, -40.0]);
    near(now(&b, "left_edge_upper"), [-30.0, 100.0 / 3.0 - 40.0]);
    near(now(&b, "upper_edge_right"), [400.0 / 3.0, 0.0]);
    b.pull("a11y-mesh-up", 4, name, [25.0, 0.0], Modifiers::NONE);
    near(now(&b, "right_edge_lower"), [225.0, 200.0 / 3.0]);
    near(now(&b, "lower_right"), [200.0, 100.0]);
    b.undo();
    b.undo();
    near(now(&b, "upper_left"), [0.0, 0.0]);
    near(now(&b, "upper_edge_left"), [200.0 / 3.0, 0.0]);
}
