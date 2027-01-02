// SPDX-License-Identifier: GPL-3.0-only
//! Drawings among what is imported, SVG and PDF files: reading one, and the list of what shapes cannot hold.

use crate::dialogs::{self, Outcome};
use crate::i18n::{tr, trf};
use crate::{why::why, widgets};
use egui::{Color32, RichText};
use mish_core::Project;
use mish_core::project::MAX_COMP_SIDE;
use mish_interop::Stop;
use mish_interop::svg::{self, Drawing, LeftOut, Names, What};
pub use mish_interop::{KINDS, is_drawing};
use mish_project::Room;
use std::io::Read;
use std::path::Path;

/// Names for what has none in a file, in the language of the window.
pub fn names() -> Names<'static> {
    Names {
        layer: "",
        group: tr("shape-group"),
        shape: tr("drawing-shape"),
        path: tr("shape-path"),
        fill: tr("shape-fill"),
        stroke: tr("shape-stroke"),
        clip: tr("drawing-clip"),
        text: tr("layer-text"),
        picture: tr("drawing-picture"),
        mask: tr("mask-name"),
        pattern: tr("drawing-pattern"),
        shadow: tr("effect-drop_shadow"),
        parts: tr("drawing-parts"),
    }
}

/// Read a drawing, unless it is stopped. Gives the name of its composition as well: that of the
/// file.
pub fn read(file: &Path, names: Names<'static>, stop: &Stop) -> Result<(String, Drawing), String> {
    let name = file
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut data = Vec::new();
    // One byte more than is read says that there are too many.
    std::fs::File::open(file)
        .and_then(|f| f.take(svg::MAX_BYTES as u64 + 1).read_to_end(&mut data))
        .map_err(|e| why(&e))?;
    let drawing = mish_interop::read_until(data, &name, names, stop).map_err(|e| why(&e))?;
    Ok((name, drawing))
}

/// Takes the room that a drawing needs in a project, or says that there is too little.
pub fn fit(d: &Drawing, room: &mut Room) -> Result<(), String> {
    let none = vec![None; d.pictures.len()];
    let like = dialogs::default_comp();
    let parts = d.commands(Project::new().peek_id(), "", None, &like, &none);
    room.take(&parts).map_err(|e| why(&e))
}

/// Why a file is not read, in the language of the window.
pub fn refusal(e: &svg::Error) -> String {
    let limit = |key: &str, n: usize| trf(key, &[("n", (n as i64).into())]);
    match e {
        svg::Error::TooLarge => limit("why-drawing-large", svg::MAX_BYTES >> 20),
        svg::Error::Packed => tr("why-drawing-packed").to_owned(),
        svg::Error::NotSvg(e) => trf("why-drawing-damaged", &[("why", e.as_str().into())]),
        svg::Error::NoSize => tr("why-drawing-no-size").to_owned(),
        svg::Error::TooWide => limit("why-drawing-wide", MAX_COMP_SIDE as usize),
        svg::Error::TooManyShapes => limit("why-drawing-shapes", svg::MAX_SHAPES),
        svg::Error::Empty => tr("why-drawing-empty").to_owned(),
        svg::Error::NotPdf(e) => trf("why-drawing-pdf", &[("why", e.as_str().into())]),
        svg::Error::Locked => tr("why-drawing-locked").to_owned(),
        svg::Error::PostScript => tr("why-drawing-postscript").to_owned(),
        svg::Error::TooLong => tr("why-drawing-slow").to_owned(),
        svg::Error::TooManyLetters => limit("why-drawing-letters", svg::MAX_LETTERS),
        svg::Error::TooMuchStyle => tr("why-drawing-style").to_owned(),
        svg::Error::Stopped => tr("status-import-stopped").to_owned(),
    }
}

/// What did not come over, by the names of the files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missed(pub Vec<(String, Vec<LeftOut>)>);

fn said(what: What) -> &'static str {
    tr(match what {
        What::Text => "drawing-left-text",
        What::Font => "drawing-left-font",
        What::Picture => "drawing-left-picture",
        What::Pattern => "drawing-left-pattern",
        What::Mask => "drawing-left-mask",
        What::Filter => "drawing-left-filter",
        What::Light => "drawing-left-light",
        What::GroupOpacity => "drawing-left-group-opacity",
        What::GroupBlend => "drawing-left-group-blend",
        What::Isolation => "drawing-left-isolation",
        What::FocalPoint => "drawing-left-focal-point",
        What::Spread => "drawing-left-spread",
        What::StretchedLine => "drawing-left-stretched-line",
        What::Dashes => "drawing-left-dashes",
        What::Clip => "drawing-left-clip",
        What::Pages => "drawing-left-pages",
        What::Shading => "drawing-left-shading",
        What::Knockout => "drawing-left-knockout",
    })
}

