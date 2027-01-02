// SPDX-License-Identifier: GPL-3.0-only
//! The brush and the eraser: a drag leaves a stroke on the selected layer, or on a new one if none is
//! selected, and is one step to undo.

use super::*;
use crate::i18n::trf;
use crate::items::Maker;
use mish_core::Time;
use mish_core::effect::Effect;
use mish_core::layer::LayerKind;
use mish_core::paint::{PAINT, Stroke as Painted, Tool as Kind};
use mish_core::property::path;
use mish_vector::geometry::largest_scale;
use mish_vector::hand::Hand;

/// How far a stroke may go from where the pointer went, in points on the screen.
const NEAR_THE_HAND: f64 = 0.75;

const WIDEST: f64 = 10_000.0;

/// The end of a brush: how wide it is in pixels of the layer, and how soft and how strong in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    pub width: f64,
    pub softness: f64,
    pub opacity: f64,
}

const TIP: Tip = Tip {
    width: 20.0,
    softness: 20.0,
    opacity: 100.0,
};

/// What the next strokes are like. Each tool keeps its own tip.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub color: [f64; 4],
    pub brush: Tip,
    pub eraser: Tip,
}

impl Default for Paint {
    fn default() -> Paint {
        Paint {
            color: [0.85, 0.32, 0.27, 1.0],
            brush: TIP,
            eraser: TIP,
        }
    }
}

impl Paint {
    /// The tip of a tool that paints.
    pub fn tip(&mut self, tool: Tool) -> Option<&mut Tip> {
        match tool {
            Tool::Brush => Some(&mut self.brush),
            Tool::Eraser => Some(&mut self.eraser),
            _ => None,
        }
    }
}

impl Tip {
    /// What the keys do with it.
    pub fn step(&mut self, a: Action) {
        let soft = |v: f64| v.clamp(0.0, 100.0);
        match a {
            // A tenth, and at least a pixel.
            Action::BrushLarger => self.width = (self.width * 1.1).max(self.width + 1.0).round(),
            Action::BrushSmaller => self.width = (self.width / 1.1).min(self.width - 1.0).round(),
            Action::BrushSofter => self.softness = soft(self.softness + 10.0),
            Action::BrushHarder => self.softness = soft(self.softness - 10.0),
            _ => {}
        }
        self.width = self.width.clamp(1.0, WIDEST);
    }
}

/// What is painted on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    /// A new layer, as large as the composition.
    New,
    /// A layer, and its effect that gets the stroke. None: a new one.
    On(Id, Option<Id>),
}

/// A stroke on its way.
#[derive(Clone, Debug)]
pub(super) struct Stroking {
    hand: Hand,
    target: Target,
    /// From the composition to the layer.
    back: Affine,
    /// Once it is in the project.
    made: Option<(Id, Item)>,
    gesture: Gesture,
}

/// A drag that changes the tip: to the sides how wide it is, up and down how soft.
#[derive(Clone, Copy, Debug)]
pub(super) struct Resize {
    from: Pos2,
    was: Tip,
    /// Points on the screen to a pixel of the layer.
    scale: f64,
}

/// What would be painted on: the topmost selected layer. None if that is locked.
fn target(h: &Handles<'_>) -> Option<Target> {
    let mut layers = h.comp.layers_in_order();
    let Some((id, l)) = layers.find(|(id, _)| h.st.selected.contains(id)) else {
        return Some(Target::New);
    };
    if l.switches.lock {
        return None;
    }
    if !crate::timeline::has_picture(h.project, l) {
        return Some(Target::New);
    }
    // The effect that is selected, or has the selected stroke, or the last one.
    let chosen = h.st.items_of(id, l).into_iter().find_map(|i| match i {
        Item::Effect(e) | Item::Stroke(e, _) => Some(e),
        _ => None,
    });
    let paints = |e: &&Effect| e.kind == PAINT && e.enabled;
    let own = l
        .effects
        .iter()
        .filter(paints)
        .find(|e| Some(e.id) == chosen);
    let own = own.or_else(|| l.effects.iter().rev().find(paints));
    Some(Target::On(id, own.map(|e| e.id)))
}

