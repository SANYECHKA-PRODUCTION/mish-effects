// SPDX-License-Identifier: GPL-3.0-only
//! Native file dialogs, and the work that follows them on a background thread: opening a
//! project and reading media files for import. The interface keeps drawing while files
//! are read; results come back through [`Jobs::poll`].

use crate::drawings;
use crate::i18n::tr;
use crate::project_settings::Guess;
use crate::session::{Access, OpenError, Session};
use crate::why::why;
use mish_core::frames::{frame_number, is_picture, sequence_frame_path};
use mish_core::history::Gesture;
use mish_core::project::{Footage, SoundTrack};
use mish_core::{FrameRate, Id, Project};
use mish_interop::Stop;
use mish_interop::svg::Drawing;
use mish_media::client::{MediaClient, OpenOptions};
use mish_media::sequences::{self, Found};
use mish_project::Room;
use mish_project::collect::CollectReport;
use mish_project::relink;
use mish_project::store::Store;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Weak};

/// File types that become footage, by extension.
pub const MEDIA: &[&str] = &[
    "mp4", "mov", "m4v", "mkv", "webm", "mxf", "avi", "ts", "m2ts", "mts", "mpg", "mpeg", "png",
    "apng", "jpg", "jpeg", "tif", "tiff", "dpx", "exr", "webp", "bmp", "gif", "wav", "aif", "aiff",
    "mp3", "m4a", "aac", "flac", "opus", "ogg",
];

pub fn pick_project() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-open-title"))
        .add_filter(tr("dialog-filter-project"), &["mish"])
        .pick_file()
}

/// Where to save; `title` names a project that has no file yet.
pub fn pick_save(current: Option<&Path>, title: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new()
        .set_title(tr("dialog-save-title"))
        .add_filter(tr("dialog-filter-project"), &["mish"]);
    match current {
        Some(p) => {
            if let Some(dir) = p.parent() {
                d = d.set_directory(dir);
            }
            if let Some(name) = p.file_name() {
                d = d.set_file_name(name.to_string_lossy());
            }
        }
        None => d = d.set_file_name(format!("{title}.mish")),
    }
    d.save_file().map(|p| {
        if p.extension().is_some() {
            p
        } else {
            p.with_extension("mish")
        }
    })
}

/// Where to write a render: a movie, image sequence or sound file.
pub fn pick_export(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-export-title"))
        .add_filter("MP4", &["mp4"])
        .add_filter("QuickTime", &["mov"])
        .add_filter("WebM", &["webm"])
        .add_filter("GIF", &["gif"])
        .add_filter("APNG", &["apng"])
        .add_filter("WebP", &["webp"])
        .add_filter("PNG", &["png"])
        .add_filter("OpenEXR", &["exr"])
        .add_filter("WAV", &["wav"])
        .set_file_name(format!("{name}.mp4"))
        .save_file()
}

pub fn pick_media() -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-import-title"))
        .add_filter(
            tr("dialog-filter-media"),
            &[MEDIA, drawings::KINDS].concat(),
        )
        .add_filter(tr("dialog-filter-all"), &["*"])
        .pick_files()
        .unwrap_or_default()
}

/// A picture for the background of the window.
#[cfg(not(test))]
pub fn pick_picture() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("settings-picture"))
        .add_filter(tr("dialog-filter-picture"), &["png", "jpg", "jpeg", "webp"])
        .pick_file()
}

#[cfg(test)]
pub fn pick_picture() -> Option<PathBuf> {
    CHOSEN.take()
}

