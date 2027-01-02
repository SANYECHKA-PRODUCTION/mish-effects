// SPDX-License-Identifier: GPL-3.0-only
//! Effects in the window: their names, the controls of their parameters, and new ones. The
//! panels are in `controls` (the effects of a layer) and `browser` (all there are, and the
//! presets). All of it follows from the descriptions in `mish-effects`.

pub mod browser;
pub mod controls;
mod curve;
pub mod mesh;
pub mod table;
mod wheel;

use crate::fields::Format;
use crate::i18n::tr;
use crate::widgets::Marks as _;
use egui::Ui;
use mish_anim::drawing::{self, DrawClip, Item};
use mish_core::effect::Effect;
use mish_core::property::Property;
use mish_core::value::Value;
use mish_core::{Command, Gesture, Id, Layer, LayerRef, Project};
use mish_effects::{Category, Description, Param, ParamKind, Unit};
use std::sync::LazyLock;

/// An effect with the keys of its names in the translations.
pub struct Named {
    pub of: &'static Description,
    pub key: &'static str,
    pub category: &'static str,
    pub params: Vec<NamedParam>,
}

pub struct NamedParam {
    pub of: &'static Description,
    pub param: &'static Param,
    pub key: &'static str,
    /// Those of what a menu has.
    pub items: Vec<&'static str>,
}

/// All effects. The keys are made once, for as long as the program runs.
pub static ALL: LazyLock<Vec<Named>> =
    LazyLock::new(|| mish_effects::ALL.iter().map(|d| named(d)).collect());

/// The key of a choice. The blending modes are called as those of layers.
pub fn item_key(param: &str, items: &[&str], item: &str) -> String {
    if items == mish_effects::MODE_NAMES {
        format!("blend-{}", item.replace('_', "-"))
    } else {
        format!("{param}-{item}")
    }
}

fn named(of: &'static Description) -> Named {
    let keep = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let params = of.params.iter().map(|param| {
        let key = keep(format!("effect-{}-{}", of.id, param.id));
        let items = match param.kind {
            ParamKind::Menu { items, .. } => items,
            _ => &[],
        };
        NamedParam {
            of,
            param,
            key,
            items: items
                .iter()
                .map(|i| keep(item_key(key, items, i)))
                .collect(),
        }
    });
    Named {
        of,
        key: keep(format!("effect-{}", of.id)),
        category: keep(format!("effects-category-{}", of.category.name())),
        params: params.collect(),
    }
}

pub fn find(kind: &str) -> Option<&'static Named> {
    ALL.iter().find(|n| n.of.id == kind)
}

/// What it is called to have chosen no other layer: an effect that goes by the picture of one
/// goes by its own then.
pub fn no_layer(key: &str) -> &'static str {
    let mut all = ALL.iter().filter(|n| n.params.iter().any(|p| p.key == key));
    let reads = all.any(|n| {
        use mish_effects::ParamKind::{ObjectLayer, Sound};
        let sounds = |p: &mish_effects::Param| matches!(p.kind, Sound | ObjectLayer);
        // Cards without one have nothing on their back.
        let bare = n.of.id == "cards";
        (n.of.param(mish_effects::PLACE.id).is_some() && !bare) || n.of.params.iter().any(sounds)
    });
    tr(if reads {
        "effects-this-layer"
    } else {
        "effects-no-layer"
    })
}

/// The parameter whose name has this key.
pub fn param(key: &str) -> Option<&'static NamedParam> {
    if !key.starts_with("effect-") {
        return None;
    }
    ALL.iter().flat_map(|n| &n.params).find(|p| p.key == key)
}

/// What an effect is called: by the user, or else what its kind is called. One that this
/// build does not have goes by its name in the project.
pub fn name(e: &Effect) -> &str {
    match (e.name.as_str(), find(&e.kind)) {
        ("", Some(n)) => tr(n.key),
        ("", None) => &e.kind,
        (own, _) => own,
    }
}

