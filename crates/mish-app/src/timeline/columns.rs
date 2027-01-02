// SPDX-License-Identifier: GPL-3.0-only
//! The columns of the layer list: the switches before and after the name, the label, and
//! the blending mode, matte and parent. A control in the row of a selected layer is about
//! all selected layers.

use super::menus::{self, Picker};
use super::*;
use crate::bin::{Bin, Press};
use crate::settings::Columns;
use mish_core::layer::{BlendMode, MatteMode};
use mish_core::project::ItemKind;
use mish_core::{LayerKind, Project};

/// A switch: its icons when it is on and off, and what it does.
type SwitchCell = (Switch, Icon, Icon, &'static str);

/// Before the name.
const FIRST: [SwitchCell; 4] = [
    (Switch::Visible, Icon::Eye, Icon::EyeOff, "switch-video"),
    (Switch::Audio, Icon::Sound, Icon::SoundOff, "switch-sound"),
    (Switch::Solo, Icon::Solo, Icon::Solo, "switch-solo"),
    (Switch::Lock, Icon::Lock, Icon::Unlock, "switch-lock"),
];

/// After the name.
const SECOND: [SwitchCell; 6] = [
    (Switch::Shy, Icon::Shy, Icon::Shy, "switch-shy"),
    (
        Switch::Collapse,
        Icon::Collapse,
        Icon::Collapse,
        "switch-collapse",
    ),
    (
        Switch::MotionBlur,
        Icon::MotionBlur,
        Icon::MotionBlur,
        "switch-motion-blur",
    ),
    (
        Switch::FrameBlend,
        Icon::FrameBlend,
        Icon::FrameBlend,
        "switch-frame-blend",
    ),
    (
        Switch::Adjustment,
        Icon::Adjustment,
        Icon::Adjustment,
        "switch-adjustment",
    ),
    (Switch::Guide, Icon::Guide, Icon::Guide, "switch-guide"),
];

/// Width of one switch.
pub(super) const CELL: f32 = 20.0;
/// Middle of the chevron, right edge of the number, middle of the label and of the kind.
pub(super) const CHEVRON: f32 = 88.0;
pub(super) const NUMBER: f32 = 118.0;
const LABEL: f32 = 125.0;
pub(super) const KIND: f32 = 139.0;
/// Where the name begins.
const NAME: f32 = 148.0;
/// Width of the blending mode, the matte and the parent, each.
const PICK: f32 = 84.0;
const GAP: f32 = 4.0;
/// Width of the time a layer takes.
const TIME: f32 = 52.0;
/// The button that deletes the layer, at the end, and the room around it.
const BIN: f32 = CELL + 2.0 * GAP;
/// The name keeps this much when there is little room; columns give way.
const NAME_MIN: f32 = 60.0;

/// Where the columns are, from the left edge of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub width: f32,
    pub name: [f32; 2],
    switches: Option<f32>,
    modes: Option<f32>,
    times: Option<f32>,
    bin: Option<f32>,
}

pub(super) fn layout(full: f32, c: &Columns) -> Layout {
    let switches = GAP + CELL * SECOND.len() as f32;
    let modes = GAP + PICK * 3.0;
    let mut wanted = NAME + c.names.max(NAME_MIN) + GAP + BIN;
    for (on, w) in [(c.switches, switches), (c.modes, modes), (c.times, TIME)] {
        wanted += if on { w } else { 0.0 };
    }
    let width = wanted.max(LIST).min(full * 0.6);
    // The times are shown for a while, to look at them: they give way last. Before them the
    // button that deletes, for which there is a key.
    let timed = c.times && width - GAP - TIME - NAME >= NAME_MIN;
    let taken = if timed { TIME } else { 0.0 };
    let bin = width - GAP - taken - BIN - NAME >= NAME_MIN;
    let edge = if bin { width - BIN } else { width };
    let right = edge - taken;
    let mut end = right - GAP;
    let mut place = |on: bool, w: f32| {
        let fits = on && end - w - NAME >= NAME_MIN;
        fits.then(|| {
            end -= w;
            end + GAP
        })
    };
    // The switches keep their place longer, so they are asked first; the modes are the
    // last column all the same.
    let has_switches = place(c.switches, switches).is_some();
    let modes_at = place(c.modes, modes);
    let name_end = end;
    let switches_at = has_switches.then_some(name_end + GAP);
    Layout {
        width,
        name: [NAME, name_end],
        switches: switches_at,
        modes: modes_at.map(|_| right - GAP - PICK * 3.0),
        times: timed.then_some(right),
        bin: bin.then_some(edge),
    }
}

