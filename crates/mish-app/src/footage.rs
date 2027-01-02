// SPDX-License-Identifier: GPL-3.0-only
//! How footage is read: the window with its frame rate, transparency, fields, pixel shape,
//! colour space, sound tracks, repeats and proxy, and what replacing its file changes.

use crate::dialogs::{Outcome, RATES, frame, section, title, trim_rate};
use crate::fields::{self, Format};
use crate::i18n::{tr, trf};
use crate::widgets;
use crate::widgets::Marks as _;
use egui::{Color32, RichText};
use mish_core::film::CYCLE;
use mish_core::project::{AlphaMode, FieldMode, Footage, FootageMeta, ItemKind, SoundTrack};
use mish_core::{Command, FrameRate, Id, Project};
use std::path::Path;

/// Pixel shapes offered: name key, width to height.
pub const SHAPES: [(&str, [u32; 2]); 8] = [
    ("footage-pixels-square", [1, 1]),
    ("footage-pixels-ntsc", [10, 11]),
    ("footage-pixels-ntsc-wide", [40, 33]),
    ("footage-pixels-pal", [12, 11]),
    ("footage-pixels-pal-wide", [16, 11]),
    ("footage-pixels-hdv", [4, 3]),
    ("footage-pixels-dvcpro", [3, 2]),
    ("footage-pixels-anamorphic", [2, 1]),
];

/// The most times footage can repeat.
const MAX_LOOPS: f64 = 9999.0;

/// The fields of the window. What is changed goes to all the items; the rest of each stays.
#[derive(Clone, Debug)]
pub struct Form {
    pub items: Vec<Id>,
    name: String,
    before: Footage,
    pub now: Footage,
    /// Colour spaces to choose from; none if the project does not manage colour.
    spaces: Vec<String>,
    /// The button that chooses a proxy file was pressed.
    pub choose_proxy: bool,
}

impl Form {
    /// For the footage among `items`; `main` is the one whose values are shown.
    pub fn new(p: &Project, items: &[Id], main: Id, spaces: Vec<String>) -> Option<Form> {
        let of = |id: &Id| match &p.items.get(id)?.kind {
            ItemKind::Footage(f) => Some(f),
            _ => None,
        };
        let items: Vec<Id> = items.iter().filter(|i| of(i).is_some()).copied().collect();
        let main = Some(main).filter(|m| items.contains(m));
        let main = main.or_else(|| items.first().copied())?;
        let f = of(&main)?;
        Some(Form {
            items,
            name: p.items.get(&main)?.name.clone(),
            before: f.clone(),
            now: f.clone(),
            spaces,
            choose_proxy: false,
        })
    }

    /// The file to ask for its sound tracks or layers: the project is older than the lists of them.
    pub fn unlisted(&self) -> Option<&str> {
        let m = self.now.meta.as_ref()?;
        let exr = mish_core::frames::is_exr(Path::new(&self.now.path));
        let unknown = m.has_audio && m.sounds.is_empty() || exr && m.layers.is_empty();
        unknown.then_some(self.now.path.as_str())
    }

    /// The sound tracks and the layers of a file that was asked.
    pub fn listed(&mut self, file: &str, sounds: Vec<SoundTrack>, layers: Vec<String>) {
        if self.unlisted() == Some(file)
            && let Some(m) = &mut self.now.meta
        {
            m.sounds = sounds;
            m.layers = layers;
        }
    }

    pub fn commands(&self, p: &Project) -> Vec<Command> {
        let changed = self.items.iter().filter_map(|id| {
            let ItemKind::Footage(old) = &p.items.get(id)?.kind else {
                return None;
            };
            let footage = change(old, &self.before, &self.now);
            (footage != *old).then_some(Command::SetFootage { id: *id, footage })
        });
        changed.collect()
    }
}

