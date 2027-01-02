// SPDX-License-Identifier: GPL-3.0-only
//! The Render Queue panel: what will be written, where, how, and how far it is.

use crate::actions::{Action, Keymap};
use crate::gone::Gone;
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::queue::{self, FILES, Item, NAME, Preset, Queue, State, TEMPLATES, Template};
use crate::theme::Palette;
use crate::why;
use crate::widgets::{self, ROW};
use egui::{CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2};
use mish_core::Project;

/// What the panel needs besides the queue.
pub struct Ctx<'a> {
    pub project: Option<&'a Project>,
    pub gone: &'a Gone,
    pub templates: &'a mut Vec<Template>,
    /// A composition is open that can be added.
    pub keymap: Option<&'a Keymap>,
}

/// Gives the command that was asked for.
pub fn show(ui: &mut Ui, q: &mut Queue, cx: &mut Ctx<'_>) -> Option<Action> {
    let p = widgets::palette(ui);
    buttons(ui, q, cx, &p);
    ui.add_space(6.0);
    if q.log.open {
        log(ui, q);
        return None;
    }
    if !q.concerns.is_empty() {
        concerns(ui, q, cx.project, &p);
    }
    if q.items.is_empty() {
        let (title, hint) = (tr("rq-empty"), tr("rq-empty-hint"));
        if let Some(keymap) = cx.keymap {
            return widgets::empty_with(
                ui,
                Icon::Layers,
                title,
                hint,
                keymap,
                &[Action::Export],
                Some(Action::Export),
            );
        }
        widgets::empty(ui, Icon::Layers, title, hint);
        return None;
    }
    let offered: Vec<Vec<Preset>> = Preset::GROUPS
        .iter()
        .map(|g| g.iter().copied().filter(|p| q.offers(*p)).collect())
        .collect();
    let paused = q.paused();
    let mut remove = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for item in &mut q.items {
                if card(ui, item, cx, &offered, paused, &p) {
                    remove = Some(item.id);
                }
                ui.add_space(4.0);
            }
        });
    if let Some(id) = remove {
        q.remove(id);
    }
    None
}

/// Start, wait and stop, and the log.
fn buttons(ui: &mut Ui, q: &mut Queue, cx: &Ctx<'_>, p: &Palette) {
    ui.horizontal_wrapped(|ui| {
        if q.rendering() {
            if q.paused() {
                if ui.button(tr("rq-go-on")).clicked() {
                    q.go_on();
                }
            } else if ui.button(tr("rq-pause")).clicked() {
                q.pause();
            }
            if ui.button(tr("rq-stop")).clicked() {
                q.stop();
            }
        } else {
            let ready = q.can_start(cx.project);
            let (color, fill) = if ready {
                (egui::Color32::BLACK, p.main)
            } else {
                (p.text_faint, p.raised)
            };
            let text = egui::RichText::new(tr("rq-render")).color(color);
            let render = egui::Button::new(text).fill(fill);
            if ui.add_enabled(ready, render).clicked() {
                q.log.open = false;
                q.concerns = q.look(cx.project, cx.gone);
                if q.concerns.is_empty() {
                    q.start(cx.project);
                }
            }
        }
        if ui.selectable_label(q.log.open, tr("rq-log")).clicked() {
            q.log.open = !q.log.open;
        }
    });
}

/// What should be known before the start, and whether to start anyway.
fn concerns(ui: &mut Ui, q: &mut Queue, project: Option<&Project>, p: &Palette) {
    let mut answer = None;
    egui::Frame::new()
        .fill(p.raised)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::label(ui, tr("rq-before"), 13.0, p.text);
            for c in &q.concerns {
                let text = egui::RichText::new(queue::concern(c)).color(p.text_dim);
                ui.add(egui::Label::new(text).wrap());
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("rq-before-go")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("rq-before-not")).clicked() {
                    answer = Some(false);
                }
            });
        });
    ui.add_space(6.0);
    match answer {
        Some(true) => q.start_anyway(project),
        Some(false) => q.concerns.clear(),
        None => {}
    }
}

