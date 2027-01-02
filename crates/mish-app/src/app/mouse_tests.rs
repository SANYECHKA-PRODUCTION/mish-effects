// SPDX-License-Identifier: GPL-3.0-only
//! Work without a single key: what the pointer alone can do, from an empty window on. All here
//! goes through the pointer as it moves and clicks, never through the keyboard or a command.

use super::layout_tests::{LARGE, SMALL, Window, faults_of};
use super::{Launch, MishApp};
use crate::dialogs::Dialog;
use crate::i18n::{Lang, tr_in};
use crate::session::Session;
use egui::accesskit::Role;
use egui::{Pos2, Rect, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::{Comp, LayerKind, Project};

/// The program as it starts for the first time, its questions answered.
fn empty_window(size: Vec2, lang: Lang, letters: f32) -> Window {
    opened(Harness::builder(), size, lang, letters)
}

fn opened(
    b: egui_kittest::HarnessBuilder<MishApp>,
    size: Vec2,
    lang: Lang,
    letters: f32,
) -> Window {
    let mut h = b
        .with_size(size)
        .with_max_steps(20)
        .allow_missing_glyphs()
        .build_eframe(|cc| {
            let launch = Launch {
                session: Some(Session::untitled()),
                adapter: "test".into(),
                lang: Some(lang),
                ..Launch::default()
            };
            MishApp::new(cc, launch)
        });
    h.state_mut().dialog = Dialog::None;
    h.state_mut().settings.letters.size = letters;
    h.run_steps(8);
    h
}

fn click_at(h: &mut Window, at: Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(6);
}

/// The buttons with that name, from the left.
fn buttons(h: &Window, name: &str) -> Vec<Rect> {
    let all = h.query_all_by_role_and_label(Role::Button, name);
    let mut all: Vec<Rect> = all.map(|n| n.rect()).collect();
    all.sort_by(|a, b| a.left().total_cmp(&b.left()));
    all
}

/// Click the only button with that name.
fn click(h: &mut Window, name: &str) {
    let all = buttons(h, name);
    assert_eq!(all.len(), 1, "{name}: {all:?}");
    click_at(h, all[0].center());
}

fn project(h: &Window) -> &Project {
    h.state().session.as_ref().expect("session").doc.project()
}

fn comp(h: &Window) -> &Comp {
    let id = h.state().active_comp.expect("an open composition");
    project(h).comp(id).expect("the composition")
}

#[test]
fn an_empty_window_is_begun_with_the_pointer() {
    let mut h = empty_window(LARGE, Lang::En, 1.0);
    // The project offers files and a composition, the picture and the timeline the latter.
    // The small one above the list is always there.
    let import = buttons(&h, "Import");
    assert_eq!(import.iter().filter(|r| r.width() > 40.0).count(), 1);
    let new = buttons(&h, "New Composition");
    assert_eq!(new.len(), 3, "{new:?}");
    for (n, at) in new.iter().enumerate() {
        click_at(&mut h, at.center());
        assert!(matches!(h.state().dialog, Dialog::Comp(_)), "button {n}");
        click(&mut h, "Cancel");
    }
    click_at(&mut h, new[1].center());
    click(&mut h, "OK");
    assert_eq!(comp(&h).order.len(), 0);
    assert_eq!(buttons(&h, "New Composition").len(), 0);

    // An open composition without layers offers the most usual ones.
    for (name, made) in [
        ("New Solid Layer", "a solid"),
        ("New Shape Layer", "a shape"),
        ("New Text Layer", "a text"),
    ] {
        let at = buttons(&h, name);
        // The panels of texts have the button as well: the timeline is lower.
        let low = at.iter().max_by(|a, b| a.top().total_cmp(&b.top()));
        click_at(&mut h, low.expect(name).center());
        let layers = &comp(&h).layers;
        assert_eq!(layers.len(), 1, "{name}");
        let kind = &layers.values().next().expect("a layer").kind;
        let right = match made {
            "a solid" => matches!(kind, LayerKind::Solid { .. }),
            "a shape" => matches!(kind, LayerKind::Shape),
            _ => matches!(kind, LayerKind::Text { .. }),
        };
        assert!(right, "{name}: {kind:?}");
        click(&mut h, "Undo New Layer");
        assert_eq!(comp(&h).layers.len(), 0);
    }
}

/// A size of one's own is typed, saved, chosen for the next composition and taken away again.
#[test]
fn a_size_of_a_composition_is_saved() {
    let mut h = empty_window(LARGE, Lang::En, 1.0);
    let open = |h: &mut Window| {
        h.state_mut().run(crate::actions::Action::NewComp);
        h.run_steps(20);
    };
    let pick = |h: &mut Window, name: &str| {
        let list = h.get_by_role_and_label(Role::ComboBox, "Size").rect();
        click_at(h, list.center());
        click(h, name);
    };
    // The toolbar has a button with that name too.
    let beside = |h: &Window, name: &str| {
        let row = h.get_by_role_and_label(Role::ComboBox, "Size").rect();
        let level = |r: &Rect| (r.center().y - row.center().y).abs() < 6.0;
        buttons(h, name).into_iter().find(level)
    };
    let press = |h: &mut Window, name: &str| {
        let at = beside(h, name).expect("a button beside the list");
        click_at(h, at.center());
    };
    let size = |h: &Window| {
        let Dialog::Comp(form) = &h.state().dialog else {
            panic!("the composition window is open");
        };
        [form.width, form.height]
    };
    let write = |h: &mut Window, text: &str| {
        h.event(egui::Event::Text(text.into()));
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
    };
    open(&mut h);
    assert!(beside(&h, "Save").is_none(), "it is among the usual ones");
    pick(&mut h, "Custom");
    write(&mut h, "1440");
    assert_eq!(size(&h), [1440.0, 1080.0]);
    let height = h.get_by_role_and_label(Role::Slider, "Height").rect();
    click_at(&mut h, height.center());
    write(&mut h, "1800");
    assert_eq!(size(&h), [1440.0, 1800.0]);
    press(&mut h, "Save");
    assert_eq!(h.state().settings.comp_sizes, [[1440, 1800]]);
    assert!(beside(&h, "Save").is_none(), "it is there already");
    click(&mut h, "Cancel");

    open(&mut h);
    assert_eq!(size(&h), [1920.0, 1080.0]);
    pick(&mut h, "1440×1800");
    click(&mut h, "OK");
    let s = &comp(&h).settings;
    assert_eq!([s.width, s.height], [1440, 1800]);

    open(&mut h);
    pick(&mut h, "1440×1800");
    press(&mut h, "Delete");
    assert!(h.state().settings.comp_sizes.is_empty());
    assert_eq!(size(&h), [1440.0, 1800.0], "only the list is shorter");
    pick(&mut h, "4K UHD  3840×2160");
    assert_eq!(size(&h), [3840.0, 2160.0]);
}

/// What the settings of a composition look like with sizes that were saved.
#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_the_sizes_of_a_composition() {
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    for (lang, name) in [(Lang::Ru, "ru"), (Lang::De, "de"), (Lang::Kk, "kk")] {
        let mut h = empty_window(LARGE, lang, 1.0);
        h.state_mut().settings.comp_sizes = vec![[1440, 1800], [2560, 1080]];
        let mut form = crate::dialogs::CompForm::new("Main".into());
        (form.width, form.height) = (1440.0, 1440.0);
        h.state_mut().dialog = Dialog::Comp(Box::new(form));
        h.run_steps(20);
        let list = h.get_by_role_and_label(Role::ComboBox, tr_in(lang, "comp-size"));
        let at = list.rect().center();
        click_at(&mut h, at);
        h.run_steps(20);
        let image = h.render().expect("a picture");
        let file = dir.join(format!("sizes-{name}.png"));
        image.save(file).expect("written");
    }
}

