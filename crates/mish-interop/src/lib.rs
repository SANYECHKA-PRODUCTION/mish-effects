// SPDX-License-Identifier: GPL-3.0-only
//! Files of other programs as what a project here is made of.
//!
//! So far: SVG, PDF and Illustrator files as shape layers, and projects of After Effects that a
//! script has written there. See docs/ARCHITECTURE.md; what is read and how far is tracked in
//! docs/PARITY.md.
#![forbid(unsafe_code)]

pub mod mishx;
pub mod pdf;
pub mod svg;

/// Files that are read as drawings, by extension.
pub const KINDS: &[&str] = &["svg", "pdf", "ai"];

pub fn is_drawing(file: &std::path::Path) -> bool {
    let kind = file.extension().and_then(|x| x.to_str());
    kind.is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k)))
}

/// Read a drawing of any kind that is known here. What kind it is the file says itself: its
/// name may say something else.
pub fn read(data: &[u8], names: &svg::Names<'_>) -> Result<svg::Drawing, svg::Error> {
    if pdf::is_pdf(data) {
        pdf::read(data, names)
    } else if pdf::is_postscript(data) {
        Err(svg::Error::PostScript)
    } else {
        svg::read(data, names)
    }
}