/// The list of what did not come over, file by file.
pub fn missed(ctx: &egui::Context, m: &Missed) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = crate::movable::Window::new(egui::Id::unique("drawing-missed"))
        .frame(dialogs::frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(480.0);
            let dim = widgets::palette(ui).text_dim;
            dialogs::title(ui, tr("drawing-missed-title"));
            ui.add_space(4.0);
            ui.label(RichText::new(tr("drawing-missed-body")).color(dim));
            ui.add_space(8.0);
            let most = (ui.ctx().content_rect().height() - 260.0).clamp(80.0, 360.0);
            dialogs::scrolled(ui).max_height(most).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (file, list) in &m.0 {
                    ui.add(egui::Label::new(RichText::new(file).strong()).truncate());
                    for l in list {
                        let times = [("n", (l.times as i64).into())];
                        let mut more = trf("drawing-missed-times", &times);
                        if !l.at.is_empty() {
                            let at = [("name", l.at.as_str().into())];
                            more = format!("{more} {}", trf("drawing-missed-at", &at));
                        }
                        ui.label(said(l.what));
                        ui.add(egui::Label::new(RichText::new(more).color(dim)).truncate());
                        ui.add_space(4.0);
                    }
                    ui.add_space(6.0);
                }
            });
            ui.add_space(12.0);
            dialogs::last_row(ui, |ui| {
                let text = RichText::new(tr("button-ok")).color(Color32::BLACK);
                let ok = egui::Button::new(text).fill(widgets::palette(ui).main);
                if ui.add(ok).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::effect::Effect;
    use std::collections::BTreeSet;

    /// The import cannot see the effects it names: here both are known.
    #[test]
    fn a_drawing_has_effects_as_they_are() {
        let file = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
            <filter id="s" x="-1" y="-1" width="3" height="3"><feDropShadow dx="3" dy="4" stdDeviation="2"/></filter>
            <filter id="g" color-interpolation-filters="sRGB"><feColorMatrix type="saturate" values="0.3"/></filter>
            <filter id="b" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="6 2"/></filter>
            <filter id="f" x="-1" y="-1" width="3" height="3"><feFlood flood-color="#f00"/><feComposite in2="SourceAlpha" operator="in"/><feOffset dx="5"/></filter>
            <pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><circle cy="5" r="3"/></pattern>
            <g filter="url(#s)"><rect width="20" height="20"/></g>
            <rect x="30" width="20" height="20" fill="red" filter="url(#g)"/>
            <rect x="60" width="20" height="20" filter="url(#b)"/>
            <rect x="90" width="20" height="20" filter="url(#f)"/>
            <rect x="120" width="50" height="50" fill="url(#p)"/>
        </svg>"##;
        let d = svg::read(file, &Names::default()).expect("reads");
        assert!(d.left_out.is_empty(), "{:?}", d.left_out);
        let mut seen = BTreeSet::new();
        let sheets = d.sheets.iter().flat_map(|s| &s.layers);
        for l in d.layers.iter().chain(sheets) {
            for e in &l.effects {
                let known = mish_effects::find(&e.kind).expect("an effect of the program");
                seen.insert(known.id);
                for p in known.params {
                    let own = l.props.get(&Effect::prop(e.id, p.id));
                    let own = own.unwrap_or_else(|| panic!("{} has no {}", known.id, p.id));
                    assert_eq!(own.value.kind(), p.value_kind(), "{} {}", known.id, p.id);
                }
                let prefix = format!("effects.{}.", e.id.0);
                let all = l.props.walk();
                let own = all
                    .iter()
                    .filter(|(path, _)| path.join(".").starts_with(&prefix));
                assert_eq!(
                    own.count(),
                    known.params.len(),
                    "{}: nothing more",
                    known.id
                );
            }
        }
        let want = [
            "channel_mixer",
            "drop_shadow",
            "fill",
            "gaussian_blur",
            "motion_tile",
        ];
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), want);
    }

    /// A file says itself what it is, and why it is not read is said in words.
    #[test]
    fn a_page_is_read_by_what_is_in_it() {
        let dir = std::env::temp_dir().join(format!("mish-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let page = include_bytes!("../../mish-interop/tests/pdf/hand/turned.pdf");
        let file = dir.join("Logo.AI");
        std::fs::write(&file, page).expect("writes");
        assert!(is_drawing(&file));
        let now = || read(&file, names(), &Stop::default());
        let (name, d) = now().expect("reads");
        assert_eq!((name.as_str(), d.size), ("Logo", [160.0, 200.0]));
        assert_eq!(d.left_out.len(), 1);
        assert_eq!(said(d.left_out[0].what), tr("drawing-left-pages"));
        std::fs::write(&file, b"%!PS-Adobe-3.0").expect("writes");
        let why = now().expect_err("no page in it");
        assert_eq!(why, tr("why-drawing-postscript"));
        // Small, and more than can be read in a moment.
        let svg =
            |inside: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{inside}</svg>"#);
        let text = svg(&format!("<text>{}</text>", "a".repeat(1_000_000)));
        std::fs::write(&file, text).expect("writes");
        let most = [("n", (svg::MAX_LETTERS as i64).into())];
        assert_eq!(now(), Err(trf("why-drawing-letters", &most)));
        let rules = ".a{fill:red}".repeat(200_000);
        std::fs::write(&file, svg(&format!("<style>{rules}</style>"))).expect("writes");
        assert_eq!(now(), Err(tr("why-drawing-style").to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What would make the project too large to be opened again is refused before it comes in.
    #[test]
    fn a_drawing_has_to_fit_into_the_project() {
        let d = mish_interop::read(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">
            <rect width="5" height="5"/></svg>"#,
            &names(),
        )
        .expect("reads");
        let mut room = Room::beside(&Project::new());
        assert_eq!(fit(&d, &mut room), Ok(()));
        let why = trf("why-drawing-no-room", &[("n", 1.into())]);
        assert_eq!(fit(&d, &mut Room(1000)), Err(why));
    }
}