/// The list with that name in the bar under the picture, which is the lowest there is.
fn under_the_picture(h: &Window, name: &str) -> Pos2 {
    let all = h.query_all_by_role_and_label(Role::ComboBox, name);
    let low = all
        .map(|n| n.rect().center())
        .max_by(|a, b| a.y.total_cmp(&b.y));
    low.expect("a list in the bar")
}

/// The resolution and the zoom are chosen where they are shown.
#[test]
fn the_resolution_and_the_zoom_are_chosen_under_the_picture() {
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    // The picture and its bar need a graphics card.
    let mut h = opened(Harness::builder().wgpu(), LARGE, Lang::En, 1.0);
    add_a_text(&mut h, Lang::En);
    let id = h.state().active_comp.expect("open");
    let pick = |h: &mut Window, list: &str, name: &str| {
        let at = under_the_picture(h, list);
        click_at(h, at);
        let entry = h.get_by_role_and_label(Role::RadioButton, name).rect();
        click_at(h, entry.center());
    };
    assert_eq!(h.state().settings.preview.downsample, 0);
    pick(&mut h, "Resolution", "1/4");
    assert_eq!(h.state().settings.preview.downsample, 4);
    pick(&mut h, "Resolution", "Automatic");
    assert_eq!(h.state().settings.preview.downsample, 0);

    pick(&mut h, "Zoom", "200 %");
    assert_eq!(h.state().views[&id].zoom, Some(2.0));
    pick(&mut h, "Zoom", "Fit up to 100 %");
    let v = h.state().views[&id];
    assert_eq!((v.zoom, v.up_to_full), (None, true));
    pick(&mut h, "Zoom", "Fit in View");
    let v = h.state().views[&id];
    assert_eq!((v.zoom, v.up_to_full), (None, false));
}