/// `f` with what differs between `before` and `now`.
fn change(f: &Footage, before: &Footage, now: &Footage) -> Footage {
    let mut f = f.clone();
    if now.frame_rate != before.frame_rate {
        // A sequence has no rate of its own to go back to.
        f.frame_rate = now
            .frame_rate
            .or(f.frame_rate.filter(|_| f.sequence.is_some()));
    }
    if now.alpha != before.alpha {
        f.alpha = now.alpha;
    }
    if now.fields != before.fields {
        f.fields = now.fields;
    }
    if now.pulldown != before.pulldown {
        f.pulldown = now.pulldown;
    }
    if now.layer != before.layer {
        let shown = now.meta.as_ref();
        if f.path == now.path
            && let (Some(m), Some(shown)) = (&mut f.meta, shown)
            && m.layers.is_empty()
        {
            m.layers.clone_from(&shown.layers);
        }
        // A file made otherwise does not have it.
        if now.layer.as_ref().is_none_or(|l| has_layer(&f, l)) {
            f.layer.clone_from(&now.layer);
        }
    }
    if now.pixel_aspect != before.pixel_aspect {
        f.pixel_aspect = now.pixel_aspect;
    }
    if now.color_space != before.color_space {
        f.color_space.clone_from(&now.color_space);
    }
    if now.loops != before.loops {
        f.loops = now.loops;
    }
    if now.sound_tracks != before.sound_tracks {
        let (own, shown) = (f.meta.as_ref(), now.meta.as_ref());
        let many = |m: Option<&FootageMeta>| m.map_or(0, |m| m.sounds.len());
        // A project of an older version does not know the tracks of its files: the window asked.
        let learnt = many(own) == 0 && f.path == now.path;
        if learnt && let (Some(m), Some(shown)) = (&mut f.meta, shown) {
            m.sounds.clone_from(&shown.sounds);
        }
        // Tracks of a file made otherwise are others.
        if many(f.meta.as_ref()) == many(shown) {
            f.sound_tracks.clone_from(&now.sound_tracks);
        }
    }
    if now.proxy != before.proxy {
        f.proxy.clone_from(&now.proxy);
    }
    if now.use_proxy != before.use_proxy || f.proxy.is_none() {
        f.use_proxy = now.use_proxy && f.proxy.is_some();
    }
    f
}

fn has_layer(f: &Footage, layer: &String) -> bool {
    f.meta.as_ref().is_some_and(|m| m.layers.contains(layer))
}