/// What was rendered and how it went, the newest at the bottom.
fn log(ui: &mut Ui, q: &Queue) {
    let lines = q.log.lines();
    if lines.is_empty() {
        widgets::empty(ui, Icon::Layers, tr("rq-log-empty"), "");
        return;
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let text = egui::RichText::new(lines.join("\n"));
            let text = text.font(FontId::monospace(11.0));
            ui.add(egui::Label::new(text).wrap().selectable(true));
        });
}

/// Where things are in the card of a render: the format and the state have a column at the right,
/// the frames one beside it, and the names what is left.
struct Lines {
    rect: Rect,
    left: f32,
    column: f32,
}

impl Lines {
    fn line(&self, from: f32, to: f32, n: usize) -> Rect {
        let top = self.rect.top() + 4.0 + ROW * n as f32;
        Rect::from_min_max(pos2(from, top), pos2(to, top + ROW))
    }

    fn name(&self, n: usize) -> Rect {
        self.line(self.left, self.column - 10.0, n)
    }

    fn side(&self, n: usize) -> Rect {
        self.line(self.column, self.rect.right() - 36.0, n)
    }
}

/// A render with its files. Says whether to take it out.
fn card(
    ui: &mut Ui,
    item: &mut Item,
    cx: &mut Ctx<'_>,
    offered: &[Vec<Preset>],
    paused: bool,
    p: &Palette,
) -> bool {
    let queued = item.state.is_queued();
    let alpha = |item: &Item, n: usize| queued && item.files[n].preset.0.alpha();
    let over = matches!(item.state, State::Failed(_) | State::Stopped);
    // The first file has the lines of the name and the state, and one for what can be done.
    let mut rows = vec![0];
    let mut next = if queued || over { 3 } else { 2 };
    for n in 1..item.files.len() {
        rows.push(next);
        next += if alpha(item, n) { 2 } else { 1 };
    }
    let size = Vec2::new(ui.available_width(), ROW * next as f32 + 8.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(4), p.raised);
    let at = Lines {
        rect,
        left: rect.left() + 10.0,
        column: rect.right() - 270.0_f32.min(rect.width() * 0.5),
    };
    title(ui, item, cx.project, &at, p);
    let mut drop = None;
    for (n, row) in rows.into_iter().enumerate() {
        format(ui, item, n, at.side(row), offered);
        // Under the name of the render, or beside the format.
        output(ui, item, n, at.name(if n == 0 { 1 } else { row }), p);
        if alpha(item, n) {
            let row = if n == 0 { 2 } else { row + 1 };
            background(ui, item, n, at.side(row), p);
        }
        if n > 0 && queued && close(ui, &at, row, ("rq_drop", item.id, n), tr("rq-drop-file"), p) {
            drop = Some(n);
        }
    }
    state(ui, item, &at, cx.project, paused, p);
    if queued || over {
        let room = at.name(2);
        let mut ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("rq_more", item.id))
                .max_rect(room)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if over {
            if widgets::icon_button_small(&mut ui, Icon::Reset, tr("rq-again")).clicked() {
                item.again();
            }
        } else {
            let more = item.files.len() < FILES;
            if more && widgets::icon_button_small(&mut ui, Icon::Plus, tr("rq-add-file")).clicked()
            {
                item.add_file();
            }
            templates(&mut ui, item, cx.templates, p);
        }
    }
    if let Some(n) = drop {
        item.files.remove(n);
    }
    !item.state.is_rendering() && close(ui, &at, 0, ("rq_x", item.id, 0), tr("rq-remove"), p)
}

