// SPDX-License-Identifier: GPL-3.0-only
//! The settings window: its pages on the left, and what they have on the right. Changes apply
//! at once, except for sizes that are dragged: those wait until the slider is let go, or it
//! would run away from under the pointer.

use crate::actions::Action;
use crate::cache_settings::{Limits, Now};
use crate::dialogs::{
    Dialog, Outcome, ShortcutsState, frame, language_choice, scrolled, theme_choice, title,
};
use crate::i18n::{self, Lang, tr, trf};
use crate::icons::{self, Icon};
use crate::settings::{
    Letters, SCALE_MIN, Settings, Surround, TEXT_MAX, TEXT_MIN, TEXT_POINTS, Tips, VERSION_MINUTES,
};
use crate::theme::{SEMIBOLD, Theme};
use crate::updates::{self, Mode};
use crate::{font_picker, movable, scale, theme, widgets};
use egui::{
    CornerRadius, FontFamily, FontId, Layout, Margin, Rect, RichText, Sense, Shape, Stroke, Ui,
    UiBuilder, Vec2,
};
use std::sync::mpsc;

/// The list of pages, a page, and the least and the most the window is high.
const PAGES: f32 = 172.0;
const PAGE: f32 = 540.0;
const LEAST: f32 = 232.0;
const HEIGHT: f32 = 648.0;
/// Around what is on a page.
const EDGE: f32 = 16.0;
/// What a setting is set with is so wide, and so far from the words about it.
const FIELD: f32 = 200.0;
const GAP: f32 = 16.0;
/// At the sides of a group of settings, and over and under each of them.
const SIDE: f32 = 12.0;
const PAD: f32 = 9.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Look,
    Size,
    Projects,
    Cache,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::General,
        Page::Look,
        Page::Size,
        Page::Projects,
        Page::Cache,
    ];

    pub fn name_key(self) -> &'static str {
        match self {
            Page::General => "settings-page-general",
            Page::Look => "settings-page-look",
            Page::Size => "settings-page-size",
            Page::Projects => "settings-page-projects",
            Page::Cache => "settings-page-cache",
        }
    }

    /// What there is on it, in a sentence under its name.
    fn about_key(self) -> &'static str {
        match self {
            Page::General => "settings-about-general",
            Page::Look => "settings-about-look",
            Page::Size => "settings-about-size",
            Page::Projects => "settings-about-projects",
            Page::Cache => "cache-hint",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::General => Icon::Sliders,
            Page::Look => Icon::Fill,
            Page::Size => Icon::Text,
            Page::Projects => Icon::Project,
            Page::Cache => Icon::Layers,
        }
    }
}

/// The fonts that can be chosen: looking at all there are takes a moment.
#[derive(Debug, Default)]
struct Fonts {
    interface: Vec<String>,
    numbers: Vec<String>,
}

#[derive(Debug)]
enum Offer {
    Looking(mpsc::Receiver<Fonts>),
    Here(Fonts),
}

impl Offer {
    fn new(ctx: &egui::Context, lang: Lang) -> Offer {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let look = move || {
            let read = |f: &&String| theme::can_be_read(f, lang);
            let interface: Vec<String> =
                mish_text::families().iter().filter(read).cloned().collect();
            let even = |f: &&String| mish_text::digits_are_even(f);
            let numbers = interface.iter().filter(even).cloned().collect();
            let _ = tx.send(Fonts { interface, numbers });
            ctx.request_repaint();
        };
        match std::thread::Builder::new()
            .name("fonts to choose".into())
            .spawn(look)
        {
            Ok(_) => Offer::Looking(rx),
            Err(_) => Offer::Here(Fonts::default()),
        }
    }
}

/// The window while it is open.
#[derive(Debug, Default)]
pub struct State {
    pub page: Page,
    /// The group of themes that is looked at, if it is not that of the one in use.
    themes: Option<usize>,
    /// The scale that is being dragged.
    scale: Option<f32>,
    /// Why the picture that was chosen is not there.
    pub picture_problem: Option<String>,
    /// For this language.
    fonts: Option<(Lang, Offer)>,
}

impl State {
    pub fn at(page: Page) -> State {
        State {
            page,
            ..State::default()
        }
    }
}

