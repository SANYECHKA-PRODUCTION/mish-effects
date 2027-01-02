// SPDX-License-Identifier: GPL-3.0-only
//! Texts and controls that have to fit: in small windows, and in languages with long words.

use super::{Launch, MishApp};
use crate::dialogs::Dialog;
use crate::expressions::Place;
use crate::i18n::Lang;
use crate::panels::Panel;
use crate::queue::Queue;
use crate::session::Session;
use crate::settings_window::{Page, State};
use crate::theme::Theme;
use egui::accesskit::Role;
use egui::epaint::{ClippedShape, Shape, TextShape};
use egui::{Rect, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use mish_core::{Command, Expression, LayerRef};

pub(super) type Window = Harness<'static, MishApp>;

pub(super) const LARGE: Vec2 = vec2(1440.0, 900.0);
/// The least the program can be made.
pub(super) const SMALL: Vec2 = crate::scale::ROOM;
/// Short words, long ones, and another alphabet.
const LANGS: [Lang; 3] = [Lang::En, Lang::De, Lang::Ru];

fn texts<'a>(s: &'a Shape, clip: Rect, out: &mut Vec<(Rect, &'a TextShape)>) {
    match s {
        Shape::Vec(all) => all.iter().for_each(|s| texts(s, clip, out)),
        Shape::Text(t) if !t.galley.text().trim().is_empty() => out.push((clip, t)),
        _ => {}
    }
}

/// Texts that are cut without "…", lie over each other or are not on the screen.
fn faults(shapes: &[ClippedShape], screen: Rect) -> Vec<String> {
    let mut all = Vec::new();
    for s in shapes {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let mut out = Vec::new();
    let mut seen: Vec<(Rect, &str)> = Vec::new();
    for (clip, t) in all {
        let r = t.visual_bounding_rect();
        let text = t.galley.text();
        // What a list has scrolled away is cut by the list.
        if clip.contains_rect(screen) && !screen.expand(1.0).contains_rect(r) {
            out.push(format!("off the screen {text:?} {r}"));
        }
        let there = r.intersect(clip);
        if !there.is_positive() {
            continue;
        }
        if r.right() > clip.right() + 1.0 || r.left() < clip.left() - 1.0 {
            out.push(format!("cut {text:?} {r} by {clip}"));
        }
        for (other, name) in &seen {
            let both = there.intersect(*other);
            if both.width() > 2.0 && both.height() > 3.0 {
                out.push(format!("over each other {text:?} and {name:?} at {both}"));
            }
        }
        seen.push((there, text));
    }
    out
}

/// What was drawn of the window, or only of the dialog that is open over it.
fn in_front(h: &Window) -> &[ClippedShape] {
    let all = &h.output().shapes;
    let screen = h.ctx.content_rect();
    let dims = |s: &ClippedShape| match &s.shape {
        Shape::Rect(r) => r.rect.contains_rect(screen) && (1..255).contains(&r.fill.a()),
        _ => false,
    };
    let from = if h.state().dialog.is_open() {
        all.iter().rposition(dims).expect("a dimmed window") + 1
    } else {
        0
    };
    &all[from..]
}

pub(super) fn faults_of(h: &Window) -> Vec<String> {
    faults(in_front(h), h.ctx.content_rect())
}

pub(super) fn window(
    size: Vec2,
    lang: Lang,
    file: &str,
    look: Option<Theme>,
    show: &str,
) -> Window {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    // A copy: what a test changes would go into a journal next to the example.
    let path = std::path::PathBuf::from(format!("{dir}{file}.mish"));
    let session = Session::copy(&path, &path, file.to_owned(), None);
    let session = session.expect("the example");
    let layer = match file {
        "effects" => "Two colours",
        "text" => "Title",
        "expressions" => "Label",
        _ => "Shapes",
    };
    // Some dialogs take more frames than usual to come to rest, on Windows six.
    let b = Harness::builder().with_size(size).with_max_steps(20);
    // The runners have no fonts for some of the languages: there are boxes, as in the program.
    let b = b.allow_missing_glyphs();
    let light = look.is_some_and(|t| t.palette().light);
    let b = b.with_theme(if light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    let b = if look.is_some() { b.wgpu() } else { b };
    let mut h = b.build_eframe(|cc| {
        MishApp::new(
            cc,
            Launch {
                session: Some(session),
                adapter: "Apple M5 · Metal · IntegratedGpu".into(),
                lang: Some(lang),
                theme: look,
                show: (!show.is_empty()).then(|| show.to_owned()),
                layer: Some(layer.to_owned()),
                ..Launch::default()
            },
        )
    });
    h.run_steps(8);
    h
}

/// Three renders: a usual one, one with a long name under way, and one that failed.
fn queue(comp: mish_core::Id) -> Queue {
    let mut q = Queue::new(egui::Context::default());
    let long = "Opening titles, second version with the longer music";
    q.add(comp, "Main".into(), "/films/Main.mp4".into(), [0, 250]);
    let file = format!("/films/{long}.mov");
    q.add(comp, long.into(), file.into(), [0, 12_500]);
    q.add(comp, "Failed".into(), "/films/failed.mov".into(), [0, 250]);
    let (done, total) = (1200, 12_500);
    q.items[1].state = crate::queue::State::Rendering {
        done,
        total,
        left: Some(std::time::Duration::from_secs(5025)),
    };
    let why = "the disk is full, nothing more can be written to it";
    let why = crate::queue::Failure::of(std::io::Error::other(why));
    q.items[2].state = crate::queue::State::Failed(why);
    q.add(
        comp,
        "Several".into(),
        "/films/Several.mov".into(),
        [0, 250],
    );
    q.items[3].add_file();
    q.items[3].set_preset(1, crate::queue::Preset::named("exrlayers").expect("known"));
    q.items[3].add_file();
    q
}

fn versions() -> Dialog {
    let one = |n: u64| mish_project::store::Version {
        path: format!("{n}.mish").into(),
        at: std::time::SystemTime::now(),
        bytes: 1024 * n,
    };
    Dialog::Versions(crate::dialogs::VersionsState {
        project: Some("effects.mish".into()),
        versions: (1..40).map(one).collect(),
        ..Default::default()
    })
}

pub(super) fn dialogs() -> Vec<Dialog> {
    // With the button that saves its size.
    let mut odd = crate::dialogs::CompForm::new("Main".into());
    (odd.width, odd.height) = (12_345.0, 12_345.0);
    let mut all = vec![
        Dialog::Shortcuts(Default::default()),
        versions(),
        Dialog::Welcome,
        Dialog::Palette(Default::default()),
        Dialog::Unsaved(crate::dialogs::After::Quit),
        Dialog::Comp(Box::new(crate::dialogs::CompForm::new("Main".into()))),
        Dialog::Comp(Box::new(odd)),
        Dialog::Precompose(crate::precompose::Form::new("Main".into(), true)),
        Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0)),
    ];
    all.extend(Page::ALL.map(|p| Dialog::Settings(State::at(p))));
    all
}

#[test]
fn dialogs_fit_into_the_smallest_window() {
    // The edges of dialogs are thicker in some themes.
    let usual = LANGS.map(|lang| (lang, Theme::Graphite));
    for (lang, theme) in usual.into_iter().chain([(Lang::Ru, Theme::Zine)]) {
        let mut h = window(SMALL, lang, "effects", None, "");
        h.state_mut().settings.theme = theme;
        for dialog in dialogs() {
            let name = format!("{lang:?} {theme:?} {dialog:?}");
            h.state_mut().dialog = dialog;
            // The first frames only measure it.
            h.run_steps(6);
            assert_eq!(faults_of(&h), [""; 0], "{}", &name[..name.len().min(60)]);
        }
    }
}

/// Everything that is written in the open dialog, and where.
fn written(h: &Window) -> Vec<(String, Rect)> {
    let mut all = Vec::new();
    for s in in_front(h) {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let one = |(_, t): &(Rect, &TextShape)| (t.galley.text().to_owned(), t.visual_bounding_rect());
    all.iter().map(one).collect()
}

/// A dialog that is open while the window gets smaller, or everything in it larger, looks as if
/// it had been opened then.
#[test]
fn dialogs_get_smaller_with_the_window() {
    let steps = |h: &mut Window, size: Vec2| {
        for _ in 0..20 {
            h.set_size(size / h.ctx.zoom_factor());
            h.step();
        }
    };
    for (dialog, again) in dialogs().into_iter().zip(dialogs()) {
        let name = format!("{dialog:?}");
        let name = &name[..name.len().min(40)];
        let mut h = window(LARGE, Lang::Ru, "effects", None, "");
        h.state_mut().dialog = dialog;
        steps(&mut h, LARGE);
        // As with the slider in the settings.
        h.state_mut().settings.scale = 2.0;
        steps(&mut h, LARGE);
        assert!(h.ctx.zoom_factor() > 1.5);
        assert_eq!(faults_of(&h), [""; 0], "{name}");

        let mut other = window(LARGE, Lang::Ru, "effects", None, "");
        other.state_mut().settings.scale = 2.0;
        steps(&mut other, LARGE);
        other.state_mut().dialog = again;
        steps(&mut other, LARGE);
        let (now, then) = (written(&h), written(&other));
        assert_eq!(now.len(), then.len(), "{name}");
        for ((text, a), (_, b)) in now.iter().zip(&then) {
            assert!(
                (a.min - b.min).length() < 1.5,
                "{name}: {text:?} at {a}, not {b}"
            );
        }
    }
}

/// A text that is read from right to left begins at the right: what is left out is at the
/// left. egui cuts at the right, so it must not have to.
#[test]
fn texts_from_right_to_left_are_cut_at_their_end() {
    let from_right = |c: char| (0x0590..=0x08FF).contains(&u32::from(c));
    let mut dots = 0;
    for show in [
        "",
        "effect-controls",
        "effects",
        "character",
        "preview",
        "shortcuts",
    ] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(SMALL, Lang::Ar, "text", None, show);
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            for (_, t) in all {
                let text = t.galley.text();
                if text.contains(from_right) {
                    assert!(!t.galley.elided, "{show} {letters}: {text:?}");
                    dots += usize::from(text.starts_with('…'));
                }
            }
        }
    }
    assert!(dots > 10, "{dots} texts are too long");
}

/// The menus, the name of the project, and the buttons at the end do not lie over each other,
/// with the longest words and the largest letters.
#[test]
fn the_title_bar_has_room_for_its_buttons() {
    let menus = [
        "file", "edit", "comp", "layer", "anim", "view", "window", "help",
    ];
    let actions = ["action-undo", "action-redo", "action-save"];
    for lang in Lang::ALL {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(SMALL, lang, "effects", None, "");
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            let name = format!("{lang:?} {letters}");
            let of = |h: &Window, key: &str| {
                let text = crate::i18n::tr_in(lang, key);
                let all = h.query_all_by_role_and_label(Role::Button, text);
                let top = all.map(|b| b.rect()).find(|r| r.top() < 40.0);
                top.unwrap_or_else(|| panic!("{name}: no {key}"))
            };
            let mut end = 0.0;
            for key in menus {
                let r = of(&h, &format!("menu-{key}"));
                assert!(r.left() >= end - 0.5, "{name}: {key} at {r}, after {end}");
                end = r.right();
            }
            // The project between them, whole or cut or not at all.
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let title = |t: &TextShape| t.galley.text() == "effects" && t.pos.y < 40.0;
            if let Some((_, t)) = all.iter().find(|(_, t)| title(t)) {
                let r = t.visual_bounding_rect();
                assert!(r.left() >= end, "{name}: the project at {r}, after {end}");
                end = r.right();
                let menu = of(&h, "menu-help");
                assert!(off(r, menu) < 1.5, "{name}: {r} is not in line with {menu}");
            } else {
                // Only with no room for a few letters.
                let room = of(&h, actions[0]).left() - end;
                assert!(letters > 1.0 && room < 80.0, "{name}: no project in {room}");
            }
            for key in actions {
                let r = of(&h, key);
                assert!(r.left() >= end - 0.5, "{name}: {key} at {r}, after {end}");
                end = r.right();
            }
            assert!(end <= SMALL.x, "{name}: {end}");

            // The program's own name is in the title of the window, which the system draws right
            // above: it is not said twice, and the menus begin where the panels do.
            h.set_size(LARGE);
            h.run_steps(4);
            let own = crate::i18n::tr_in(lang, "app-name");
            assert!(h.query_by_role_and_label(Role::Label, own).is_none());
            assert!(of(&h, "menu-file").left() < 16.0, "{name}");
        }
    }
}