/// How the number of a parameter is shown and dragged. The whole slider is about 200 points.
pub fn format(p: &Param) -> Format {
    match p.kind {
        ParamKind::Number {
            range: [min, max],
            slider: [from, to],
            unit,
            ..
        } => {
            let suffix = match unit {
                Unit::None => "",
                Unit::Percent => " %",
                Unit::Degrees | Unit::Turns => "°",
                Unit::Pixels => " px",
            };
            let mut f = Format::plain((to - from) / 200.0).suffix(suffix);
            // Parts of a second: tenths would be too coarse.
            if unit == Unit::None && to - from <= 4.0 {
                f.decimals = 2;
            }
            f.range(min, max)
        }
        ParamKind::Angle { .. } => Format::plain(1.0).suffix("°"),
        ParamKind::Wheel => Format::plain(0.5).suffix(" %"),
        _ => Format::plain(1.0).suffix(" px"),
    }
}

/// A check mark, or a menu of choices. The new value.
pub fn choice(ui: &mut Ui, id: egui::Id, p: &NamedParam, now: u32, width: f32) -> Option<Value> {
    let name = tr(p.key);
    if let ParamKind::Switch { .. } = p.param.kind {
        let mut on = now != 0;
        let r = ui.check(&mut on, "");
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, now != 0, name));
        return r.clicked().then(|| Value::Enum(on.into()));
    }
    let mut chosen = None;
    let text = p.items.get(now as usize).map_or("", |key| tr(key));
    let text = crate::widgets::chosen(ui, text, width);
    let list = crate::widgets::as_wide(ui, width, |ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(text)
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                for (i, key) in (0..).zip(&p.items) {
                    if ui.selectable_label(i == now, tr(key)).clicked() && i != now {
                        chosen = Some(Value::Enum(i));
                    }
                }
            })
    });
    crate::focus::name(&list.response, name);
    chosen
}

/// What a parameter that is neither a number nor a choice is edited with.
pub fn special(
    ui: &mut Ui,
    id: egui::Id,
    p: &NamedParam,
    now: &Value,
    width: f32,
) -> Option<(Value, Option<Gesture>)> {
    match (p.param.kind, now) {
        (ParamKind::Curve, Value::Path(now)) => {
            let own = (p.of, p.param.id);
            let (v, g) = curve::button(ui, id, own.0, own.1, tr(p.key), now, width)?;
            Some((Value::Path(v), Some(g)))
        }
        (ParamKind::Wheel, Value::Vec2(now)) => {
            let (v, g) = wheel::button(ui, id, tr(p.key), *now, width)?;
            Some((Value::Vec2(v), Some(g)))
        }
        (ParamKind::Mesh { .. }, Value::Mesh(now)) => {
            let v = mesh::cells(ui, id, tr(p.key), now, width)?;
            Some((Value::Mesh(v), None))
        }
        (ParamKind::File, Value::Text(now)) => {
            let v = table::button(ui, tr(p.key), now, width)?;
            Some((Value::Text(v), None))
        }
        _ => None,
    }
}

/// A new effect for a layer whose picture fills `rect`, with some values that are not the usual.
pub fn fresh(d: &Description, rect: [f64; 4], set: &[(&str, Value)]) -> DrawClip {
    let mut own = defaults(d, rect);
    for (name, prop) in &mut own {
        if let Some((_, v)) = set.iter().find(|(n, _)| n == name) {
            prop.value = v.clone();
        }
    }
    let mut props = mish_core::property::PropGroup::default();
    for (name, prop) in own {
        props.insert(&[name.to_owned()], prop);
    }
    // It gets another id when it is put into a layer.
    DrawClip::of_effects(vec![(Effect::new(Id(1), d.id), props)])
}