/// `most` is the largest scale there is room for. `clear` is set when the cache is to be
/// emptied.
pub fn show(
    ctx: &egui::Context,
    st: &mut State,
    s: &mut Settings,
    most: f32,
    now: &Now,
    clear: &mut bool,
) -> Outcome {
    let mut out = Outcome::Stay;
    let screen = ctx.content_rect().size();
    let room = screen - Vec2::splat(48.0);
    let page = PAGE.min(room.x - PAGES).max(200.0);
    let height = HEIGHT.min(room.y).max(200.0);
    // As high as the page needs, but its top stays where it is: the list of pages must not move
    // away from under the pointer.
    let id = egui::Id::unique("settings");
    let top = ((screen.y - height) / 2.0).max(0.0);
    let resp = movable::Window::new(id)
        .usually(egui::Align2::CENTER_TOP, Vec2::new(0.0, top))
        .frame(frame(ctx).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            ui.set_width(PAGES + page);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            // The page lies lower than the list beside it; how high it is shows at the end.
            let floor = ui.painter().add(Shape::Noop);
            let row = ui.horizontal_top(|ui| {
                ui.allocate_ui(Vec2::new(PAGES, height), |ui| {
                    ui.set_width(PAGES);
                    ui.vertical(|ui| pages(ui, st));
                });
                ui.allocate_ui(Vec2::new(page, height), |ui| {
                    ui.set_min_size(Vec2::new(page, LEAST.min(height)));
                    ui.vertical(|ui| {
                        if heading(ui, st.page) {
                            out = Outcome::Close;
                        }
                        let left = height - ui.min_rect().height() - EDGE;
                        // With room for the bar at the right of the groups.
                        let edges = Margin {
                            left: EDGE as i8,
                            right: 2,
                            ..Margin::ZERO
                        };
                        egui::Frame::new().inner_margin(edges).show(ui, |ui| {
                            scrolled(ui)
                                .id_salt(st.page.name_key())
                                .auto_shrink([false, true])
                                .max_height(left)
                                .show(ui, |ui| {
                                    ui.set_max_width(page - 2.0 * EDGE);
                                    match st.page {
                                        Page::General => general(ui, s, &mut out),
                                        Page::Look => look(ui, st, s),
                                        Page::Size => sizes(ui, st, s, most),
                                        Page::Projects => projects(ui, s),
                                        Page::Cache => *clear = cache(ui, &mut s.cache, now),
                                    }
                                });
                        });
                        ui.add_space(EDGE);
                    });
                });
            });
            let p = widgets::palette(ui);
            let r = row.response.rect;
            let r = r.with_min_x(r.left() + PAGES);
            let CornerRadius { ne, se, .. } = widgets::corners(ui, 5);
            let ends = CornerRadius {
                ne,
                se,
                ..CornerRadius::ZERO
            };
            ui.painter().set(floor, Shape::rect_filled(r, ends, p.base));
            ui.painter()
                .vline(r.left(), r.y_range(), Stroke::new(1.0, p.line));
        });
    if matches!(out, Outcome::Stay) && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

fn pages(ui: &mut Ui, st: &mut State) {
    let p = widgets::palette(ui);
    ui.add_space(EDGE - 2.0);
    ui.horizontal(|ui| {
        ui.add_space(EDGE);
        title(ui, tr("settings-title"));
    });
    ui.add_space(12.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    for page in Page::ALL {
        let on = st.page == page;
        let name = tr(page.name_key());
        let (rect, r) = ui.allocate_exact_size(Vec2::new(PAGES, 28.0), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
        let rect = rect.shrink2(Vec2::new(8.0, 0.0));
        let fill = if on {
            Some(p.selected)
        } else {
            r.hovered().then_some(p.hover)
        };
        if let Some(fill) = fill {
            ui.painter()
                .rect_filled(rect, widgets::corners(ui, 4), fill);
        }
        let color = if on { p.text } else { p.text_dim };
        let icon =
            Rect::from_center_size(rect.left_center() + Vec2::new(16.0, 0.0), Vec2::splat(16.0));
        icons::paint(
            ui,
            page.icon(),
            icon,
            if on { p.accent } else { p.text_dim },
        );
        let room = rect
            .with_min_x(icon.right() + 8.0)
            .with_max_x(rect.right() - 4.0);
        if r.clicked() {
            st.page = page;
        }
        if widgets::text_in(ui, room, name, FontId::proportional(13.0), color) {
            r.on_hover_text(name);
        }
    }
}

/// The name of a page, what there is on it, and the way out at its right. True if that was used.
fn heading(ui: &mut Ui, page: Page) -> bool {
    const OUT: f32 = 20.0;
    let p = widgets::palette(ui);
    let edges = Margin {
        left: EDGE as i8,
        right: EDGE as i8,
        top: EDGE as i8 - 2,
        bottom: 12,
    };
    let shown = egui::Frame::new().inner_margin(edges).show(ui, |ui| {
        let width = ui.available_width() - OUT - 8.0;
        let (all, r) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
        let name = tr(page.name_key());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, name));
        let font = FontId::new(15.0, FontFamily::Name(SEMIBOLD.into()));
        widgets::text_in(ui, all, name, font, p.text);
        // Over the list of pages it is the title as well.
        movable::title_ends(ui, all.bottom());
        ui.add_space(3.0);
        let font = FontId::proportional(12.0);
        let about = tr(page.about_key());
        let job = widgets::lines(ui, about, font, p.text_dim, width, usize::MAX);
        ui.add(egui::Label::new(job));
        let at = all.right_top() + Vec2::new(8.0, 0.0);
        let place = Rect::from_min_size(at, Vec2::splat(OUT));
        let mut corner = ui.new_child(UiBuilder::new().max_rect(place));
        widgets::icon_button_small(&mut corner, Icon::Close, tr("button-close")).clicked()
    });
    shown.inner
}

