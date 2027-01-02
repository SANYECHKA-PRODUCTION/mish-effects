// SPDX-License-Identifier: GPL-3.0-only
//! Files of other programs as what a project here is made of.
//!
//! So far: SVG, PDF and Illustrator files as shape layers. See docs/ARCHITECTURE.md; what is
//! read and how far is tracked in docs/PARITY.md.
#![forbid(unsafe_code)]

pub mod pdf;
pub mod svg;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// Files that are read as drawings, by extension.
pub const KINDS: &[&str] = &["svg", "pdf", "ai"];

pub fn is_drawing(file: &std::path::Path) -> bool {
    let kind = file.extension().and_then(|x| x.to_str());
    kind.is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k)))
}

/// Says to those who read a file that nobody waits for it any more. Its copies are one.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn ask(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Read a drawing of any kind that is known here. What kind it is the file says itself: its
/// name may say something else.
pub fn read(data: &[u8], names: &svg::Names<'_>) -> Result<svg::Drawing, svg::Error> {
    read_here(data, names, &Stop::default())
}

fn read_here(data: &[u8], names: &svg::Names<'_>, stop: &Stop) -> Result<svg::Drawing, svg::Error> {
    if pdf::is_pdf(data) {
        pdf::read_until(data, names, stop)
    } else if pdf::is_postscript(data) {
        Err(svg::Error::PostScript)
    } else {
        svg::read_with(data, names, &[], stop)
    }
}

/// How often it is looked whether a drawing is still wanted.
const LOOK: Duration = Duration::from_millis(50);
/// Groups, clips and masks lie in each other, and each takes some of the stack.
const STACK: usize = 64 << 20;

/// [`read`] on a thread of its own, with an answer as soon as `stop` is asked for. The libraries
/// do not look up from their work, so the thread may go on for a while by itself; nothing comes
/// of it then. `layer` is the name of the drawing, in place of the one in `names`.
pub fn read_until(
    data: Vec<u8>,
    layer: &str,
    names: svg::Names<'static>,
    stop: &Stop,
) -> Result<svg::Drawing, svg::Error> {
    let (send, receive) = mpsc::channel();
    let (layer, asked) = (layer.to_owned(), stop.clone());
    std::thread::Builder::new()
        .name("drawing".to_owned())
        .stack_size(STACK)
        .spawn(move || {
            let names = svg::Names {
                layer: &layer,
                ..names
            };
            // Nobody listens any more if it was stopped.
            let _ = send.send(read_here(&data, &names, &asked));
        })
        .map_err(|e| svg::Error::NotSvg(e.to_string()))?;
    loop {
        match receive.recv_timeout(LOOK) {
            Ok(read) => return read,
            Err(RecvTimeoutError::Timeout) if stop.is_asked() => return Err(svg::Error::Stopped),
            Err(RecvTimeoutError::Timeout) => {}
            // A fault of a library ended the thread, and not the program.
            Err(RecvTimeoutError::Disconnected) => {
                return Err(svg::Error::NotSvg("its content is broken".to_owned()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn reading(file: &str, stop: &Stop) -> Result<svg::Drawing, svg::Error> {
        let data = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="90" height="90">{file}</svg>"#
        );
        read_until(data.into_bytes(), "a file", svg::Names::default(), stop)
    }

    #[test]
    fn a_drawing_is_the_same_from_a_thread_of_its_own() {
        let figure = r#"<rect width="5" height="5"/>"#;
        let there = reading(figure, &Stop::default()).expect("reads");
        assert_eq!(there.layers[0].name, "a file");
        assert_eq!(reading("", &Stop::default()), Err(svg::Error::Empty));
    }

    #[test]
    fn nobody_has_to_wait_for_a_drawing_to_its_end() {
        // As many letters as there may be, in one text: that takes usvg many seconds.
        let long = format!("<text>{}</text>", "a".repeat(svg::MAX_LETTERS));
        let stop = Stop::default();
        let other = stop.clone();
        let asks = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            other.ask();
            Instant::now()
        });
        let read = reading(&long, &stop);
        let waited = asks.join().expect("asked").elapsed();
        assert_eq!(read, Err(svg::Error::Stopped));
        assert!(waited < Duration::from_secs(1), "{waited:?}");
    }
}