/// Whether the layer has a picture, and whether it can have sound.
fn media(project: &Project, l: &Layer) -> (bool, bool) {
    match &l.kind {
        LayerKind::Footage { item } => match project.items.get(item).map(|i| &i.kind) {
            Some(ItemKind::Footage(f)) => f
                .meta
                .as_ref()
                .map_or((true, true), |m| (m.has_video, m.has_audio)),
            _ => (true, true),
        },
        LayerKind::Comp { .. } => (true, true),
        LayerKind::Null | LayerKind::Camera { .. } | LayerKind::Light { .. } => (false, false),
        LayerKind::Solid { .. }
        | LayerKind::Text { .. }
        | LayerKind::Shape
        | LayerKind::Model { .. } => (true, false),
    }
}

/// Whether the layer is drawn, so that it can blend, have a matte and be one.
pub fn has_picture(project: &Project, l: &Layer) -> bool {
    media(project, l).0
}

/// Whether a switch does something for the layer.
pub fn offers(project: &Project, l: &Layer, s: Switch) -> bool {
    let (picture, sound) = media(project, l);
    match s {
        Switch::Visible => picture || !sound,
        Switch::Audio => sound,
        Switch::Solo | Switch::Lock | Switch::Shy => true,
        Switch::Collapse => matches!(l.kind, LayerKind::Comp { .. }),
        Switch::MotionBlur | Switch::Adjustment | Switch::Guide => picture,
        // Compositions are drawn at any time there is, and a still is always the same.
        Switch::FrameBlend | Switch::FrameMotion => match &l.kind {
            LayerKind::Footage { item } => match project.items.get(item).map(|i| &i.kind) {
                Some(ItemKind::Footage(f)) => {
                    let meta = f.meta.as_ref();
                    meta.is_some_and(|m| m.has_video && !m.still && m.frames > 1)
                }
                _ => false,
            },
            _ => false,
        },
        // There is no 3D yet.
        Switch::ThreeD => false,
    }
}

/// Set a switch of the layers that have it.
pub fn switch_command(
    comp_id: Id,
    project: &Project,
    comp: &Comp,
    layers: &BTreeSet<Id>,
    switch: Switch,
    on: bool,
) -> Option<Command> {
    let changes = |id: &&Id| {
        let l = comp.layers.get(*id);
        l.is_some_and(|l| l.switches.get(switch) != on && offers(project, l, switch))
    };
    let set = |id: &Id, switch: Switch, on: bool| {
        let at = LayerRef {
            comp: comp_id,
            layer: *id,
        };
        Command::SetSwitch { at, switch, on }
    };
    let mut commands: Vec<Command> = Vec::new();
    for id in layers.iter().filter(changes) {
        commands.push(set(id, switch, on));
        // Frames from the motion are a way to blend them: there is not one without the other.
        let with = match (switch, on) {
            (Switch::FrameBlend, false) => Switch::FrameMotion,
            (Switch::FrameMotion, _) => Switch::FrameBlend,
            _ => continue,
        };
        let own = comp.layers.get(id).map(|l| l.switches.get(with));
        if own.is_some_and(|own| own != on) {
            commands.push(set(id, with, on));
        }
    }
    if commands.is_empty() {
        return None;
    }
    // The first layer to be blurred: without the composition's own switch nothing would
    // happen.
    let blur = switch == Switch::MotionBlur && on;
    if blur && !comp.layers.values().any(|l| l.switches.motion_blur) {
        commands.extend(motion_blur_command(comp_id, comp, true));
    }
    Some(Command::Batch {
        label: "cmd-layer-switch".into(),
        commands,
    })
}

/// Motion blur of the whole composition, for the layers that have it on.
pub fn motion_blur_command(comp_id: Id, comp: &Comp, on: bool) -> Option<Command> {
    let mut settings = comp.settings.clone();
    settings.motion_blur.enabled = on;
    (settings != comp.settings).then_some(Command::SetCompSettings {
        comp: comp_id,
        settings,
    })
}