/// What the lists under the picture look like.
#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_the_lists_under_the_picture() {
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    for (lang, name) in [(Lang::Ru, "ru"), (Lang::De, "de"), (Lang::Ja, "ja")] {
        for key in ["viewer-zoom", "preview-resolution"] {
            let mut h = opened(Harness::builder().wgpu(), LARGE, lang, 1.0);
            add_a_text(&mut h, lang);
            let at = under_the_picture(&h, tr_in(lang, key));
            click_at(&mut h, at);
            h.run_steps(20);
            let image = h.render().expect("a picture");
            let file = dir.join(format!("bar-{name}-{key}.png"));
            image.save(file).expect("written");
        }
    }
}

/// Click the entry of an open menu.
fn choose(h: &mut Window, name: &str) {
    let at = h.get_by_role_and_label(Role::MenuItem, name).rect();
    click_at(h, at.center());
}

/// A composition with a text in it, made with the pointer.
fn with_a_text(size: Vec2, lang: Lang, letters: f32) -> Window {
    let mut h = empty_window(size, lang, letters);
    add_a_text(&mut h, lang);
    h
}

fn add_a_text(h: &mut Window, lang: Lang) {
    let new = buttons(h, tr_in(lang, "action-new-comp"));
    click_at(h, new.last().expect("a button").center());
    h.run_steps(20);
    click(h, tr_in(lang, "button-ok"));
    let text = buttons(h, tr_in(lang, "action-new-text"));
    let low = text.iter().max_by(|a, b| a.top().total_cmp(&b.top()));
    click_at(h, low.expect("the button in the timeline").center());
}

fn right_click_at(h: &mut Window, at: Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    h.run_steps(6);
}