/// The parameters of a new effect on a layer whose picture fills `rect`.
fn defaults(d: &Description, [l, t, r, b]: [f64; 4]) -> Vec<(&'static str, Property)> {
    let own = d.props([r - l, b - t]);
    let one = |p: &Param| {
        let mut prop = own.get(&[p.id.to_owned()])?.clone();
        // Points are parts of the picture, which does not begin at zero in a text.
        if let Value::Vec2(at) = &mut prop.value
            && matches!(p.kind, ParamKind::Point { .. })
        {
            let [x, y] = *at;
            *at = [x + l, y + t];
        }
        if let Value::Mesh(m) = &mut prop.value {
            *m = m.mapped([1.0, 0.0, l, 0.0, 1.0, t]);
        }
        Some((p.id, prop))
    };
    d.params.iter().filter_map(one).collect()
}

/// The command that gives an effect its first values again, without keyframes. Parameters
/// that an older version did not have come in with it. None if nothing changes.
pub fn reset(at: LayerRef, l: &Layer, id: Id, rect: [f64; 4]) -> Option<Command> {
    let of = find(&drawing::effect(l, id)?.kind)?.of;
    let mut commands = Vec::new();
    for (name, prop) in defaults(of, rect) {
        let path = Effect::prop(id, name);
        match l.props.get(&path) {
            Some(now) if *now == prop => {}
            Some(_) => commands.push(Command::SetProperty { at, path, prop }),
            None => commands.push(Command::InsertProperty { at, path, prop }),
        }
    }
    (!commands.is_empty()).then(|| Command::Batch {
        label: "cmd-reset-effect".into(),
        commands,
    })
}

/// The parameters that this effect does not have in the project, for an older version of the
/// program put it there: their paths and first values, which are what it is drawn with.
pub fn later(
    l: &Layer,
    e: &Effect,
    rect: impl FnOnce() -> [f64; 4],
) -> Vec<(Vec<String>, Property)> {
    let Some(known) = find(&e.kind) else {
        return Vec::new();
    };
    let there = |id: &str| l.props.get(&Effect::prop(e.id, id)).is_some();
    if known.params.iter().all(|n| there(n.param.id)) {
        return Vec::new();
    }
    let all = defaults(known.of, rect()).into_iter();
    all.filter(|(id, _)| !there(id))
        .map(|(id, prop)| (Effect::prop(e.id, id), prop))
        .collect()
}

/// The command, and before it those parameters it is about that the project does not have yet, see
/// [`later`].
pub fn complete(p: &Project, command: Command) -> Command {
    let mut missing = Vec::new();
    gather(p, &command, &mut missing);
    if missing.is_empty() {
        return command;
    }
    let label = command.label();
    let mut commands = missing;
    commands.push(command);
    Command::Batch { label, commands }
}

fn gather(p: &Project, command: &Command, missing: &mut Vec<Command>) {
    let (at, path) = match command {
        Command::Batch { commands, .. } => {
            for c in commands {
                gather(p, c, missing);
            }
            return;
        }
        Command::SetValue { at, path, .. }
        | Command::SetKey { at, path, .. }
        | Command::SetExpression { at, path, .. }
        | Command::SetProperty { at, path, .. } => (*at, path),
        _ => return,
    };
    let Some(Item::Effect(id)) = Item::of(path) else {
        return;
    };
    let Some(c) = p.comp(at.comp) else { return };
    let Some(l) = c
        .layers
        .get(&at.layer)
        .filter(|l| l.props.get(path).is_none())
    else {
        return;
    };
    let same = |c: &Command| matches!(c, Command::InsertProperty { at: a, path: b, .. } if *a == at && b == path);
    if missing.iter().any(same) {
        return;
    }
    let Some(e) = drawing::effect(l, id) else {
        return;
    };
    let rect = || crate::handles::source_rect(p, c, l, mish_core::Time(0)).unwrap_or_default();
    let new = later(l, e, rect).into_iter().find(|(own, _)| own == path);
    missing.extend(new.map(|(path, prop)| Command::InsertProperty { at, path, prop }));
}