/// From what is painted on to the composition.
fn space(h: &Handles<'_>, t: Target) -> Affine {
    match t {
        Target::New => Affine::IDENTITY,
        Target::On(id, _) => affine(&h.world(id)),
    }
}

/// Where the pointer has been since the last frame while its button was down, in order: it goes
/// through more places than there are frames. `begins` if it was pressed in this one.
fn trail(ui: &Ui, begins: bool) -> Vec<Pos2> {
    ui.input(|i| {
        let mut down = !begins;
        let mut out = Vec::new();
        for e in &i.events {
            match e {
                egui::Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    if down || *pressed {
                        out.push(*pos);
                    }
                    down = *pressed;
                }
                egui::Event::PointerMoved(pos) if down => out.push(*pos),
                _ => {}
            }
        }
        out
    })
}

pub(super) fn input(ui: &Ui, area: &Response, h: &mut Handles<'_>, tool: Tool) -> bool {
    if h.drawing.grab.is_none() && finished(ui, h).1 {
        h.drawing.take(Tool::Select);
        return true;
    }
    let target = target(h);
    if area.hovered() && target.is_none() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
    }
    let (Some(q), Some(target)) = (pressed(ui, area), target) else {
        return true;
    };
    let space = space(h, target);
    let scale = largest_scale(h.to_screen() * space);
    let Some(back) = inverse(&space).filter(|_| scale > 0.0) else {
        return true;
    };
    if ui.input(|i| i.modifiers.command) {
        let was = h.drawing.paint.tip(tool).copied().unwrap_or(TIP);
        h.drawing.grab = Some(Grab::Resize(Resize {
            from: q,
            was,
            scale,
        }));
        return true;
    }
    let at = back * h.under(q);
    h.drawing.grab = Some(Grab::Paint(Box::new(Stroking {
        hand: Hand::new([at.x, at.y], 1.0, NEAR_THE_HAND / scale),
        target,
        back,
        made: None,
        gesture: Gesture::fresh(),
    })));
    true
}

pub(super) fn resize(h: &mut Handles<'_>, r: &Resize, q: Pos2) {
    let by = q - r.from;
    let tool = h.drawing.tool;
    if let Some(tip) = h.drawing.paint.tip(tool) {
        // The ring goes with the pointer.
        let width = r.was.width + 2.0 * f64::from(by.x) / r.scale;
        tip.width = width.round().clamp(1.0, WIDEST);
        tip.softness = (r.was.softness - f64::from(by.y) * 0.5)
            .round()
            .clamp(0.0, 100.0);
    }
}

pub(super) fn drag(ui: &Ui, h: &mut Handles<'_>, s: &mut Stroking) {
    for q in trail(ui, s.made.is_none()) {
        let at = s.back * h.under(q);
        s.hand.go([at.x, at.y], 1.0);
    }
    let path = s.hand.path();
    let Some((layer, item)) = s.made else {
        s.made = make(h, s, path);
        return;
    };
    let name = item.prop(props::PATH);
    let l = h.comp.layers.get(&layer);
    let now = l.and_then(|l| l.props.get(&name));
    if now.is_some_and(|p| p.value != Value::Path(path.clone())) {
        let set = Command::SetValue {
            at: h.at(layer),
            path: name,
            value: Value::Path(path),
        };
        h.edits.push((set, Some(s.gesture)));
    }
}

