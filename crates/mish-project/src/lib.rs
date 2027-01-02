// SPDX-License-Identifier: GPL-3.0-only
//! The `.mish` project format.
//!
//! JSON with a stable field order and a schema number, so it diffs well in git.
//! Media paths are stored relative to the project file when they share a root with it.
//! Saving is atomic: the new file is written next to the old one, flushed to disk and
//! renamed over it, so a crash leaves either the old or the new project, never a mix.
//! A file that may not be written to is not replaced, and any other keeps its mode.
//! Between saves, every change is appended to a journal (see [`journal`]) and can be
//! replayed after a crash. Earlier versions and projects never saved are kept in the
//! program's own data folder (see [`store`]).
#![forbid(unsafe_code)]

pub mod collect;
pub mod journal;
pub mod paths;
pub mod preset;
pub mod relink;
pub mod store;

use mish_core::project::{Comp, CompSettings, Item, ItemKind};
use mish_core::{CmdError, Command, FrameRate, Id, Project, Time};
use serde::{Deserialize, Serialize};
use std::fs::Permissions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The newest schema this build can read and the one it writes.
///
/// History: 0 compositions only; 1 full model (phase 1); 2 blending modes, track mattes,
/// preserve transparency, motion blur; 3 footage fields, proxy switch and file info;
/// 4 guides; 5 masks, shapes and gradients; 6 operations on paths; 7 masks that
/// are soft by vertex; 8 fonts of the system, texts in a box; 9 effects on layers;
/// 10 expressions of properties; 11 a stroke along the letters of a text; 12 parts of a text
/// with values of their own; 13 the case and place of letters, features and axes of fonts.
/// 14 animators of texts; 15 texts on a path; 16 trackers of a layer; 17 values that name a
/// mask; 18 the switch that blends frames; 19 the one that makes them from the motion;
/// 20 keyframes that were found and not set by hand; 21 curves drawn by their vertices alone;
/// 22 the sound tracks of footage; 23 film in interlaced footage and the layer of an OpenEXR file.
/// Schemas 1 to 22 read as 23 with defaults.
pub const SCHEMA_VERSION: u32 = 23;

/// Projects are read and written up to this size, by the window and the command line alike: what
/// was saved can be opened again, and a file made to fill the memory is not read.
pub const MAX_PROJECT_BYTES: u64 = 4 << 30;