/// The menu of the picture: of a layer where there is one, which is selected by that, and of the
/// composition elsewhere. Needs a GPU, as the picture does.
#[test]
fn a_right_click_on_the_picture_is_about_what_is_there() {
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let mut h = opened(Harness::builder().wgpu(), LARGE, Lang::En, 1.0);
    add_a_text(&mut h, Lang::En);
    h.run_steps(4);
    // Where a pixel of the composition is on the screen, from two that the pointer is over.
    let mut under = |at: Pos2| {
        h.hover_at(at);
        h.run_steps(2);
        let at = h.state().probe.at.expect("over the picture");
        egui::vec2(at[0] as f32, at[1] as f32)
    };
    let (a, b) = (Pos2::new(560.0, 240.0), Pos2::new(860.0, 380.0));
    let (pa, pb) = (under(a), under(b));
    let scale = (b - a) / (pb - pa);
    let place = |x: f32, y: f32| a + (egui::vec2(x, y) - pa) * scale;
    let has = |h: &Window, name: &str| h.query_by_role_and_label(Role::MenuItem, name).is_some();

    // Nothing is selected; the text is in the middle.
    click_at(&mut h, place(60.0, 60.0));
    let id = h.state().active_comp.expect("a composition");
    assert!(h.state().timelines[&id].selected.is_empty());
    right_click_at(&mut h, place(960.0, 520.0));
    assert_eq!(h.state().timelines[&id].selected.len(), 1);
    assert!(has(&h, "Duplicate") && !has(&h, "Composition Settings"));
    choose(&mut h, "Duplicate");
    assert_eq!(comp(&h).layers.len(), 2);
    assert!(!has(&h, "Duplicate"), "the menu is closed");

    // It is about the layer on the handles of its box as well, which lie over the picture.
    let handles: Vec<Rect> = h
        .query_all_by_role(Role::Button)
        .map(|n| n.rect())
        .filter(|r| r.width() < 24.0 && (r.center() - place(960.0, 520.0)).length() < 160.0)
        .collect();
    assert!(handles.len() >= 8, "{handles:?}");
    for r in handles {
        right_click_at(&mut h, r.center());
        assert!(has(&h, "Duplicate"), "at {r}");
        // On the title bar, where a click changes nothing else.
        click_at(&mut h, Pos2::new(1200.0, 20.0));
        assert!(!has(&h, "Duplicate"), "closed again");
    }

    // Beside it the menu is about the composition.
    right_click_at(&mut h, place(60.0, 60.0));
    assert!(!has(&h, "Duplicate") && has(&h, "Composition Settings"));
    choose(&mut h, "New Solid Layer");
    assert_eq!(comp(&h).layers.len(), 3);
    let zoom = |h: &Window| h.state().views[&id].zoom;
    let fitted = zoom(&h);
    // Now a solid is everywhere, and the zoom is one level further.
    right_click_at(&mut h, place(60.0, 60.0));
    assert!(has(&h, "Duplicate"));
    let views = buttons(&h, "View");
    let own = views.iter().filter(|r| r.top() > 40.0);
    assert_eq!(own.count(), 1, "beside the one of the title bar: {views:?}");
    click_at(&mut h, Pos2::new(1300.0, 700.0));
    assert!(!has(&h, "Duplicate"), "a click elsewhere closes it");
    click(&mut h, "View");
    choose(&mut h, "Actual Pixels");
    assert_ne!(zoom(&h), fitted);
    click(&mut h, "View");
    choose(&mut h, "Fit in View");
    assert_eq!(zoom(&h), fitted);
}

/// All of it with the pointer: from an empty window to a finished picture of what was made. Only
/// the window that asks where to write is the system's, and answered here. Needs a GPU and the
/// media helper, see `scenario`.
#[test]
fn from_nothing_to_a_render_without_a_key() {
    let _turn = super::viewer_tests::gpu_turn();
    if !super::scenario::ready() {
        return;
    }
    let dir = super::scenario::Folder::new("mish-pointer");
    let mut h = opened(Harness::builder().wgpu(), LARGE, Lang::En, 1.0);
    add_a_text(&mut h, Lang::En);
    click(&mut h, "New Layer");
    choose(&mut h, "New Solid Layer");
    assert_eq!(comp(&h).layers.len(), 2);

    // The solid is on top of the text: under it with the menu of the picture.
    let middle = Pos2::new(735.0, 276.0);
    let top = |h: &Window| comp(h).layers_in_order().next().map(|(id, _)| id);
    let solid = top(&h);
    right_click_at(&mut h, middle);
    choose(&mut h, "Move Layer to Bottom");
    assert_ne!(top(&h), solid);

    // The text, which is on top now, is picked with a click and moved by dragging it.
    click_at(&mut h, middle);
    let place = |h: &Window| {
        let path = mish_core::property::path(&["transform", "position"]);
        let text = &comp(h).layers[&top(h).expect("a layer")];
        let at = text.props.get(&path).expect("a position");
        at.value.components()[0]
    };
    let before = place(&h);
    h.hover_at(middle);
    h.run_steps(2);
    h.drag_at(middle);
    h.run_steps(2);
    for x in [20.0, 60.0, 90.0] {
        h.hover_at(middle + egui::vec2(x, 0.0));
        h.run_steps(2);
    }
    h.drop_at(middle + egui::vec2(90.0, 0.0));
    h.run_steps(4);
    assert!(place(&h) > before + 50.0, "{} {before}", place(&h));

    // The queue offers the export; what it asks the system is answered here.
    let tab = h.get_by_label("Render Queue").rect();
    click_at(&mut h, tab.center());
    assert_eq!(buttons(&h, "Export").len(), 1);
    let id = h.state().active_comp.expect("a composition");
    let out = dir.join("made.png");
    let q = &mut h.state_mut().queue;
    q.add(id, "made".into(), out, [0, 2]);
    h.run_steps(4);
    click(&mut h, "Render");
    let limit = std::time::Duration::from_secs(120);
    super::scenario::wait(&mut h, limit, |a| !a.queue.rendering());
    let state = &h.state().queue.items[0].state;
    assert!(matches!(state, crate::queue::State::Done(_)), "{state:?}");
    assert!(dir.join("made_00001.png").is_file());
}

