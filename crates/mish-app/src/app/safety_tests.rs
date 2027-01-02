// SPDX-License-Identifier: GPL-3.0-only
//! Safety of work as the user meets it: a project never saved is offered at the next start,
//! a project open in another window opens as a copy, earlier versions come back, files arrive
//! in the project they were dropped on, and the window waits for a save.

use super::scenario::Dropped;
use super::{Launch, MishApp};
use crate::actions::Action;
use crate::dialogs::{After, Dialog};
use crate::files::Done;
use crate::i18n::Lang;
use crate::session::{Access, Session};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::Command;
use mish_project::store::Store;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Window = Harness<'static, MishApp>;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mish-safety-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("folder");
    d
}

fn access(dir: &Path) -> Access {
    Access {
        store: Some(Store::new(dir.join("data"))),
        held: None,
    }
}

fn window(dir: &Path, session: Option<Session>, in_use: Option<PathBuf>) -> Window {
    let store = access(dir).store;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session,
                    store,
                    in_use,
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    // No first-run questions: other tests have those.
    if h.state().dialog == Dialog::Welcome {
        h.state_mut().dialog = Dialog::None;
    }
    wait(&mut h, |a| !a.jobs.busy());
    h
}

fn wait(h: &mut Window, done: impl Fn(&MishApp) -> bool) {
    let start = Instant::now();
    h.run_steps(2);
    while !done(h.state()) {
        assert!(start.elapsed() < Duration::from_secs(20), "takes too long");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn add(s: &mut Session, name: &str) {
    let id = s.doc.project().peek_id();
    let cmd = Command::AddComp {
        id,
        name: name.into(),
        parent: None,
        settings: crate::dialogs::default_comp(),
    };
    s.apply_in(cmd, None);
    s.flush_journal();
}

/// A project on the disk with one composition of the same name.
fn made(dir: &Path, name: &str) -> PathBuf {
    let file = dir.join(format!("{name}.mish"));
    let mut s = Session::untitled_in(access(dir).store);
    add(&mut s, name);
    assert!(s.save_as_now(&file));
    file
}

/// A window with the first of two projects, and a drawing to import, which needs no helper.
fn two_projects(dir: &Path) -> (Window, [PathBuf; 2], PathBuf) {
    let files = ["Monday", "Tuesday"].map(|name| made(dir, name));
    let drawing = dir.join("logo.svg");
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="48">
        <rect width="20" height="10" fill="red"/></svg>"#;
    std::fs::write(&drawing, svg).expect("written");
    let s = Session::open(&files[0], &access(dir)).expect("opens");
    (window(dir, Some(s), None), files, drawing)
}

fn has_open(a: &MishApp, file: &Path) -> bool {
    a.session.as_ref().and_then(|s| s.path.as_deref()) == Some(file)
}

fn comps(h: &Window) -> Vec<String> {
    let s = h.state().session.as_ref().expect("session");
    let items = &s.doc.project().items;
    items.values().map(|i| i.name.clone()).collect()
}

#[test]
fn a_project_never_saved_is_offered_at_the_next_start() {
    let dir = scratch("offer");
    for names in [&["Titles", "Intro"][..], &["Sketch"]] {
        let mut s = Session::untitled_in(access(&dir).store);
        names.iter().for_each(|n| add(&mut s, n));
    }
    let mut h = window(&dir, None, None);
    assert!(matches!(h.state().dialog, Dialog::Versions(_)));
    h.get_by_label("Projects That Were Never Saved");
    // Another window that starts meanwhile does not offer them again.
    let other = window(&dir, None, None);
    assert_eq!(other.state().dialog, Dialog::None);
    drop(other);
    // Deleting asks once more; the newest is on top.
    h.get_by_label("Sketch");
    h.get_all_by_label("Delete").next().expect("button").click();
    h.run_steps(4);
    assert_eq!(h.state().left_behind.len(), 2);
    click(&mut h, "Delete for good?");
    assert_eq!(h.state().left_behind.len(), 1);
    assert!(h.query_by_label("Sketch").is_none());
    h.get_by_label("Titles, Intro");
    // Later: it is in the File menu, and there at the next start.
    click(&mut h, "Later");
    assert_eq!(h.state().dialog, Dialog::None);
    assert!(h.state().enabled(Action::Versions));
    drop(h);
    let mut h = window(&dir, None, None);
    click(&mut h, "Open");
    assert_eq!(comps(&h), ["Titles", "Intro"]);
    assert!(h.state().is_dirty() && h.state().active_comp.is_some());
    assert_eq!(h.state().dialog, Dialog::None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_project_open_in_another_window_opens_as_a_copy() {
    let dir = scratch("in-use");
    let file = dir.join("film.mish");
    let mut s = Session::untitled_in(access(&dir).store);
    add(&mut s, "Main");
    assert!(s.save_as_now(&file));
    let first = window(&dir, Some(s), None);
    // By a double click in the file manager, and from the window.
    let mut h = window(&dir, None, Some(file.clone()));
    h.get_by_label("film.mish is open in another window");
    click(&mut h, "Cancel");
    assert!(comps(&h).is_empty());
    h.state_mut().leave(After::Open(file.clone()));
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(h.state().dialog, Dialog::InUse(file.clone()));
    click(&mut h, "Open a Copy");
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(comps(&h), ["Main"]);
    let s = h.state().session.as_ref().expect("session");
    assert_eq!((s.path.clone(), s.title()), (None, "film (copy)".into()));
    drop(first);
    // The first window is closed: the project opens as itself.
    h.state_mut().leave(After::Open(file.clone()));
    wait(&mut h, |a| !a.jobs.busy());
    let s = h.state().session.as_ref().expect("session");
    assert_eq!(s.path.as_deref(), Some(&*file));
    let _ = std::fs::remove_dir_all(dir);
}

/// A double click in Finder: the running program is asked to open the project.
#[test]
fn a_project_that_the_system_asks_for_opens_in_the_window() {
    let dir = scratch("asked");
    let [first, second, third] = ["First", "Second", "Third"].map(|name| made(&dir, name));
    let (system, asked) = std::sync::mpsc::channel();
    // The program was started for it: it is there before the window is.
    system.send(first.clone()).expect("a window");
    let store = access(&dir).store;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let launch = Launch {
                store,
                asked: Some(asked),
                lang: Some(Lang::En),
                ..Launch::default()
            };
            MishApp::new(cc, launch)
        });
    if h.state().dialog == Dialog::Welcome {
        h.state_mut().dialog = Dialog::None;
    }
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(comps(&h), ["First"]);

    // While it runs; of two it is the last.
    for file in [&third, &second] {
        system.send(file.clone()).expect("a window");
    }
    h.run_steps(2);
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(comps(&h), ["Second"]);

    // The one that is open already stays as it is, with its changes.
    add(h.state_mut().session.as_mut().expect("session"), "Change");
    system.send(second).expect("a window");
    h.run_steps(2);
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(h.state().dialog, Dialog::None);
    assert!(h.state().is_dirty());
    assert_eq!(comps(&h), ["Second", "Change"]);

    // Another one does not take them away without a word.
    system.send(third.clone()).expect("a window");
    h.run_steps(2);
    assert_eq!(h.state().dialog, Dialog::Unsaved(After::Open(third)));
    click(&mut h, "Don't Save");
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(comps(&h), ["Third"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// However soon another project is opened after them.
#[test]
fn files_arrive_in_the_project_they_were_dropped_on() {
    let dir = scratch("dropped");
    let (mut h, [monday, tuesday], drawing) = two_projects(&dir);
    // Something else for this project goes on until the test lets it end.
    let (end, ends) = std::sync::mpsc::channel::<()>();
    h.state_mut().jobs.spawn_here(move || {
        let _ = ends.recv();
        Done::Parts(String::new(), Vec::new(), Vec::new())
    });
    for file in [drawing, tuesday.clone()] {
        let dropped = std::sync::Arc::new(Dropped(file));
        h.input_mut().dropped_files.push(dropped);
        h.step();
    }
    // Whoever asked for the project is told why it is not there, all the time.
    let waits = "The other project opens as soon as the files for this one are read";
    h.get_by_label(waits);
    wait(&mut h, |a| {
        let s = a.session.as_ref().expect("session");
        s.doc.project().items.len() == 2
    });
    h.get_by_label(waits);
    assert_eq!(h.state().dialog, Dialog::None);
    end.send(()).expect("it waits");
    wait(&mut h, |a| !a.jobs.busy());
    assert!(h.query_by_label(waits).is_none());
    assert_eq!(comps(&h), ["Monday", "logo"]);
    // The drawing is a change like any other, so it is asked about.
    let Dialog::Unsaved(next) = &h.state().dialog else {
        panic!("not asked: {:?}", h.state().dialog);
    };
    assert_eq!(*next, After::Open(tuesday.clone()));
    let save = h.get_all_by_label("Save").last().expect("button");
    save.click();
    h.run_steps(4);
    wait(&mut h, |a| has_open(a, &tuesday));
    assert_eq!(comps(&h), ["Tuesday"]);
    assert!(!h.state().is_dirty());
    assert_eq!(mish_project::load(&monday).expect("loads").items.len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn files_read_for_a_project_that_is_gone_do_not_go_into_the_next() {
    let dir = scratch("gone");
    let (mut h, [_, tuesday], drawing) = two_projects(&dir);
    h.state_mut().import(vec![drawing]);
    let next = Session::open(&tuesday, &access(&dir)).expect("opens");
    h.state_mut().replace_session(next);
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(comps(&h), ["Tuesday"]);
    assert!(!h.state().is_dirty());
    let said = "One file was not imported: another project was opened first";
    assert_eq!(h.state().notice.as_deref(), Some(said));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_import_is_stopped_from_the_status_bar() {
    let dir = scratch("stopped");
    let (mut h, [_, tuesday], drawing) = two_projects(&dir);
    // As many letters as there may be take many seconds.
    let text = "a".repeat(mish_interop::svg::MAX_LETTERS);
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg"><text>{text}</text></svg>"#);
    std::fs::write(&drawing, svg).expect("written");
    h.state_mut().import(vec![drawing]);
    wait(&mut h, |a| a.jobs.is_reading());
    // The project that waits for it does not open then, without the files that were given.
    h.state_mut().leave(After::Open(tuesday));
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    let asked = Instant::now();
    wait(&mut h, |a| !a.jobs.busy());
    assert!(asked.elapsed() < Duration::from_secs(2));
    assert_eq!(comps(&h), ["Monday"]);
    assert!(!h.state().is_dirty());
    let said = h.state().notice.as_deref();
    assert_eq!(said, Some("The import was stopped"));
    assert!(h.query_by_label("Cancel").is_none());
    assert_eq!(h.state().dialog, Dialog::None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_question_about_files_is_answered_before_the_project_is_left() {
    let dir = scratch("asks");
    let (mut h, [_, tuesday], _) = two_projects(&dir);
    let plates = dir.join("plates");
    std::fs::create_dir(&plates).expect("folder");
    for n in 1..=3 {
        std::fs::write(plates.join(format!("p_{n:02}.png")), b"").expect("written");
    }
    h.state_mut().import(vec![plates]);
    wait(&mut h, |a| !a.jobs.busy());
    assert!(matches!(h.state().dialog, Dialog::Sequences(_)));
    h.state_mut().leave(After::Open(tuesday.clone()));
    h.run_steps(4);
    assert!(matches!(h.state().dialog, Dialog::Sequences(_)));
    assert_eq!(comps(&h), ["Monday"]);
    click(&mut h, "Cancel");
    wait(&mut h, |a| has_open(a, &tuesday));
    assert_eq!(comps(&h), ["Tuesday"]);

    // A window about something in a project goes with it: its number is another thing's now.
    let id = h.state().active_comp.expect("open");
    h.state_mut().comp_settings_dialog(id);
    h.run_steps(2);
    assert!(matches!(h.state().dialog, Dialog::Comp(_)));
    h.state_mut().replace_session(Session::untitled());
    h.run_steps(2);
    assert_eq!(h.state().dialog, Dialog::None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_earlier_version_comes_back_as_a_copy() {
    let dir = scratch("earlier");
    let file = dir.join("film.mish");
    let mut s = Session::untitled_in(access(&dir).store);
    add(&mut s, "Good");
    assert!(s.save_as_now(&file));
    std::thread::sleep(Duration::from_millis(5));
    add(&mut s, "Mistake");
    assert!(s.save_as_now(&file));
    let mut h = window(&dir, Some(s), None);
    click(&mut h, "File");
    click(&mut h, "Recover an Earlier Version…");
    h.get_by_label("Earlier Versions");
    let buttons: Vec<_> = h.get_all_by_label("Open a Copy").collect();
    assert_eq!(buttons.len(), 2);
    buttons[1].click();
    drop(buttons);
    wait(&mut h, |a| {
        !a.jobs.busy() && a.session.as_ref().is_some_and(|s| s.path.is_none())
    });
    assert_eq!(comps(&h), ["Good"]);
    let there = mish_project::load(&file).expect("loads");
    assert_eq!(there.items.len(), 2, "the project is as it was");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_waits_for_the_save_and_stays_if_it_fails() {
    let dir = scratch("waits");
    let file = dir.join("film.mish");
    let mut s = Session::untitled_in(access(&dir).store);
    add(&mut s, "Main");
    assert!(s.save_as_now(&file));
    add(&mut s, "More");
    let mut h = window(&dir, Some(s), None);
    // Saved from the question about unsaved changes.
    h.state_mut().leave(After::New);
    h.run_steps(3);
    // The title bar has a button of that name too; the question lies over it.
    let save = h.get_all_by_label("Save").last().expect("button");
    save.click();
    h.run_steps(4);
    wait(&mut h, |a| {
        a.session.as_ref().is_some_and(|s| s.path.is_none())
    });
    assert!(comps(&h).is_empty(), "a new project");
    assert_eq!(mish_project::load(&file).expect("loads").items.len(), 2);

    // A folder where the file should be: the save fails, and nothing is given up.
    h.state_mut().leave(After::Open(file.clone()));
    wait(&mut h, |a| !a.jobs.busy());
    let s = h.state_mut().session.as_mut().expect("session");
    add(s, "Unsaved");
    std::fs::remove_file(&file).expect("removed");
    std::fs::create_dir(&file).expect("folder");
    std::fs::write(file.join("x"), b"x").expect("written");
    assert!(h.state_mut().save());
    // Closing meanwhile waits too.
    h.state_mut().leave(After::Quit);
    wait(&mut h, |a| {
        !a.session.as_ref().is_some_and(Session::is_saving)
    });
    assert!(!h.state().allow_close && h.state().is_dirty());
    assert_eq!(comps(&h), ["Main", "More", "Unsaved"]);
    let _ = std::fs::remove_dir_all(dir);
}
