// SPDX-License-Identifier: GPL-3.0-only
//! The mesh of a selected effect in the viewer: its lines, its nodes, which are dragged, and the
//! handles of the chosen ones. And how many cells it has, in the controls.

use crate::handles::Handles;
use crate::i18n::{tr, trf};
use crate::properties::set_command;
use crate::theme::{LEMON, ON_IMAGE};
use egui::{CornerRadius, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use mish_anim::drawing::Item;
use mish_anim::time::layer_time;
use mish_anim::value_at;
use mish_core::effect::Effect;
use mish_core::mesh::{MAX_CELLS, Mesh, Node};
use mish_core::value::Value;
use mish_core::{Command, Gesture, Id, Layer, Time};
use mish_effects::{mesh_of, params_of};
use std::collections::BTreeSet;

/// How near the pointer has to be, in points.
const NEAR: f32 = 7.0;
/// The same for a node and its handle when they lie close together, as they do in a small view: each
/// has half of the way between them, but never less than this.
const NEAREST: f32 = 3.0;
/// Two handles lie on one line if they are off it by no more than this part of their length.
const STRAIGHT: f64 = 1e-3;

/// How many cells can be chosen.
const CELLS: [u32; 12] = [1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 24, MAX_CELLS];

/// The cells of a mesh, across and down. The new mesh, if other ones were chosen.
pub(super) fn cells(ui: &mut Ui, id: egui::Id, name: &str, now: &Mesh, width: f32) -> Option<Mesh> {
    let mut wanted = [now.across, now.down];
    let gap = 4.0;
    let wide = (width - gap) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, (way, key)) in wanted
            .iter_mut()
            .zip(["mesh-across", "mesh-down"])
            .enumerate()
        {
            let now = way.to_string();
            let text = crate::widgets::chosen(ui, &now, wide);
            let list = crate::widgets::as_wide(ui, wide, |ui| {
                egui::ComboBox::from_id_salt(id.with(i))
                    .selected_text(text)
                    .width(wide)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for n in CELLS {
                            if ui.selectable_label(n == *way, n.to_string()).clicked() {
                                *way = n;
                            }
                        }
                    })
            });
            let label = format!("{name}: {}", tr(key));
            crate::focus::name(&list.response, &label);
        }
    });
    (wanted != [now.across, now.down]).then(|| now.with_cells(wanted[0], wanted[1]))
}

/// A handle of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

impl Way {
    const ALL: [Way; 4] = [Way::Left, Way::Right, Way::Up, Way::Down];

    fn of(self, n: &mut Node) -> &mut [f64; 2] {
        match self {
            Way::Left => &mut n.left,
            Way::Right => &mut n.right,
            Way::Up => &mut n.up,
            Way::Down => &mut n.down,
        }
    }

    fn get(self, mut n: Node) -> [f64; 2] {
        *self.of(&mut n)
    }

    fn opposite(self) -> Way {
        match self {
            Way::Left => Way::Right,
            Way::Right => Way::Left,
            Way::Up => Way::Down,
            Way::Down => Way::Up,
        }
    }

    /// Whether node `n` has an edge that way.
    fn is_inside(self, m: &Mesh, n: usize) -> bool {
        let wide = m.across as usize + 1;
        let (i, j) = (n % wide, n / wide);
        match self {
            Way::Left => i > 0,
            Way::Right => i < m.across as usize,
            Way::Up => j > 0,
            Way::Down => j < m.down as usize,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Way::Left => "a11y-mesh-left",
            Way::Right => "a11y-mesh-right",
            Way::Up => "a11y-mesh-up",
            Way::Down => "a11y-mesh-down",
        }
    }
}

/// The effect whose mesh is in the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    layer: Id,
    effect: Id,
}

/// What is dragged, and how the mesh was before.
#[derive(Clone, Debug)]
struct Drag {
    node: usize,
    way: Option<Way>,
    mesh: Mesh,
    /// On the layer.
    press: [f64; 2],
    /// The handle on the other side stays in line.
    smooth: bool,
    gesture: Gesture,
}

#[derive(Clone, Debug, Default)]
struct State {
    of: Option<(Id, Id)>,
    chosen: BTreeSet<usize>,
    drag: Option<Drag>,
}

fn effect_of(l: &Layer, id: Id) -> Option<&Effect> {
    l.effects.iter().find(|e| e.id == id)
}