/// The layers a control in the row of `id` is about.
pub(super) fn about(st: &TimelineState, id: Id) -> BTreeSet<Id> {
    if st.selected.contains(&id) {
        st.selected.clone()
    } else {
        [id].into()
    }
}

/// Everything in the row of a layer but its number, kind and name.
pub(super) fn cells(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    row: Rect,
    lay: &Layout,
) {
    let cell = |x: f32, w: f32| {
        Rect::from_min_size(pos2(row.left() + x, row.top()), Vec2::new(w, row.height()))
    };
    for (i, s) in FIRST.iter().enumerate() {
        switch_ui(ui, st, cx, id, l, s, cell(i as f32 * CELL, CELL));
    }
    label_ui(ui, st, cx, id, l, cell(LABEL - 6.0, 12.0));
    if let Some(x) = lay.switches {
        for (i, s) in SECOND.iter().enumerate() {
            switch_ui(ui, st, cx, id, l, s, cell(x + i as f32 * CELL, CELL));
        }
    }
    if let Some(x) = lay.modes {
        for (i, what) in Picker::COLUMNS.into_iter().enumerate() {
            let r = cell(x + i as f32 * PICK, PICK - GAP);
            pick_ui(ui, st, cx, id, l, what, r);
        }
    }
    if let Some(x) = lay.times {
        let key = egui::Id::unique(("tl-time", cx.comp_id, id));
        let part = crate::profiler::Part::Layer(id);
        crate::profiler::cell(ui, key, &l.name, part, &cx.times, cell(x, TIME - GAP));
    }
    if let Some(x) = lay.bin {
        let bin = Bin {
            id: bin_id(cx, id),
            label: &|| named(tr("action-delete"), l),
            keys: cx.keymap.first(Action::Delete),
            kept: l.switches.lock.then(|| tr("effects-locked")),
            seen: st.selected.contains(&id) || at_row(ui, st, row),
        };
        let place = Rect::from_center_size(cell(x, CELL).center(), Vec2::splat(CELL));
        if let Some(by) = bin.show(ui, place) {
            *cx.delete = Some(Delete::Layer(id));
            if by == Press::Keys {
                st.heirs.press((id, RowKind::Layer));
            }
        }
    }
}

/// The button that deletes the layer.
fn bin_id(cx: &Ctx<'_>, layer: Id) -> egui::Id {
    egui::Id::unique(("tl-bin", cx.comp_id, layer))
}

/// What has the focus in the row of a layer after the row that had it: the same button, or the
/// name if that cannot be used.
pub(super) fn heir(cx: &Ctx<'_>, lay: &Layout, layer: Id, l: &Layer) -> egui::Id {
    match lay.bin {
        Some(_) if !l.switches.lock => bin_id(cx, layer),
        _ => egui::Id::unique(("tl-row", cx.comp_id, layer)),
    }
}

/// The pointer is at this row of the list, and not in the middle of something else.
pub(super) fn at_row(ui: &Ui, st: &TimelineState, row: Rect) -> bool {
    st.drag.is_none() && ui.rect_contains_pointer(row)
}

fn switch_ui(
    ui: &mut Ui,
    st: &TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    &(switch, on_icon, off_icon, tip): &SwitchCell,
    r: Rect,
) {
    if !offers(cx.project, l, switch) {
        return;
    }
    let p = widgets::palette(ui);
    let on = l.switches.get(switch);
    let resp = ui.interact(
        r,
        egui::Id::unique(("tl-switch", cx.comp_id, id, switch as u8)),
        Sense::click(),
    );
    if resp.hovered() {
        ui.painter().rect_filled(
            r.shrink2(Vec2::new(0.0, 2.0)),
            CornerRadius::same(4),
            p.hover,
        );
    }
    let tint = match (on, resp.hovered()) {
        (true, _) => p.text,
        (false, true) => p.text_dim,
        // What is off keeps out of the way.
        (false, false) if on_icon == off_icon => p.text_faint.gamma_multiply(0.5),
        (false, false) => p.text_faint,
    };
    // The switch that blends frames has a second way to do it.
    let motion = switch == Switch::FrameBlend && l.switches.frame_motion && on;
    let (icon, tip) = match (on, motion) {
        (true, true) => (Icon::FrameMotion, "switch-frame-motion"),
        (true, false) => (on_icon, tip),
        (false, _) => (off_icon, tip),
    };
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(r.center(), Vec2::splat(14.0)),
        tint,
    );
    resp.widget_info(|| {
        let label = named(tr(tip), l);
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label)
    });
    let clicked = resp.clicked();
    resp.on_hover_text(tr(tip));
    if clicked {
        let layers = about(st, id);
        // Mixed, from the motion, and off again.
        let (switch, to) = match (switch, on, motion) {
            (Switch::FrameBlend, true, false) => (Switch::FrameMotion, true),
            _ => (switch, !on),
        };
        let command = switch_command(cx.comp_id, cx.project, cx.comp, &layers, switch, to);
        cx.edits.extend(command.map(|c| (c, None)));
    }
}