/// A file with a colour table to use in place of `old`, looked for where that one is.
#[cfg(not(test))]
pub fn pick_table(old: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new()
        .set_title(tr("dialog-table-title"))
        .add_filter(tr("dialog-filter-table"), &mish_color::TABLES);
    // System dialogs do not take the long form of Windows paths.
    let old = Path::new(old.strip_prefix(r"\\?\").unwrap_or(old));
    if let Some(dir) = old.parent().filter(|d| d.is_dir()) {
        d = d.set_directory(dir);
    }
    d.pick_file()
}

#[cfg(test)]
thread_local! {
    /// What the user chooses in a test, where no dialog can be answered.
    pub static CHOSEN: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn pick_table(_: &str) -> Option<PathBuf> {
    CHOSEN.take()
}

pub fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(tr(title)).pick_folder()
}

/// A file to show in place of `old`, looked for where that one is.
pub fn pick_replacement(old: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new()
        .set_title(tr("dialog-replace-title"))
        .add_filter(tr("dialog-filter-media"), MEDIA)
        .add_filter(tr("dialog-filter-all"), &["*"]);
    // System dialogs do not take the long form of Windows paths.
    let old = Path::new(old.strip_prefix(r"\\?\").unwrap_or(old));
    if let Some(dir) = old.parent().filter(|d| d.is_dir()) {
        d = d.set_directory(dir);
    }
    d.pick_file()
}

/// The proxy of footage: for a sequence of pictures the file that has the number of its
/// first frame, whichever frame was chosen.
pub fn first_frame(file: &Path, f: &Footage) -> String {
    let number = Path::new(&f.path);
    let number = frame_number(number).and_then(|(_, n, _)| n.parse().ok());
    let first = number
        .filter(|_| f.sequence.is_some() && is_picture(file))
        .and_then(|n| sequence_frame_path(file, n))
        .filter(|p| p.exists());
    let file = first.as_deref().unwrap_or(file);
    file.to_string_lossy().into_owned()
}

pub fn pick_folders() -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-import-folder-title"))
        .pick_folders()
        .unwrap_or_default()
}

/// Something found to import.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The folder it goes into, an index into [`Plan::folders`].
    pub folder: Option<usize>,
    pub found: Found,
    /// The pictures to import if a sequence is not wanted as one.
    pub alone: Vec<PathBuf>,
}

/// What there is to import: files and the folders they were in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The item that shows the one file from now on; none to add items.
    pub replace: Option<Id>,
    /// The folder of the project that everything goes into.
    pub into: Option<Id>,
    /// Names of the folders, each with the one it is in, which comes before it.
    pub folders: Vec<(String, Option<usize>)>,
    pub entries: Vec<Entry>,
    /// Folders that could not be read.
    pub failed: Vec<(PathBuf, String)>,
}

/// How deep folders in folders are followed.
const MAX_DEPTH: usize = 32;

impl Plan {
    /// Look through what the user chose. Files are taken as they are; of folders, the files
    /// that can be imported.
    pub fn look(paths: Vec<PathBuf>, into: Option<Id>) -> Plan {
        let mut plan = Plan {
            into,
            ..Plan::default()
        };
        let (dirs, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| p.is_dir());
        match files.as_slice() {
            // One frame stands for its sequence.
            [one] => plan.entries.push(Entry {
                folder: None,
                found: sequences::around(one).unwrap_or_else(|| Found::File(one.clone())),
                alone: files,
            }),
            _ => plan.add(None, &files),
        }
        for d in dirs {
            plan.add_folder(&d, None, 0);
        }
        plan.drop_empty();
        plan
    }

    fn add(&mut self, folder: Option<usize>, files: &[PathBuf]) {
        for found in sequences::group(files) {
            let alone = match &found {
                Found::File(_) => Vec::new(),
                Found::Sequence { first, range } => (range[0]..=range[1])
                    .filter_map(|n| sequence_frame_path(first, n))
                    .collect(),
            };
            self.entries.push(Entry {
                folder,
                found,
                alone,
            });
        }
    }

    fn add_folder(&mut self, dir: &Path, parent: Option<usize>, depth: usize) {
        let list = match std::fs::read_dir(dir) {
            Ok(l) => l,
            Err(e) => {
                self.failed.push((dir.to_owned(), why(&e)));
                return;
            }
        };
        let (mut files, mut dirs) = (Vec::new(), Vec::new());
        for e in list.flatten() {
            let path = e.path();
            // Links to folders are not followed: they can lead back here.
            let link = e.file_type().is_ok_and(|t| t.is_symlink());
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            } else if !path.is_dir() {
                let known = |x: &str| MEDIA.iter().any(|m| x.eq_ignore_ascii_case(m));
                let kind = path.extension().and_then(|x| x.to_str());
                if kind.is_some_and(known) || drawings::is_drawing(&path) {
                    files.push(path);
                }
            } else if !link && depth < MAX_DEPTH {
                dirs.push(path);
            }
        }
        files.sort();
        dirs.sort();
        // A whole disk has no name.
        let name = dir.file_name().unwrap_or(dir.as_os_str());
        self.folders
            .push((name.to_string_lossy().into_owned(), parent));
        let me = Some(self.folders.len() - 1);
        self.add(me, &files);
        for d in dirs {
            self.add_folder(&d, me, depth + 1);
        }
    }

    /// Folders with nothing to import in them are left out.
    fn drop_empty(&mut self) {
        let used = used_folders(&self.folders, self.entries.iter().map(|e| e.folder));
        let mut to = vec![None; self.folders.len()];
        let mut kept = Vec::new();
        for (i, (name, parent)) in std::mem::take(&mut self.folders).into_iter().enumerate() {
            if used[i] {
                to[i] = Some(kept.len());
                kept.push((name, parent.and_then(|p: usize| to[p])));
            }
        }
        self.folders = kept;
        for e in &mut self.entries {
            e.folder = e.folder.and_then(|f| to[f]);
        }
    }

    /// The sequences found: the file of the first frame, and the numbers.
    pub fn sequences(&self) -> impl Iterator<Item = (&Path, [u32; 2])> {
        self.entries.iter().filter_map(|e| match &e.found {
            Found::Sequence { first, range } => Some((first.as_path(), *range)),
            Found::File(_) => None,
        })
    }

    /// Import the pictures of all sequences one by one.
    pub fn separate(&mut self) {
        let entries = std::mem::take(&mut self.entries);
        self.entries = entries
            .into_iter()
            .flat_map(|e| match e.found {
                Found::File(_) => vec![e],
                Found::Sequence { .. } => e
                    .alone
                    .into_iter()
                    .map(|f| Entry {
                        folder: e.folder,
                        found: Found::File(f),
                        alone: Vec::new(),
                    })
                    .collect(),
            })
            .collect();
    }
}