/// A window that has come to rest is asked for controls without a name; see `Harness::run`.
#[test]
fn everything_in_dialogs_has_a_name() {
    use mish_core::project::Footage;
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    for dialog in dialogs() {
        h.state_mut().dialog = dialog;
        h.run();
    }
    let s = h.state_mut().session.as_mut().expect("open");
    let id = s.doc.project().peek_id();
    let (name, footage) = ("one.mov".into(), Footage::file("/nowhere/one.mov"));
    let parent = None;
    s.apply_in(
        mish_core::Command::AddFootage {
            id,
            name,
            parent,
            footage,
        },
        None,
    );
    let spaces = vec!["ACEScg".to_owned()];
    let form = crate::footage::Form::new(s.doc.project(), &[id], id, spaces);
    h.state_mut().dialog = Dialog::Footage(Box::new(form.expect("footage")));
    h.run();
}

/// However many sound tracks a file has, its settings can be accepted.
#[test]
fn the_settings_of_footage_fit_the_smallest_window() {
    use mish_core::project::{Footage, FootageMeta, SoundTrack};
    let mut h = window(SMALL, Lang::En, "effects", None, "");
    let mut footage = Footage::file("/nowhere/one.mkv");
    let track = |n| SoundTrack {
        name: "A long name of a track ".repeat(3),
        language: "eng".into(),
        channels: 2,
        main: n == 0,
        readable: true,
    };
    footage.meta = Some(FootageMeta {
        width: 64,
        height: 36,
        frames: 50,
        frame_rate: mish_core::FrameRate::FPS_25,
        duration: mish_core::Time::from_seconds(2),
        has_video: true,
        has_audio: true,
        still: false,
        sounds: (0..12).map(track).collect(),
        layers: Vec::new(),
    });
    let s = h.state_mut().session.as_mut().expect("open");
    let id = s.doc.project().peek_id();
    let (name, parent) = ("one.mkv".into(), None);
    let add = mish_core::Command::AddFootage {
        id,
        name,
        parent,
        footage,
    };
    assert!(s.apply_in(add, None));
    let form = crate::footage::Form::new(s.doc.project(), &[id], id, vec!["ACEScg".into()]);
    h.state_mut().dialog = Dialog::Footage(Box::new(form.expect("footage")));
    h.run_steps(4);
    let screen = h.ctx.content_rect();
    for name in ["OK", "Cancel"] {
        let r = h.get_by_role_and_label(Role::Button, name).rect();
        assert!(screen.contains_rect(r), "{name} at {r}");
    }
}

#[test]
fn the_shortcuts_can_be_closed_and_reset_in_the_smallest_window() {
    let mut h = window(SMALL, Lang::En, "effects", None, "shortcuts");
    h.run_steps(4);
    let screen = h.ctx.content_rect();
    for name in ["Close", "Reset all"] {
        let r = h.get_by_role_and_label(Role::Button, name).rect();
        assert!(screen.contains_rect(r), "{name} at {r}");
    }
    h.get_by_role_and_label(Role::Button, "Close").click();
    h.run_steps(3);
    assert!(!h.state().dialog.is_open());
}

#[test]
fn the_render_queue_keeps_its_columns_apart() {
    let shown = |width: f32| {
        let mut h = Harness::builder()
            .with_size(vec2(width, 260.0))
            .build_ui_state(
                |ui, q: &mut Queue| {
                    let mut cx = crate::queue_panel::Ctx {
                        project: None,
                        gone: &Default::default(),
                        templates: &mut Vec::new(),
                        keymap: None,
                    };
                    crate::queue_panel::show(ui, q, &mut cx);
                },
                queue(mish_core::Id(1)),
            );
        h.run_steps(3);
        faults(&h.output().shapes, h.ctx.content_rect())
    };
    for width in [320.0, 480.0, 610.0, 1100.0, 2000.0] {
        assert_eq!(shown(width), [""; 0], "{width}");
    }
}

/// The times of the ruler that are drawn.
fn times(h: &Window) -> Vec<String> {
    let mut all = Vec::new();
    for s in &h.output().shapes {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let size = |t: &TextShape| t.galley.job.sections[0].format.font_id.size;
    let time = |t: &str| t.len() == 8 && t.split(':').all(|n| n.parse::<u32>().is_ok());
    all.iter()
        .filter(|(_, t)| size(t) == 10.0 && time(t.galley.text()))
        .map(|(_, t)| t.galley.text().to_owned())
        .collect()
}

#[test]
fn the_ruler_has_no_part_of_a_time() {
    for size in [LARGE, SMALL] {
        let h = window(size, Lang::En, "effects", None, "");
        let cut = |f: &String| f.contains(":0");
        let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
        assert_eq!(found, [""; 0], "{size}");
        // The ones that fit are there.
        let times = times(&h);
        assert!(times.len() >= 2 && times[0] == "00:00:00", "{times:?}");
    }
}

#[test]
fn the_graph_says_and_offers_everything_in_a_small_window() {
    for lang in LANGS {
        let mut h = window(SMALL, lang, "effects", None, "graph");
        let hint = crate::i18n::tr_in(lang, "graph-empty");
        let about = |f: &String| f.contains(hint);
        let found: Vec<String> = faults_of(&h).into_iter().filter(about).collect();
        assert_eq!(found, [""; 0], "{lang:?}");
        // The last of the tools is beyond the edge, and can be scrolled to.
        let last = crate::i18n::tr_in(lang, "action-key-hold");
        let right = h.ctx.content_rect().right();
        let at = |h: &Window| h.get_by_role_and_label(Role::Button, last).rect();
        assert!(at(&h).right() > right, "{lang:?}: there is room for all");
        h.get_by_role_and_label(Role::Button, last).scroll_to_me();
        h.run_steps(30);
        assert!(at(&h).right() <= right, "{lang:?}: {}", at(&h));
    }
}

#[test]
fn long_names_in_lists_end_with_dots() {
    use crate::widgets::{Lead, Row};
    let name = "Opening titles, second version";
    for detail in ["", "1920×1080"] {
        let mut h = Harness::builder()
            .with_size(vec2(170.0, 60.0))
            .build_ui(move |ui| {
                let row = Row {
                    depth: 1,
                    fold: None,
                    lead: Lead::Icon(crate::icons::Icon::Comp),
                    name,
                    detail,
                    selected: false,
                    open: false,
                    alternate: false,
                    kept: 0.0,
                };
                row.show(ui);
            });
        h.run_steps(2);
        assert_eq!(faults(&h.output().shapes, h.ctx.content_rect()), [""; 0]);
        // The pointer over it shows it whole.
        let row = h.get_by_role_and_label(Role::ListItem, name).rect();
        h.hover_at(row.center());
        h.run_steps(60);
        assert!(h.query_by_role_and_label(Role::Label, name).is_some());
    }
}

#[test]
fn the_tabs_fit_over_narrow_panels() {
    let panels = ["", "character", "paragraph", "info", "audio", "effects"];
    for lang in LANGS {
        for show in panels.into_iter().chain(["effect-controls"]) {
            let h = window(SMALL, lang, "effects", None, show);
            assert_eq!(faults_of(&h), [""; 0], "{lang:?} {show}");
            let screen = h.ctx.content_rect();
            for tab in h.get_all_by_role(Role::Tab) {
                assert!(screen.contains_rect(tab.rect()), "{lang:?}: {}", tab.rect());
            }
            // So there is nothing to scroll.
            let bars = h.query_all_by_role(Role::ScrollBar).map(|b| b.rect());
            assert_eq!(bars.filter(|b| b.width() > b.height()).count(), 0);
        }
    }
    let mut h = window(SMALL, Lang::En, "effects", None, "");
    let name = "Effect Controls";
    let tab = h.get_by_role_and_label(Role::Tab, name).rect();
    h.hover_at(tab.center());
    h.run_steps(60);
    assert!(h.query_by_role_and_label(Role::Label, name).is_some());
}

#[test]
fn the_tabs_follow_the_window() {
    let shown = |h: &Window| {
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let of = |t: &TextShape| t.galley.text() == "Effect Controls";
        let tab = all.iter().find(|(_, t)| of(t)).expect("the tab").1;
        !tab.galley.elided
    };
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    assert!(shown(&h));
    for (size, whole) in [(SMALL, false), (LARGE, true)] {
        h.set_size(size);
        // It asks for the frame in which they are fitted; nothing else may come.
        let mut asked = false;
        for _ in 0..4 {
            h.step();
            let causes = h.ctx.repaint_causes();
            asked |= causes.iter().any(|c| c.file.ends_with("app.rs"));
        }
        assert!(asked, "{size}");
        assert_eq!(shown(&h), whole, "{size}");
    }
}

#[test]
fn the_lists_of_the_preview_fit_into_its_panel() {
    for lang in LANGS {
        for size in [SMALL, vec2(1100.0, 700.0), LARGE] {
            let h = window(size, lang, "effects", None, "preview");
            assert_eq!(faults_of(&h), [""; 0], "{lang:?} {size}");
            let tab = crate::i18n::tr_in(lang, "panel-preview");
            let tab = h.get_by_role_and_label(Role::Tab, tab).rect();
            let name = crate::i18n::tr_in(lang, "preview-range");
            let list = h.get_by_role_and_label(Role::ComboBox, name).rect();
            // The viewer begins where the panel ends.
            let viewer = crate::i18n::tr_in(lang, "panel-composition");
            let viewer = h.get_by_role_and_label(Role::Tab, viewer).rect();
            assert!(list.right() < viewer.left() - 4.0, "{lang:?} {list}");
            assert!(list.width() > 90.0 && list.top() > tab.bottom());
        }
    }
}

#[test]
fn hints_of_empty_panels_keep_off_the_edges() {
    for lang in LANGS {
        for size in [vec2(170.0, 200.0), vec2(170.0, 70.0), vec2(400.0, 200.0)] {
            let of = |key| crate::i18n::tr_in(lang, key);
            let (title, hint) = (of("empty-no-comp"), of("empty-pick-comp"));
            let mut h = Harness::builder().with_size(size).build_ui(move |ui| {
                crate::widgets::empty(ui, crate::icons::Icon::Layers, title, hint);
            });
            h.run_steps(2);
            let screen = h.ctx.content_rect();
            assert_eq!(
                faults(&h.output().shapes, screen),
                [""; 0],
                "{lang:?} {size}"
            );
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            assert_eq!(all.len(), 2);
            for (_, t) in all {
                let r = t.visual_bounding_rect();
                let room = screen.shrink2(vec2(10.0, 0.0));
                assert!(room.contains_rect(r), "{lang:?} {size}: {r}");
            }
        }
    }
}

/// The scroll bars that can be seen in the dialog.
fn bars(h: &Window) -> usize {
    let boxes = in_front(h).iter().filter_map(|s| match &s.shape {
        Shape::Rect(r) if r.fill.a() > 60 => Some(r.rect),
        _ => None,
    });
    let boxes: Vec<Rect> = boxes.collect();
    let edge = boxes.iter().map(|r| r.right()).fold(0.0, f32::max);
    // At the right end, narrow and upright.
    let bar = |r: &&Rect| {
        r.right() > edge - 40.0 && (4.0..=8.0).contains(&r.width()) && r.height() > r.width() + 2.0
    };
    boxes.iter().filter(bar).count()
}

#[test]
fn dialogs_show_that_there_is_more_below() {
    let comp = || Dialog::Comp(Box::new(crate::dialogs::CompForm::new("Main".into())));
    let look = || Dialog::Settings(State::at(Page::Look));
    let short = || Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0));
    let keys = || Dialog::Shortcuts(Default::default());
    let palette = || Dialog::Palette(Default::default());
    let all: [(Vec2, &dyn Fn() -> Dialog, usize); 8] = [
        (SMALL, &comp, 1),
        (SMALL, &look, 1),
        (SMALL, &keys, 1),
        (SMALL, &versions, 1),
        (SMALL, &palette, 1),
        (LARGE, &keys, 1),
        // Everything is there already.
        (SMALL, &short, 0),
        (LARGE, &comp, 0),
    ];
    for (size, dialog, count) in all {
        let mut h = window(size, Lang::En, "effects", None, "");
        h.state_mut().dialog = dialog();
        h.run_steps(20);
        let name = format!("{:?}", h.state().dialog);
        assert_eq!(bars(&h), count, "{size} {}", &name[..name.len().min(30)]);
    }
}

/// How far the middle of `r` is from the middle of the row that `of` is in.
fn off(r: Rect, of: Rect) -> f32 {
    (r.center().y - of.center().y).abs()
}