/// Settings that go together, on a ground of their own.
fn group(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut Rows)) {
    let p = widgets::palette(ui);
    if ui.min_rect().height() > 1.0 {
        ui.add_space(10.0);
    }
    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(widgets::corners(ui, 6))
        .inner_margin(Margin::symmetric(SIDE as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui, &mut Rows::default());
        });
}

/// What there is to know about a setting.
#[derive(Clone, Copy, Default)]
struct About<'a> {
    name: &'a str,
    /// What it does.
    does: &'a str,
    /// How things are now, in a line of its own.
    now: &'a str,
    /// How much of it is taken, from 0 to 1.
    taken: Option<f32>,
}

/// The settings of a group, one in a row and a line between them. All that they are set with is
/// under each other.
#[derive(Default)]
struct Rows {
    begun: bool,
}

impl Rows {
    fn line(&mut self, ui: &mut Ui) {
        if self.begun {
            let size = Vec2::new(ui.available_width(), 1.0);
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            let line = Stroke::new(1.0, widgets::palette(ui).line);
            ui.painter().hline(r.x_range(), r.center().y, line);
        }
        self.begun = true;
    }

    /// The name of a setting with what it does under it, and level with their middle what it is
    /// set with, which gets its width. In a narrow window that is below.
    fn row(&mut self, ui: &mut Ui, name: &str, does: &str, add: impl FnOnce(&mut Ui, f32)) {
        let about = About {
            name,
            does,
            ..About::default()
        };
        self.place(ui, about, FIELD, Sense::hover(), add);
    }

    /// One that is on or off. All of its row turns it.
    fn switch(&mut self, ui: &mut Ui, name: &str, does: &str, on: &mut bool) {
        let about = About {
            name,
            does,
            ..About::default()
        };
        let width = widgets::SWITCH.x;
        let r = self.place(ui, about, width, Sense::CLICK, |ui, _| {
            widgets::switch(ui, on, name);
        });
        if r.clicked() {
            *on = !*on;
        }
    }