/// Which folders have something in them, themselves or further down.
pub fn used_folders(
    folders: &[(String, Option<usize>)],
    of: impl Iterator<Item = Option<usize>>,
) -> Vec<bool> {
    let mut used = vec![false; folders.len()];
    for f in of {
        let mut up = f;
        while let Some(i) = up {
            used[i] = true;
            up = folders[i].1;
        }
    }
    used
}

/// What a file is once it is read.
pub enum Content {
    Footage(Footage),
    /// A composition with shape layers.
    /// With what became of its pictures, in their order.
    Drawing(Drawing, Vec<Option<Footage>>),
}

/// A file read for import: its name in the project and what it is, or why it could not be
/// read.
pub struct Imported {
    pub folder: Option<usize>,
    pub path: PathBuf,
    pub result: Result<(String, Content), String>,
}

/// Everything read for one import.
pub struct Batch {
    pub replace: Option<Id>,
    pub into: Option<Id>,
    pub folders: Vec<(String, Option<usize>)>,
    pub files: Vec<Imported>,
}

pub enum Done {
    Opened(PathBuf, Result<Box<Session>, OpenError>),
    /// Projects never saved that a killed program left behind.
    LeftBehind(Vec<Session>),
    /// What there is to import.
    Found(Plan),
    Imported(Batch),
    /// Files that were missing, where they are now, and how many were missing.
    Relinked(Vec<relink::Found>, usize),
    Collected(Result<CollectReport, NotCollected>),
    Baked(Box<Baked>),
    Told(Told),
    /// A file, its sound tracks and its layers.
    Parts(String, Vec<SoundTrack>, Vec<String>),
    /// So many files were to be imported into a project that is not in the window any more.
    TooLate(usize),
    /// The import of so many files was stopped, and nothing of it comes in.
    Stopped(usize),
    /// A fault of the program, or of a library that reads files, ended the work.
    Crashed,
}

impl Done {
    /// What is left to say of work whose project is gone.
    fn too_late(self) -> Option<Done> {
        let files = match self {
            Done::Found(plan) => plan.entries.len() + plan.failed.len(),
            Done::Imported(batch) => batch.files.len(),
            Done::Stopped(files) => files,
            _ => 0,
        };
        (files > 0).then_some(Done::TooLate(files))
    }
}