/// Add the stroke to the project and select it.
fn make(h: &mut Handles<'_>, s: &Stroking, line: BezierPath) -> Option<(Id, Item)> {
    let tool = h.drawing.tool;
    let (kind, name) = match tool {
        Tool::Eraser => (Kind::Eraser, "paint-eraser"),
        _ => (Kind::Brush, "paint-brush"),
    };
    let tip = *h.drawing.paint.tip(tool)?;
    let mut own = Painted::props(kind, line);
    let mut set = |name: &str, v: Value| own.insert(&[name.to_owned()], Property::new(v));
    set(props::STROKE_WIDTH, Value::Scalar(tip.width));
    set(props::SOFTNESS, Value::Scalar(tip.softness));
    set(props::OPACITY, Value::Scalar(tip.opacity));
    if kind == Kind::Brush {
        set(props::COLOR, Value::Color(h.drawing.paint.color));
    }
    let paints = mish_effects::find(PAINT)?.props([0.0; 2]);
    let next = h.project.peek_id();
    let style = h.drawing.style;
    let (command, layer, item) = match s.target {
        Target::New => {
            let mut maker = Maker::new(Id(next.0 + 1), None, style);
            let (effect, mut stroke) = (maker.id(), Painted::new(maker.id(), kind));
            stroke.name = maker.name(name);
            let item = Item::Stroke(effect, stroke.id);
            let mut l = empty_layer(h.comp);
            l.effects.push_back(Effect {
                strokes: [stroke].into_iter().collect(),
                ..Effect::new(effect, PAINT)
            });
            for (path, prop) in paints.walk() {
                l.props
                    .insert(&Effect::prop(effect, &path[0]), prop.clone());
            }
            for (path, prop) in own.walk() {
                l.props.insert(&item.prop(&path[0]), prop.clone());
            }
            let add = Command::AddLayer {
                comp: h.comp_id,
                id: next,
                index: 0,
                layer: Box::new(l),
            };
            (add, next, item)
        }
        Target::On(layer, effect) => {
            let l = h.comp.layers.get(&layer)?;
            let at = h.at(layer);
            let mut maker = Maker::new(next, Some(l), style);
            let mut commands = Vec::new();
            let effect = effect.unwrap_or_else(|| {
                let effect = Effect::new(maker.id(), PAINT);
                let id = effect.id;
                commands.push(Command::AddEffect {
                    at,
                    index: l.effects.len(),
                    effect,
                    props: paints,
                });
                id
            });
            let mut stroke = Painted::new(maker.id(), kind);
            stroke.name = maker.name(name);
            let item = Item::Stroke(effect, stroke.id);
            commands.push(Command::AddStroke {
                at,
                effect,
                index: 0,
                stroke,
                props: own,
            });
            let label = "cmd-new-stroke".into();
            (Command::Batch { label, commands }, layer, item)
        }
    };
    h.edits.push((command, Some(s.gesture)));
    // Selected, so that it can be changed or deleted at once. The list does not go there: with
    // every stroke it would.
    if s.target == Target::New {
        h.st.choose([layer]);
    }
    h.st.clear_parts();
    h.st.items.insert((layer, item));
    Some((layer, item))
}

/// A layer that is as large as the composition and has nothing on it yet.
fn empty_layer(c: &mish_core::Comp) -> Layer {
    let taken = |n: &String| c.layers.values().any(|l| l.name == *n);
    let named = |n: i64| trf("paint-layer-name", &[("n", n.into())]);
    let name = (1..).map(named).find(|n| !taken(n)).unwrap_or_default();
    let cs = &c.settings;
    let kind = LayerKind::Solid {
        color: [0.0; 4],
        width: cs.width,
        height: cs.height,
    };
    let mut l = Layer::new(name, kind, Time::ZERO, cs.duration);
    // It turns and grows around its middle.
    let middle = [f64::from(cs.width) / 2.0, f64::from(cs.height) / 2.0, 0.0];
    for name in [props::ANCHOR, props::POSITION] {
        if let Some(p) = l.props.get_mut(&path(&[props::TRANSFORM, name])) {
            p.value = Value::Vec3(middle);
        }
    }
    l
}

