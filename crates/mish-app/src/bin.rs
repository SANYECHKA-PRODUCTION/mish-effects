// SPDX-License-Identifier: GPL-3.0-only
//! The button that deletes, at the end of rows and in the bar over them, and where the focus
//! goes when a row goes with its button.

use crate::actions::Chord;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::widgets::{ROW, command_tip, palette};
use egui::{CornerRadius, Event, Id, Key, PointerButton, Rect, Sense, Ui, Vec2};

/// A button that deletes, at a place that is kept for it.
pub struct Bin<'a> {
    pub id: Id,
    /// What it does and to what, for screen readers.
    pub label: &'a dyn Fn() -> String,
    /// The keys that do the same.
    pub keys: Option<Chord>,
    /// Why it cannot be used.
    pub kept: Option<&'a str>,
    /// It is drawn: its row is the one that the pointer is at, or is selected.
    pub seen: bool,
}

/// What a bin was pressed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Pointer,
    /// The keyboard, or a screen reader: the focus is on the bin.
    Keys,
}

impl Bin<'_> {
    /// Quiet until the pointer is on it.
    pub fn show(self, ui: &Ui, r: Rect) -> Option<Press> {
        let p = palette(ui);
        let free = self.kept.is_none();
        let sense = if free { Sense::click() } else { Sense::hover() };
        let resp = ui.interact(r, self.id, sense);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, free, (self.label)()));
        let down = resp.is_pointer_button_down_on();
        let hot = free && (resp.hovered() || down);

        // A finger comes without hovering first: nobody presses what was not there to be seen.
        let (drawn, held) = (self.id.with("drawn"), self.id.with("held"));
        let pass = ui.ctx().cumulative_pass_nr();
        if ui.input(|i| i.pointer.any_pressed()) && (down || resp.clicked()) {
            let last: Option<u64> = ui.data(|d| d.get_temp(drawn));
            let there = last.is_some_and(|at| at + 1 == pass);
            ui.data_mut(|d| d.insert_temp(held, there));
        }
        if self.seen || hot || resp.has_focus() {
            ui.data_mut(|d| d.insert_temp(drawn, pass));
            if hot {
                let bg = if down { p.pressed } else { p.hover };
                ui.painter().rect_filled(r, CornerRadius::same(4), bg);
            }
            let tint = match (free, hot) {
                (true, true) => p.error,
                (true, false) => p.text_dim,
                (false, _) => p.text_faint.gamma_multiply(0.6),
            };
            // As the icons beside it: in tool bars they are larger.
            let size = if r.width() > ROW { 16.0 } else { 12.0 };
            let at = Rect::from_center_size(r.center(), Vec2::splat(size));
            icons::paint(ui, Icon::Bin, at, tint);
        }
        let press = if resp.clicked_by(PointerButton::Primary) {
            // After the first click of two the next row is under the pointer: it stays.
            let one = !resp.double_clicked() && !resp.triple_clicked();
            let seen = ui.data(|d| d.get_temp(held)).unwrap_or(false);
            (one && seen).then_some(Press::Pointer)
        } else {
            (resp.clicked() && !repeated(ui)).then_some(Press::Keys)
        };
        resp.on_hover_ui(|ui| {
            command_tip(ui, tr("action-delete"), self.keys);
            if let Some(why) = self.kept {
                ui.label(egui::RichText::new(why).size(11.0).color(p.text_dim));
            }
        });
        press
    }
}

/// The key that presses a button is being held: the focus has gone on to the next row, which
/// is not meant.
fn repeated(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}

/// Who gets the focus from a bin that goes with its row: the row that moves up to its place, or
/// else the one above it. If the row stays after all, its own bin has it again.
#[derive(Clone, Debug)]
pub struct Heirs<K>(Vec<K>);

impl<K> Default for Heirs<K> {
    fn default() -> Heirs<K> {
        Heirs(Vec::new())
    }
}

impl<K: PartialEq> Heirs<K> {
    /// The bin of this row was pressed with the keyboard.
    pub fn press(&mut self, row: K) {
        self.0 = vec![row];
    }

    /// Once all rows were drawn: these were there, from the top.
    pub fn among(&mut self, rows: impl IntoIterator<Item = K>) {
        let [pressed] = &self.0[..] else { return };
        let mut rows: Vec<K> = rows.into_iter().collect();
        let Some(at) = rows.iter().position(|r| r == pressed) else {
            return;
        };
        let below = rows.split_off(at);
        rows.reverse();
        self.0 = below.into_iter().chain(rows).collect();
    }

    /// Before the rows are drawn: the one that gets the focus now, of those that are `there`.
    /// While a question lies over the window it waits for the answer.
    pub fn take(&mut self, ui: &Ui, there: impl Fn(&K) -> bool) -> Option<K> {
        if self.0.is_empty() || !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
            return None;
        }
        std::mem::take(&mut self.0).into_iter().find(there)
    }
}

/// Give the focus to a widget of this frame, but not while a text is typed: the row may have
/// come back long after it went.
pub fn focus(ui: &Ui, id: Id) {
    if ui.ctx().text_edit_focused() {
        return;
    }
    ui.memory_mut(|m| m.request_focus(id));
    // It is drawn with it from the next one on.
    ui.ctx().request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_below_comes_first_and_then_the_one_above() {
        let order = |pressed: u32, rows: &[u32]| {
            let mut h = Heirs::default();
            h.press(pressed);
            h.among(rows.iter().copied());
            h.0
        };
        assert_eq!(order(3, &[1, 2, 3, 4, 5]), [3, 4, 5, 2, 1]);
        assert_eq!(order(5, &[1, 4, 5]), [5, 4, 1]);
        assert_eq!(order(7, &[7]), [7]);
        // Nothing was pressed.
        let mut none = Heirs::default();
        none.among([1, 2]);
        assert!(none.0.is_empty());
    }
}
