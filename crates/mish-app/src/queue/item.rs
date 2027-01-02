// SPDX-License-Identifier: GPL-3.0-only
//! A render in the queue and the files it makes.

use super::preset::free;
use super::{FILES, Preset, State, Template};
use mish_core::{FrameRate, Id, Project};
use mish_export::Unfit;
use std::path::PathBuf;
use std::sync::Arc;

/// A file of a render.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub out: PathBuf,
    pub preset: Preset,
    /// Without the background of the composition. Only for formats with alpha.
    pub transparent: bool,
}

impl File {
    /// In the format its name suggests.
    pub fn new(out: PathBuf) -> File {
        let preset = Preset::for_path(&out);
        File {
            out,
            preset,
            transparent: preset.0.usually_transparent(),
        }
    }

    pub fn set_preset(&mut self, preset: Preset) {
        self.preset = preset;
        self.transparent = preset.0.usually_transparent();
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: u64,
    pub comp: Id,
    pub name: String,
    /// What is made of every frame. There is one at least.
    pub files: Vec<File>,
    /// Frames `[from, to)` of the composition as it was when it was added: see [`Item::frames`].
    pub range: [i64; 2],
    /// How fast the composition was then. None if the frames count as they are.
    pub rate: Option<FrameRate>,
    pub state: State,
    /// The project it belongs to, if that is not the open one: it was begun in an earlier window,
    /// or another project was opened since.
    pub(super) own: Option<Arc<Project>>,
    /// The file of that project, if it has one: opened again, it is the open one once more.
    pub(super) home: Option<PathBuf>,
    /// The frames that were asked for when it was started last.
    pub(super) made: Option<[i64; 2]>,
    /// It was begun in an earlier window and cut off there.
    pub(super) kept: bool,
    /// Layers whose footage is not there come out empty.
    pub(super) allow_missing: bool,
    /// It may have left something on the disk.
    pub(super) begun: bool,
}

impl Item {
    pub(super) fn new(id: u64, comp: Id, name: String, out: PathBuf, range: [i64; 2]) -> Item {
        Item {
            id,
            comp,
            name,
            files: vec![File::new(out)],
            range,
            rate: None,
            state: State::Queued,
            own: None,
            home: None,
            made: None,
            kept: false,
            allow_missing: false,
            begun: false,
        }
    }

    pub(super) fn project<'a>(&'a self, open: Option<&'a Project>) -> Option<&'a Project> {
        self.own.as_deref().or(open)
    }

    /// The frames `[from, to)` that it makes: the same piece of time as when it was added, as far
    /// as the composition has it now. None are left if `to` is not after `from`.
    pub fn frames(&self, open: Option<&Project>) -> [i64; 2] {
        let Some(c) = self.project(open).and_then(|p| p.comp(self.comp)) else {
            return self.range;
        };
        let now = c.settings.frame_rate;
        let [mut from, mut to] = self.range;
        if let Some(then) = self.rate.filter(|then| *then != now) {
            from = now.time_to_frame(then.frame_to_time(from));
            // A frame that it ends in belongs to it.
            let end = then.frame_to_time(to);
            to = now.time_to_frame(end);
            to += i64::from(now.frame_to_time(to) < end);
        }
        [from, to.min(c.settings.duration_frames())]
    }

    /// The frames to be named beside it: those it makes, or made if it was started already.
    pub fn named(&self, open: Option<&Project>) -> [i64; 2] {
        let now = match self.made {
            Some(made) if !self.state.waits() => made,
            _ => self.frames(open),
        };
        // Of a composition that is too short now it says which ones it was to be.
        if now[0] < now[1] { now } else { self.range }
    }

    /// Why it cannot be rendered as it is set, if so.
    pub fn unfit(&self, open: Option<&Project>) -> Option<Unfit> {
        let c = self.project(open)?.comp(self.comp)?;
        let [from, to] = self.frames(open);
        if to <= from {
            return Some(Unfit::NoFrames);
        }
        self.files.iter().find_map(|f| f.preset.0.unfit(c))
    }