/// Whatever a value is changed with: numbers, colours, lists, check marks, curves and files.
#[test]
fn values_are_level_with_the_names_of_their_properties() {
    use mish_core::{Id, LayerRef, Time};
    let (comp, layer) = (Id(1), Id(2));
    let fields = [
        Role::Slider,
        Role::ColorWell,
        Role::ComboBox,
        Role::CheckBox,
        Role::Button,
    ];
    let mut kinds = std::collections::HashSet::new();
    for effect in crate::effects::ALL.iter() {
        let own = effect.of.props([100.0, 100.0]);
        let high = 40.0 * effect.params.len() as f32 + 40.0;
        let mut h = Harness::builder()
            .with_size(vec2(400.0, high))
            .build_ui(move |ui| {
                // As the theme has it.
                let space = ui.spacing_mut();
                space.interact_size.y = crate::widgets::ROW;
                space.button_padding = vec2(8.0, 4.0);
                for p in &effect.params {
                    let path = [p.param.id.to_owned()];
                    let prop = own.get(&path).expect("the parameter");
                    let (owner, at) = (("test", comp, layer), LayerRef { comp, layer });
                    crate::properties::property_row(
                        ui,
                        owner,
                        at,
                        p.key,
                        &path,
                        prop,
                        true,
                        Time::ZERO,
                    );
                }
            });
        h.run_steps(2);
        for p in &effect.params {
            // There are no layers and masks to choose from without a project. It is the list that
            // menus have.
            use mish_effects::ParamKind;
            if matches!(
                p.param.kind,
                ParamKind::Layer
                    | ParamKind::Sound
                    | ParamKind::Mask
                    | ParamKind::Outline { .. }
                    | ParamKind::ObjectLayer
                    | ParamKind::ObjectSet
            ) {
                continue;
            }
            let name = [("name", crate::i18n::tr(p.key).into())];
            let name = crate::i18n::trf("a11y-stopwatch", &name);
            // It is in the middle of the row, as the name is.
            let watch = h.get_by_role_and_label(Role::CheckBox, &name).rect();
            let mut found = 0;
            for role in fields {
                let there = h.query_all_by_role(role).map(|n| n.rect());
                for r in there.filter(|r| r.left() > watch.right() && off(*r, watch) < 12.0) {
                    let what = format!("{} {role:?} {r} at {watch}", p.key);
                    assert!(off(r, watch) < 0.1, "not level: {what}");
                    assert!(r.height() <= crate::fields::HEIGHT, "too high: {what}");
                    kinds.insert(format!("{role:?}"));
                    found += 1;
                }
            }
            assert!(found > 0, "{} has nothing to change it with", p.key);
        }
    }
    assert_eq!(kinds.len(), fields.len(), "{kinds:?}");
}

/// Show the properties of the selected layer in the timeline.
fn expand(h: &mut Window) {
    let comp = h.state().active_comp.expect("a composition");
    let st = h.state_mut().timelines.entry(comp).or_default();
    st.expanded.extend(st.selected.clone());
    h.run_steps(4);
}

#[test]
fn numbers_in_the_timeline_are_level_with_their_names() {
    // Only the rows that can be seen are there.
    let mut h = window(vec2(1440.0, 1600.0), Lang::En, "effects", None, "");
    expand(&mut h);
    let watches = h.query_all_by_role(Role::CheckBox);
    let watches: Vec<Rect> = watches.map(|w| w.rect()).collect();
    let mut found = 0;
    for field in h.query_all_by_role(Role::Slider) {
        let r = field.rect();
        // Only the timeline has the stopwatch behind the numbers, with the button of the
        // expression between them.
        let behind =
            |w: &&Rect| (0.0..40.0).contains(&(w.left() - r.right())) && off(r, **w) < 12.0;
        if let Some(w) = watches.iter().find(behind) {
            assert!(off(r, *w) < 0.1, "{r} at {w}");
            found += 1;
        }
    }
    assert!(found >= 4, "{found} numbers");
}

#[test]
fn names_of_themes_keep_apart() {
    for size in [SMALL, LARGE] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(size, Lang::Ru, "effects", None, "");
            h.state_mut().settings.letters.size = letters;
            h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
            h.run_steps(8);
            assert_eq!(faults_of(&h), [""; 0], "{size} {letters}");
        }
    }
}

/// What the themes draw, as it was painted: every picture and every filled rectangle.
fn painted(h: &Window) -> Vec<(Rect, Option<egui::Color32>)> {
    let one = |s: &ClippedShape| match &s.shape {
        Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => {
            Some((m.calc_bounds(), None))
        }
        Shape::Rect(r) if r.brush.is_some() => Some((r.rect, None)),
        Shape::Rect(r) => Some((r.rect, Some(r.fill))),
        _ => None,
    };
    h.output().shapes.iter().filter_map(one).collect()
}

/// The pictures in the title bar that are higher than its icons: the mark of a theme, or the row
/// of figures of a loud one.
fn drawn_in_the_title_bar(h: &Window) -> Vec<Rect> {
    let high = |(r, fill): &(Rect, Option<egui::Color32>)| {
        fill.is_none() && r.bottom() < 40.0 && r.height() > 20.0
    };
    let all = painted(h).into_iter().filter(high);
    all.map(|(r, _)| r).collect()
}

/// The band of a theme: a picture, or a line in its accent, along the lower edge of the title
/// bar and as wide as the window.
fn bands(h: &Window, t: Theme) -> Vec<Rect> {
    let wide = h.ctx.content_rect().width();
    let accent = t.palette().accent;
    let band = |(r, fill): &(Rect, Option<egui::Color32>)| {
        let line = fill.is_none_or(|f| f == accent && r.height() <= 1.0);
        line && r.width() >= wide && r.height() <= 8.0 && (38.0..=40.0).contains(&r.bottom())
    };
    let all = painted(h).into_iter().filter(band);
    all.map(|(r, _)| r).collect()
}

/// What a theme draws in the title bar is where nothing else is and whole, the row of a loud
/// theme is gone where there is no room for it, and with the look of the theme off all of it is.
#[test]
fn drawings_of_themes_keep_off_the_title_bar() {
    let largest = crate::settings::TEXT_MAX;
    for (size, letters, row) in [
        (SMALL, largest, false),
        (SMALL, 1.0, true),
        (LARGE, 1.0, true),
    ] {
        let mut h = window(size, Lang::Ru, "effects", None, "");
        h.state_mut().settings.letters.size = letters;
        h.run_steps(4);
        assert_eq!(drawn_in_the_title_bar(&h), [], "the usual theme has none");
        for t in Theme::all().filter(|t| t.decor().is_some()) {
            h.state_mut().settings.theme = t;
            h.run_steps(4);
            assert_eq!(faults_of(&h), [""; 0], "{size} {t:?}");
            let all = drawn_in_the_title_bar(&h);
            if Theme::LOUD.contains(&t) {
                assert_eq!(all.len(), usize::from(row), "{size} {t:?}");
            } else {
                // A mark is small: there is room for it wherever the menus leave any.
                assert!(all.len() <= 1, "{size} {t:?}: {all:?}");
                assert!(letters > 1.0 || all.len() == 1, "{size} {t:?}");
                let square = |r: &Rect| (r.width() - 24.0).abs() < 0.1 && r.height() == r.width();
                assert!(all.iter().all(square), "{size} {t:?}: {all:?}");
            }
            for r in all {
                assert!(r.top() >= 0.0, "{t:?}: {r}");
                let over = written(&h).into_iter().find(|(_, w)| w.intersects(r));
                assert_eq!(over, None, "{t:?}");
            }
            assert_eq!(bands(&h, t).len(), 1, "{size} {t:?}");
        }
        // For its colours alone.
        h.state_mut().settings.theme_look = false;
        for t in Theme::all().filter(|t| t.decor().is_some()) {
            h.state_mut().settings.theme = t;
            h.run_steps(4);
            assert_eq!(drawn_in_the_title_bar(&h), [], "{size} {t:?}");
            assert_eq!(bands(&h, t), [], "{size} {t:?}");
        }
    }
}

/// Whoever comes with a theme is in one place of the window, below everything that is in it, and
/// not there at all where there is no room, or where the theme is there for its colours alone.
/// Only the themes about an animal have somebody.
#[test]
fn whoever_comes_with_a_theme_keeps_off_everything_else() {
    // The only pictures that are square and that large.
    let seen = |h: &Window| -> Vec<Rect> {
        let large = |(r, fill): &(Rect, Option<egui::Color32>)| {
            fill.is_none() && r.height() >= 99.0 && (r.width() - r.height()).abs() < 1.0
        };
        let all = painted(h).into_iter().filter(large);
        all.map(|(r, _)| r).collect()
    };
    for (size, there) in [(LARGE, true), (SMALL, false)] {
        let mut h = window(size, Lang::Ru, "text", None, "");
        assert_eq!(seen(&h), [], "the usual theme has nobody");
        for t in Theme::all().filter(|t| t.decor().is_some()) {
            h.state_mut().settings.theme = t;
            h.run_steps(4);
            let all = seen(&h);
            let comes = there && Theme::FURRY.contains(&t);
            assert_eq!(all.len(), usize::from(comes), "{size} {t:?}: {all:?}");
            for r in all {
                assert!(h.ctx.content_rect().contains_rect(r), "{t:?}: {r}");
                // No larger than the line of the icons allows.
                assert!(r.height() <= 124.0, "{t:?}: {r}");
                let over = written(&h).into_iter().find(|(_, w)| w.intersects(r));
                assert_eq!(over, None, "{t:?}");
            }
        }
        h.state_mut().settings.theme_look = false;
        for t in Theme::FURRY {
            h.state_mut().settings.theme = t;
            h.run_steps(4);
            assert_eq!(seen(&h), [], "{size} {t:?}");
        }
    }
}

/// The look of a theme can be switched off wherever there is something to switch off: letters,
/// a picture, or only drawings.
#[test]
fn the_look_of_every_theme_with_drawings_can_be_switched_off() {
    let name = crate::i18n::tr_in(Lang::En, "settings-theme-look");
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
    h.run_steps(8);
    assert!(
        h.query_by_role_and_label(Role::Switch, name).is_none(),
        "nothing to switch off in the usual theme"
    );
    for t in Theme::all().filter(|t| t.decor().is_some()) {
        h.state_mut().settings.theme = t;
        h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
        h.run_steps(8);
        assert!(
            h.query_by_role_and_label(Role::Switch, name).is_some(),
            "{t:?}"
        );
    }
}

/// A picture that is made brighter in a viewer without room for the number that does it.
/// Needs a GPU, as the viewer does.
#[test]
fn a_narrow_viewer_tells_what_changes_the_picture() {
    use egui::Key;
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let mut h = window(SMALL, Lang::En, "effects", Some(Theme::Graphite), "");
    let comp = h.state().active_comp.expect("a composition");
    let of = |h: &Window, role: Role, key: &str| {
        let name = crate::i18n::tr_in(Lang::En, key);
        h.query_by_role_and_label(role, name).map(|n| n.rect())
    };
    let accent = Theme::Graphite.palette().accent;
    let lit = |h: &Window, r: Rect| {
        let in_accent = |s: &Shape| match s {
            Shape::Rect(s) => r.contains_rect(s.rect) && s.fill == accent,
            Shape::Mesh(m) => {
                r.contains_rect(m.calc_bounds()) && m.vertices.iter().any(|v| v.color == accent)
            }
            _ => false,
        };
        h.output().shapes.iter().any(|s| in_accent(&s.shape))
    };
    let press = |h: &mut Window, key: Key| {
        h.key_press(key);
        h.run_steps(4);
    };
    let plain = of(&h, Role::Button, "viewer-more").expect("the menu");
    assert!(!lit(&h, plain));

    h.state_mut().views.entry(comp).or_default().look.exposure = 1.0;
    h.run_steps(4);
    assert_eq!(of(&h, Role::Button, "viewer-more"), None);
    let r = of(&h, Role::Button, "viewer-more-changed").expect("it says so");
    assert!(lit(&h, r));

    // With the keyboard: to the menu, over the number to the button that resets it.
    let name = crate::i18n::tr_in(Lang::En, "viewer-more-changed");
    h.get_by_role_and_label(Role::Button, name).focus();
    h.run_steps(3);
    press(&mut h, Key::Enter);
    let number = crate::i18n::tr_in(Lang::En, "viewer-exposure");
    assert!(h.query_by_role_and_label(Role::Slider, number).is_some());
    press(&mut h, Key::ArrowDown);
    assert!(h.get_by_role_and_label(Role::Slider, number).is_focused());
    press(&mut h, Key::Tab);
    let reset = crate::i18n::tr_in(Lang::En, "viewer-exposure-reset");
    assert!(h.get_by_role_and_label(Role::Button, reset).is_focused());
    press(&mut h, Key::Enter);
    assert_eq!(h.state().views[&comp].look.exposure, 0.0);
    press(&mut h, Key::Escape);
    assert!(
        of(&h, Role::Slider, "viewer-exposure").is_none(),
        "it closes"
    );
    let r = of(&h, Role::Button, "viewer-more").expect("as before");
    assert!(!lit(&h, r));

    // The switches of the overlays are there too, and the channel.
    h.hover_at(r.center());
    h.drag_at(r.center());
    h.drop_at(r.center());
    h.run_steps(4);
    let grid = crate::i18n::tr_in(Lang::En, "action-grid");
    h.get_by_role_and_label(Role::CheckBox, grid).click();
    h.run_steps(4);
    assert!(h.state().views[&comp].grid);
    let red = crate::i18n::tr_in(Lang::En, "viewer-ch-red");
    h.get_by_role_and_label(Role::RadioButton, red).click();
    h.run_steps(4);
    assert!(of(&h, Role::Button, "viewer-more-changed").is_some());

    // With room for everything there is no such menu.
    h.set_size(LARGE);
    h.run_steps(8);
    for key in ["viewer-more", "viewer-more-changed"] {
        assert_eq!(of(&h, Role::Button, key), None, "{key}");
    }
}