/// The mesh of an effect at layer time `tau`.
fn mesh_at(l: &Layer, e: &Effect, tau: Time) -> Option<Mesh> {
    let get = |name: &str| Some(value_at(l.props.get(&Effect::prop(e.id, name))?, tau));
    mesh_of(&e.kind, get)
}

/// The one selected layer has a selected effect with a mesh, and both can be changed.
pub fn shown(h: &Handles<'_>) -> Option<Shown> {
    let mut all = h.st.selected.iter();
    let (Some(layer), None) = (all.next().copied(), all.next()) else {
        return None;
    };
    let l = h.comp.layers.get(&layer).filter(|l| !l.switches.lock)?;
    let tau = layer_time(l, h.t);
    let chosen = |e: &&Effect| h.st.items.contains(&(layer, Item::Effect(e.id)));
    let mut own = l.effects.iter().filter(chosen).filter(|e| e.enabled);
    let effect = own.find(|e| mesh_at(l, e, tau).is_some())?.id;
    Some(Shown { layer, effect })
}

/// The commands that give an effect this mesh where it has another. What an expression sets stays.
fn commands(h: &Handles<'_>, of: Shown, mesh: Mesh) -> Vec<Command> {
    let Some(l) = h.comp.layers.get(&of.layer) else {
        return Vec::new();
    };
    let Some(e) = effect_of(l, of.effect) else {
        return Vec::new();
    };
    let tau = layer_time(l, h.t);
    let one = |(name, value): (&str, Value)| {
        let path = Effect::prop(e.id, name);
        let prop = l.props.get(&path)?;
        let free = prop.expression.as_ref().is_none_or(|x| !x.enabled);
        let other = value_at(prop, tau) != value;
        (free && other).then(|| set_command(h.at(of.layer), &path, prop, tau, value))
    };
    params_of(&e.kind, mesh)
        .into_iter()
        .filter_map(one)
        .collect()
}

/// A place to a hundredth of a pixel: what is dragged needs no more, and files stay readable.
fn near(p: [f64; 2]) -> [f64; 2] {
    p.map(|v| (v * 100.0).round() / 100.0)
}

/// The mesh with what is dragged at `to`.
fn dragged(d: &Drag, chosen: &BTreeSet<usize>, to: [f64; 2], alt: bool, shift: bool) -> Mesh {
    let mut by = [to[0] - d.press[0], to[1] - d.press[1]];
    if shift {
        let still = usize::from(by[0].abs() > by[1].abs());
        by[still] = 0.0;
    }
    let moved = |p: [f64; 2]| near([p[0] + by[0], p[1] + by[1]]);
    let mut mesh = d.mesh.clone();
    let Some(way) = d.way else {
        for n in chosen {
            if let Some(node) = mesh.nodes.get_mut(*n) {
                node.at = moved(node.at);
            }
        }
        return mesh;
    };
    let other = way.opposite();
    let paired = d.smooth && !alt && other.is_inside(&mesh, d.node);
    if let Some(node) = mesh.nodes.get_mut(d.node) {
        let now = moved(*way.of(node));
        *way.of(node) = now;
        let long = now[0].hypot(now[1]);
        if paired && long > 0.0 {
            let [x, y] = *other.of(node);
            let keeps = x.hypot(y);
            *other.of(node) = near(now.map(|v| -v / long * keeps));
        }
    }
    mesh
}

/// The handles on both sides of a node lie on one line.
fn is_smooth(n: Node, way: Way) -> bool {
    let ([a, b], [c, d]) = (way.get(n), way.opposite().get(n));
    let size = a.hypot(b) * c.hypot(d);
    (a * d - b * c).abs() <= STRAIGHT * size && a * c + b * d < 0.0
}