/// A cross at the right end of a line.
fn close(
    ui: &Ui,
    at: &Lines,
    row: usize,
    id: (&'static str, u64, usize),
    name: &str,
    p: &Palette,
) -> bool {
    let y = at.side(row).center().y;
    let x = Rect::from_center_size(pos2(at.rect.right() - 18.0, y), Vec2::splat(20.0));
    let resp = ui
        .interact(x, egui::Id::unique(id), Sense::click())
        .on_hover_text(name);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let color = if resp.hovered() { p.text } else { p.text_faint };
    icons::paint(ui, Icon::Close, x.shrink(4.0), color);
    resp.clicked()
}

fn title(ui: &Ui, item: &Item, project: Option<&Project>, at: &Lines, p: &Palette) {
    let [from, to] = item.named(project);
    let range = [("from", from.into()), ("to", (to - 1).into())];
    let small = FontId::proportional(11.0);
    let frames = trf("rq-frames", &range);
    let frames = ui.painter().layout_no_wrap(frames, small, p.text_dim);
    let wide = frames.size().x.max(110.0) + 16.0;
    // They give way to the name.
    let there = at.column - wide - at.left >= 120.0;
    let end = if there { at.column - wide } else { at.column } - 10.0;
    let room = at.line(at.left, end, 0);
    if there {
        let y = room.center().y - frames.size().y / 2.0;
        let at = pos2(at.column - wide, y);
        ui.painter().galley(at, frames, p.text_dim);
    }
    let id = egui::Id::unique(("rq_name", item.id));
    widgets::name_in(ui, room, id, &item.name, 13.0, p.text);
}

/// The format of a file, while it can still change.
fn format(ui: &mut Ui, item: &mut Item, n: usize, room: Rect, offered: &[Vec<Preset>]) {
    let now = item.files[n].preset;
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("rq_format", item.id, n))
            .max_rect(room),
    );
    let mut next = None;
    ui.add_enabled_ui(item.state.is_queued(), |ui| {
        let format = egui::ComboBox::from_id_salt(("rq_preset", item.id, n))
            .selected_text(tr(now.label_key()))
            .width(room.width().min(210.0))
            .truncate()
            .height(420.0)
            .show_ui(ui, |ui| {
                for (n, group) in offered.iter().enumerate() {
                    if n > 0 {
                        ui.separator();
                    }
                    for &pr in group {
                        let label = tr(pr.label_key());
                        if ui.selectable_label(now == pr, label).clicked() {
                            next = Some(pr);
                        }
                    }
                }
            });
        crate::focus::name(&format.response, tr("rq-format"));
    });
    if let Some(pr) = next {
        item.set_preset(n, pr);
    }
}

fn background(ui: &mut Ui, item: &mut Item, n: usize, room: Rect, p: &Palette) {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("rq_background", item.id, n))
            .max_rect(room)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let text = tr("rq-transparent");
    let on = widgets::switch(&mut child, &mut item.files[n].transparent, text);
    on.on_hover_text(tr("rq-transparent-hint"));
    let beside = room.with_min_x(room.left() + widgets::SWITCH.x + 8.0);
    let id = egui::Id::unique(("rq_transparent", item.id, n));
    widgets::name_in(ui, beside, id, text, 11.0, p.text_dim);
}

/// A file: its name, the whole path on hover, click to choose another.
fn output(ui: &mut Ui, item: &mut Item, n: usize, room: Rect, p: &Palette) {
    let out = &item.files[n].out;
    let name = out.file_name().unwrap_or_default();
    let name = name.to_string_lossy().into_owned();
    let id = egui::Id::unique(("rq_out", item.id, n));
    let about = format!("{}\n{}", out.display(), tr("rq-change-output"));
    let r = ui.interact(room, id, Sense::click()).on_hover_text(about);
    let color = if r.hovered() { p.text } else { p.text_dim };
    widgets::text_in(ui, room, &name, FontId::monospace(12.0), color);
    if r.clicked()
        && item.state.is_queued()
        && let Some(path) = crate::files::pick_export(&item.name)
        && !item
            .files
            .iter()
            .enumerate()
            .any(|(k, f)| k != n && f.out == path)
    {
        item.files[n] = queue::File::new(path);
    }
}