/// The line at the bottom says what the pointer does where it is, and nothing over a place where
/// it does nothing. In every language it is there whole or not at all.
#[test]
fn the_status_bar_says_what_the_pointer_does() {
    let mut h = with_a_text(LARGE, Lang::En, 1.0);
    let says = |h: &Window, key: &str| h.query_by_label(tr_in(Lang::En, key)).is_some();
    let hover = |h: &mut Window, at: Pos2| {
        h.hover_at(at);
        h.run_steps(4);
    };
    let row = h.get_by_role_and_label(Role::Row, "Title").rect();
    hover(&mut h, row.left_center() + Vec2::new(160.0, 0.0));
    assert!(says(&h, "hint-row"));
    // The bar of the layer is beside its row, and the ruler above that.
    let ruler = Pos2::new(1200.0, row.top() - 20.0);
    hover(&mut h, Pos2::new(1200.0, row.center().y));
    assert!(says(&h, "hint-bar"));
    hover(&mut h, ruler);
    assert!(says(&h, "hint-ruler"));
    let id = h.state().active_comp.expect("a composition");
    let name = project(&h).items[&id].name.clone();
    let rows = h.query_all_by_label(&name).map(|n| n.rect());
    // In the project, which is at the left; the viewer may name it too.
    let item = rows.min_by(|a, b| a.left().total_cmp(&b.left()));
    let item = item.expect("the composition in the project");
    hover(&mut h, item.center());
    assert!(says(&h, "hint-comp"));
    hover(&mut h, item.center() + Vec2::new(0.0, 120.0));
    let keys = ["row", "bar", "ruler", "comp", "number", "select"];
    assert!(keys.iter().all(|k| !says(&h, &format!("hint-{k}"))));

    for lang in Lang::ALL {
        for (size, letters) in [
            (SMALL, 1.0),
            (LARGE, 1.0),
            (LARGE, crate::settings::TEXT_MAX),
        ] {
            let what = format!("{lang:?} {size} {letters}");
            let mut h = with_a_text(size, lang, letters);
            let plus = buttons(&h, tr_in(lang, "cmd-new-layer"))[0];
            // The longest is that of a row.
            hover(&mut h, plus.center() + Vec2::new(130.0, 30.0));
            assert_eq!(faults_of(&h), [""; 0], "{what}");
            let line = tr_in(lang, "hint-row");
            let there = h.query_by_label(line).is_some();
            assert!(
                there || size != LARGE || letters > 1.0,
                "{what}: there is room"
            );
        }
    }
}

/// Commands can be looked for with a button. It gives way to the name of the project where the
/// window is narrow.
#[test]
fn commands_are_looked_for_with_a_button() {
    let mut h = empty_window(LARGE, Lang::En, 1.0);
    click(&mut h, "Command Palette");
    assert!(matches!(h.state().dialog, Dialog::Palette(_)));
    for lang in [Lang::En, Lang::Ru, Lang::De, Lang::Ar] {
        for (size, letters) in [
            (SMALL, 1.0),
            (SMALL, crate::settings::TEXT_MAX),
            (Vec2::new(1000.0, 700.0), 1.0),
            (LARGE, crate::settings::TEXT_MAX),
        ] {
            let what = format!("{lang:?} {size} {letters}");
            let h = empty_window(size, lang, letters);
            assert_eq!(faults_of(&h), [""; 0], "{what}");
            let search = buttons(&h, tr_in(lang, "action-palette"));
            let undo = tr_in(lang, "action-undo");
            let undo = buttons(&h, undo).first().copied().expect("undo");
            assert!(search.iter().all(|s| s.right() < undo.left()), "{what}");
            assert!(size != LARGE || !search.is_empty(), "{what}: there is room");
        }
    }
}