/// Draws the mesh and acts on the pointer.
pub fn show(ui: &mut Ui, h: &mut Handles<'_>, of: Shown) {
    let Some(drawn) = h.drawn.layers.get(&of.layer) else {
        return;
    };
    let Some(e) = effect_of(drawn, of.effect) else {
        return;
    };
    let Some(mesh) = mesh_at(drawn, e, layer_time(drawn, h.t)) else {
        return;
    };
    let name = super::name(e).to_owned();
    let key = egui::Id::unique(("viewer_mesh", h.comp_id));
    let mut st: State = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    if st.of != Some((of.layer, of.effect)) {
        st = State {
            of: Some((of.layer, of.effect)),
            ..State::default()
        };
    }
    st.chosen.retain(|n| *n < mesh.nodes.len());

    let world = h.world(of.layer);
    let (min, scale) = (h.img.min, h.scale);
    let screen = |p: [f64; 2]| {
        let [x, y] = world.apply(p);
        min + Vec2::new(x as f32, y as f32) * scale
    };
    let clip = h.img.expand(200.0).intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(clip);
    lines(&painter, &mesh, &screen);

    let input = ui.input(|i| {
        let p = &i.pointer;
        let at = (p.press_origin(), p.interact_pos());
        (at, p.primary_down() || p.primary_released(), i.modifiers)
    });
    let ((press, pointer), held, m) = input;
    let on_layer = |q: Pos2| {
        let d = (q - min) / scale;
        let back = world.inverse()?;
        Some(back.apply([f64::from(d.x), f64::from(d.y)]))
    };
    let begin = |node: usize, way: Option<Way>| {
        Some(Drag {
            node,
            way,
            mesh: mesh.clone(),
            press: on_layer(press?)?,
            smooth: way.is_some_and(|w| is_smooth(mesh.nodes[node], w)),
            gesture: Gesture::fresh(),
        })
    };
    let id = |n: usize, part: usize| {
        egui::Id::unique(("viewer_mesh", h.comp_id, of.layer, of.effect, n, part))
    };
    let grip = |ui: &Ui, (at, reach): (Pos2, f32), id: egui::Id, label: &str, n: usize| {
        let r = Rect::from_center_size(at, Vec2::splat(2.0 * reach));
        let resp = ui.interact(r, id, Sense::click_and_drag());
        resp.widget_info(|| {
            let args = [("n", (n as i64 + 1).into()), ("name", name.as_str().into())];
            egui::WidgetInfo::labeled(egui::Role::Button, true, trf(label, &args))
        });
        resp.on_hover_cursor(egui::CursorIcon::Grab)
    };

    // The one patch of a mesh with a single cell shows all it has.
    let single = mesh.nodes.len() == 4;
    let mut reach = vec![NEAR; mesh.nodes.len()];
    for (n, node) in mesh.nodes.iter().enumerate() {
        if !single && !st.chosen.contains(&n) {
            continue;
        }
        let at = screen(node.at);
        for (part, way) in Way::ALL.into_iter().enumerate() {
            if !way.is_inside(&mesh, n) {
                continue;
            }
            let [x, y] = way.get(*node);
            let end = screen([node.at[0] + x, node.at[1] + y]);
            painter.line_segment([at, end], Stroke::new(1.0, ON_IMAGE.text));
            painter.circle_filled(end, 4.0, ON_IMAGE.base);
            painter.circle_filled(end, 3.0, LEMON);
            let half = ((end - at).length() / 2.0).clamp(NEAREST, NEAR);
            reach[n] = reach[n].min(half);
            let resp = grip(ui, (end, half), id(n, part + 1), way.label(), n);
            if resp.drag_started_by(egui::PointerButton::Primary) {
                st.drag = begin(n, Some(way));
            }
        }
    }
    // Over the handles: one that lies on its node does not hide it.
    for (n, node) in mesh.nodes.iter().enumerate() {
        let at = screen(node.at);
        if !clip.expand(NEAR).contains(at) {
            continue;
        }
        let on = st.chosen.contains(&n);
        let sq = Rect::from_center_size(at, Vec2::splat(7.0));
        let (fill, edge) = match on {
            true => (LEMON, ON_IMAGE.base),
            false => (ON_IMAGE.base, LEMON),
        };
        painter.rect_filled(sq, CornerRadius::ZERO, fill);
        let inside = egui::StrokeKind::Inside;
        painter.rect_stroke(sq, CornerRadius::ZERO, Stroke::new(1.0, edge), inside);
        let resp = grip(ui, (at, reach[n]), id(n, 0), "a11y-mesh-node", n);
        let drags = resp.drag_started_by(egui::PointerButton::Primary);
        if (resp.clicked() || drags) && !(drags && on) {
            let adds = m.shift || m.command;
            if adds && !drags && on {
                st.chosen.remove(&n);
            } else {
                if !adds {
                    st.chosen.clear();
                }
                st.chosen.insert(n);
            }
        }
        if drags {
            st.drag = begin(n, None);
        }
    }

    // The last move can come in the same frame as the release.
    if let (Some(d), Some(to), true) = (&st.drag, pointer.and_then(on_layer), held) {
        let next = dragged(d, &st.chosen, to, m.alt, m.shift);
        let commands = commands(h, of, next);
        if !commands.is_empty() {
            let label = "cmd-mesh".into();
            let all = Command::Batch { label, commands };
            h.edits.push((all, Some(d.gesture)));
        }
        ui.memory_mut(|m| m.stop_text_input());
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        st.drag = None;
    }
    ui.data_mut(|d| d.insert_temp(key, st));
}