/// What a control does and for which layer, for screen readers.
fn named(what: &str, l: &Layer) -> String {
    let what = what.split(':').next().unwrap_or(what).to_owned();
    crate::i18n::trf(
        "a11y-layer-control",
        &[("what", what.into()), ("name", l.name.clone().into())],
    )
}

fn label_ui(ui: &mut Ui, st: &mut TimelineState, cx: &mut Ctx<'_>, id: Id, l: &Layer, r: Rect) {
    let p = widgets::palette(ui);
    let resp = control(ui, cx, id, l, Picker::Label, r);
    let chip = Rect::from_center_size(r.center(), Vec2::new(4.0, 14.0));
    let chip = if resp.hovered() && !l.switches.lock {
        chip.expand2(Vec2::new(2.0, 1.0))
    } else {
        chip
    };
    let color = label_color(l.label).unwrap_or(p.line);
    ui.painter().rect_filled(chip, CornerRadius::same(1), color);
    menus::popup(st, cx, id, l, Picker::Label, &resp);
}

/// A clickable cell that opens the menu `what`.
fn control(ui: &Ui, cx: &Ctx<'_>, id: Id, l: &Layer, what: Picker, r: Rect) -> egui::Response {
    let free = !l.switches.lock;
    let sense = if free { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(
        r,
        egui::Id::unique(("tl-pick", cx.comp_id, id, what as u8)),
        sense,
    );
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ComboBox, free, named(tr(what.name_key()), l))
    });
    resp
}

fn pick_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    what: Picker,
    r: Rect,
) {
    if what != Picker::Parent && !has_picture(cx.project, l) {
        return;
    }
    let p = widgets::palette(ui);
    let resp = control(ui, cx, id, l, what, r);
    let r = r.shrink2(Vec2::new(0.0, 2.0));
    let hot = resp.hovered() && !l.switches.lock;
    if hot || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(r, CornerRadius::same(4), p.hover);
    }
    let name = |id: Id| cx.comp.layers.get(&id).map(|l| l.name.as_str());
    // What is chosen, or nothing.
    let (icon, text) = match what {
        Picker::Parent => (Icon::Link, l.parent.and_then(name)),
        Picker::Matte => (Icon::Matte, l.track_matte.and_then(|m| name(m.layer))),
        _ => {
            let set = l.blend_mode != BlendMode::Normal || l.preserve_transparency;
            let text = tr(menus::blend_key(l.blend_mode));
            (Icon::Blend, set.then_some(text))
        }
    };
    let quiet = p.text_faint.gamma_multiply(if hot { 1.0 } else { 0.5 });
    let tint = if text.is_some() { p.text_dim } else { quiet };
    let at = Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), Vec2::splat(12.0));
    icons::paint(ui, icon, at, tint);
    if let Some(text) = text {
        ui.painter()
            .with_clip_rect(r.shrink2(Vec2::new(2.0, 0.0)))
            .text(
                pos2(r.left() + 18.0, r.center().y),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(11.0),
                if l.switches.lock {
                    p.text_faint
                } else {
                    p.text_dim
                },
            );
    }
    if resp.hovered() {
        let mut tip = tr(what.name_key()).to_owned();
        if let Some(text) = text {
            tip = format!("{tip}: {text}");
        }
        if let (Picker::Matte, Some(m)) = (what, l.track_matte) {
            tip = format!("{tip} ({})", tr(matte_key(m.mode)));
        }
        resp.clone().on_hover_text(tip);
    }
    menus::popup(st, cx, id, l, what, &resp);
}