/// The name an item gets when its file is imported.
fn name_of(f: &Footage) -> String {
    let path = Path::new(&f.path);
    match f.sequence {
        Some(range) => mish_media::sequences::name(path, range),
        None => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

/// Let an item show another file. What was set by hand stays: how fast it plays, how often,
/// its fields and transparency, its layer if the new file has it, and its sound tracks if that has
/// as many. Pixel shape and colour are those of the new file, and so is film found in it, which
/// begins where the file does. A proxy of the old one goes. An item named after its file gets the
/// new name.
pub fn replace(p: &Project, item: Id, new: Footage) -> Vec<Command> {
    let Some(it) = p.items.get(&item) else {
        return Vec::new();
    };
    let ItemKind::Footage(old) = &it.kind else {
        return Vec::new();
    };
    let mut footage = Footage {
        alpha: old.alpha,
        fields: new.pulldown.map_or(old.fields, |_| new.fields),
        loops: old.loops,
        ..new
    };
    let layer = old.layer.clone();
    footage.layer = layer.filter(|l| has_layer(&footage, l));
    let many = |f: &Footage| f.meta.as_ref().map_or(0, |m| m.sounds.len());
    if many(&footage) == many(old) {
        footage.sound_tracks.clone_from(&old.sound_tracks);
    }
    // The rate of a sequence was asked for just now.
    if footage.sequence.is_none() && old.sequence.is_none() {
        footage.frame_rate = old.frame_rate;
    }
    let mut out = Vec::new();
    if it.name == name_of(old) {
        let name: String = name_of(&footage);
        let name = name.chars().filter(|c| !c.is_control()).collect();
        out.push(Command::RenameItem { id: item, name });
    }
    out.push(Command::SetFootage { id: item, footage });
    out
}

/// A typed frame rate: exact for the usual ones, thousandths otherwise.
fn rate_of(v: f64) -> Option<FrameRate> {
    let near = |r: &FrameRate| (r.as_f64() - v).abs() < 0.006;
    let usual = RATES.iter().map(|(r, _)| *r);
    // 23.98 and 29.97 are said for rates that are not quite that.
    if let Some(r) = usual.into_iter().find(near)
        && (v.fract() != 0.0 || r.den() == 1)
    {
        return Some(r);
    }
    let n = (v * 1000.0).round() as u32;
    let whole = n.is_multiple_of(1000);
    let (n, d) = if whole { (n / 1000, 1) } else { (n, 1000) };
    FrameRate::new(n, d).ok()
}

pub fn dialog(ctx: &egui::Context, f: &mut Form) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = crate::movable::Window::new(egui::Id::unique("footage_settings"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(460.0);
            let dim = widgets::palette(ui).text_dim;
            title(ui, tr("footage-title"));
            crate::dialogs::body(ui, |ui| {
                ui.add_space(4.0);
                let (what, path) = match f.items.len() {
                    0 | 1 => (f.name.clone(), f.now.path.clone()),
                    n => {
                        let n = [("n", (n as i64).into())];
                        (trf("footage-many", &n), tr("footage-many-hint").to_owned())
                    }
                };
                ui.add(egui::Label::new(what).truncate());
                let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
                ui.add(egui::Label::new(RichText::new(path).size(11.0).color(dim)).truncate());
                let m = f.now.meta.clone();
                let has_video = m.as_ref().is_none_or(|m| m.has_video);
                let still = m.as_ref().is_some_and(|m| m.still);
                if has_video && !still {
                    rate(ui, &mut f.now);
                }
                if !still {
                    section(ui, tr("footage-loops"));
                    let id = egui::Id::unique("footage_loops");
                    let format = Format::plain(0.1).range(1.0, MAX_LOOPS);
                    let label = tr("footage-loops");
                    let loops = f64::from(f.now.loops);
                    if let Some(c) = fields::number(ui, id, loops, format, 90.0, false, label) {
                        f.now.loops = c.value.round().clamp(1.0, MAX_LOOPS) as u32;
                    }
                }
                sound(ui, &mut f.now);
                if has_video {
                    picture(ui, &mut f.now, still);
                    if !f.spaces.is_empty() {
                        colour(ui, f);
                    }
                }
                if f.items.len() == 1 {
                    proxy(ui, f, dim);
                }
            });
            ui.add_space(16.0);
            crate::dialogs::last_row(ui, |ui| {
                let text = RichText::new(tr("button-ok")).color(Color32::BLACK);
                let ok = egui::Button::new(text)
                    .fill(widgets::palette(ui).main)
                    .min_size(egui::vec2(80.0, 26.0));
                if ui.add(ok).clicked() {
                    out = Outcome::Accept;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

fn rate(ui: &mut egui::Ui, f: &mut Footage) {
    section(ui, tr("comp-rate"));
    let own = f.own_rate().unwrap_or(FrameRate::FPS_30);
    ui.horizontal(|ui| {
        // Pictures have no rate of their own.
        if f.sequence.is_none() {
            let text = trf("footage-rate-file", &[("rate", trim_rate(own).into())]);
            if ui.choice(f.frame_rate.is_none(), text).clicked() {
                f.frame_rate = None;
            }
            let set = ui.choice(f.frame_rate.is_some(), tr("footage-rate-set"));
            if set.clicked() && f.frame_rate.is_none() {
                f.frame_rate = Some(own);
            }
        }
        let now = f.frame_rate.unwrap_or(own);
        let id = egui::Id::unique("footage_rate");
        let format = Format::plain(0.1).range(0.01, 1000.0);
        let value = (now.as_f64() * 1000.0).round() / 1000.0;
        let label = tr("comp-rate");
        if let Some(c) = fields::number(ui, id, value, format, 90.0, false, label)
            && let Some(r) = rate_of(c.value)
        {
            f.frame_rate = Some(r);
        }
    });
}

/// What a sound track is called: its number, and what the file says of it.
fn sound_name(n: usize, s: &SoundTrack) -> String {
    let mut all = vec![trf("footage-sound-track", &[("n", (n as i64 + 1).into())])];
    all.extend([&s.name, &s.language].map(Clone::clone));
    all.push(match s.channels {
        _ if !s.readable => tr("footage-sound-unreadable").to_owned(),
        0 => String::new(),
        1 => tr("footage-sound-mono").to_owned(),
        2 => tr("footage-sound-stereo").to_owned(),
        n => trf("footage-sound-channels", &[("n", i64::from(n).into())]),
    });
    all.retain(|t| !t.is_empty());
    all.join("  ·  ")
}

/// Which sound tracks are heard, where there is a choice.
fn sound(ui: &mut egui::Ui, f: &mut Footage) {
    let sounds = f.meta.as_ref().map(|m| m.sounds.clone());
    let sounds = sounds.filter(|s| s.len() > 1).unwrap_or_default();
    if sounds.is_empty() {
        return;
    }
    section(ui, tr("footage-sounds"));
    for (n, s) in sounds.iter().enumerate() {
        let mut on = f.hears(n);
        // One that cannot be read any more can still be taken away.
        let may = s.readable || on;
        if ui.check_if(may, &mut on, sound_name(n, s)).changed() {
            f.hear(n, on);
        }
    }
}

/// What is said after an import: where the file leaves a choice, and what was guessed of it.
pub fn worth_saying(f: &Footage) -> Vec<&'static str> {
    let many = f.meta.as_ref().is_some_and(|m| m.layers.len() > 1);
    // Files of OpenEXR are like that, and it is no news.
    let guessed = !mish_core::frames::is_exr(Path::new(&f.path));
    let multiplied = f.alpha == AlphaMode::Premultiplied && guessed;
    let all = [
        (heard(f).is_some(), "status-imported-sounds"),
        (f.film().is_some(), "status-imported-film"),
        (many, "status-imported-layers"),
        (multiplied, "status-imported-multiplied"),
    ];
    all.into_iter().filter(|a| a.0).map(|a| a.1).collect()
}

/// How many of several sound tracks are heard, for the footage in the list.
pub fn heard(f: &Footage) -> Option<String> {
    let all = f.meta.as_ref().map_or(0, |m| m.sounds.len());
    let n = (0..all).filter(|n| f.hears(*n)).count();
    let said = [("n", (n as i64).into()), ("all", (all as i64).into())];
    (all > 1).then(|| trf("footage-sounds-heard", &said))
}

/// Which layer of the file is shown, where there is a choice.
fn layers(ui: &mut egui::Ui, f: &mut Footage) {
    let all = f.meta.as_ref().map(|m| m.layers.clone());
    let all = all.unwrap_or_default();
    if all.len() < 2 && f.layer.is_none() {
        return;
    }
    section(ui, tr("footage-layer"));
    let none = tr("footage-layer-usual");
    let now = f.layer.clone();
    let combo = egui::ComboBox::from_id_salt("footage_layer")
        .width(340.0)
        .height(280.0)
        .selected_text(now.as_deref().unwrap_or(none))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut f.layer, None, none);
            for l in all {
                ui.selectable_value(&mut f.layer, Some(l.clone()), l);
            }
        });
    crate::focus::name(&combo.response, tr("footage-layer"));
}

/// Whether the fields are those of film, and which frame its cycle begins with.
fn film(ui: &mut egui::Ui, f: &mut Footage) {
    if f.fields == FieldMode::Off || !f.may_be_film() {
        return;
    }
    section(ui, tr("footage-film"));
    let named = |n: Option<u8>| match n {
        None => tr("footage-film-off").to_owned(),
        Some(n) => trf("footage-film-from", &[("n", (i64::from(n) + 1).into())]),
    };
    let combo = egui::ComboBox::from_id_salt("footage_film")
        .width(340.0)
        .selected_text(named(f.pulldown))
        .show_ui(ui, |ui| {
            for n in std::iter::once(None).chain((0..CYCLE).map(Some)) {
                ui.selectable_value(&mut f.pulldown, n, named(n));
            }
        });
    crate::focus::name(&combo.response, tr("footage-film"));
}

fn picture(ui: &mut egui::Ui, f: &mut Footage, still: bool) {
    layers(ui, f);
    section(ui, tr("footage-alpha"));
    ui.horizontal(|ui| {
        for (mode, key) in [
            (AlphaMode::Straight, "footage-alpha-straight"),
            (AlphaMode::Premultiplied, "footage-alpha-premultiplied"),
            (AlphaMode::Ignore, "footage-alpha-ignore"),
        ] {
            ui.choice_of(&mut f.alpha, mode, tr(key));
        }
    });
    if !still {
        section(ui, tr("footage-fields"));
        ui.horizontal(|ui| {
            for (mode, key) in [
                (FieldMode::Off, "footage-fields-off"),
                (FieldMode::UpperFirst, "footage-fields-upper"),
                (FieldMode::LowerFirst, "footage-fields-lower"),
            ] {
                ui.choice_of(&mut f.fields, mode, tr(key));
            }
        });
        film(ui, f);
    }
    section(ui, tr("footage-pixels"));
    pixels(ui, "footage_pixels", &mut f.pixel_aspect);
}

/// Choosing the shape of a pixel.
pub fn pixels(ui: &mut egui::Ui, id: &str, now: &mut [u32; 2]) {
    let named = |key: &str, [w, h]: [u32; 2]| format!("{}  {w}:{h}", tr(key));
    let known = SHAPES.iter().find(|(_, a)| a == now);
    let combo = egui::ComboBox::from_id_salt(id)
        .width(260.0)
        .height(280.0)
        .selected_text(named(known.map_or("size-custom", |(k, _)| k), *now))
        .show_ui(ui, |ui| {
            for (key, a) in SHAPES {
                ui.selectable_value(now, a, named(key, a));
            }
        });
    crate::focus::name(&combo.response, tr("footage-pixels"));
}

fn colour(ui: &mut egui::Ui, f: &mut Form) {
    section(ui, tr("footage-colour"));
    let none = tr("footage-colour-project");
    let now = f.now.color_space.clone();
    let combo = egui::ComboBox::from_id_salt("footage_colour")
        .width(340.0)
        .selected_text(now.as_deref().unwrap_or(none))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut f.now.color_space, None, none);
            for s in &f.spaces {
                ui.selectable_value(&mut f.now.color_space, Some(s.clone()), s);
            }
        });
    crate::focus::name(&combo.response, tr("footage-colour"));
}