/// Between the time, the transport and the zoom there is not always room for all the tools.
/// Needs a GPU, as the viewer does.
#[test]
fn tools_under_the_viewer_are_whole_or_not_there() {
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let mut seen = [0, 0];
    for step in 0..18 {
        let size = vec2(800.0 + 40.0 * step as f32, 700.0);
        let h = window(size, Lang::En, "effects", Some(Theme::Graphite), "");
        let of = |role: Role, key: &str| {
            let name = crate::i18n::tr_in(Lang::En, key);
            h.query_by_role_and_label(role, name).map(|n| n.rect())
        };
        let play = of(Role::Button, "action-play").expect("the transport");
        // The transport is in the middle and has two more buttons at each side.
        let [left, right] = [play.left() - 40.0, play.right() + 40.0];
        for (i, key) in ["action-region", "viewer-exposure-reset"]
            .iter()
            .enumerate()
        {
            let role = [Role::CheckBox, Role::Button][i];
            seen[i] += usize::from(of(role, key).is_some());
        }
        let mut all = true;
        for key in ["transparency", "grid", "safe-zones", "rulers", "region"] {
            let key = format!("action-{key}");
            if let Some(r) = of(Role::CheckBox, &key) {
                assert!(r.right() <= left, "{size} {key}: {r}, up to {left}");
            } else {
                all = false;
            }
        }
        for (role, key) in [
            (Role::Button, "viewer-exposure-reset"),
            (Role::Slider, "viewer-exposure"),
        ] {
            if let Some(r) = of(role, key) {
                assert!(r.left() >= right, "{size} {key}: {r}, from {right}");
            } else {
                all = false;
            }
        }
        // What is not there is in a menu.
        let more = of(Role::Button, "viewer-more");
        assert_eq!(more.is_none(), all, "{size}: {more:?}");
        if let Some(r) = more {
            assert!(r.left() >= right, "{size}: {r}, from {right}");
        }
    }
    // Both kinds of width were among them.
    assert!(seen.iter().all(|n| (1..18).contains(n)), "{seen:?}");
}

#[test]
fn numbers_of_the_sound_scale_keep_apart() {
    for size in [SMALL, LARGE] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            // Higher, so that all of the panel is in view.
            let mut h = window(size + vec2(0.0, 300.0), Lang::Ru, "effects", None, "audio");
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            assert_eq!(faults_of(&h), [""; 0], "{size} {letters}");
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let count = |t: &str| all.iter().filter(|(_, s)| s.galley.text() == t).count();
            let some = ["-60", "-48", "-36", "-24"].map(count);
            assert!(some.iter().sum::<usize>() > 0, "{size} {letters}");
        }
    }
}

/// The tools of the graph that are beyond its edge: a bar under them says that they are there.
#[test]
fn the_graph_shows_that_there_are_more_tools() {
    let mut h = window(LARGE, Lang::Ru, "effects", None, "graph");
    for (size, there) in [(LARGE, false), (SMALL, true)] {
        h.set_size(size);
        h.run_steps(20);
        let fit = crate::i18n::tr_in(Lang::Ru, "graph-fit");
        let tools = h.get_by_role_and_label(Role::Button, fit).rect();
        let under = |s: &ClippedShape| match &s.shape {
            Shape::Rect(r) => {
                let at = r.rect;
                r.fill.a() > 60
                    && s.clip_rect.contains(at.center())
                    && (2.0..4.0).contains(&at.height())
                    && at.width() > 30.0
                    && (tools.center().y..tools.bottom() + 6.0).contains(&at.center().y)
            }
            _ => false,
        };
        let bars = h.output().shapes.iter().filter(|s| under(s)).count();
        assert_eq!(bars > 0, there, "{size}: {bars}");
    }
}

/// The times over the timeline, and the band of the work area under them.
#[test]
fn times_on_the_ruler_keep_off_the_band() {
    for letters in [1.0, crate::settings::TEXT_MAX] {
        let mut h = window(LARGE, Lang::En, "effects", None, "");
        h.state_mut().settings.letters.size = letters;
        h.run_steps(6);
        let row = h.get_by_role_and_label(Role::Row, "Changing").rect();
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let time = |t: &TextShape| t.galley.text() == "00:01:00";
        let (_, t) = all.iter().find(|(_, t)| time(t)).expect("a time");
        let low = t.pos.y + t.galley.size().y;
        // The band is four points high, right above the rows.
        assert!(
            low <= row.top() - 5.0,
            "{letters}: {low} over {}",
            row.top()
        );
    }
}

/// A list that is as wide as what is chosen in it pushed the colour next to it out of the
/// panel, and the columns under it went by that width.
#[test]
fn the_character_of_a_text_fits_into_a_narrow_panel() {
    for lang in LANGS {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(SMALL + vec2(0.0, 500.0), lang, "text", None, "character");
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            let cut = |f: &String| f.starts_with("cut");
            let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
            assert_eq!(found, [""; 0], "{lang:?} {letters}");
            for well in h.query_all_by_role(Role::ColorWell) {
                let r = well.rect();
                assert!(r.right() <= SMALL.x - 4.0, "{lang:?} {letters}: {r}");
            }
        }
    }
}

/// Names of layers, effects and properties that are too long for their column.
#[test]
fn long_names_in_the_timeline_end_with_dots() {
    for letters in [1.0, crate::settings::TEXT_MAX] {
        for show in ["", "effect-controls"] {
            // Higher, so that the properties are in view.
            let mut h = window(SMALL + vec2(0.0, 500.0), Lang::Ru, "effects", None, show);
            h.state_mut().settings.letters.size = letters;
            for kind in ["gaussian_blur", "directional_blur"] {
                let what = crate::effects::What::Effect(kind);
                h.state_mut().apply_effect(what, None);
            }
            expand(&mut h);
            h.run_steps(6);
            let cut = |f: &String| f.starts_with("cut");
            let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
            assert_eq!(found, [""; 0], "{letters} {show}");
        }
    }
    // The pointer over one shows it whole.
    let mut h = window(SMALL, Lang::Ru, "effects", None, "");
    h.state_mut().settings.letters.size = crate::settings::TEXT_MAX;
    h.run_steps(6);
    let name = "Under the lens";
    let row = h.get_by_role_and_label(Role::Row, name).rect();
    assert!(h.query_by_role_and_label(Role::Label, name).is_none());
    h.hover_at(row.center());
    h.run_steps(60);
    assert!(h.query_by_role_and_label(Role::Label, name).is_some());
}

/// The panels have lists of names and no titles: the font of titles is not for them.
#[test]
fn names_in_panels_are_not_in_the_font_of_titles() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    h.state_mut().settings.theme = Theme::Valentine;
    h.run_steps(8);
    let mut all = Vec::new();
    for s in in_front(&h) {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let in_family = |family: &'static str| {
        let family = egui::FontFamily::Name(family.into());
        let of = |t: &&TextShape| {
            let mut parts = t.galley.job.sections.iter();
            parts.any(|s| s.format.font_id.family == family)
        };
        let found = all.iter().map(|(_, t)| *t).filter(of);
        found
            .map(|t| t.galley.text().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(in_family(crate::theme::SEMIBOLD), [""; 0]);
    assert_eq!(in_family(crate::theme::STRONG), ["Effects"]);
}

/// Two numbers side by side, as a scale has, with the largest letters in narrow panels.
#[test]
fn numbers_keep_to_their_fields() {
    for (file, show) in [("effects", ""), ("text", "character")] {
        let mut h = window(SMALL + vec2(0.0, 500.0), Lang::Ru, file, None, show);
        h.state_mut().settings.letters.size = crate::settings::TEXT_MAX;
        h.run_steps(6);
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let mut found = 0;
        for field in h.query_all_by_role(Role::Slider) {
            let field = field.rect();
            for (_, t) in &all {
                let r = t.visual_bounding_rect();
                // A field that is scrolled away lies under the texts of another panel.
                let own = (r.left() - field.left() - 4.0).abs() < 3.0;
                if own && field.contains(r.left_center()) {
                    assert!(r.right() <= field.right() + 0.5, "{file}: {r} in {field}");
                    found += 1;
                }
            }
        }
        assert!(found > 5, "{file}: {found} numbers");
    }
}

/// The dots under a number say that it can be dragged: in the Character and Properties panels,
/// in Effect Controls and in the timeline.
#[test]
fn every_number_has_dots_under_it_at_every_scale() {
    let panels = [
        ("text", "character"),
        ("effects", "effect-controls"),
        ("effects", ""),
    ];
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (file, show) in panels {
            // As large on the screen as it has to be to have the same room.
            let size = vec2(1440.0, 1300.0) * scale;
            let mut h = window(size, Lang::En, file, None, show);
            h.state_mut().settings.scale = scale;
            for _ in 0..4 {
                h.set_size(size / h.ctx.zoom_factor());
                h.run_steps(1);
            }
            assert!((h.ctx.pixels_per_point() - scale).abs() < 1e-3);
            expand(&mut h);
            let name = format!("{file} {show} at {scale}");

            let shapes = &h.output().shapes;
            let mut lines = Vec::new();
            let mut all = Vec::new();
            for s in shapes {
                texts(&s.shape, s.clip_rect, &mut all);
                if let Shape::Mesh(m) = &s.shape {
                    lines.push((m.calc_bounds().intersect(s.clip_rect), m));
                }
            }
            let mut found = 0;
            for field in h.query_all_by_role(Role::Slider) {
                let r = field.rect();
                // Not what a panel has scrolled away.
                let shown = |(clip, t): &&(Rect, &TextShape)| {
                    clip.contains_rect(r) && r.contains(t.visual_bounding_rect().center())
                };
                if !all.iter().any(|t| shown(&t)) {
                    continue;
                }
                let line = lines
                    .iter()
                    .find(|(at, _)| at.is_positive() && r.contains_rect(*at));
                let (at, line) = line.unwrap_or_else(|| panic!("{name}: no dots in {r}"));
                assert!(at.width() > 0.4 * r.width(), "{name}: {at} in {r}");
                for v in &line.vertices {
                    let [x, y] = [v.pos.x, v.pos.y].map(|v| v * scale);
                    let off = (x - x.round()).abs().max((y - y.round()).abs());
                    assert!(off < 1e-2, "{name}: {x} {y}");
                }
                found += 1;
            }
            assert!(found >= 8, "{name}: {found} numbers");
        }
    }
}

/// The search of the Project panel, which is narrow in a small window.
fn search(h: &Window, lang: Lang) -> egui_kittest::Node<'_> {
    let name = crate::i18n::tr_in(lang, "project-search");
    h.get_by_role_and_label(Role::TextInput, name)
}

fn button<'a>(h: &'a Window, lang: Lang, key: &str) -> Option<egui_kittest::Node<'a>> {
    h.query_by_role_and_label(Role::Button, crate::i18n::tr_in(lang, key))
}

