// SPDX-License-Identifier: GPL-3.0-only
//! Renders that are under way, noted on the disk with the project they were begun with: if the
//! program ends before they do, the next window has them in its queue.

use super::{File, Item, Preset, State};
use mish_core::{Id, Project};
use serde::{Deserialize, Serialize};
use std::fs::File as Open;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Note {
    version: u32,
    name: String,
    comp: u64,
    range: [i64; 2],
    allow_missing: bool,
    files: Vec<Written>,
    /// As in a project file.
    project: String,
}

#[derive(Serialize, Deserialize)]
struct Written {
    out: PathBuf,
    format: String,
    transparent: bool,
}

/// A note, locked as long as this lives. It stays when this is dropped.
#[derive(Debug)]
pub struct Kept {
    path: PathBuf,
    file: Open,
}

impl Kept {
    /// Note a render before it begins, in place of an older note about the same files.
    pub fn write(dir: &Path, item: &Item, project: &Project) -> io::Result<Kept> {
        std::fs::create_dir_all(dir)?;
        forget(dir, &item.files);
        let bytes = mish_project::to_bytes(project, dir).map_err(io::Error::other)?;
        let note = Note {
            version: VERSION,
            name: item.name.clone(),
            comp: item.comp.0,
            range: item.frames(Some(project)),
            allow_missing: item.allow_missing,
            files: (item.files.iter())
                .map(|f| Written {
                    out: f.out.clone(),
                    format: f.preset.name().to_owned(),
                    transparent: f.transparent,
                })
                .collect(),
            project: String::from_utf8(bytes).map_err(io::Error::other)?,
        };
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default().as_millis();
        let path = dir.join(format!("{now}-{}-{n}.json", std::process::id()));
        let mut file = Open::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)?;
        // Without locks another window may show it as well, and no more than that.
        let _ = file.try_lock();
        file.write_all(&serde_json::to_vec(&note)?)?;
        file.sync_all()?;
        Ok(Kept { path, file })
    }

    /// The render is over.
    pub fn remove(self) {
        drop(self.file);
        let _ = std::fs::remove_file(self.path);
    }

    fn open(path: PathBuf) -> Option<(Kept, Note)> {
        let mut file = Open::options().read(true).write(true).open(&path).ok()?;
        if let Err(std::fs::TryLockError::WouldBlock) = file.try_lock() {
            return None;
        }
        let mut text = String::new();
        file.read_to_string(&mut text).ok()?;
        let note: Note = serde_json::from_str(&text).ok()?;
        (note.version == VERSION).then_some((Kept { path, file }, note))
    }
}

/// The notes that no window has, oldest first.
fn all(dir: &Path) -> Vec<(Kept, Note)> {
    let found = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut paths: Vec<PathBuf> = found.map(|e| e.path()).collect();
    paths.retain(|p| p.extension().is_some_and(|e| e == "json"));
    paths.sort();
    paths.into_iter().filter_map(Kept::open).collect()
}

/// The renders that were cut off. They get their numbers from the queue.
pub fn left_behind(dir: &Path) -> Vec<(Kept, Item)> {
    let item = |n: Note| {
        let project = mish_project::from_bytes(n.project.as_bytes(), dir).ok()?;
        project.comp(Id(n.comp))?;
        let file = |w: Written| {
            Some(File {
                out: w.out,
                preset: Preset::named(&w.format)?,
                transparent: w.transparent,
            })
        };
        let files: Option<Vec<File>> = n.files.into_iter().map(file).collect();
        Some(Item {
            id: 0,
            comp: Id(n.comp),
            name: n.name,
            files: files.filter(|f| !f.is_empty())?,
            range: n.range,
            rate: None,
            state: State::CutOff,
            own: Some(Arc::new(project)),
            home: None,
            made: None,
            kept: true,
            allow_missing: n.allow_missing,
            begun: true,
        })
    };
    let one = |(k, n)| item(n).map(|i| (k, i));
    all(dir).into_iter().filter_map(one).collect()
}

/// Throw away the notes about a render to these files.
pub fn forget(dir: &Path, files: &[File]) {
    for (k, n) in all(dir) {
        let same = |w: &Written| files.iter().any(|f| f.out == w.out);
        if n.files.iter().any(same) {
            k.remove();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::scenario::Folder;

    #[test]
    fn a_render_that_is_noted_comes_back_once_nobody_is_at_it() {
        let dir = Folder::new("mish-renders");
        let s = crate::session::Session::untitled();
        let mut p = s.doc.project().clone();
        let settings = crate::app::queue_tests::settings();
        let add = mish_core::Command::AddComp {
            id: Id(7),
            name: "Main".into(),
            parent: None,
            settings,
        };
        let mut doc = mish_core::Doc::new(p);
        doc.apply(add).expect("applies");
        p = doc.project().clone();
        let mut item = Item::new(1, Id(7), "Main".into(), "/o/a.mp4".into(), [3, 9]);
        item.files.push(File::new("/o/b.exr".into()));
        item.files[1].transparent = true;
        let k = Kept::write(&dir, &item, &p).expect("written");
        assert!(left_behind(&dir).is_empty(), "it is being rendered");
        drop(k);
        let mut back = left_behind(&dir);
        assert_eq!(back.len(), 1);
        let (k, got) = back.remove(0);
        assert_eq!((got.comp, got.range), (Id(7), [3, 9]));
        assert_eq!(got.files, item.files);
        assert!(got.own.as_deref() == Some(&p));
        drop(k);
        // Another render to one of its files takes its place.
        item.files.remove(1);
        Kept::write(&dir, &item, &p).expect("written").remove();
        assert!(left_behind(&dir).is_empty());
        std::fs::write(dir.join("1.json"), "{broken").expect("written");
        assert!(left_behind(&dir).is_empty());
    }
}