/// A progress bar while rendering, a line of text otherwise.
fn state(
    ui: &mut Ui,
    item: &Item,
    at: &Lines,
    project: Option<&Project>,
    paused: bool,
    p: &Palette,
) {
    let room = at.side(1);
    let room = room.with_min_x(room.left() + 8.0);
    let id = egui::Id::unique(("rq_state", item.id));
    if let State::Rendering { done, total, left } = &item.state
        && *total > 0
    {
        let bar = Rect::from_min_size(
            pos2(room.left(), room.center().y - 3.0),
            Vec2::new(room.width() * 0.3, 6.0),
        );
        let painter = ui.painter();
        painter.rect_filled(bar, CornerRadius::same(3), p.base);
        let k = (*done as f32 / *total as f32).clamp(0.0, 1.0);
        painter.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * k, bar.height())),
            CornerRadius::same(3),
            p.accent,
        );
        let counts = [("done", (*done).into()), ("total", (*total).into())];
        let counts = trf("rq-progress", &counts);
        let text = if paused {
            let both = [("counts", counts.as_str().into())];
            trf("rq-paused", &both)
        } else if done == total {
            tr("rq-finishing").to_owned()
        } else if let Some(left) = left {
            let both = [
                ("percent", ((k * 100.0) as i64).into()),
                ("time", queue::clock(*left).into()),
            ];
            trf("rq-progress-left", &both)
        } else {
            counts.clone()
        };
        let room = room.with_min_x(bar.right() + 8.0);
        widgets::text_in(ui, room, &text, FontId::proportional(11.0), p.text_dim);
        ui.interact(room, id, Sense::hover())
            .on_hover_text(format!("{text}\n{counts}"));
        return;
    }
    let unfit = item.unfit(project);
    let mut more = Vec::new();
    let (text, color) = match &item.state {
        State::Queued if let Some(unfit) = unfit => (why::unfit(unfit), p.error),
        s => {
            let color = match s {
                State::Done(report) => {
                    more = queue::details(report);
                    p.text
                }
                State::Failed(_) => p.error,
                _ => p.text_dim,
            };
            (queue::said(s), color)
        }
    };
    if more.is_empty() {
        widgets::name_in(ui, room, id, &text, 11.0, color);
    } else {
        widgets::text_in(ui, room, &text, FontId::proportional(11.0), color);
        more.insert(0, text);
        ui.interact(room, id, Sense::hover())
            .on_hover_text(more.join("\n"));
    }
}

/// The templates: take one, save what is set here as one, delete one.
fn templates(ui: &mut Ui, item: &mut Item, all: &mut Vec<Template>, p: &Palette) {
    let open = widgets::icon_button_small(ui, Icon::Preset, tr("rq-templates"));
    let field = egui::Id::unique(("rq_template_name", item.id));
    egui::Popup::menu(&open)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            widgets::menu_frame(ui, 260.0);
            let mut drop = None;
            for (n, t) in all.iter().enumerate() {
                ui.push_id(n, |ui| {
                    ui.horizontal(|ui| {
                        let room = ui.available_width() - 28.0;
                        let name = widgets::chosen(ui, &t.name, room - 16.0).into_owned();
                        let of = |s: &queue::Set| Preset::named(&s.format).map(Preset::label_key);
                        let formats: Vec<&str> = t.files.iter().filter_map(of).map(tr).collect();
                        let take = widgets::as_wide(ui, room, |ui| {
                            widgets::menu_item(ui, &name, None, true)
                        });
                        if take.on_hover_text(formats.join("\n")).clicked() {
                            item.apply(t);
                            ui.close();
                        }
                        let about = trf("rq-template-delete", &[("name", t.name.as_str().into())]);
                        if widgets::icon_button_small(ui, Icon::Close, &about).clicked() {
                            drop = Some(n);
                        }
                    });
                });
            }
            if let Some(n) = drop {
                all.remove(n);
            }
            if all.is_empty() {
                widgets::label(ui, tr("rq-templates-none"), 11.0, p.text_dim);
            }
            ui.separator();
            let mut name: String = ui.data(|d| d.get_temp(field)).unwrap_or_default();
            let edit = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .char_limit(NAME)
                    .hint_text(tr("rq-template-name"))
                    .desired_width(f32::INFINITY),
            );
            crate::focus::name(&edit, tr("rq-template-name"));
            let named = !name.trim().is_empty();
            let by_key = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let save = ui.add_enabled(named, egui::Button::new(tr("rq-template-save")));
            if named && (save.clicked() || by_key) {
                let t = Template::of(&name, &item.files);
                match all.iter().position(|o| o.name == t.name) {
                    Some(n) => all[n] = t,
                    None if all.len() < TEMPLATES => all.push(t),
                    None => {}
                }
                name.clear();
            }
            ui.data_mut(|d| d.insert_temp(field, name));
        });
}