#[test]
fn the_search_of_a_narrow_project_panel_has_room() {
    let apart = ["action-new-folder", "action-import"];
    for lang in LANGS {
        for (size, narrow) in [(SMALL, true), (LARGE, false)] {
            let mut h = window(size, lang, "effects", None, "");
            let name = format!("{lang:?} {size}");
            let hint = crate::i18n::tr_in(lang, "project-search");
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let hint = all.iter().find(|(_, t)| t.galley.text() == hint);
            assert!(!hint.expect("the hint").1.galley.elided, "{name}");
            let field = search(&h, lang).rect();
            assert!(field.width() > 60.0, "{name}: {field}");

            // The panel ends where the viewer begins.
            let viewer = crate::i18n::tr_in(lang, "panel-composition");
            let edge = h.get_by_role_and_label(Role::Tab, viewer).rect().left();
            let fits = |r: Rect| r.left() >= field.right() && r.right() <= edge;
            let add = button(&h, lang, "project-add").map(|b| b.rect());
            assert_eq!(add.is_some(), narrow, "{name}");
            for key in apart {
                let r = button(&h, lang, key).map(|b| b.rect());
                assert_eq!(r.is_some(), !narrow, "{name} {key}");
                assert!(r.or(add).is_some_and(fits), "{name} {key}: {r:?} {edge}");
            }

            // While something is looked for, the cross is there, and the field stays as it is.
            h.state_mut().project.search = "a".into();
            h.run_steps(3);
            assert_eq!(search(&h, lang).rect(), field, "{name}");
            let cross = button(&h, lang, "project-search-clear").expect("the cross");
            assert!(fits(cross.rect()), "{name}: {} {edge}", cross.rect());
            assert!(button(&h, lang, "project-add").is_none(), "{name}");
            if narrow {
                assert_eq!(Some(cross.rect()), add, "{name}");
            }
        }
    }
}

#[test]
fn a_narrow_project_panel_is_used_from_the_keyboard() {
    use egui::{Event, Key};
    let (lang, clear) = (Lang::En, "project-search-clear");
    let mut h = window(SMALL, lang, "effects", None, "");
    let press = |h: &mut Window, key: Key| {
        h.key_press(key);
        h.run_steps(3);
    };
    let write = |h: &mut Window, text: &str| {
        h.event(Event::Text(text.into()));
        h.run_steps(3);
    };
    search(&h, lang).click();
    h.run_steps(3);
    write(&mut h, "zzz");
    press(&mut h, Key::Tab);
    assert!(button(&h, lang, clear).expect("the cross").is_focused());
    press(&mut h, Key::Enter);
    assert_eq!(h.state().project.search, "");
    // What is written next goes into the search again. With the mouse it is the same.
    write(&mut h, "yy");
    assert_eq!(h.state().project.search, "yy");
    button(&h, lang, clear).expect("the cross").click();
    h.run_steps(3);
    assert!(search(&h, lang).is_focused());
    assert_eq!(h.state().project.search, "");

    press(&mut h, Key::Tab);
    assert!(button(&h, lang, "project-add").expect("+").is_focused());
    let entries = |h: &Window| {
        let named = |n: &&str| h.query_by_role_and_label(Role::MenuItem, n).is_some();
        ["New Folder", "Import…", "Import Folder…"]
            .iter()
            .filter(|n| named(n))
            .count()
    };
    assert_eq!(entries(&h), 0);
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    press(&mut h, Key::Escape);
    assert_eq!(entries(&h), 0, "Escape closes it");

    h.state_mut().project.selected.clear();
    let items = |h: &Window| {
        let s = h.state().session.as_ref().expect("open");
        s.doc.project().items.len()
    };
    let before = items(&h);
    button(&h, lang, "project-add").expect("+").focus();
    h.run_steps(3);
    press(&mut h, Key::Enter);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(items(&h), before + 1, "the first entry makes a folder");
    assert_eq!(entries(&h), 0);
}

/// The most the status bar can have to say at once, in the smallest window.
#[test]
fn texts_in_the_status_bar_keep_apart() {
    use crate::updates::State;
    let new = r#"[{"tag_name":"v70.10.0","body":"New."}]"#;
    for lang in LANGS {
        let why = "/films/a folder with a long name/effects.mish.journal";
        let said = [("why", why.into())];
        let said = crate::i18n::trf_in(lang, "status-journal-failed", &said);
        for card in [
            "Apple M5 · Metal · IntegratedGpu",
            "!llvmpipe (LLVM 19.1) · Vulkan · Cpu",
        ] {
            for update in [false, true] {
                let mut h = window(SMALL, lang, "effects", None, "");
                let a = h.state_mut();
                a.adapter = card.into();
                a.media_problem = Some("it is not there".into());
                a.notice = Some(said.clone());
                if update {
                    let url = crate::updates::tests::server("200 OK", new);
                    a.updates.use_server(url);
                    a.updates.check();
                    let begun = std::time::Instant::now();
                    while *h.state().updates.state() == State::Checking {
                        assert!(begun.elapsed().as_secs() < 20, "no answer");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        h.step();
                    }
                    assert!(h.state().updates.newer().is_some());
                }
                h.run_steps(3);
                let name = format!("{lang:?} {card} {update}");
                assert_eq!(faults_of(&h), [""; 0], "{name}");
                // Each has room to say what it is about, and is whole for screen readers.
                let media = crate::i18n::tr_in(lang, "status-no-media");
                for text in [media, &said] {
                    let r = h.get_by_role_and_label(Role::Label, text).rect();
                    assert!(r.width() > 80.0, "{name}: {text} at {r}");
                }
            }
        }
    }
}

#[test]
fn the_dividers_between_panels_have_a_name() {
    for lang in LANGS {
        let h = window(LARGE, lang, "effects", None, "");
        let name = crate::i18n::tr_in(lang, "panel-divider");
        let all = h.query_all_by_role(Role::Splitter).count();
        let named = h.query_all_by_role_and_label(Role::Splitter, name).count();
        assert!(all > 3 && named == all, "{lang:?}: {named} of {all}");
    }
}

/// Takes pictures of windows to look at, into the folder `MISH_LOOK`.
struct Camera {
    dir: std::path::PathBuf,
    lang: Lang,
    /// How large everything is drawn, and the letters alone.
    scale: f32,
    letters: f32,
}

impl Camera {
    /// `MISH_LOOK_LANG` says the language, `MISH_LOOK_SCALE` and `MISH_LOOK_LETTERS` the sizes
    /// in percent.
    fn new() -> Camera {
        let percent = |name: &str| {
            let given = std::env::var(name).map_or(100.0, |v| v.parse().expect("a number"));
            given / 100.0
        };
        let lang = std::env::var("MISH_LOOK_LANG").expect("a language");
        Camera {
            dir: std::env::var_os("MISH_LOOK").expect("a folder").into(),
            lang: Lang::from_key(&lang).expect("a language"),
            scale: percent("MISH_LOOK_SCALE"),
            letters: percent("MISH_LOOK_LETTERS"),
        }
    }

    /// A picture, and what is wrong with the texts in it.
    fn take(&self, h: &mut Window, name: &str) {
        let only = self.lang.key();
        enlarge(h, self.scale, self.letters);
        for f in faults_of(h) {
            println!("{only} {name}: {f}");
        }
        let mut all = Vec::new();
        for s in in_front(h) {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        for (_, t) in all.iter().filter(|(_, t)| t.galley.elided) {
            println!("{only} {name}: dots {:?}", t.galley.text());
        }
        let img = h.render().expect("a picture");
        let file = self.dir.join(format!("{only}-{name}.png"));
        img.save(file).expect("written");
    }
}

/// Where expressions are seen and written.
#[derive(Clone, Copy, Debug)]
enum Scene {
    /// One of three lines, with what it gives.
    Written,
    /// The values in the panel of properties and in the timeline.
    Values,
    /// One that is being written, with a mistake in its second line.
    Mistake,
    /// Names to choose from while typing: those of members, and those of layers.
    Names,
    Layers,
    /// The menu of what can be written.
    Insert,
    /// A layer with a long name, whose expression does not work.
    Broken,
    /// The effects that hold values for expressions.
    Controls,
    /// No property.
    Nothing,
}

const LONG: &str = "Opening titles, second version with the longer music";

impl Scene {
    const ALL: [Scene; 9] = [
        Scene::Written,
        Scene::Values,
        Scene::Mistake,
        Scene::Names,
        Scene::Layers,
        Scene::Insert,
        Scene::Broken,
        Scene::Controls,
        Scene::Nothing,
    ];

    /// `large` is how large everything is drawn, and the letters alone.
    fn window(self, size: Vec2, lang: Lang, look: Option<Theme>, large: [f32; 2]) -> Window {
        let show = match self {
            Scene::Values | Scene::Broken => "",
            Scene::Controls => "effect-controls",
            _ => "expression",
        };
        // There is room for the transform where the values are.
        let more = if show.is_empty() { 400.0 } else { 0.0 };
        let size = size + vec2(0.0, more);
        let mut h = window(size, lang, "expressions", look, show);
        // First, as a person has it: a menu that is open keeps the size it has.
        enlarge(&mut h, large[0], large[1]);
        let comp = h.state().active_comp.expect("a composition");
        let layer = |h: &Window, name: &str| {
            let c = project(h).comp(comp).expect("the composition");
            let own = c.layers.iter().find(|(_, l)| l.name == name);
            LayerRef {
                comp,
                layer: *own.expect("the layer").0,
            }
        };
        let label = layer(&h, "Label");
        let position = Place::new(label, &["transform", "position"].map(str::to_owned));
        let write = |h: &mut Window, text: &str| {
            let p = project(h).clone();
            let editor = &mut h.state_mut().expressions.editor;
            editor.open(position.clone(), &p, true);
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(text.to_owned()));
        };
        match self {
            Scene::Written => {}
            Scene::Values => {
                // It has no text, whose settings would stand above the values.
                let card = layer(&h, "Loose card").layer;
                let st = h.state_mut().timelines.entry(comp).or_default();
                st.selected = [card].into();
                h.run_steps(2);
                unfold(&mut h);
            }
            Scene::Mistake => write(
                &mut h,
                "card = thisComp.layer('Loose card');\ncard.position + lost.value",
            ),
            Scene::Names | Scene::Layers => {
                let to = layer(&h, "Follower 1");
                let name = LONG.to_owned();
                run(&mut h, Command::RenameLayer { at: to, name });
                let begun = match self {
                    Scene::Names => "wiggle(2, 30) + thisComp.",
                    _ => "wiggle(2, 30) + thisComp.layer(\"",
                };
                write(&mut h, begun);
            }
            Scene::Insert => {
                h.run_steps(4);
                h.get_by_label(crate::i18n::tr_in(lang, "expression-insert"))
                    .click();
            }
            Scene::Broken => {
                let name = LONG.to_owned();
                run(&mut h, Command::RenameLayer { at: label, name });
                let expression = Some(Expression::new("lost.value"));
                let Place { at, path } = position.clone();
                let set = Command::SetExpression {
                    at,
                    path,
                    expression,
                };
                run(&mut h, set);
                unfold(&mut h);
            }
            Scene::Controls => {
                let all = mish_effects::ALL.iter().map(|e| e.id);
                for kind in all.filter(|k| k.ends_with("_control")) {
                    let what = crate::effects::What::Effect(kind);
                    h.state_mut().apply_effect(what, None);
                }
            }
            Scene::Nothing => {
                h.state_mut().expressions.editor = Default::default();
            }
        }
        // Until the values have come.
        h.run_steps(3);
        let start = std::time::Instant::now();
        while h.state().expressions.watch.busy() {
            assert!(start.elapsed() < std::time::Duration::from_secs(20));
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.step();
        }
        h.run_steps(2);
        h
    }
}

/// Show the properties of the selected layer at the top of the timeline.
pub(super) fn unfold(h: &mut Window) {
    expand(h);
    let comp = h.state().active_comp.expect("a composition");
    let above = {
        let c = project(h).comp(comp).expect("the composition");
        let chosen = &h.state().timelines[&comp].selected;
        c.order.iter().take_while(|l| !chosen.contains(l)).count()
    };
    let st = h.state_mut().timelines.entry(comp).or_default();
    st.scroll = above as f32 * 24.0;
    h.run_steps(2);
}

pub(super) fn project(h: &Window) -> &mish_core::Project {
    h.state().session.as_ref().expect("open").doc.project()
}

fn run(h: &mut Window, c: Command) {
    let s = h.state_mut().session.as_mut().expect("open");
    assert!(s.apply_in(c, None));
    h.run_steps(2);
}

/// Draw everything as large as this, and the letters alone, in a window that stays as large
/// on the screen.
fn enlarge(h: &mut Window, scale: f32, letters: f32) {
    let size = h.ctx.content_rect().size() * h.ctx.zoom_factor();
    let set = &mut h.state_mut().settings;
    (set.scale, set.letters.size) = (scale, letters);
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(12));
        h.set_size(size / h.ctx.zoom_factor());
        h.step();
    }
}

/// The rooms and shades that everything is looked at in.
const ROOMS: [(Vec2, &str); 2] = [(LARGE, "large"), (SMALL, "small")];
const SHADES: [(Theme, &str); 2] = [(Theme::Graphite, "dark"), (Theme::Light, "light")];

/// Windows in which the panels are narrow: the smallest one, and a usual one with everything
/// larger; how large everything is drawn, and the letters alone.
const NARROW: [(Vec2, [f32; 2]); 3] = [
    (SMALL, [1.0, 1.0]),
    (SMALL, [1.0, crate::settings::TEXT_MAX]),
    (LARGE, [1.5, crate::settings::TEXT_MAX]),
];