    fn place(
        &mut self,
        ui: &mut Ui,
        about: About<'_>,
        field: f32,
        sense: Sense,
        add: impl FnOnce(&mut Ui, f32),
    ) -> egui::Response {
        self.line(ui);
        let p = widgets::palette(ui);
        let room = ui.available_width();
        let beside = room >= 2.0 * FIELD;
        let width = if beside { room - field - GAP } else { room };
        let lay = |text: &str, size: f32, color| {
            let font = FontId::proportional(size);
            widgets::lines(ui, text, font, color, width, usize::MAX)
        };
        let mut words = vec![lay(about.name, 13.0, p.text)];
        for text in [about.does, about.now] {
            if !text.is_empty() {
                words.push(lay(text, 11.0, p.text_dim));
            }
        }
        let high = |job: &egui::text::LayoutJob| ui.painter().layout_job(job.clone()).size().y;
        let between = 2.0;
        let meter = if about.taken.is_some() { 9.0 } else { 0.0 };
        let text = words.iter().map(|j| high(j) + between).sum::<f32>() - between + meter;
        // A list or a button with the letters as large as they are now.
        let space = ui.spacing();
        let letters = ui.text_style_height(&egui::TextStyle::Button);
        let least = (letters + 2.0 * space.button_padding.y).max(space.interact_size.y);
        let inside = if beside {
            text.max(least)
        } else {
            text + 6.0 + least
        };
        let size = Vec2::new(room, inside + 2.0 * PAD);
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        // Under what is in it, which gets the clicks first.
        let whole = ui.interact(all, ui.scope_id().with(about.name), sense);
        let inner = all.shrink2(Vec2::new(0.0, PAD));

        let mut at = inner.min;
        if beside {
            at.y += (inside - text) / 2.0;
        }
        let place = Rect::from_min_size(at, Vec2::new(width, text));
        let down = Layout::top_down(egui::Align::Min);
        let mut child = ui.new_child(UiBuilder::new().max_rect(place).layout(down));
        child.spacing_mut().item_spacing.y = between;
        for job in words {
            child.add(egui::Label::new(job).selectable(false));
        }
        if let Some(part) = about.taken {
            let line = Rect::from_min_size(
                place.left_bottom() - Vec2::new(0.0, 4.0),
                Vec2::new(width.min(220.0), 4.0),
            );
            let round = widgets::corners(ui, 2);
            ui.painter().rect_filled(line, round, p.raised);
            // What is there at all can be seen.
            let part = if part > 0.0 {
                part.clamp(0.02, 1.0)
            } else {
                0.0
            };
            let full = line.with_max_x(line.left() + line.width() * part);
            ui.painter().rect_filled(full, round, p.accent);
        }

        let field = field.min(room);
        let at = if beside {
            egui::pos2(inner.right() - field, inner.center().y - least / 2.0)
        } else {
            egui::pos2(inner.left(), inner.bottom() - least)
        };
        let place = Rect::from_min_size(at, Vec2::new(field, least));
        let mut child = ui.new_child(UiBuilder::new().max_rect(place).layout(down));
        child.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        add(&mut child, field);
        whole
    }
}

/// One of a few, from a list as wide as the others.
fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    label: &str,
    width: f32,
    now: &mut T,
    all: impl IntoIterator<Item = T>,
    name: impl Fn(T) -> String,
) {
    let shown = name(*now);
    let shown = widgets::chosen(ui, &shown, width).into_owned();
    let list = widgets::as_wide(ui, width, |ui| {
        egui::ComboBox::from_id_salt(label)
            .selected_text(shown)
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                for v in all {
                    if ui.selectable_label(*now == v, name(v)).clicked() {
                        *now = v;
                    }
                }
            })
    });
    crate::focus::name(&list.response, label);
}

/// A button as wide as the lists, with an icon at its left if there is one for it. `name` says
/// what it is for, where `text` alone does not.
fn wide_button(ui: &mut Ui, icon: Option<Icon>, text: &str, name: &str, width: f32) -> bool {
    let sides = if icon.is_some() { 30.0 } else { 8.0 };
    let font = FontId::proportional(13.0);
    let short = widgets::shortened(ui, text, &font, width - 2.0 * sides);
    let r = ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = sides;
        let button = egui::Button::new(short.into_owned()).truncate();
        ui.add_sized([width, 24.0], button)
    });
    let r = r.inner;
    if let Some(icon) = icon {
        let at = r.rect.left_center() + Vec2::new(17.0, 0.0);
        let place = egui::Rect::from_center_size(at, Vec2::splat(16.0));
        icons::paint(ui, icon, place, widgets::palette(ui).text_dim);
    }
    crate::focus::name(&r, name);
    r.clicked()
}