/// The plus above the layers has every kind that the menu has, and a layer it makes is there.
#[test]
fn layers_are_added_with_the_plus_above_them() {
    let mut h = with_a_text(LARGE, Lang::En, 1.0);
    for (n, (a, _)) in crate::actions::Action::NEW_LAYERS.into_iter().enumerate() {
        click(&mut h, "New Layer");
        choose(&mut h, tr_in(Lang::En, a.label_key()));
        assert_eq!(comp(&h).layers.len(), n + 2, "{a:?}");
        let open = h.query_by_role_and_label(Role::MenuItem, "New Null Layer");
        assert!(open.is_none(), "the menu is closed");
    }
}

/// The plus and the buttons beside it stay over the list, however narrow that is.
#[test]
fn the_bar_above_the_layers_stays_over_them() {
    for lang in [Lang::En, Lang::Ru, Lang::Ar] {
        for (size, letters) in [
            (SMALL, 1.0),
            (SMALL, crate::settings::TEXT_MAX),
            (LARGE, crate::settings::TEXT_MAX),
        ] {
            let what = format!("{lang:?} {size} {letters}");
            let mut h = with_a_text(size, lang, letters);
            assert_eq!(faults_of(&h), [""; 0], "{what}");
            let plus = buttons(&h, tr_in(lang, "cmd-new-layer"));
            assert_eq!(plus.len(), 1, "{what}");
            let search = tr_in(lang, "timeline-search");
            let search = h.get_by_role_and_label(Role::TextInput, search).rect();
            assert!(plus[0].right() < search.left(), "{what}");
            let last = tr_in(lang, "timeline-show-times");
            let last = h.get_by_role_and_label(Role::CheckBox, last).rect();
            assert!(search.right() < last.left(), "{what}: {search} {last}");
            // The ruler begins at the line right of the list, and nothing of the bar is on it.
            let lines = h.output().shapes.iter().filter_map(|s| match s.shape {
                egui::Shape::LineSegment { points: [a, b], .. } => Some((a, b)),
                _ => None,
            });
            let list = lines
                .filter(|(a, b)| a.x == b.x && b.y - a.y > 60.0 && a.y < last.top())
                .map(|(a, _)| a.x)
                .find(|x| *x > search.left());
            let list = list.expect("the line");
            assert!(last.right() <= list, "{what}: {last} over {list}");
            let bin = h.get_by_role_and_label(Role::Button, tr_in(lang, "action-delete"));
            let bin = bin.rect();
            let fits = last.right() <= bin.left() && bin.right() <= list;
            assert!(fits, "{what}: {bin} between {last} and {list}");
            // Its menu lies over what is there, and all of it is on the screen.
            click_at(&mut h, plus[0].center());
            let screen = h.ctx.content_rect();
            for (a, _) in crate::actions::Action::NEW_LAYERS {
                let name = tr_in(lang, a.label_key());
                let entry = h.get_by_role_and_label(Role::MenuItem, name).rect();
                assert!(screen.contains_rect(entry), "{what}: {a:?} {entry}");
            }
        }
    }
}

/// The buttons show the keys that do the same under the pointer.
#[test]
fn a_button_of_an_empty_panel_teaches_its_keys() {
    let mut h = empty_window(LARGE, Lang::En, 1.0);
    let at = buttons(&h, "New Composition")[1].center();
    h.hover_at(at);
    std::thread::sleep(std::time::Duration::from_millis(600));
    h.run_steps(8);
    let keys = h.state().keymap.first(crate::actions::Action::NewComp);
    let keys = keys.expect("it has some");
    let last = crate::actions::key_name(keys.key);
    let mut said = Vec::new();
    fn texts(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Vec(all) => all.iter().for_each(|s| texts(s, out)),
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            _ => {}
        }
    }
    for s in &h.output().shapes {
        texts(&s.shape, &mut said);
    }
    assert!(
        said.iter().any(|s| s == last || *s == keys.text()),
        "no {last:?} in {said:?}"
    );
}