/// The text, the buttons and what is wrong stay in the panel, and the reason is all there.
#[test]
fn a_mistake_can_be_read_in_a_narrow_panel() {
    for lang in LANGS.into_iter().chain([Lang::Ar]) {
        for (size, large) in NARROW {
            let h = Scene::Mistake.window(size, lang, None, large);
            let what = format!("{lang:?} {size} {large:?}");
            let faults = faults_of(&h);
            assert!(faults.is_empty(), "{what}: {faults:#?}");
            let mut all = Vec::new();
            for s in in_front(&h) {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let reason = all
                .iter()
                .map(|(_, t)| t)
                .find(|t| t.galley.text().contains("ReferenceError"));
            let reason = reason.expect("the reason");
            let rows: Vec<String> = reason.galley.rows.iter().map(|r| r.text()).collect();
            assert!(!reason.galley.elided, "{what}: {rows:?}");
            let screen = h.ctx.content_rect();
            for key in ["expression-apply", "button-cancel"] {
                let button = button(&h, lang, key).expect("the button").rect();
                assert!(screen.contains_rect(button), "{what}: {key} at {button}");
            }
            // It looks like the sign that gives a draft up, but takes the expression away.
            let remove = button(&h, lang, "expression-remove");
            assert!(remove.is_none(), "{what}");
        }
    }
}

/// The mark of a layer with a broken expression stands behind its name, not on it.
#[test]
fn a_broken_expression_does_not_hide_the_name_of_its_layer() {
    for (size, large) in NARROW {
        let h = Scene::Broken.window(size, Lang::En, None, large);
        let mark = "1 expression does not work";
        let mark = h.get_by_role_and_label(Role::Button, mark).rect();
        let mut all = Vec::new();
        for s in in_front(&h) {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let names = all.iter().filter(|(_, t)| t.galley.text() == LONG);
        let names = names.map(|(clip, t)| t.visual_bounding_rect().intersect(*clip));
        // The panel of properties has it too.
        let own: Vec<Rect> = names.filter(|r| off(*r, mark) < 6.0).collect();
        assert_eq!(own.len(), 1, "{size} {large:?}");
        let ends = own[0].right();
        assert!(ends < mark.left(), "{size} {large:?}: {ends}, {mark}");
    }
}

/// The names to choose from while typing: a long one ends with dots, and the others can be got
/// at with the wheel, the bar and the keys.
#[test]
fn all_names_to_choose_from_can_be_seen() {
    // The list, and which of the names are in view.
    let list = |h: &Window| {
        let area = egui::Id::unique("expression-list");
        let area = h.ctx.memory(|m| m.area_rect(area)).expect("the list");
        let all = h.query_all_by_role(Role::ListBoxOption);
        let seen = all.filter(|n| area.contains(n.rect().center()));
        let seen = seen.map(|n| n.accesskit_node().label().expect("a name"));
        (area, seen.collect::<Vec<String>>())
    };
    for (size, large) in NARROW {
        let what = format!("{size} {large:?}");
        let mut h = Scene::Layers.window(size, Lang::En, None, large);
        let cut = |f: &String| f.starts_with("cut") && f.contains(LONG);
        assert!(!faults_of(&h).iter().any(cut), "{what}");
        let (area, first) = list(&h);
        assert_eq!((first.len(), first[1].as_str()), (8, LONG), "{what}");

        // The wheel.
        h.hover_at(area.center());
        h.step();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -2000.0),
            source: egui::MouseWheelSource::Wheel,
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(40);
        let last = "Bar 10".to_owned();
        assert!(list(&h).1.contains(&last), "{what}: {:?}", list(&h).1);

        // The bar, back to the top; a click on it closes nothing.
        let bar = egui::pos2(area.right() - 6.0, area.bottom() - 30.0);
        h.hover_at(bar);
        h.step();
        h.drag_at(bar);
        h.step();
        h.drop_at(bar);
        h.run_steps(3);
        h.drag_at(bar);
        h.step();
        let top = egui::pos2(bar.x, area.top() - 100.0);
        h.hover_at(top);
        h.run_steps(3);
        h.drop_at(top);
        h.run_steps(3);
        assert_eq!(list(&h).1, first, "{what}");

        // The keys: up from the first one is the last.
        h.key_press(egui::Key::ArrowUp);
        h.run_steps(40);
        assert!(list(&h).1.contains(&last), "{what}: {:?}", list(&h).1);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let text = h.state().expressions.editor.text().to_owned();
        assert!(text.contains("layer(\"Bar 10"), "{what}: {text}");
    }
}

/// In a narrow panel the button of the expression left nothing of the names but their dots.
#[test]
fn names_of_properties_can_be_read_in_a_narrow_panel() {
    let names = [
        (Scene::Values, ["prop-position", "prop-rotation"]),
        (
            Scene::Controls,
            // Not the check box: in German it is longer than the panel.
            ["effect-angle_control-angle", "effect-color_control-color"],
        ),
    ];
    for lang in [Lang::De, Lang::Ru] {
        for (size, large) in NARROW {
            for (scene, keys) in names {
                let h = scene.window(size, lang, None, large);
                let what = format!("{lang:?} {size} {large:?} {scene:?}");
                let mut all = Vec::new();
                for s in in_front(&h) {
                    texts(&s.shape, s.clip_rect, &mut all);
                }
                // The panels on the right.
                let left = h.ctx.content_rect().right() - 210.0;
                for key in keys {
                    let name = crate::i18n::tr_in(lang, key);
                    let mut own = all.iter().map(|(_, t)| t);
                    let own = own.find(|t| t.pos.x > left && t.galley.text() == name);
                    let own = own.unwrap_or_else(|| panic!("{what}: no {name}"));
                    assert!(!own.galley.elided, "{what}: {name}");
                }
            }
        }
    }
}

/// What is broken into lines for a narrow panel is read from the first line to the last, also in
/// a language that goes from right to left. Such a text is drawn with its words turned around.
#[test]
fn lines_from_right_to_left_are_in_their_order() {
    let lang = Lang::Ar;
    for (size, large) in NARROW {
        let lines = |scene: Scene, part: &str| {
            let h = scene.window(size, lang, None, large);
            let mut all = Vec::new();
            for s in in_front(&h) {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let mut all = all.iter().map(|(_, t)| &t.galley);
            let text = all.find(|g| g.text().contains(part)).expect("the text");
            let lines: Vec<String> = text.text().lines().map(str::to_owned).collect();
            assert!(lines.len() > 1, "{size} {large:?}: {lines:?}");
            // egui would have begun with the last words.
            assert_eq!(text.rows.len(), lines.len(), "{size} {large:?}: {lines:?}");
            lines
        };
        // The hint of an empty panel, word by word.
        let hint = crate::i18n::tr_in(lang, "expression-none-hint");
        let read = |line: &str| line.split(' ').rev().map(str::to_owned).collect::<Vec<_>>();
        let word = hint.split(' ').next().expect("the last word");
        let shown: Vec<String> = lines(Scene::Nothing, word)
            .iter()
            .flat_map(|l| read(l))
            .collect();
        assert_eq!(shown, read(hint), "{size} {large:?}");
        // A mistake: first where it is, then what it is.
        let reason = lines(Scene::Mistake, "ReferenceError");
        let at = |part: &str| reason.iter().position(|l| l.contains(part));
        let order = ["17", "ReferenceError:", "defined"].map(|p| at(p).expect("a part"));
        assert_eq!(order[0], 0, "{size} {large:?}: {reason:?}");
        assert!(order.is_sorted(), "{size} {large:?}: {reason:?}");
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_expressions() {
    let camera = Camera::new();
    // All of them, or those that are named.
    let only = std::env::var("MISH_LOOK_SCENE").unwrap_or_default();
    let asked = |s: &Scene| only.is_empty() || only.contains(&format!("{s:?}"));
    for (size, room) in ROOMS {
        for (theme, shade) in SHADES {
            for scene in Scene::ALL.into_iter().filter(asked) {
                let large = [camera.scale, camera.letters];
                let mut h = scene.window(size, camera.lang, Some(theme), large);
                camera.take(&mut h, &format!("{room}-{shade}-expression-{scene:?}"));
            }
        }
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_windows_and_dialogs() {
    let camera = Camera::new();
    let lang = camera.lang;
    let save = |h: &mut Window, name: &str| camera.take(h, name);
    let dark = Some(Theme::Graphite);
    for (size, room) in ROOMS {
        for (theme, shade) in SHADES.map(|(t, name)| (Some(t), name)) {
            for file in ["effects", "text", "shapes"] {
                let mut h = window(size, lang, file, theme, "");
                save(&mut h, &format!("{room}-{shade}-{file}"));
            }
            // Whatever values are changed with, also in the timeline, in a higher window.
            let tall = size + vec2(0.0, 400.0);
            for show in ["", "effect-controls"] {
                let mut h = window(tall, lang, "effects", theme, show);
                // In the first one there is room for the transform in the timeline.
                let kinds = ["gaussian_blur", "levels", "curves", "lut"];
                for kind in kinds.into_iter().filter(|_| !show.is_empty()) {
                    let what = crate::effects::What::Effect(kind);
                    h.state_mut().apply_effect(what, None);
                }
                expand(&mut h);
                save(&mut h, &format!("{room}-{shade}-values-{show}"));
            }
        }
        for show in super::SHOWABLE {
            let mut h = window(size, lang, "effects", dark, show);
            save(&mut h, &format!("{room}-show-{show}"));
        }
        let mut h = window(size, lang, "effects", dark, "");
        for page in Page::ALL {
            h.state_mut().dialog = Dialog::Settings(State::at(page));
            save(&mut h, &format!("{room}-page-{page:?}"));
        }
        let form = crate::precompose::Form::new("Main 1".into(), true);
        h.state_mut().dialog = Dialog::Precompose(form);
        save(&mut h, &format!("{room}-precompose"));
        h.state_mut().dialog = Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0));
        save(&mut h, &format!("{room}-stretch"));
        h.state_mut().dialog = versions();
        save(&mut h, &format!("{room}-versions"));
        h.state_mut().dialog = Dialog::None;
        let a = h.state_mut();
        a.queue = queue(a.active_comp.expect("a composition"));
        let tab = a.dock.find_tab(&Panel::RenderQueue).expect("the panel");
        a.dock.set_active_tab(tab).expect("the tab opens");
        save(&mut h, &format!("{room}-queue"));
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_themes() {
    let camera = Camera::new();
    // `MISH_LOOK_PICTURE` is the user's own one.
    if let Some(file) = std::env::var_os("MISH_LOOK_PICTURE") {
        let mut h = window(LARGE, camera.lang, "text", Some(Theme::Graphite), "");
        h.state_mut().settings.backdrop.file = Some(file.to_string_lossy().into_owned());
        for (t, strength) in [(Theme::Graphite, 0.7), (Theme::Light, 1.0)] {
            h.state_mut().settings.theme = t;
            h.state_mut().settings.backdrop.strength = strength;
            std::thread::sleep(std::time::Duration::from_secs(1));
            h.run_steps(8);
            camera.take(&mut h, &format!("own-picture-{}", t.key()));
        }
        h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
        h.run_steps(20);
        camera.take(&mut h, "own-picture-settings");
        return;
    }
    for t in Theme::all().filter(|t| t.decor().is_some()) {
        let mut h = window(LARGE, camera.lang, "text", Some(t), "");
        camera.take(&mut h, &format!("theme-{}", t.key()));
        // A window over it, with its edge and its shadow.
        h.state_mut().dialog =
            Dialog::Precompose(crate::precompose::Form::new("Main 1".into(), true));
        camera.take(&mut h, &format!("theme-{}-dialog", t.key()));
    }
    let mut h = window(
        vec2(900.0, 1250.0),
        camera.lang,
        "text",
        Some(Theme::Graphite),
        "",
    );
    for (key, themes) in Theme::groups() {
        // In the last one of the group, whose looks differ most.
        if let Some(t) = themes.last() {
            h.state_mut().settings.theme = *t;
        }
        h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
        h.run_steps(20);
        // One that has none yet does not open by itself.
        let tab = crate::i18n::tr_in(camera.lang, key);
        h.get_by_role_and_label(Role::Tab, tab).click();
        h.run_steps(8);
        camera.take(&mut h, &format!("settings-{key}"));
    }
    for t in [Theme::Light, Theme::Zine] {
        h.state_mut().settings.theme = t;
        h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
        h.run_steps(20);
        camera.take(&mut h, &format!("settings-{}", t.key()));
    }
}

/// The title of the text example with everything that a text can have: a mask that it goes
/// along, an animator with both kinds of selectors, and the effects that read another layer.
/// The other layers are there to choose from.
pub(super) fn dressed(h: &mut Window) {
    use crate::animators::{New, Preset, add};
    use mish_core::animator::SelectorKind;
    use mish_core::drawing::Mask;
    use mish_core::layer::TextPath;
    use mish_core::value::BezierPath;
    let comp = h.state().active_comp.expect("a composition");
    let chosen = &h.state().timelines[&comp].selected;
    let layer = *chosen.first().expect("the title");
    let at = LayerRef { comp, layer };
    let id = project(h).peek_id();
    let way = BezierPath {
        vertices: vec![[0.0, 0.0], [900.0, 60.0]],
        in_tangents: vec![[0.0; 2]; 2],
        out_tangents: vec![[0.0; 2]; 2],
        ..BezierPath::default()
    };
    let mask = Command::AddMask {
        at,
        index: 0,
        mask: Mask::new(id, LONG),
        props: Mask::props(way),
    };
    run(h, mask);
    let path = Some(TextPath::new(id));
    run(h, Command::SetTextPath { at, path });
    let st = h.state_mut().timelines.entry(comp).or_default();
    let own = mish_anim::drawing::Item::Mask(id);
    st.open.insert((layer, own));
    let news = [
        (false, New::Preset(Preset::RiseLetters)),
        (true, New::Selector(SelectorKind::WIGGLE)),
    ];
    for (near, new) in news {
        let p = project(h);
        let l = p.comp(comp).expect("comp").layers[&layer].clone();
        let near = near.then(|| l.animators[0].id);
        let made = add(p.peek_id(), at, &l, near, new, mish_core::Time::ZERO);
        let (command, item) = made.expect("something to add");
        run(h, command);
        let st = h.state_mut().timelines.entry(comp).or_default();
        st.open.insert((layer, item));
    }
    for kind in ["map_blur", "gradient_wipe"] {
        h.state_mut()
            .apply_effect(crate::effects::What::Effect(kind), None);
    }
    h.run_steps(3);
}

/// The parts of the window that have most to say about a text and its effects, in every
/// language, with the largest letters where the panels are narrowest. Each is shown from its
/// top and from its end, and nothing in it is cut by the edge of its panel. With `MISH_LOOK`
/// it leaves pictures there.
#[test]
fn a_text_with_all_it_can_have_fits_in_every_language() {
    let dir = std::env::var_os("MISH_LOOK").map(std::path::PathBuf::from);
    for lang in Lang::ALL {
        let at = |key: &str| crate::i18n::tr_in(lang, key);
        // The other narrow windows for long words and for what is read from the right.
        let more = [Lang::De, Lang::Ar].contains(&lang);
        let rooms = NARROW.into_iter().enumerate();
        for (_, (size, [scale, letters])) in rooms.filter(|(i, _)| more || *i == 1) {
            let look = dir.is_some().then_some(Theme::Graphite);
            let mut h = window(size + vec2(0.0, 700.0), lang, "text", look, "paragraph");
            enlarge(&mut h, scale, letters);
            dressed(&mut h);
            unfold(&mut h);
            let see = |h: &mut Window, what: &str| {
                let name = format!("{}-{}-{scale}-{letters}-{what}", lang.key(), size.x);
                let cut = |f: &String| f.starts_with("cut");
                let found: Vec<String> = faults_of(h).into_iter().filter(cut).collect();
                assert_eq!(found, [""; 0], "{name}");
                // Dots alone do not say what there is.
                let mut all = Vec::new();
                for s in in_front(h) {
                    texts(&s.shape, s.clip_rect, &mut all);
                }
                let short = |t: &TextShape| {
                    let left = t.galley.rows.iter().map(|r| r.glyphs.len()).sum::<usize>();
                    t.galley.elided && left < 2
                };
                let dots = all.iter().filter(|(_, t)| short(t));
                let dots: Vec<&str> = dots.map(|(_, t)| t.galley.text()).collect();
                assert_eq!(dots, [""; 0], "{name}");
                if let Some(dir) = &dir {
                    let img = h.render().expect("a picture");
                    img.save(dir.join(format!("{name}.png"))).expect("written");
                }
            };
            let scroll = |h: &mut Window, to: &str| {
                let all = h.get_all_by_label(at(to));
                all.last().expect("on the panel").scroll_to_me();
                h.run_steps(12);
            };
            let open = |h: &mut Window, panel: Panel| {
                let a = h.state_mut();
                let tab = a.dock.find_tab(&panel).expect("the panel");
                a.dock.set_active_tab(tab).expect("the tab opens");
                h.run_steps(4);
            };
            see(&mut h, "top");
            scroll(&mut h, "prop-last-margin");
            see(&mut h, "paragraph-end");
            open(&mut h, Panel::Character);
            see(&mut h, "character");
            open(&mut h, Panel::Properties);
            see(&mut h, "properties");
            scroll(&mut h, "animator-directions");
            see(&mut h, "properties-end");
        }
    }
}

/// The Tracker panel, with its points, a mask and the whole picture, has room for its words in
/// every language, with the largest letters too. With `MISH_LOOK` it leaves pictures there.
#[test]
fn the_tracker_has_room_for_its_words_in_every_language() {
    use crate::tracker::{Subject, Use};
    let dir = std::env::var_os("MISH_LOOK").map(std::path::PathBuf::from);
    for lang in Lang::ALL {
        for (size, [scale, letters]) in NARROW {
            let look = dir.is_some().then_some(Theme::Graphite);
            // High enough for all of the panel, also where the letters of a language are missing
            // and wide squares stand for them.
            let mut h = window(size + vec2(0.0, 900.0), lang, "effects", look, "");
            enlarge(&mut h, scale, letters);
            h.state_mut().show_panel(Panel::Tracker, true);
            h.run_steps(6);
            let new = crate::i18n::tr_in(lang, "tracker-new-two");
            h.get_by_role_and_label(Role::Button, new).click();
            h.run_steps(6);
            for (subject, what_for) in [
                (Subject::Points, Use::Follow),
                (Subject::Points, Use::Steady),
                (Subject::Mask, Use::Follow),
                (Subject::Film, Use::Follow),
            ] {
                let st = &mut h.state_mut().trackers;
                (st.subject, st.what_for) = (subject, what_for);
                h.run_steps(6);
                let name = format!(
                    "{}-{}-{scale}-{letters}-{subject:?}-{what_for:?}",
                    lang.key(),
                    size.x
                );
                let cut = |f: &String| f.starts_with("cut");
                let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
                assert_eq!(found, [""; 0], "{name}");
                // From the first line to the last: where egui breaks a line, it begins with the
                // last words.
                if lang == Lang::Ar && subject == Subject::Film {
                    let hint = crate::i18n::tr_in(lang, "tracker-film-hint");
                    let word = hint.split(' ').next().expect("the last word");
                    let mut all = Vec::new();
                    for s in in_front(&h) {
                        texts(&s.shape, s.clip_rect, &mut all);
                    }
                    let mut all = all.iter().map(|(_, t)| &t.galley);
                    let shown = all.find(|g| g.text().contains(word)).expect("the hint");
                    let read = |text: &str| -> Vec<String> {
                        let lines = text.lines().flat_map(|l| l.split(' ').rev());
                        lines.map(str::to_owned).collect()
                    };
                    assert!(shown.rows.len() > 2, "{name}");
                    assert_eq!(shown.rows.len(), shown.text().lines().count(), "{name}");
                    assert_eq!(read(shown.text()), read(hint), "{name}");
                }
                if let Some(dir) = &dir {
                    let img = h.render().expect("a picture");
                    img.save(dir.join(format!("{name}.png"))).expect("written");
                }
            }
        }
    }
}

/// Where the picture and what lies over it may be drawn.
fn viewer_of(h: &Window) -> Rect {
    let comp = h.state().active_comp.expect("a composition");
    let size = h.state().views[&comp].panel;
    let mut all = h.output().shapes.iter().filter_map(|s| match &s.shape {
        Shape::Rect(r) if (r.rect.size() - size).length() < 0.5 => Some(r.rect),
        _ => None,
    });
    all.next_back().expect("the ground of the picture")
}

/// The frames of layers and masks, handles, paths of motion, grids and rulers end where the viewer
/// does, however large the picture is shown: nothing of them lies on the tools or on another panel.
/// With `MISH_LOOK` it leaves pictures there. Needs a GPU, as the viewer does.
#[test]
fn what_lies_over_the_picture_stays_in_the_viewer() {
    use crate::drawing::Tool;
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let dir = std::env::var_os("MISH_LOOK").map(std::path::PathBuf::from);
    let cases = [
        ("opener", "Title", 64, Tool::Select),
        ("opener", "Coral card", 34, Tool::Select),
        ("shapes", "Light", 20, Tool::Select),
        ("shapes", "Shapes", 20, Tool::Pen),
        ("text", "Justified", 0, Tool::Text),
    ];
    for size in [LARGE, SMALL] {
        for (file, layer, frame, tool) in cases {
            let mut h = window(size, Lang::En, file, Some(Theme::Graphite), "");
            let comp = h.state().active_comp.expect("a composition");
            let c = project(&h).comp(comp).expect("the composition");
            let id = c.layers.iter().find(|(_, l)| l.name == layer);
            let id = *id.expect("the layer").0;
            let a = h.state_mut();
            a.times.insert(comp, frame);
            a.timelines.entry(comp).or_default().selected = [id].into();
            a.drawing.take(tool);
            let view = a.views.get_mut(&comp).expect("shown");
            (view.grid, view.safe, view.rulers) = (true, true, true);
            for (n, (zoom, pan)) in [
                (None, Vec2::ZERO),
                (Some(1.5), Vec2::ZERO),
                (Some(1.5), vec2(-700.0, 300.0)),
                (Some(4.0), vec2(300.0, -200.0)),
            ]
            .into_iter()
            .enumerate()
            {
                let view = h.state_mut().views.get_mut(&comp).expect("shown");
                (view.zoom, view.pan) = (zoom, pan);
                h.run_steps(4);
                let name = format!("{}-{file}-{layer}-{n}", size.x);
                if let Some(dir) = &dir {
                    let img = h.render().expect("a picture");
                    img.save(dir.join(format!("{name}.png"))).expect("written");
                }
                let area = viewer_of(&h);
                let mut inside = 0;
                for s in &h.output().shapes {
                    let seen = s.shape.visual_bounding_rect().intersect(s.clip_rect);
                    if !seen.is_positive() || !seen.intersects(area.shrink(1.0)) {
                        continue;
                    }
                    // What the viewer itself lies on.
                    if seen.contains_rect(area) {
                        continue;
                    }
                    inside += 1;
                    let out = !area.expand(1.0).contains_rect(seen);
                    assert!(!out, "{name}: {seen} of {:?}, not in {area}", s.shape);
                }
                assert!(inside > 0, "{name}: nothing over the picture");
            }
        }
    }
}

/// A handle that would lie under the tools is not there for the pointer: the tool gets the click.
/// Needs a GPU, as the viewer does.
#[test]
fn a_handle_outside_the_viewer_does_not_take_a_click() {
    use crate::drawing::Tool;
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let mut h = window(LARGE, Lang::En, "text", Some(Theme::Graphite), "");
    let comp = h.state().active_comp.expect("a composition");
    let handle = |h: &Window| h.get_by_label("Resize Title (left)").rect().center();
    let tool = h.get_by_label("Star (S)").rect().center();
    let away = tool - handle(&h);
    h.state_mut().views.get_mut(&comp).expect("shown").pan += away;
    h.run_steps(4);
    assert!((handle(&h) - tool).length() < 2.0, "the handle is there");
    h.hover_at(tool);
    h.run_steps(2);
    h.drag_at(tool);
    h.drop_at(tool);
    h.run_steps(4);
    assert_eq!(h.state().drawing.tool(), Tool::Star);
}

/// Lists under each other are as wide as each other, whatever is chosen in them.
#[test]
fn lists_of_effects_are_all_as_wide() {
    for lang in LANGS {
        for (size, [scale, letters]) in NARROW {
            let size = size + vec2(0.0, 700.0);
            let mut h = window(size, lang, "text", None, "effect-controls");
            enlarge(&mut h, scale, letters);
            dressed(&mut h);
            let lists = h.query_all_by_role(Role::ComboBox).map(|n| n.rect());
            let right = h.ctx.content_rect().right();
            let own: Vec<Rect> = lists.filter(|r| r.right() > right - 30.0).collect();
            assert_eq!(own.len(), 4, "{lang:?} {size} {scale}: {own:?}");
            for r in &own {
                assert!(
                    (r.width() - own[0].width()).abs() < 0.6,
                    "{lang:?}: {own:?}"
                );
                assert!(r.right() <= right, "{lang:?}: {r}");
            }
        }
    }
}

/// A time that is broken into two lines reads as two times.
#[test]
fn times_in_the_info_panel_stay_in_one_line() {
    for (size, [scale, letters]) in NARROW {
        let mut h = window(size + vec2(0.0, 700.0), Lang::De, "text", None, "info");
        enlarge(&mut h, scale, letters);
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        // At the left, where the panel is.
        let time = |t: &&TextShape| {
            let text = t.galley.text();
            t.pos.x < 180.0 && text.len() == 10 && text.matches(':').count() == 3
        };
        let times: Vec<&TextShape> = all.into_iter().map(|(_, t)| t).filter(time).collect();
        // The first frame, the last one and how long that is.
        assert_eq!(times.len(), 3, "{size} {scale}");
        for t in times {
            assert_eq!(
                t.galley.rows.len(),
                1,
                "{size} {scale}: {:?}",
                t.galley.text()
            );
        }
    }
}

/// The least and the largest scale, some between that are no round numbers, and each with the
/// smallest, the usual and the largest letters, in windows that have room for them: nothing is
/// cut or over something else, and the settings say what was chosen.
#[test]
fn every_scale_goes_with_every_size_of_the_text() {
    let [least, most] = [crate::settings::SCALE_MIN, crate::settings::SCALE_MAX];
    let wide = vec2(3840.0, 2160.0);
    let rooms = [
        (SMALL, least),
        (LARGE, least),
        (LARGE, 1.0),
        (LARGE, 1.33),
        (LARGE, 1.8),
        (wide, 2.75),
        (wide, most),
    ];
    for lang in [Lang::De, Lang::Ru, Lang::Ar] {
        for (size, scale) in rooms {
            let mut h = window(size, lang, "text", None, "");
            for points in [8.0, 13.0, 18.0] {
                let what = format!("{lang:?} {size} {scale} {points}");
                h.state_mut().dialog = Dialog::None;
                enlarge(&mut h, scale, points / crate::settings::TEXT_POINTS);
                assert!((h.ctx.zoom_factor() - scale).abs() < 1e-3, "{what}");
                assert_eq!(faults_of(&h), [""; 0], "{what}");
                h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
                h.run_steps(8);
                assert_eq!(faults_of(&h), [""; 0], "{what}, settings");
                let said: Vec<String> = written(&h).into_iter().map(|w| w.0).collect();
                let percents = (scale * 100.0).round().to_string();
                for want in [percents, format!("{points} pt")] {
                    assert!(said.contains(&want), "{what}: no {want} in {said:?}");
                }
                // Each has a row of its own, and what sets it is under the other.
                let at = |role, key| {
                    let name = crate::i18n::tr_in(lang, key);
                    h.get_by_role_and_label(role, name).rect()
                };
                let slider = at(Role::Slider, "settings-scale");
                let list = at(Role::ComboBox, "settings-text-size");
                assert!(slider.bottom() < list.top(), "{what}: {slider} {list}");
                let ends = [slider.left() - list.left(), slider.right() - list.right()];
                let inside = ends[0] > -0.6 && ends[1] < 0.6;
                assert!(inside, "{what}: {slider} {list}");
            }
        }
    }
}

/// What the settings are set with is in one column, as wide as each other, on every page, and
/// the list of pages stays where it is when another one is opened.
#[test]
fn the_settings_are_in_one_column() {
    for lang in [Lang::En, Lang::De, Lang::Ar] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(LARGE, lang, "text", None, "");
            h.state_mut().settings.letters.size = letters;
            let mut tabs: Option<Vec<Rect>> = None;
            let mut column: Option<egui::Rangef> = None;
            for page in Page::ALL {
                let what = format!("{lang:?} {letters} {page:?}");
                h.state_mut().dialog = Dialog::Settings(State::at(page));
                h.run_steps(12);
                assert_eq!(faults_of(&h), [""; 0], "{what}");
                let now: Vec<Rect> = Page::ALL
                    .map(|p| crate::i18n::tr_in(lang, p.name_key()))
                    .map(|name| h.get_by_role_and_label(Role::Tab, name).rect())
                    .into();
                assert_eq!(tabs.get_or_insert_with(|| now.clone()), &now, "{what}");
                if page == Page::Look {
                    // Its list is below the themes.
                    let name = crate::i18n::tr_in(lang, "settings-surround");
                    h.get_by_role_and_label(Role::ComboBox, name).scroll_to_me();
                    h.run_steps(20);
                }
                let lists = h.query_all_by_role(Role::ComboBox).map(|n| n.rect());
                // Not those of the panels behind the window.
                let first = now[0].right();
                let screen = h.ctx.content_rect();
                let inside = |r: &Rect| r.left() > first && r.right() < screen.right() - 250.0;
                let lists: Vec<Rect> = lists.filter(inside).collect();
                assert!(!lists.is_empty(), "{what}");
                for r in lists {
                    let x = *column.get_or_insert(r.x_range());
                    let same = (r.left() - x.min).abs() < 0.6 && (r.right() - x.max).abs() < 0.6;
                    assert!(same, "{what}: {r} is not at {x:?}");
                }
            }
        }
    }
}

/// The names of the settings of a page with what is said about each.
fn settings_of(page: Page) -> Vec<[&'static str; 2]> {
    match page {
        Page::General => vec![
            ["settings-language", "settings-language-hint"],
            ["shortcuts-title", "shortcuts-physical-note"],
            ["settings-tips", "settings-tips-hint"],
            ["settings-updates", "update-privacy"],
            ["update-have", "settings-version-hint"],
        ],
        Page::Look => vec![
            ["settings-theme", "settings-theme-hint"],
            ["settings-surround", "settings-surround-hint"],
            ["settings-motion", "settings-motion-hint"],
            ["settings-scroll-bars", "settings-scroll-bars-hint"],
        ],
        Page::Size => vec![
            ["settings-scale", "settings-scale-hint"],
            ["settings-text-size", "settings-text-size-hint"],
            ["settings-font", "settings-font-hint"],
            ["settings-number-font", "settings-number-font-hint"],
            ["settings-size-reset", "settings-size-reset-hint"],
        ],
        Page::Projects => vec![
            ["settings-reopen", "settings-reopen-hint"],
            ["settings-versions", "settings-versions-hint"],
        ],
        Page::Cache => vec![
            ["cache-video", "cache-video-hint"],
            ["cache-memory", "cache-memory-hint"],
            ["cache-disk", "cache-disk-hint"],
            ["settings-cache", "settings-cache-hint"],
        ],
    }
}

/// Every setting has a row of its own with its name, and under that what it does; the next one
/// begins below.
#[test]
fn every_setting_has_its_row_and_says_what_it_does() {
    for lang in [Lang::En, Lang::Ru, Lang::De, Lang::Ja] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(LARGE, lang, "text", None, "");
            h.state_mut().settings.letters.size = letters;
            for page in Page::ALL {
                h.state_mut().dialog = Dialog::Settings(State::at(page));
                h.run_steps(12);
                assert_eq!(faults_of(&h), [""; 0], "{lang:?} {letters} {page:?}");
                // A panel may be called like one of the others.
                let tab = crate::i18n::tr_in(lang, Page::General.name_key());
                let pages = h.get_by_role_and_label(Role::Tab, tab).rect().right();
                // Where it is, also if it has to be scrolled to.
                let find = |key: &str| {
                    let version = crate::updates::current().to_string();
                    let want = crate::i18n::trf_in(lang, key, &[("version", version.into())]);
                    let all = h.query_all_by_role_and_label(Role::Label, &want);
                    // Not those of the panels behind the window.
                    let here = all.map(|n| n.rect()).filter(|r| r.left() > pages);
                    let here: Vec<Rect> = here.collect();
                    assert_eq!(here.len(), 1, "{lang:?} {letters} {page:?}: {want:?}");
                    here[0]
                };
                let mut above = f32::NEG_INFINITY;
                for [name, does] in settings_of(page) {
                    let (name, does) = (find(name), find(does));
                    let what = format!("{lang:?} {letters} {page:?}: {name} {does}");
                    assert!(name.top() > above, "{what}");
                    assert!(does.top() > name.center().y, "{what}");
                    assert!((does.left() - name.left()).abs() < 0.6, "{what}");
                    above = does.bottom();
                }
            }
        }
    }
}

/// A switch is turned by itself and by the words beside it, once each.
#[test]
fn a_switch_of_the_settings_is_turned_by_all_of_its_row() {
    let mut h = window(LARGE, Lang::En, "text", None, "");
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Projects));
    h.run_steps(8);
    let reopen = |h: &Window| h.state().settings.reopen;
    let begun = reopen(&h);
    let name = crate::i18n::tr_in(Lang::En, "settings-reopen");
    h.get_by_role_and_label(Role::Switch, name).click();
    h.run_steps(4);
    assert_eq!(reopen(&h), !begun, "by itself");
    let at = h.get_by_role_and_label(Role::Switch, name).rect();
    let words = at.left_center() - vec2(200.0, 0.0);
    for (at, want) in [(words, begun), (at.center(), !begun)] {
        h.hover_at(at);
        h.run_steps(2);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(4);
        assert_eq!(reopen(&h), want, "at {at}");
    }
}

