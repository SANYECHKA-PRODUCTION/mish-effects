// SPDX-License-Identifier: GPL-3.0-only
//! Masks and shapes in the Properties panel: a line that opens each, and what is chosen for
//! it besides its properties.

use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::items::{self, Set};
use crate::timeline::{Edit, TimelineState, label_color};
use crate::widgets::Marks as _;
use crate::widgets::{self, ROW};
use egui::{FontId, Rect, Sense, Ui, Vec2, pos2};
use mish_anim::drawing::{self, Item};
use mish_core::Layer;
use mish_core::command::LayerRef;

/// The line of a mask or a shape, and below it what can be chosen if it is open.
pub(super) fn head(
    ui: &mut Ui,
    st: &mut TimelineState,
    edits: &mut Vec<Edit>,
    (at, l): (LayerRef, &Layer),
    item: Item,
    inset: f32,
) {
    let Some(name) = items::name(l, item) else {
        return;
    };
    let p = widgets::palette(ui);
    let one = (at.layer, item);
    let open = st.open.contains(&one);
    let size = Vec2::new(ui.available_width(), ROW);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| {
        let label = trf("a11y-expand", &[("name", name.into())]);
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, open, label)
    });
    let cy = r.center().y;
    let left = r.left() + inset;
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let hot = if resp.hovered() { p.text } else { p.text_dim };
    let place = |x: f32| Rect::from_center_size(pos2(left + x, cy), Vec2::splat(12.0));
    icons::paint(ui, icon, place(8.0), hot);
    let label = match item {
        Item::Mask(id) => drawing::mask(l, id).and_then(|m| label_color(m.label)),
        _ => None,
    };
    icons::paint(
        ui,
        items::icon(l, item),
        place(24.0),
        label.unwrap_or(p.text_dim),
    );
    let names = r.with_min_x(left + 36.0);
    if widgets::text_in(ui, names, name, FontId::proportional(12.0), p.text) {
        resp.clone().on_hover_text(name);
    }
    if resp.clicked() && !st.open.remove(&one) {
        st.open.insert(one);
    }
    if !open {
        return;
    }
    let about = [item].into();
    let mut set = |s: Set| edits.extend(items::set(at, l, &about, s).map(|c| (c, None)));
    let free = drawing::is_free(l, item);
    let line = |ui: &mut Ui, content: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.set_min_height(ROW);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(inset + 38.0);
            content(ui);
        });
    };
    // In a narrow panel a list stands under its name, as the values of properties do.
    let room = (ui.available_width() - inset - 38.0).max(48.0);
    let below = ui.available_width() < super::NARROW;
    let name = if below { room } else { 98.0 };
    let width = if below { room } else { room - name }.min(150.0);
    for c in items::choices(l, item) {
        let mut list = |ui: &mut Ui| {
            ui.add_enabled_ui(free, |ui| {
                let shown = widgets::as_wide(ui, width, |ui| {
                    let text = widgets::chosen(ui, c.text(), width);
                    egui::ComboBox::from_id_salt(("props-choice", at.layer, item, c.name))
                        .selected_text(text)
                        .width(width)
                        .truncate()
                        .show_ui(ui, |ui| {
                            for (key, s) in &c.options {
                                if ui.selectable_label(c.now == *s, tr(key)).clicked() {
                                    set(*s);
                                }
                            }
                        })
                });
                crate::focus::name(&shown.response, tr(c.name));
            });
        };
        line(ui, &mut |ui| {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(name, ROW), Sense::hover());
            if widgets::text_in(ui, r, tr(c.name), FontId::proportional(12.0), p.text_dim) {
                resp.on_hover_text(tr(c.name));
            }
            if !below {
                list(ui);
            }
        });
        if below {
            line(ui, &mut |ui| list(ui));
        }
    }
    let switch = |ui: &mut Ui, key: &str, on: bool, free: bool| {
        let mut on = on;
        let text = egui::RichText::new(tr(key)).size(12.0);
        ui.check_if(free, &mut on, text).clicked()
    };
    match item {
        Item::Mask(id) => {
            let Some(m) = drawing::mask(l, id) else {
                return;
            };
            let mut set = |i: usize| {
                set(match i {
                    0 => Set::Inverted(!m.inverted),
                    _ => Set::Locked(!m.locked),
                });
            };
            let both = [
                ("mask-inverted", m.inverted, free),
                ("switch-lock", m.locked, true),
            ];
            // Side by side, or one under the other where there is no room.
            if below {
                for (i, (key, on, may)) in both.into_iter().enumerate() {
                    line(ui, &mut |ui| {
                        if switch(ui, key, on, may) {
                            set(i);
                        }
                    });
                }
            } else {
                line(ui, &mut |ui| {
                    for (i, (key, on, may)) in both.into_iter().enumerate() {
                        if switch(ui, key, on, may) {
                            set(i);
                        }
                        ui.add_space(12.0);
                    }
                });
            }
        }
        _ => {
            let on = items::is_on(l, item);
            line(ui, &mut |ui| {
                if switch(ui, items::on_key(item), on, true) {
                    set(Set::Visible(!on));
                }
            });
        }
    }
}