    /// Put another file beside the ones it has: the same picture in a format of its own.
    pub fn add_file(&mut self) {
        if let Some(last) = self.files.last().filter(|_| self.files.len() < FILES) {
            let mut f = last.clone();
            f.out = free(&self.unnumbered(self.files.len() - 1), &self.files);
            self.files.push(f);
        }
    }

    /// Give a file another format, and the name that goes with it.
    pub fn set_preset(&mut self, n: usize, preset: Preset) {
        let Some(mut f) = self.files.get(n).cloned() else {
            return;
        };
        f.set_preset(preset);
        let at = self.unnumbered(n).with_extension(preset.extension());
        self.files[n].out = PathBuf::new();
        f.out = free(&at, &self.files);
        self.files[n] = f;
    }

    /// The path of a file without the number that kept it apart from the first.
    fn unnumbered(&self, n: usize) -> PathBuf {
        let (first, own) = (&self.files[0].out, &self.files[n].out);
        let stem = |p: &PathBuf| p.file_stem().map(|s| s.to_string_lossy().into_owned());
        let (a, b) = (
            stem(first).unwrap_or_default(),
            stem(own).unwrap_or_default(),
        );
        let more = b.strip_prefix(&a).and_then(|m| m.strip_prefix(' '));
        let number = more.is_some_and(|m| m.parse::<u32>().is_ok());
        if number && first.parent() == own.parent() {
            first.with_extension(own.extension().unwrap_or_default())
        } else {
            own.clone()
        }
    }

    pub fn apply(&mut self, t: &Template) {
        if let Some(first) = self.files.first() {
            let files = t.files(&first.out);
            if !files.is_empty() {
                self.files = files;
            }
        }
    }

    /// Render it once more, as the project is now.
    pub fn again(&mut self) {
        let over = matches!(
            self.state,
            State::Failed(_) | State::Stopped | State::Done(_)
        );
        if over {
            self.state = if self.kept {
                State::CutOff
            } else {
                State::Queued
            };
        }
    }

    /// The names of its files, for a line of text.
    pub(super) fn outs(&self) -> String {
        let name = |f: &File| {
            let name = f.out.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let all: Vec<String> = self.files.iter().map(name).collect();
        all.join(", ")
    }
}

/// Where a file goes, as the export is told.
pub(super) fn path_of(f: &File) -> PathBuf {
    if f.preset.0.is_sequence() {
        numbered(&f.out)
    } else {
        f.out.clone()
    }
}

/// An image sequence's file pattern: `name_#####.ext`.
fn numbered(out: &std::path::Path) -> PathBuf {
    if mish_export::number_at(out).is_some() {
        return out.to_path_buf();
    }
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = out
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.with_file_name(format!("{stem}_#####.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_get_their_number_into_the_name() {
        let png = File::new("/o/f.png".into());
        assert_eq!(path_of(&png), PathBuf::from("/o/f_#####.png"));
        let inside = File::new("/a#b/f.png".into());
        assert_eq!(path_of(&inside), PathBuf::from("/a#b/f_#####.png"));
        let film = File::new("/o/f.mp4".into());
        assert_eq!(path_of(&film), film.out);
    }

    #[test]
    fn files_of_a_render_have_names_of_their_own() {
        let mut i = Item::new(1, Id(1), "Main".into(), "/o/Main.mp4".into(), [0, 10]);
        i.add_file();
        i.set_preset(1, Preset::PRORES_422_HQ);
        i.add_file();
        i.set_preset(2, Preset::H264);
        let names = |i: &Item| {
            let name = |f: &File| f.out.file_name().expect("a name").to_os_string();
            i.files.iter().map(name).collect::<Vec<_>>()
        };
        assert_eq!(names(&i), ["Main.mp4", "Main.mov", "Main 2.mp4"]);
        // Its own name is not in its way.
        i.set_preset(0, Preset::named("hevc").expect("known"));
        assert_eq!(names(&i)[0], "Main.mp4");
        for _ in 0..2 * FILES {
            i.add_file();
        }
        assert_eq!(i.files.len(), FILES);
    }
}