/// Something of the Effects & Presets panel: what is applied, and what is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    /// By the name of its kind.
    Effect(&'static str),
    /// By its place in the list.
    Preset(usize),
}

/// Where something is put that was not meant for the selected layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub layer: Id,
    /// The place among the effects of the layer; none for after the selected ones.
    pub index: Option<usize>,
}

/// Whether an effect would do something on this layer. One without a picture can still have
/// the values that expressions read. Without a `what`: whether any effect would.
pub fn fits(project: &Project, l: &Layer, what: Option<What>) -> bool {
    let control = |kind| find(kind).is_some_and(|n| n.of.category == Category::Control);
    crate::timeline::has_picture(project, l)
        || match what {
            None | Some(What::Preset(_)) => true,
            Some(What::Effect(kind)) => control(kind) || shows_sound_of(project, l, kind),
        }
}

/// Whether the layer is only heard, and this effect shows what is heard: it gets a layer of its
/// own for that.
pub fn shows_sound_of(project: &Project, l: &Layer, kind: &str) -> bool {
    use crate::timeline::{has_picture, offers};
    let sound = |p: &Param| p.kind == ParamKind::Sound;
    !has_picture(project, l)
        && offers(project, l, mish_core::layer::Switch::Audio)
        && find(kind).is_some_and(|n| n.of.params.iter().any(sound))
}

/// The effects that fit, by category, as menus. The one that was clicked.
pub fn menu(ui: &mut Ui, fits: impl Fn(What) -> bool) -> Option<&'static Named> {
    let mut chosen = None;
    let mut last: Option<Category> = None;
    let fits = |n: &&Named| fits(What::Effect(n.of.id));
    for n in ALL.iter().filter(fits) {
        // They stand together: the list is in the order of the categories.
        let known = last.replace(n.of.category) == Some(n.of.category);
        if known {
            continue;
        }
        ui.menu_button(tr(n.category), |ui| {
            ui.set_min_width(180.0);
            let same = |o: &&Named| o.of.category == n.of.category;
            for n in ALL.iter().filter(same).filter(fits) {
                if ui.button(tr(n.key)).clicked() {
                    chosen = Some(n);
                    ui.close();
                }
            }
        });
    }
    chosen
}