/// All of them are whole and on their panels, also in the smallest window, with the largest
/// letters and in a language that is read from right to left; and a screen reader is told what
/// they are called even where the name is cut.
#[test]
fn the_buttons_of_empty_panels_fit() {
    for lang in [Lang::En, Lang::Ru, Lang::De, Lang::Ja, Lang::Ar] {
        for (size, letters) in [
            (SMALL, 1.0),
            (SMALL, crate::settings::TEXT_MAX),
            (LARGE, crate::settings::TEXT_MAX),
        ] {
            let what = format!("{lang:?} {size} {letters}");
            let mut h = empty_window(size, lang, letters);
            assert_eq!(faults_of(&h), [""; 0], "{what}, no composition");
            let name = tr_in(lang, "action-new-comp");
            let new = buttons(&h, name);
            assert!(new.len() >= 2, "{what}: {new:?}");
            let screen = h.ctx.content_rect();
            for (n, a) in new.iter().enumerate() {
                assert!(screen.contains_rect(*a), "{what}: {a}");
                let apart = new[n + 1..].iter().all(|b| !a.intersects(*b));
                assert!(apart, "{what}: {new:?}");
            }
            let last = new.last().expect("a button").center();
            click_at(&mut h, last);
            // The window grows until everything in it fits, and its buttons move.
            h.run_steps(20);
            assert_eq!(faults_of(&h), [""; 0], "{what}, a new composition");
            click(&mut h, tr_in(lang, "button-ok"));
            assert_eq!(h.state().dialog, Dialog::None, "{what}");
            assert_eq!(faults_of(&h), [""; 0], "{what}, no layers");
            let text = buttons(&h, tr_in(lang, "action-new-text"));
            assert!(!text.is_empty(), "{what}: the main one is always there");
        }
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_empty_panels() {
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    for (lang, size, letters, name) in [
        (Lang::Ru, LARGE, 1.0, "ru-large"),
        (Lang::Ru, SMALL, 1.0, "ru-small"),
        (Lang::Ar, SMALL, crate::settings::TEXT_MAX, "ar-small-18"),
    ] {
        let mut h = empty_window(size, lang, letters);
        let save = |h: &mut Window, what: &str| {
            let img = h.render().expect("a picture");
            let file = dir.join(format!("{name}-{what}.png"));
            img.save(file).expect("written");
        };
        save(&mut h, "begin");
        let at = buttons(&h, tr_in(lang, "action-new-comp"))[1].center();
        click_at(&mut h, at);
        click(&mut h, tr_in(lang, "button-ok"));
        save(&mut h, "comp");
        let text = buttons(&h, tr_in(lang, "action-new-text"));
        let low = text.iter().max_by(|a, b| a.top().total_cmp(&b.top()));
        click_at(&mut h, low.expect("the button").center());
        click(&mut h, tr_in(lang, "cmd-new-layer"));
        save(&mut h, "plus");
        click_at(&mut h, Pos2::new(size.x / 2.0, 20.0));
        h.get_by_label(tr_in(lang, "panel-render-queue")).click();
        h.run_steps(4);
        save(&mut h, "queue");

        let mut h = opened(Harness::builder().wgpu(), size, lang, letters);
        add_a_text(&mut h, lang);
        // The frame is drawn on another thread.
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(25));
            h.run_steps(1);
        }
        let middle = Pos2::new(size.x / 2.0, size.y / 3.0);
        h.hover_at(middle);
        h.run_steps(4);
        save(&mut h, "hint");
        right_click_at(&mut h, middle);
        save(&mut h, "layer_menu");
        click_at(&mut h, Pos2::new(size.x - 8.0, size.y - 8.0));
        right_click_at(&mut h, Pos2::new(size.x * 0.3, size.y * 0.18));
        save(&mut h, "picture_menu");
    }
}