pub(super) fn matte_key(m: MatteMode) -> &'static str {
    match m {
        MatteMode::Alpha => "matte-alpha",
        MatteMode::AlphaInverted => "matte-alpha-inverted",
        MatteMode::Luma => "matte-luma",
        MatteMode::LumaInverted => "matte-luma-inverted",
    }
}

/// The line between the list and the time area: dragging it gives the names more room.
pub(super) fn divider(ui: &mut Ui, cx: &mut Ctx<'_>, x: f32, full: Rect) {
    let line = Rect::from_min_max(pos2(x - 3.0, full.top()), pos2(x + 3.0, full.bottom()));
    let resp = ui
        .interact(
            line,
            egui::Id::unique(("tl-divider", cx.comp_id)),
            Sense::CLICK | Sense::DRAG,
        )
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if resp.double_clicked() {
        cx.columns.names = Columns::default().names;
    } else if resp.dragged()
        && let Some(q) = resp.interact_pointer_pos()
    {
        // The width it has for certain, so that it follows the pointer without a delay.
        let now = layout(full.width(), cx.columns);
        let names = now.name[1] - now.name[0] + q.x - (full.left() + now.width);
        cx.columns.names = names.clamp(NAME_MIN, 600.0);
    }
    if resp.hovered() || resp.dragged() {
        ui.painter().line_segment(
            [pos2(x, full.top()), pos2(x, full.bottom())],
            Stroke::new(2.0, widgets::palette(ui).text_faint),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_give_way_to_names() {
        let all = Columns {
            switches: true,
            modes: true,
            times: true,
            names: 134.0,
        };
        let l = layout(1400.0, &all);
        assert!(l.width > LIST && l.modes.is_some());
        assert_eq!(l.name[1] - l.name[0], 134.0);
        let (s, m) = (l.switches.expect("switches"), l.modes.expect("modes"));
        let t = l.times.expect("times");
        let b = l.bin.expect("the button");
        assert!(l.name[1] < s && s < m && m < t && t < b && b + CELL < l.width);
        // The usual list has the switches only.
        assert_eq!(layout(1400.0, &Columns::default()).width, LIST);
        // In a narrow panel the modes go first, then the switches.
        let l = layout(700.0, &all);
        assert!(l.switches.is_some() && l.modes.is_none());
        let l = layout(420.0, &all);
        assert!(l.switches.is_none() && l.modes.is_none());
        assert!(l.name[1] - l.name[0] >= NAME_MIN && l.bin.is_some());
        // And at last the button, unless it is the times that there is no room for.
        let l = layout(390.0, &all);
        assert!(l.name[1] - l.name[0] >= NAME_MIN && l.bin.is_none());
    }

    /// Footage without sound has no sound switch, sound alone has no picture to hide.
    #[test]
    fn layers_offer_the_switches_that_do_something() {
        use mish_core::project::{Footage, FootageMeta};
        let mut p = Project::new();
        let mut footage = |has_video, has_audio| {
            let id = p.peek_id();
            let mut footage = Footage::file("/f");
            footage.meta = Some(FootageMeta {
                width: 16,
                height: 16,
                frames: 25,
                frame_rate: FrameRate::FPS_25,
                duration: Time(1000),
                has_video,
                has_audio,
                still: false,
                sounds: Vec::new(),
                layers: Vec::new(),
            });
            Command::AddFootage {
                id,
                name: "f".into(),
                parent: None,
                footage,
            }
            .apply(&mut p)
            .expect("footage");
            LayerKind::Footage { item: id }
        };
        let (clip, silent, song) = (
            footage(true, true),
            footage(true, false),
            footage(false, true),
        );
        let asked = [
            Switch::Visible,
            Switch::Audio,
            Switch::Collapse,
            Switch::MotionBlur,
            Switch::Solo,
        ];
        for (kind, has) in [
            (clip, [true, true, false, true, true]),
            (silent, [true, false, false, true, true]),
            (song, [false, true, false, false, true]),
            (LayerKind::Null, [true, false, false, false, true]),
            (
                LayerKind::Comp { item: Id(99) },
                [true, true, true, true, true],
            ),
        ] {
            let l = Layer::new("l", kind.clone(), Time::ZERO, Time(1));
            assert_eq!(asked.map(|s| offers(&p, &l, s)), has, "{kind:?}");
        }
    }
}