fn general(ui: &mut Ui, s: &mut Settings, out: &mut Outcome) {
    group(ui, |ui, rows| {
        let name = tr("settings-language");
        rows.row(ui, name, tr("settings-language-hint"), |ui, width| {
            language_choice(ui, s, true, width);
        });
        let (name, does) = (tr("shortcuts-title"), tr("shortcuts-physical-note"));
        rows.row(ui, name, does, |ui, width| {
            let text = tr("settings-edit-shortcuts");
            if wide_button(ui, Some(Icon::Keyboard), text, name, width) {
                *out = Outcome::Open(Dialog::Shortcuts(ShortcutsState::default()));
            }
        });
        let name = tr("settings-tips");
        rows.row(ui, name, tr("settings-tips-hint"), |ui, width| {
            choice(ui, name, width, &mut s.tips, Tips::ALL, |t| {
                tr(t.name_key()).to_owned()
            });
        });
    });
    group(ui, |ui, rows| {
        let name = tr("settings-updates");
        rows.row(ui, name, tr("update-privacy"), |ui, width| {
            let all = [Mode::AtStart, Mode::Manual].map(Some);
            choice(ui, name, width, &mut s.updates, all, |m| match m {
                Some(Mode::AtStart) => tr("update-at-start").to_owned(),
                Some(Mode::Manual) => tr("update-manual").to_owned(),
                None => "–".to_owned(),
            });
        });
        let version = updates::current().to_string();
        let have = trf("update-have", &[("version", version.into())]);
        rows.row(ui, &have, tr("settings-version-hint"), |ui, width| {
            let text = tr("update-check-now");
            if wide_button(ui, None, text, text, width) {
                *out = Outcome::Run(Action::CheckUpdates);
            }
        });
    });
}

fn look(ui: &mut Ui, st: &mut State, s: &mut Settings) {
    group(ui, |ui, rows| {
        let about = About {
            name: tr("settings-theme"),
            does: tr("settings-theme-hint"),
            ..About::default()
        };
        rows.place(ui, about, 0.0, Sense::hover(), |_, _| ());
        let groups = Theme::groups();
        let used = groups.iter().position(|(_, all)| all.contains(&s.theme));
        let shown = st.themes.or(used).unwrap_or(0).min(groups.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for (n, (key, _)) in groups.iter().enumerate() {
                if tab(ui, tr(key), n == shown) {
                    st.themes = Some(n);
                }
            }
        });
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        if groups[shown].1.is_empty() {
            let dim = widgets::palette(ui).text_dim;
            ui.label(egui::RichText::new(tr("theme-none-yet")).color(dim));
        }
        theme_choice(ui, s, &groups[shown].1, true);
        ui.add_space(2.0);
        let look = [
            s.theme.faces().is_some(),
            s.theme.picture().is_some(),
            s.theme.decor().is_some(),
        ];
        if look.contains(&true) {
            let (name, does) = (tr("settings-theme-look"), tr("settings-theme-look-hint"));
            rows.switch(ui, name, does, &mut s.theme_look);
        }
    });
    group(ui, |ui, rows| {
        let own = &mut s.backdrop;
        let failed = |why: &String| trf("settings-picture-failed", &[("why", why.into())]);
        let problem = st.picture_problem.as_ref().map(failed);
        let about = About {
            name: tr("settings-picture"),
            does: tr("settings-picture-hint"),
            now: problem.as_deref().unwrap_or_default(),
            ..About::default()
        };
        let file = own.file.as_deref().map(std::path::Path::new);
        let file = file.and_then(|f| f.file_name()?.to_str());
        let shown = file.unwrap_or(tr("settings-picture-choose")).to_owned();
        rows.place(ui, about, FIELD, Sense::hover(), |ui, width| {
            if wide_button(ui, None, &shown, about.name, width)
                && let Some(file) = crate::files::pick_picture()
            {
                own.file = Some(file.to_string_lossy().into_owned());
            }
        });
        if own.file.is_none() {
            return;
        }
        let name = tr("settings-picture-strength");
        rows.row(ui, name, tr("settings-picture-strength-hint"), |ui, _| {
            // Seen while it is dragged: nothing moves by that.
            let mut held = None;
            let range = [crate::backdrop::LEAST, 1.0];
            percent(ui, name, &mut held, &mut own.strength, range);
            if let Some(v) = held {
                own.strength = v;
            }
        });
        let name = tr("settings-picture-off");
        rows.row(ui, name, tr("settings-picture-off-hint"), |ui, width| {
            if wide_button(ui, None, tr("settings-picture-off-do"), name, width) {
                own.file = None;
            }
        });
    });
    group(ui, |ui, rows| {
        let name = tr("settings-surround");
        rows.row(ui, name, tr("settings-surround-hint"), |ui, width| {
            choice(ui, name, width, &mut s.surround, Surround::ALL, |v| {
                tr(v.name_key()).to_owned()
            });
        });
        let (name, does) = (tr("settings-motion"), tr("settings-motion-hint"));
        rows.switch(ui, name, does, &mut s.motion);
        let (name, does) = (tr("settings-scroll-bars"), tr("settings-scroll-bars-hint"));
        rows.switch(ui, name, does, &mut s.scroll_bars);
    });
}