/// An import that would make a project larger than this is refused, see [`Room`]. It is well
/// below [`MAX_PROJECT_BYTES`], for the work with what came in makes a project grow, too.
pub const MAX_BYTES_AFTER_IMPORT: u64 = 1 << 30;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("cannot read project file: {0}")]
    Io(#[from] std::io::Error),
    #[error("project file is {0} bytes, the limit is {MAX_PROJECT_BYTES}")]
    TooLarge(u64),
    #[error("project file is not valid: {0}")]
    Parse(#[from] serde_json::Error),
    #[error(
        "project was saved by a newer MISH Effects (schema {found}, this build reads up to {SCHEMA_VERSION})"
    )]
    NewerSchema { found: u32 },
    #[error("project is not consistent: {0}")]
    Invalid(#[from] CmdError),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("cannot write project file: {0}")]
    Io(#[from] std::io::Error),
    #[error("cannot encode project: {0}")]
    Encode(#[from] serde_json::Error),
    #[error("the project file can only be read")]
    ReadOnly,
    #[error("the project is {0} bytes, and above {MAX_PROJECT_BYTES} it cannot be read again")]
    TooLarge(u64),
}

/// Why something is not imported.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("with it the project would be larger than {} GB", MAX_BYTES_AFTER_IMPORT >> 30)]
pub struct NoRoom;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV2 {
    schema: u32,
    project: Project,
}

/// Counts what is written to it.
struct Counted(u64);

impl Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// How long the file of a project is, whose media lie elsewhere. One that cannot be written has
/// no end.
fn size(project: &Project) -> u64 {
    let file = FileV2 {
        schema: SCHEMA_VERSION,
        project: project.clone(),
    };
    let mut size = Counted(0);
    match serde_json::to_writer_pretty(&mut size, &file) {
        Ok(()) => size.0 + 1,
        Err(_) => u64::MAX,
    }
}

/// How much may still be imported into a project, in bytes of its file.
#[derive(Debug)]
pub struct Room(pub u64);

impl Room {
    /// What `project` leaves. All of it is gone through: not for the thread of a window.
    pub fn beside(project: &Project) -> Room {
        Room(MAX_BYTES_AFTER_IMPORT.saturating_sub(size(project)))
    }

    /// Takes the room that `parts` need, which fit into a new project. If there is less, none
    /// is taken.
    pub fn take(&mut self, parts: &[Command]) -> Result<(), NoRoom> {
        let mut alone = Project::new();
        for c in parts {
            // What a project does not take is said when it is put into the real one.
            let _ = c.apply(&mut alone);
        }
        self.0 = self.0.checked_sub(size(&alone)).ok_or(NoRoom)?;
        Ok(())
    }
}

/// Encode a project. Media paths become relative to `base_dir` where possible.
pub fn to_bytes(project: &Project, base_dir: &Path) -> Result<Vec<u8>, SaveError> {
    let file = FileV2 {
        schema: SCHEMA_VERSION,
        project: paths::map_media(project, |p| paths::to_stored(p, base_dir)),
    };
    let mut out = serde_json::to_vec_pretty(&file)?;
    out.push(b'\n');
    if out.len() as u64 > MAX_PROJECT_BYTES {
        return Err(SaveError::TooLarge(out.len() as u64));
    }
    Ok(out)
}

/// Decode a project of any supported schema. Relative media paths resolve against `base_dir`.
pub fn from_bytes(bytes: &[u8], base_dir: &Path) -> Result<Project, LoadError> {
    // Read the schema number first, so a newer file gives a clear error
    // instead of an "unknown field" one.
    #[derive(Deserialize)]
    struct Header {
        schema: u32,
    }
    let header: Header = serde_json::from_slice(bytes)?;
    let project = match header.schema {
        0 => migrate_v0(serde_json::from_slice(bytes)?),
        // Schemas from 1 on differ only by fields that have defaults, and by what they lack.
        1..=SCHEMA_VERSION => serde_json::from_slice::<FileV2>(bytes)?.project,
        found => return Err(LoadError::NewerSchema { found }),
    };
    let project = paths::map_media(&project, |p| paths::from_stored(p, base_dir));
    mish_core::validate::project(&project)?;
    Ok(project)
}

/// Load a project file.
pub fn load(path: &Path) -> Result<Project, LoadError> {
    from_bytes(&read(path)?, &base_dir(path))
}

/// The bytes of a project file, unless there are too many.
pub fn read(path: &Path) -> Result<Vec<u8>, LoadError> {
    let len = std::fs::metadata(path)?.len();
    if len > MAX_PROJECT_BYTES {
        return Err(LoadError::TooLarge(len));
    }
    Ok(std::fs::read(path)?)
}

/// The directory relative media paths are stored against.
pub fn base_dir(project_file: &Path) -> PathBuf {
    let abs = std::path::absolute(project_file).unwrap_or_else(|_| project_file.to_path_buf());
    abs.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The temporary file a save writes before renaming it into place.
pub fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.saving"))
}

/// Save atomically. Returns the bytes written (the journal records their hash).
pub fn save(project: &Project, path: &Path) -> Result<Vec<u8>, SaveError> {
    let mode = mode_to_keep(path)?;
    let bytes = to_bytes(project, &base_dir(path))?;
    write_with_mode(path, &bytes, mode)?;
    Ok(bytes)
}

/// The mode of the project file at `path`, if there is one, for the file that takes its place.
/// A rename asks only for a folder that can be written to, so whether the file itself can be
/// is looked at here.
fn mode_to_keep(path: &Path) -> Result<Option<Permissions>, SaveError> {
    let mode = match std::fs::metadata(path) {
        Ok(m) if m.is_file() => m.permissions(),
        // There is none. What else may be wrong comes up when it is written.
        _ => return Ok(None),
    };
    // Files of others, and those that are locked in Finder, have a mode that says nothing.
    let refused = || {
        let open = std::fs::OpenOptions::new().write(true).open(path);
        open.is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
    };
    if mode.readonly() || (cfg!(unix) && refused()) {
        return Err(SaveError::ReadOnly);
    }
    Ok(Some(mode))
}

/// Write `bytes` to `path` so that readers see either the old or the new content.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_with_mode(path, bytes, None)
}

/// [`write_atomic`] for a file that has this mode from the start, or that of any new file.
fn write_with_mode(path: &Path, bytes: &[u8], mode: Option<Permissions>) -> std::io::Result<()> {
    let tmp = temp_path(path);
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        if let Some(mode) = mode {
            // Some disks know no modes. That is no reason to lose the work.
            let _ = f.set_permissions(mode);
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        rename_replacing(&tmp, path)?;
        sync_dir(path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Rename over an existing file. On Windows a virus scanner or the search indexer may hold
/// a file for a moment after it is written, and the rename fails with "access denied";
/// retry for up to about a second before giving up.
fn rename_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e)
                if cfg!(windows)
                    && e.kind() == std::io::ErrorKind::PermissionDenied
                    && attempt < 20 =>
            {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Make the rename durable (POSIX needs the directory flushed; Windows has no equivalent).
fn sync_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        std::fs::File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Schema 0 (phase 0): a list of compositions with a background.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV0 {
    #[allow(dead_code)]
    schema: u32,
    comps: Vec<CompV0>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompV0 {
    #[allow(dead_code)]
    id: String,
    name: String,
    width: u32,
    height: u32,
    frame_rate: FrameRate,
    duration_frames: u64,
    background: [f64; 3],
}

fn migrate_v0(v0: FileV0) -> Project {
    let mut p = Project::new();
    for c in v0.comps {
        let id = Id(p.next_id);
        p.next_id += 1;
        let frames = i64::try_from(c.duration_frames).unwrap_or(i64::MAX);
        let settings = CompSettings {
            width: c.width,
            height: c.height,
            pixel_aspect: [1, 1],
            frame_rate: c.frame_rate,
            duration: c.frame_rate.frame_to_time(frames),
            start_time: Time::ZERO,
            background: c.background,
            motion_blur: Default::default(),
        };
        p.items.insert(
            id,
            Item {
                name: c.name,
                parent: None,
                kind: ItemKind::Comp(Comp::new(settings)),
            },
        );
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(names: &[&str]) -> Vec<Command> {
        let first = Project::new().peek_id().0;
        let one = |(i, name): (usize, &&str)| Command::AddFolder {
            id: Id(first + i as u64),
            name: (*name).to_owned(),
            parent: None,
        };
        names.iter().enumerate().map(one).collect()
    }

    #[test]
    fn there_is_room_for_so_much_and_no_more() {
        let parts = folders(&["a", "b"]);
        let mut whole = Project::new();
        for c in &parts {
            c.apply(&mut whole).expect("a folder");
        }
        let size = MAX_BYTES_AFTER_IMPORT - Room::beside(&whole).0;
        let written = to_bytes(&whole, Path::new("/")).expect("written");
        assert_eq!(size, written.len() as u64);

        let mut room = Room(2 * size + 10);
        room.take(&parts).expect("once");
        room.take(&parts).expect("twice");
        assert_eq!(room.0, 10);
        assert_eq!(room.take(&parts), Err(NoRoom));
        assert_eq!(room.0, 10, "none is taken");
    }
}