/// The settings open at the group of the theme in use, and every theme there is can be found in
/// one of the groups and chosen.
#[test]
fn every_theme_can_be_chosen_in_the_settings() {
    let mut h = window(LARGE, Lang::En, "text", None, "");
    h.state_mut().settings.theme = Theme::Dragon;
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
    h.run_steps(8);
    assert!(h.query_by_label(Theme::Dragon.name()).is_some());
    let mut chosen = Vec::new();
    for (key, themes) in Theme::groups() {
        let name = crate::i18n::tr_in(Lang::En, key);
        h.get_by_role_and_label(Role::Tab, name).click();
        h.run_steps(6);
        assert_eq!(faults_of(&h), [""; 0], "{name}");
        // A place that is kept for themes to come says so.
        let none = crate::i18n::tr_in(Lang::En, "theme-none-yet");
        assert_eq!(
            h.query_by_label(none).is_some(),
            themes.is_empty(),
            "{name}"
        );
        for t in themes {
            h.get_by_role_and_label(Role::RadioButton, t.name()).click();
            h.run_steps(3);
            assert_eq!(h.state().settings.theme, t);
            chosen.push(t);
        }
    }
    assert_eq!(chosen, Theme::all().collect::<Vec<_>>());
}

/// All the scales of the View menu can be got at in the smallest window.
#[test]
fn the_menu_of_scales_fits_into_the_smallest_window() {
    for letters in [1.0, crate::settings::TEXT_MAX] {
        let mut h = window(SMALL, Lang::En, "text", None, "");
        h.state_mut().settings.letters.size = letters;
        h.run_steps(6);
        h.get_by_role_and_label(Role::Button, "View").click();
        h.run_steps(6);
        h.get_by_role_and_label(Role::Button, "Interface scale")
            .click();
        h.run_steps(10);
        let screen = h.ctx.content_rect();
        let mut above = f32::NEG_INFINITY;
        for v in crate::scale::STEPS {
            let label = format!("{} %", crate::scale::percent(v));
            let r = h.get_by_role_and_label(Role::RadioButton, &label).rect();
            assert!(screen.contains_rect(r), "{letters} {label}: {r}");
            assert!(r.top() >= above - 0.5, "{letters} {label}: {r}");
            above = r.bottom();
        }
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_lists_of_sizes() {
    let camera = Camera::new();
    for (size, room) in ROOMS {
        let size = size + vec2(0.0, 300.0);
        let mut h = window(
            size,
            camera.lang,
            "text",
            Some(Theme::Graphite),
            "character",
        );
        camera.take(&mut h, &format!("{room}-size"));
        let label = crate::i18n::tr_in(camera.lang, "text-size-list");
        let arrows = h.get_all_by_label(label).map(|n| n.rect().center());
        let left = arrows.min_by(|a, b| a.x.total_cmp(&b.x));
        let at = left.expect("an arrow in the panel");
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(8);
        camera.take(&mut h, &format!("{room}-size-list"));
        h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
        h.run_steps(8);
        let label = crate::i18n::tr_in(camera.lang, "settings-text-size");
        h.get_by_role_and_label(Role::ComboBox, label).click();
        h.run_steps(8);
        camera.take(&mut h, &format!("{room}-settings-list"));
        for page in Page::ALL {
            h.state_mut().dialog = Dialog::Settings(State::at(page));
            h.run_steps(20);
            camera.take(&mut h, &format!("{room}-settings-{page:?}"));
        }
    }
}