fn proxy(ui: &mut egui::Ui, f: &mut Form, dim: Color32) {
    section(ui, tr("footage-proxy"));
    let file = f.now.proxy.clone();
    let name = file.as_deref().map(Path::new).and_then(Path::file_name);
    let name = name.map(|n| n.to_string_lossy().into_owned());
    let hint = tr("footage-proxy-none").to_owned();
    crate::widgets::label(ui, &name.unwrap_or(hint), 13.0, dim);
    ui.horizontal(|ui| {
        let has = file.is_some();
        ui.check_if(has, &mut f.now.use_proxy, tr("action-use-proxy"));
        f.choose_proxy = ui.button(tr("footage-proxy-choose")).clicked();
        let remove = egui::Button::new(tr("footage-proxy-remove"));
        if ui.add_enabled(has, remove).clicked() {
            f.now.proxy = None;
            f.now.use_proxy = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_rates_are_the_exact_ones() {
        assert_eq!(rate_of(23.976), Some(FrameRate::FPS_23_976));
        assert_eq!(rate_of(23.98), Some(FrameRate::FPS_23_976));
        assert_eq!(rate_of(29.97), Some(FrameRate::FPS_29_97));
        assert_eq!(rate_of(24.0), Some(FrameRate::FPS_24));
        assert_eq!(rate_of(12.0), FrameRate::new(12, 1).ok());
        assert_eq!(rate_of(12.5), FrameRate::new(12_500, 1000).ok());
        assert_eq!(rate_of(0.0), None);
    }

    #[test]
    fn only_what_was_changed_goes_to_the_others() {
        let before = Footage::file("a.mov");
        let mut now = before.clone();
        now.frame_rate = Some(FrameRate::FPS_24);
        let mut other = Footage::file("b.mov");
        other.loops = 3;
        other.alpha = AlphaMode::Ignore;
        let want = Footage {
            frame_rate: Some(FrameRate::FPS_24),
            ..other.clone()
        };
        assert_eq!(change(&other, &before, &now), want);
        // Back to the rate of the file: a sequence keeps the one it has.
        let mut frames = Footage::file("s_01.png");
        frames.sequence = Some([1, 5]);
        frames.frame_rate = Some(FrameRate::FPS_25);
        assert_eq!(change(&frames, &now, &before), frames);
    }

    fn recording(file: &str, tracks: usize) -> Footage {
        let mut f = Footage::file(file);
        let track = |n| SoundTrack {
            name: String::new(),
            language: String::new(),
            channels: 2,
            main: n == 0,
            readable: true,
        };
        f.meta = Some(FootageMeta {
            width: 64,
            height: 36,
            frames: 50,
            frame_rate: FrameRate::FPS_25,
            duration: mish_core::Time::from_seconds(2),
            has_video: true,
            has_audio: true,
            still: false,
            sounds: (0..tracks).map(track).collect(),
            layers: Vec::new(),
        });
        f
    }

    #[test]
    fn chosen_sound_tracks_go_to_files_that_have_as_many() {
        let before = recording("a.mkv", 3);
        let mut now = before.clone();
        now.hear(2, true);
        assert_eq!(now.sound_tracks, Some(vec![0, 2]));
        let (three, two) = (recording("b.mkv", 3), recording("c.mkv", 2));
        let heard = |f: &Footage| change(f, &before, &now).sound_tracks;
        assert_eq!(heard(&three), Some(vec![0, 2]));
        assert_eq!(heard(&two), None);
        // The main one alone is no choice, and none at all is one.
        now.hear(2, false);
        assert_eq!(now.sound_tracks, None);
        now.hear(0, false);
        assert_eq!(now.sound_tracks, Some(Vec::new()));
    }

    #[test]
    fn a_project_of_before_learns_the_tracks_with_the_choice() {
        let old = recording("a.mkv", 0);
        let mut p = Project::new();
        let id = p.peek_id();
        let mut doc = mish_core::Doc::new(p);
        doc.apply(Command::AddFootage {
            id,
            name: "a.mkv".into(),
            parent: None,
            footage: old.clone(),
        })
        .expect("added");
        p = doc.project().clone();
        let mut form = Form::new(&p, &[id], id, Vec::new()).expect("form");
        assert_eq!(form.unlisted(), Some("a.mkv"));
        let sounds = recording("a.mkv", 2).meta.expect("meta").sounds;
        form.listed("other.mkv", sounds.clone(), Vec::new());
        assert!(form.unlisted().is_some());
        form.listed("a.mkv", sounds.clone(), Vec::new());
        assert!(form.commands(&p).is_empty(), "nothing was chosen");
        form.now.hear(1, true);
        let [Command::SetFootage { footage, .. }] = &form.commands(&p)[..] else {
            panic!("one change");
        };
        assert_eq!(footage.sound_tracks, Some(vec![0, 1]));
        assert_eq!(footage.meta.as_ref().expect("meta").sounds, sounds);
    }
}