/// Something from the panel is dragged over `area`: what, and whether it was let go there.
pub fn dragged_over(ui: &Ui, area: egui::Rect) -> Option<(What, egui::Pos2, bool)> {
    let what = *egui::DragAndDrop::payload::<What>(ui.ctx())?;
    let at = ui.input(|i| i.pointer.interact_pos())?;
    let dropped = ui.input(|i| i.pointer.primary_released());
    ui.rect_contains_pointer(area)
        .then_some((what, at, dropped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::Change;
    use egui_kittest::{Harness, kittest::Queryable as _};
    use mish_core::layer::LayerKind;
    use mish_core::{Time, property::Keyframe};

    fn layer() -> Layer {
        Layer::new("l", LayerKind::Null, Time::ZERO, Time(1000))
    }

    #[test]
    fn names_come_from_the_user_or_the_kind() {
        let mut e = Effect::new(Id(1), "tint");
        assert_eq!(name(&e), tr("effect-tint"));
        e.name = "Night".into();
        assert_eq!(name(&e), "Night");
        assert_eq!(name(&Effect::new(Id(1), "org.example.x")), "org.example.x");
        assert_eq!(
            param("effect-tint-amount").map(|p| p.param.id),
            Some("amount")
        );
        assert!(param("effect-tint").is_none() && param("prop-scale").is_none());
    }

    #[test]
    fn a_reset_brings_back_values_and_what_is_missing() {
        let mut l = layer();
        let d = find("tint").expect("built in").of;
        let clip = fresh(d, [10.0, 20.0, 110.0, 70.0], &[]);
        let (e, own) = clip.effects()[0].clone();
        l.effects.push_back(e);
        for (p, prop) in own.walk() {
            l.props.insert(&Effect::prop(Id(1), &p[0]), prop.clone());
        }
        let (comp, layer) = (Id(5), Id(6));
        let at = LayerRef { comp, layer };
        let rect = [0.0; 4];
        assert_eq!(reset(at, &l, Id(1), rect), None, "it is as it was");
        let amount = Effect::prop(Id(1), "amount");
        let mut p = Property::new(Value::Scalar(100.0));
        p.set_key(Keyframe::linear(Time(5), Value::Scalar(1.0), 1));
        l.props.insert(&amount, p);
        l.props.remove(&Effect::prop(Id(1), "white"));
        let Some(Command::Batch { commands, .. }) = reset(at, &l, Id(1), rect) else {
            panic!("there is something to do");
        };
        assert!(matches!(&commands[..], [
            Command::InsertProperty { .. },
            Command::SetProperty { prop, .. },
        ] if !prop.is_animated()));
    }

    static SAMPLE: Description = Description {
        id: "sample",
        category: Category::Blur,
        params: &[
            Param::new("on", ParamKind::Switch { default: false }),
            Param::new(
                "way",
                ParamKind::Menu {
                    default: 0,
                    items: &["left", "right"],
                },
            ),
            Param::new(
                "place",
                ParamKind::Point {
                    default: [0.5, 0.5],
                },
            ),
        ],
        shader: "",
        covers: mish_effects::same,
        reads: mish_effects::same,
        passes: |_, _| Vec::new(),
    };

    #[test]
    fn points_begin_in_the_middle_of_the_picture() {
        let all = defaults(&SAMPLE, [10.0, -40.0, 110.0, 20.0]);
        assert_eq!(all[2].1.value, Value::Vec2([60.0, -10.0]));
    }

    #[test]
    fn switches_and_menus_are_chosen_with_a_click() {
        let state = (0u32, 0u32);
        let mut h = Harness::builder().build_ui_state(
            |ui, (on, way): &mut (u32, u32)| {
                let n = named(&SAMPLE);
                for (p, now) in n.params.iter().zip([on, way]) {
                    let id = egui::Id::unique(p.param.id);
                    if let Some(Value::Enum(v)) = choice(ui, id, p, *now, 120.0) {
                        *now = v;
                    }
                }
            },
            state,
        );
        // Without a translation a name is its key.
        h.get_by_label("effect-sample-on").click();
        h.run_steps(2);
        assert_eq!(*h.state(), (1, 0));
        h.get_by_label("effect-sample-way").click();
        h.run_steps(3);
        h.get_by_label("effect-sample-way-right").click();
        h.run_steps(3);
        assert_eq!(*h.state(), (1, 1));
        h.get_by_label("effect-sample-on").click();
        h.run_steps(2);
        assert_eq!(*h.state(), (0, 1));
    }

    #[test]
    fn no_layer_is_called_what_it_does() {
        assert_eq!(
            no_layer("effect-gradient_wipe-map"),
            tr("effects-this-layer")
        );
        assert_eq!(no_layer("effect-cards-back"), tr("effects-no-layer"));
    }

    #[test]
    fn numbers_stay_in_the_range_of_the_parameter() {
        let p = param("effect-tint-amount").expect("there").param;
        assert_eq!(format(p).text(40.0), "40 %");
        let mut h = Harness::builder().build_ui_state(
            |ui, out: &mut Vec<Change>| {
                let id = egui::Id::unique("n");
                let c = crate::fields::number(ui, id, 40.0, format(p), 100.0, false, "n");
                out.extend(c);
            },
            Vec::new(),
        );
        h.get_by_label("n").click();
        h.run_steps(2);
        h.event(egui::Event::Text("900".into()));
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().last().map(|c| c.value), Some(100.0));
    }
}