/// The ring that the next stroke would cover, in place of the pointer, and inside it a fainter one
/// where the softness begins.
pub(super) fn ring(ui: &Ui, area: &Response, h: &mut Handles<'_>) {
    let tool = h.drawing.tool;
    let (Some(target), Some(tip)) = (target(h), h.drawing.paint.tip(tool).copied()) else {
        return;
    };
    let at = match &h.drawing.grab {
        // It grows around the place where it was taken.
        Some(Grab::Resize(r)) => Some(r.from),
        _ => ui.input(|i| i.pointer.hover_pos()),
    };
    let over = area.contains_pointer() || h.drawing.grab.is_some();
    let Some(at) = at.filter(|_| over) else {
        return;
    };
    let c = (h.to_screen() * space(h, target)).as_coeffs();
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let round = |radius: f64| -> Vec<Pos2> {
        let one = |i: u32| {
            let a = f64::from(i) / 64.0 * std::f64::consts::TAU;
            let (x, y) = (radius * a.cos(), radius * a.sin());
            let by = [c[0] * x + c[2] * y, c[1] * x + c[3] * y];
            at + Vec2::new(by[0] as f32, by[1] as f32)
        };
        (0..64).map(one).collect()
    };
    let line = |points: Vec<Pos2>, strong: f32| {
        // Seen on any picture: a light line in a dark one.
        let dark = egui::Color32::BLACK.gamma_multiply(0.5 * strong);
        painter.add(egui::Shape::closed_line(
            points.clone(),
            Stroke::new(3.0, dark),
        ));
        let light = egui::Color32::WHITE.gamma_multiply(strong);
        painter.add(egui::Shape::closed_line(points, Stroke::new(1.0, light)));
    };
    let radius = tip.width / 2.0;
    let outer = round(radius);
    let size = Rect::from_points(&outer).size().min_elem();
    let inner = radius * (1.0 - tip.softness / 100.0);
    if size < 6.0 {
        // Too small to see what it covers.
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        return;
    }
    line(outer, 1.0);
    if inner > 0.0 && tip.softness > 0.0 {
        line(round(inner), 0.4);
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
}

/// The button with the tip of the tool, and its numbers under it.
pub(super) fn tip_button(ui: &mut Ui, tip: &mut Tip) {
    let p = widgets::palette(ui);
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(4), p.hover);
    }
    // Larger by its logarithm: a brush may have thousands of pixels.
    let radius = (tip.width.log2() as f32).clamp(1.5, 9.0);
    let soft = tip.softness as f32 / 100.0;
    let painter = ui.painter();
    painter.circle_filled(r.center(), radius, p.text.gamma_multiply(1.0 - 0.6 * soft));
    painter.circle_filled(r.center(), radius * (1.0 - soft), p.text);
    let label = tr("tool-tip");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let resp = resp.on_hover_text(label);
    egui::Popup::menu(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            egui::Grid::new("tool_tip").num_columns(2).show(ui, |ui| {
                for (key, v) in [
                    ("prop-stroke-width", &mut tip.width),
                    ("prop-softness", &mut tip.softness),
                    ("prop-opacity", &mut tip.opacity),
                ] {
                    let (name, fmt) = (tr(key), crate::properties::format_of(key));
                    ui.label(name);
                    let id = egui::Id::unique(("tool_tip", key));
                    if let Some(c) = crate::fields::number(ui, id, *v, fmt, 64.0, false, name) {
                        *v = c.value;
                    }
                    ui.end_row();
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_change_a_tip_by_a_tenth_and_at_least_a_pixel() {
        let mut t = Tip { width: 3.0, ..TIP };
        t.step(Action::BrushLarger);
        assert_eq!(t.width, 4.0);
        t.width = 200.0;
        t.step(Action::BrushLarger);
        assert_eq!(t.width, 220.0);
        t.step(Action::BrushSmaller);
        assert_eq!(t.width, 200.0);
        for _ in 0..200 {
            t.step(Action::BrushSmaller);
            t.step(Action::BrushHarder);
        }
        assert_eq!((t.width, t.softness), (1.0, 0.0));
        for _ in 0..200 {
            t.step(Action::BrushLarger);
            t.step(Action::BrushSofter);
        }
        assert_eq!((t.width, t.softness), (WIDEST, 100.0));
    }
}