/// What files say of their colour where a project had to guess.
pub struct Told {
    /// The change that guessed.
    pub gesture: Gesture,
    pub spaces: Vec<(Guess, String)>,
}

/// Keyframes in the place of expressions, or why there are none.
pub struct Baked {
    /// The project they were worked out from.
    pub project: mish_core::Project,
    pub made: Result<Vec<mish_core::Command>, Vec<String>>,
}

/// Why a project was not collected.
pub enum NotCollected {
    Stopped,
    Failed(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub done: u64,
    pub all: u64,
}

/// Files being copied, seen from the window.
#[derive(Debug, Default)]
pub struct Copying {
    done: AtomicU64,
    all: AtomicU64,
    stop: AtomicBool,
}

impl Copying {
    pub fn now(&self) -> Progress {
        Progress {
            done: self.done.load(Ordering::Relaxed),
            all: self.all.load(Ordering::Relaxed),
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Background work started from the interface.
pub struct Jobs {
    tx: Sender<Ended>,
    rx: Receiver<Ended>,
    ctx: egui::Context,
    running: usize,
    /// Counts the projects that were in the window; the last one is there now.
    project: u64,
    /// How much of what runs is for that one.
    here: usize,
    copying: Option<Arc<Copying>>,
    /// What stops each import, for as long as it goes on.
    reading: Vec<Weak<Stop>>,
}

/// Work that ended, and the project it was for, if it was for one.
struct Ended {
    project: Option<u64>,
    done: Done,
}

impl Jobs {
    pub fn new(ctx: egui::Context) -> Jobs {
        let (tx, rx) = mpsc::channel();
        Jobs {
            tx,
            rx,
            ctx,
            running: 0,
            project: 0,
            here: 0,
            copying: None,
            reading: Vec::new(),
        }
    }

    pub fn busy(&self) -> bool {
        self.running > 0
    }

    /// Something is under way that will change the project in the window.
    pub fn busy_here(&self) -> bool {
        self.here > 0
    }

    /// Another project is in the window. What was started for the one before is not for it,
    /// though it may well have items with the same numbers.
    pub fn change_project(&mut self) {
        self.project += 1;
        self.here = 0;
        self.stop_reading();
    }

    /// Start work that is for the window, whichever project it has in the end.
    fn spawn(&mut self, work: impl FnOnce() -> Done + Send + 'static) {
        self.start(None, work);
    }

    /// Start work for the project in the window. No other one is given what comes of it.
    pub fn spawn_here(&mut self, work: impl FnOnce() -> Done + Send + 'static) {
        self.start(Some(self.project), work);
    }

    fn start(&mut self, project: Option<u64>, work: impl FnOnce() -> Done + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let started = std::thread::Builder::new()
            .name("mish-files".into())
            .spawn(move || {
                // Somebody waits for the end of it, whatever that is.
                let done = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Done::Crashed);
                let _ = tx.send(Ended { project, done });
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.running += 1;
            self.here += usize::from(project.is_some());
        }
    }

    /// Open a copy of a project that has no file: of `source`, which is `original` or an
    /// earlier version of it.
    pub fn open_copy(
        &mut self,
        source: PathBuf,
        original: PathBuf,
        name: String,
        store: Option<Store>,
    ) {
        self.spawn(move || {
            let r = Session::copy(&source, &original, name, store).map(Box::new);
            Done::Opened(source, r)
        });
    }

    /// Look for projects that were never saved.
    pub fn look_for_unsaved(&mut self, store: Store) {
        self.spawn(move || {
            let places = store.left_behind().into_iter();
            Done::LeftBehind(
                places
                    .filter_map(|p| Session::left_behind(p, store.clone()))
                    .collect(),
            )
        });
    }

    /// Open a project; `saved` leaves out changes a journal has that were not saved.
    pub fn open(&mut self, path: PathBuf, saved: bool, access: Access) {
        self.spawn(move || {
            let open = if saved {
                Session::open_saved
            } else {
                Session::open
            };
            let r = open(&path, &access).map(Box::new);
            Done::Opened(path, r)
        });
    }

    /// Look for files to import in what the user chose, to go into a folder of the project.
    pub fn look(&mut self, paths: Vec<PathBuf>, into: Option<Id>) {
        self.spawn_here(move || Done::Found(Plan::look(paths, into)));
    }

    /// Look at a file that an item is to show from now on.
    pub fn look_to_replace(&mut self, file: PathBuf, item: Id) {
        self.spawn_here(move || {
            let mut plan = Plan::look(vec![file], None);
            plan.replace = Some(item);
            Done::Found(plan)
        });
    }

    /// Look for the missing files of a project under a folder.
    pub fn relink(&mut self, project: Project, folder: PathBuf) {
        self.spawn_here(move || {
            let lost = relink::missing(&project).len();
            Done::Relinked(relink::search(&project, &[folder]), lost)
        });
    }

    /// Copy a project with its files into a new folder in `parent`.
    pub fn collect(&mut self, project: Project, name: String, parent: PathBuf) {
        let copying = Arc::new(Copying::default());
        self.copying = Some(copying.clone());
        self.spawn(move || {
            let mut on = |done, all| {
                copying.done.store(done, Ordering::Relaxed);
                copying.all.store(all, Ordering::Relaxed);
                !copying.stop.load(Ordering::Relaxed)
            };
            let r = mish_project::collect::collect_new(&project, &name, &parent, &mut on);
            Done::Collected(r.map_err(|e| {
                if copying.stop.load(Ordering::Relaxed) {
                    NotCollected::Stopped
                } else {
                    NotCollected::Failed(why(&e))
                }
            }))
        });
    }

    /// The copying that goes on now.
    pub fn collecting(&self) -> Option<&Copying> {
        self.copying.as_deref()
    }

    /// Read media files for import into `project`. `rate` is how fast sequences play.
    pub fn import(&mut self, plan: Plan, project: Project, rate: FrameRate) {
        let names = drawings::names();
        // Files' colour tags are used if the project manages colour.
        let managed = project.settings.working_space.is_some();
        let stop = Arc::new(Stop::default());
        self.reading.retain(|r| r.strong_count() > 0);
        self.reading.push(Arc::downgrade(&stop));
        self.spawn_here(move || {
            // Drawings are read here, without the helper that reads the others.
            let mut client = None;
            let mut room = None;
            let mut files: Vec<Imported> = Vec::new();
            let all = plan.entries.len() + plan.failed.len();
            for e in plan.entries {
                if stop.is_asked() {
                    break;
                }
                let (path, sequence) = match e.found {
                    Found::File(f) => (f, None),
                    Found::Sequence { first, range } => (first, Some((range, rate))),
                };
                let result = if !drawings::is_drawing(&path) {
                    match client.get_or_insert_with(|| MediaClient::new().map_err(|e| why(&e))) {
                        Ok(c) => read(c, &path, sequence, managed, true)
                            .map(|(name, f)| (name, Content::Footage(f))),
                        Err(why) => Err(why.clone()),
                    }
                } else if plan.replace.is_some() {
                    Err(tr("drawing-not-footage").to_owned())
                } else {
                    let room = room.get_or_insert_with(|| Room::beside(&project));
                    drawings::read(&path, names, &stop).and_then(|(name, mut d)| {
                        drawings::fit(&d, room)?;
                        let pictures = pictures(&mut client, &path, &mut d, managed);
                        Ok((name, Content::Drawing(d, pictures)))
                    })
                };
                files.push(Imported {
                    folder: e.folder,
                    path,
                    result,
                });
            }
            // All of it or nothing: half an import would have to be looked through.
            if stop.is_asked() {
                return Done::Stopped(all);
            }
            files.extend(plan.failed.into_iter().map(|(path, why)| Imported {
                folder: None,
                path,
                result: Err(why),
            }));
            Done::Imported(Batch {
                replace: plan.replace,
                into: plan.into,
                folders: plan.folders,
                files,
            })
        });
    }

    /// Files are being read for an import.
    pub fn is_reading(&self) -> bool {
        self.reading.iter().any(|r| r.strong_count() > 0)
    }

    /// Nothing is to come of the imports that go on.
    pub fn stop_reading(&mut self) {
        for r in self.reading.drain(..).filter_map(|r| r.upgrade()) {
            r.ask();
        }
    }

    /// Ask a file for its sound tracks and layers. One that does not open says nothing.
    pub fn ask_for_parts(&mut self, file: String) {
        self.spawn_here(move || {
            let read = MediaClient::new()
                .map_err(|e| why(&e))
                .and_then(|mut c| read(&mut c, Path::new(&file), None, false, false));
            let meta = read.ok().and_then(|(_, f)| f.meta);
            let (sounds, layers) = meta.map(|m| (m.sounds, m.layers)).unwrap_or_default();
            Done::Parts(file, sounds, layers)
        });
    }

    /// Ask files for their colour space. One that does not open says nothing.
    pub fn ask_for_spaces(&mut self, guesses: Vec<Guess>, gesture: Gesture) {
        self.spawn_here(move || {
            let mut spaces = Vec::new();
            if let Ok(mut client) = MediaClient::new() {
                for g in guesses {
                    // The rate does not matter here.
                    let sequence = g.sequence.map(|r| (r, FrameRate::FPS_25));
                    let read = read(&mut client, Path::new(&g.file), sequence, true, false);
                    if let Some(space) = read.ok().and_then(|(_, f)| f.color_space) {
                        spaces.push((g, space));
                    }
                }
            }
            Done::Told(Told { gesture, spaces })
        });
    }

    /// The next finished work, the oldest first. One at a time, for it may be a project that
    /// takes the place of the one which the rest was for.
    pub fn poll(&mut self) -> Option<Done> {
        loop {
            let Ended { project, done } = self.rx.try_recv().ok()?;
            self.running = self.running.saturating_sub(1);
            if self.running == 0 || matches!(done, Done::Collected(_)) {
                self.copying = None;
            }
            if project.is_none() {
                return Some(done);
            }
            if project == Some(self.project) {
                self.here = self.here.saturating_sub(1);
                return Some(done);
            }
            if let Some(said) = done.too_late() {
                return Some(said);
            }
        }
    }
}

/// `look`: what the file does not say is guessed from its pictures, which takes a moment.
fn read(
    client: &mut MediaClient,
    path: &Path,
    sequence: Option<([u32; 2], FrameRate)>,
    managed: bool,
    look: bool,
) -> Result<(String, Footage), String> {
    let abs = std::fs::canonicalize(path).map_err(|e| why(&e))?;
    let range = sequence.map(|(r, _)| r);
    let (h, info) = client
        .open(
            &abs,
            OpenOptions {
                sequence: range,
                hardware: false,
            },
        )
        .map_err(|e| why(&e))?;
    let file = abs.to_string_lossy();
    let mut footage = mish_media::source::footage_for(&file, range, &info, managed);
    if look {
        mish_media::look::interpret(client, h, &info, &mut footage);
    }
    client.close(h);
    if let Some((range, rate)) = sequence {
        // Pictures have no rate of their own.
        footage.frame_rate = Some(rate);
        if let Some(m) = &mut footage.meta {
            m.frame_rate = rate;
            m.duration = rate.frame_to_time(m.frames as i64);
        }
        return Ok((sequences::name(&abs, range), footage));
    }
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((name, footage))
}

/// The pictures inside a drawing as footage: they are written beside its file and read from
/// there. One that cannot be is none, and the drawing says so.
fn pictures(
    client: &mut Option<Result<MediaClient, String>>,
    file: &Path,
    d: &mut Drawing,
    managed: bool,
) -> Vec<Option<Footage>> {
    let saved = d.save_pictures(file);
    let mut out = Vec::with_capacity(saved.len());
    for (i, path) in saved.into_iter().enumerate() {
        let read = path.map_err(|e| why(&e)).and_then(|path| {
            let client = client.get_or_insert_with(|| MediaClient::new().map_err(|e| why(&e)));
            let client = client.as_mut().map_err(|e| e.clone())?;
            // Nothing to guess: pictures of these formats are never premultiplied.
            read(client, &path, None, managed, false)
        });
        if read.is_err() {
            let name = d.pictures[i].name.clone();
            d.lost_picture(&name);
        }
        out.push(read.ok().map(|(_, f)| f));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_found_for_one_project_is_not_given_to_another() {
        let mut jobs = Jobs::new(egui::Context::default());
        let all = |jobs: &mut Jobs| {
            let mut all = Vec::new();
            while jobs.busy() {
                all.extend(jobs.poll());
                std::thread::yield_now();
            }
            all
        };
        let read = || {
            Done::Imported(Batch {
                replace: Some(Id(1)),
                into: None,
                folders: Vec::new(),
                files: vec![Imported {
                    folder: None,
                    path: "a.png".into(),
                    result: Err(String::new()),
                }],
            })
        };
        jobs.spawn_here(read);
        assert!(jobs.busy_here());
        assert!(matches!(all(&mut jobs)[..], [Done::Imported(_)]));
        assert!(!jobs.busy_here());

        // What has no files to lose is not worth a word.
        jobs.spawn_here(read);
        jobs.spawn_here(|| Done::Relinked(Vec::new(), 1));
        jobs.change_project();
        assert!(jobs.busy() && !jobs.busy_here());
        assert!(matches!(all(&mut jobs)[..], [Done::TooLate(1)]));
        // An import is stopped when its project goes.
        jobs.spawn_here(|| Done::Stopped(2));
        jobs.change_project();
        assert!(matches!(all(&mut jobs)[..], [Done::TooLate(2)]));
        // A project that is opened is for the window.
        jobs.spawn(|| Done::LeftBehind(Vec::new()));
        jobs.change_project();
        assert!(matches!(all(&mut jobs)[..], [Done::LeftBehind(_)]));
    }

    #[test]
    fn work_that_crashes_has_an_end_too() {
        let mut jobs = Jobs::new(egui::Context::default());
        jobs.spawn_here(|| panic!("a fault in a library"));
        let start = std::time::Instant::now();
        let end = loop {
            if let Some(end) = jobs.poll() {
                break end;
            }
            assert!(start.elapsed().as_secs() < 20, "nothing comes");
            std::thread::yield_now();
        };
        assert!(matches!(end, Done::Crashed));
        assert!(!jobs.busy() && !jobs.busy_here());
    }

    #[test]
    fn a_folder_is_looked_through_with_the_folders_in_it() {
        let dir = std::env::temp_dir().join(format!("mish-look-{}", std::process::id()));
        for d in ["shots/plates", "shots/notes", "shots/empty"] {
            std::fs::create_dir_all(dir.join(d)).expect("dir");
        }
        let files = [
            "shots/b.mov",
            "shots/.hidden.mov",
            "shots/plates/p_01.png",
            "shots/plates/p_02.png",
            "shots/plates/p_03.png",
            "shots/notes/read me.txt",
        ];
        for f in files {
            std::fs::write(dir.join(f), b"").expect("write");
        }
        let mut plan = Plan::look(vec![dir.join("shots")], None);
        let one = Plan::look(vec![dir.join("shots/plates/p_02.png")], None);
        let gone = Plan::look(vec![dir.join("shots/notes")], None);
        std::fs::remove_dir_all(&dir).expect("remove");
        let folders = [("shots".to_owned(), None), ("plates".to_owned(), Some(0))];
        assert_eq!(plan.folders, folders, "without the empty ones");
        assert_eq!(plan.entries.len(), 2);
        assert_eq!(plan.entries[0].folder, Some(0));
        assert_eq!(plan.entries[1].folder, Some(1));
        assert_eq!(
            plan.sequences().map(|(_, r)| r).collect::<Vec<_>>(),
            [[1, 3]]
        );
        plan.separate();
        assert_eq!(plan.entries.len(), 4);
        assert!(plan.entries[1..].iter().all(|e| e.folder == Some(1)));
        // One frame stands for the sequence, and for itself if that is not wanted.
        assert_eq!(one.sequences().next().map(|(_, r)| r), Some([1, 3]));
        let mut one = one;
        one.separate();
        let alone = Found::File(dir.join("shots/plates/p_02.png"));
        assert_eq!(
            one.entries.iter().map(|e| &e.found).collect::<Vec<_>>(),
            [&alone]
        );
        assert!(gone.entries.is_empty() && gone.folders.is_empty());
    }
}