/// The edges of all cells.
fn lines(painter: &egui::Painter, m: &Mesh, screen: &impl Fn([f64; 2]) -> Pos2) {
    let wide = m.across as usize + 1;
    for (n, a) in m.nodes.iter().enumerate() {
        for (way, next) in [(Way::Right, n + 1), (Way::Down, n + wide)] {
            let Some(b) = m.nodes.get(next).filter(|_| way.is_inside(m, n)) else {
                continue;
            };
            let end = |n: &Node, way: Way| {
                let [x, y] = way.get(*n);
                screen([n.at[0] + x, n.at[1] + y])
            };
            let points = [
                screen(a.at),
                end(a, way),
                end(b, way.opposite()),
                screen(b.at),
            ];
            painter.add(Shape::CubicBezier(
                egui::epaint::CubicBezierShape::from_points_stroke(
                    points,
                    false,
                    egui::Color32::TRANSPARENT,
                    Stroke::new(1.0, LEMON),
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(mesh: &Mesh, node: usize, way: Option<Way>) -> Drag {
        Drag {
            node,
            way,
            mesh: mesh.clone(),
            press: [0.0; 2],
            smooth: way.is_some_and(|w| is_smooth(mesh.nodes[node], w)),
            gesture: Gesture::fresh(),
        }
    }

    #[test]
    fn chosen_nodes_move_together_and_take_their_handles_along() {
        let m = Mesh::even(2, 2, [300.0, 300.0]);
        let chosen: BTreeSet<usize> = [3, 4].into();
        let next = dragged(&drag(&m, 4, None), &chosen, [10.0, -4.0], false, false);
        assert_eq!(next.nodes[4].at, [160.0, 146.0]);
        assert_eq!(next.nodes[3].at, [10.0, 146.0]);
        assert_eq!(next.nodes[4].left, m.nodes[4].left);
        assert_eq!(next.nodes[5], m.nodes[5]);
        // Straight to one side with Shift.
        let next = dragged(&drag(&m, 4, None), &chosen, [10.0, -4.0], false, true);
        assert_eq!(next.nodes[4].at, [160.0, 150.0]);
    }

    #[test]
    fn a_handle_turns_the_one_on_the_other_side() {
        let m = Mesh::even(2, 2, [300.0, 300.0]);
        let none = BTreeSet::new();
        let d = drag(&m, 4, Some(Way::Right));
        assert!(d.smooth);
        // It was 50 long and points down now.
        let next = dragged(&d, &none, [-50.0, 80.0], false, false);
        assert_eq!(next.nodes[4].right, [0.0, 80.0]);
        assert_eq!(next.nodes[4].left, [0.0, -50.0]);
        assert_eq!(next.nodes[4].up, m.nodes[4].up);
        // Alone with Alt, and a corner stays one without it.
        let corner = dragged(&d, &none, [-50.0, 80.0], true, false);
        assert_eq!(corner.nodes[4].left, m.nodes[4].left);
        let d = drag(&corner, 4, Some(Way::Right));
        assert!(!d.smooth);
        let next = dragged(&d, &none, [3.0, 0.0], false, false);
        assert_eq!(next.nodes[4].right, [3.0, 80.0]);
        assert_eq!(next.nodes[4].left, m.nodes[4].left);
        // At the edge there is nothing on the other side to turn.
        let d = drag(&m, 3, Some(Way::Right));
        let next = dragged(&d, &none, [0.0, 9.0], false, false);
        assert_eq!(next.nodes[3].left, m.nodes[3].left);
    }
}