/// One of the groups of themes. True if it was chosen.
fn tab(ui: &mut Ui, name: &str, on: bool) -> bool {
    let p = widgets::palette(ui);
    let color = if on { p.text } else { p.text_dim };
    let font = FontId::proportional(12.0);
    let text = ui.painter().layout_no_wrap(name.to_owned(), font, color);
    let size = Vec2::new(text.size().x + 16.0, text.size().y.max(16.0) + 8.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
    let fill = match (on, r.hovered()) {
        (true, _) => p.selected,
        (false, true) => p.hover,
        (false, false) => p.raised,
    };
    ui.painter()
        .rect_filled(rect, widgets::corners(ui, 4), fill);
    let at = rect.center() - text.size() / 2.0;
    ui.painter().galley(at, text, color);
    r.clicked()
}

/// How much finished frames may take, and what they take now. True if they are to go.
fn cache(ui: &mut Ui, l: &mut Limits, now: &Now) -> bool {
    let mut clear = false;
    group(ui, |ui, rows| {
        for limit in crate::cache_settings::limits(l, now) {
            let name = tr(limit.name);
            let about = About {
                name,
                does: tr(limit.does),
                now: &limit.now,
                taken: limit.taken,
            };
            rows.place(ui, about, FIELD, Sense::hover(), |ui, width| {
                let all = limit.all.iter().copied();
                let amount = crate::cache_settings::amount;
                choice(ui, name, width, limit.value, all, amount);
            });
        }
    });
    group(ui, |ui, rows| {
        let name = tr("settings-cache");
        rows.row(ui, name, tr("settings-cache-hint"), |ui, width| {
            let text = tr("action-clear-cache");
            clear = wide_button(ui, None, text, text, width);
        });
    });
    clear
}

/// A list with the size of the text, by half points, each written as large as it is.
fn text_size(ui: &mut Ui, name: &str, size: &mut f32) {
    let points = |v: f32| (v * TEXT_POINTS * 10.0).round() / 10.0;
    let now = points(*size);
    let [least, most] = [TEXT_MIN, TEXT_MAX].map(|v| (points(v) * 2.0) as u8);
    let slot = egui::Id::unique("text_size_opened");
    let width = ui.available_width();
    let list = widgets::as_wide(ui, width, |ui| {
        egui::ComboBox::from_id_salt("text_size")
            .selected_text(format!("{now} pt"))
            .width(width)
            .height(320.0)
            .show_ui(ui, |ui| {
                for n in least..=most {
                    let n = f32::from(n) / 2.0;
                    // All that is written is as large as the size says already.
                    let text = RichText::new(format!("{n} pt")).size(n / *size);
                    let entry = ui.selectable_label(n == now, text);
                    if n == now {
                        widgets::reveal(ui, slot, &entry);
                    }
                    if entry.clicked() {
                        *size = n / TEXT_POINTS;
                    }
                }
            })
    });
    if list.response.clicked() {
        widgets::opened(ui, slot);
    }
    crate::focus::name(&list.response, name);
}

/// A slider in percent. What it is dragged to is in `held` until it is let go.
fn percent(ui: &mut Ui, name: &str, held: &mut Option<f32>, value: &mut f32, range: [f32; 2]) {
    let mut n = (held.unwrap_or(*value) * 100.0).round();
    let slider = egui::Slider::new(&mut n, range[0] * 100.0..=range[1] * 100.0)
        .step_by(1.0)
        .max_decimals(0)
        .update_while_editing(false)
        .suffix(" %");
    // What the number behind it leaves, however large the letters are.
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widest = ui
        .painter()
        .layout_no_wrap("400 %".into(), font, egui::Color32::WHITE);
    let space = ui.spacing();
    let number = widest.size().x + 2.0 * space.button_padding.x + space.item_spacing.x;
    ui.spacing_mut().slider_width = (ui.available_width() - number).max(80.0);
    let r = ui.add_enabled(range[1] > range[0], slider);
    crate::focus::name(&r, name);
    if r.dragged() {
        *held = Some(n / 100.0);
    } else if let Some(v) = held.take() {
        *value = v;
    } else if r.changed() {
        *value = n / 100.0;
    }
}

fn sizes(ui: &mut Ui, st: &mut State, s: &mut Settings, most: f32) {
    let lang = i18n::lang();
    if st.fonts.as_ref().is_none_or(|(l, _)| *l != lang) {
        st.fonts = Some((lang, Offer::new(ui.ctx(), lang)));
    }
    if let Some((_, o)) = &mut st.fonts
        && let Offer::Looking(rx) = o
        && let Ok(found) = rx.try_recv()
    {
        *o = Offer::Here(found);
    }

    let drawn = s.scale.min(most);
    let mut scale = drawn;
    let n = |v: f32| scale::percent(v).into();
    let about = if s.scale > most {
        let names = [("n", n(s.scale)), ("most", n(most))];
        trf("settings-scale-waits", &names)
    } else if s.scale >= most && most < crate::settings::SCALE_MAX {
        // Only for those who are at the end of it.
        trf("settings-scale-room", &[("most", n(most))])
    } else {
        tr("settings-scale-hint").to_owned()
    };
    group(ui, |ui, rows| {
        let name = tr("settings-scale");
        rows.row(ui, name, &about, |ui, _| {
            percent(ui, name, &mut st.scale, &mut scale, [SCALE_MIN, most]);
        });
        let name = tr("settings-text-size");
        rows.row(ui, name, tr("settings-text-size-hint"), |ui, _| {
            text_size(ui, name, &mut s.letters.size);
        });
    });
    if scale != drawn {
        s.scale = scale;
    }

    let none = Fonts::default();
    let (fonts, ready) = match &st.fonts {
        Some((_, Offer::Here(f))) => (f, true),
        _ => (&none, false),
    };
    // What is being dragged is shown in the sample first.
    let larger = st.scale.map_or(1.0, |v| v / drawn);
    group(ui, |ui, rows| {
        for (label, does, own, family, all) in [
            (
                tr("settings-font"),
                tr("settings-font-hint"),
                "IBM Plex Sans",
                &mut s.letters.font,
                &fonts.interface,
            ),
            (
                tr("settings-number-font"),
                tr("settings-number-font-hint"),
                "IBM Plex Mono",
                &mut s.letters.numbers,
                &fonts.numbers,
            ),
        ] {
            let gone = family
                .as_ref()
                .filter(|f| !mish_text::families().contains(f));
            let gone = gone.map(|f| {
                let names = [("name", f.clone().into()), ("own", own.into())];
                trf("settings-font-missing", &names)
            });
            let does = gone.as_deref().unwrap_or(does);
            rows.row(ui, label, does, |ui, width| {
                ui.add_enabled_ui(ready, |ui| {
                    let now = family.as_deref();
                    let chosen = widgets::as_wide(ui, width, |ui| {
                        font_picker::interface(ui, label, now, own, all, width)
                    });
                    if let Some(f) = chosen {
                        *family = f;
                    }
                });
            });
        }
        sample(ui, larger);
    });
    group(ui, |ui, rows| {
        let changed = s.scale != 1.0 || s.letters != Letters::default();
        let name = tr("settings-size-reset");
        rows.row(ui, name, tr("settings-size-reset-hint"), |ui, width| {
            ui.add_enabled_ui(changed, |ui| {
                if wide_button(ui, None, tr("settings-reset"), name, width) {
                    s.scale = 1.0;
                    s.letters = Letters::default();
                }
            });
        });
    });
}

/// How the fonts look, everything `larger` than it is now.
fn sample(ui: &mut Ui, larger: f32) {
    let p = widgets::palette(ui);
    egui::Frame::new()
        .fill(p.base)
        .corner_radius(widgets::corners(ui, 4))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            let text = RichText::new(tr("settings-sample-text")).size(TEXT_POINTS * larger);
            ui.add(egui::Label::new(text.color(p.text)).wrap());
            let numbers = FontId::monospace(12.0 * larger);
            let text = RichText::new("0:00:12:05   1920 × 1080   0123456789");
            ui.label(text.font(numbers).color(p.text_dim));
        });
    ui.add_space(SIDE);
}

fn projects(ui: &mut Ui, s: &mut Settings) {
    group(ui, |ui, rows| {
        let (name, does) = (tr("settings-reopen"), tr("settings-reopen-hint"));
        rows.switch(ui, name, does, &mut s.reopen);
        let name = tr("settings-versions");
        rows.row(ui, name, tr("settings-versions-hint"), |ui, width| {
            let every = &mut s.version_minutes;
            choice(ui, name, width, every, VERSION_MINUTES, |m| {
                trf("settings-versions-every", &[("n", i64::from(m).into())])
            });
        });
    });
}
