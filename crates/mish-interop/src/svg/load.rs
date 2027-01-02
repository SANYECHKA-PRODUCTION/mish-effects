// SPDX-License-Identifier: GPL-3.0-only
//! What a file gives `usvg` to do, counted before it gets the file. Some small ones keep it
//! busy for minutes and fill gigabytes, and nothing stops it once it has begun.

use super::{Error, MAX_XML_DEPTH};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use usvg::roxmltree::{Document, Node, NodeId};

/// A drawing with more letters than this is not read. Each is made into an outline, also where
/// the text stays a text, and its place is looked for from the start of the text.
pub const MAX_LETTERS: usize = 40_000;
/// For whatever ends in a style sheet, a rule or a value, the lines from its start are counted.
/// This is how many bytes may be gone through for that.
const MAX_STYLE: u64 = 20_000_000_000;
/// Each rule is held against each element.
const MAX_MATCHES: u64 = 1_000_000_000;
/// With more elements than this usvg gives up by itself.
const MAX_ELEMENTS: u64 = 1_000_000;

const XLINK: &str = "http://www.w3.org/1999/xlink";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// What may still be read for one drawing, and for those that are pictures inside it.
pub(super) struct Room(Mutex<Load>);

impl Default for Room {
    fn default() -> Self {
        Room(Mutex::new(Load {
            letters: MAX_LETTERS as u64,
            style: MAX_STYLE,
            matches: MAX_MATCHES,
        }))
    }
}

impl Room {
    /// Takes the room that a file needs, or says what there is too much of.
    // NOTE: letters in markers and patterns are counted once, not as often as they are drawn,
    // and a selector of many steps can take longer than one look at each element. Such a file
    // keeps its thread busy; whoever waits for it can stop waiting.
    pub fn take(&self, file: &Document<'_>) -> Result<(), Error> {
        let load = Load::of(file);
        let mut left = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let letters = left.letters.checked_sub(load.letters);
        left.letters = letters.ok_or(Error::TooManyLetters)?;
        let style = left.style.checked_sub(load.style);
        left.style = style.ok_or(Error::TooMuchStyle)?;
        let matches = left.matches.checked_sub(load.matches);
        left.matches = matches.ok_or(Error::TooMuchStyle)?;
        Ok(())
    }
}

#[derive(Debug)]
struct Load {
    letters: u64,
    style: u64,
    matches: u64,
}

impl Load {
    fn of(file: &Document<'_>) -> Load {
        let mut uses = Uses::default();
        let (mut rules, mut style) = (0u64, 0u64);
        for n in file.descendants().filter(Node::is_element) {
            if let Some(id) = n.attribute("id") {
                uses.ids.entry(id).or_insert(n);
            }
            uses.spaces |= n.attribute((XML, "space")) == Some("preserve");
            if n.has_tag_name("style") {
                let text: String = n.children().filter_map(|c| c.text()).collect();
                rules += count_rules(&text);
                style = style.saturating_add(passes(&text));
            } else if let Some(own) = n.attribute("style") {
                style = style.saturating_add(passes(own));
            }
        }
        let [letters, elements] = uses.within(file.root(), false, 0);
        Load {
            letters,
            style,
            matches: rules.saturating_mul(elements.min(MAX_ELEMENTS)),
        }
    }
}

/// How many bytes are gone through to read a sheet: all before it for each mark that ends
/// something.
fn passes(sheet: &str) -> u64 {
    let ends = |b: &&u8| matches!(**b, b'{' | b'}' | b':' | b';' | b',' | b'@');
    let marks = sheet.as_bytes().iter().filter(ends).count() as u64;
    marks.saturating_mul(sheet.len() as u64)
}

/// The rules of a sheet: one for each selector, of which a block may have several.
fn count_rules(sheet: &str) -> u64 {
    let (mut rules, mut inside) = (0, false);
    for b in sheet.bytes() {
        match b {
            b'{' => {
                rules += 1;
                inside = true;
            }
            b'}' => inside = false,
            b',' if !inside => rules += 1,
            _ => {}
        }
    }
    rules
}

/// What elements show by pointing at others, each as often as it is shown.
#[derive(Default)]
struct Uses<'a, 'i> {
    /// Of several elements with one name it is the first.
    ids: HashMap<&'a str, Node<'a, 'i>>,
    /// Somewhere in the file spaces are letters like others.
    spaces: bool,
    known: HashMap<(NodeId, bool), [u64; 2]>,
}

impl<'a, 'i> Uses<'a, 'i> {
    /// The letters and the elements in `top`. `all` takes the letters that are in no text, too:
    /// a `tref` sets them.
    fn within(&mut self, top: Node<'a, 'i>, all: bool, depth: u32) -> [u64; 2] {
        if let Some(known) = self.known.get(&(top.id(), all)) {
            return *known;
        }
        // usvg leaves out what shows itself, and refuses what goes too deep.
        self.known.insert((top.id(), all), [0; 2]);
        if depth > MAX_XML_DEPTH {
            return [0; 2];
        }
        let mut sum = [0u64; 2];
        for n in top.descendants() {
            if n.is_text() {
                let parent = n.parent().map_or("", |p| p.tag_name().name());
                if all || matches!(parent, "text" | "tspan" | "textPath" | "a") {
                    sum[0] = sum[0].saturating_add(self.letters(n.text().unwrap_or_default()));
                }
                continue;
            }
            if !n.is_element() {
                continue;
            }
            sum[1] = sum[1].saturating_add(1);
            let whole = n.has_tag_name("tref");
            if (whole || n.has_tag_name("use"))
                && let Some(to) = self.target(n)
            {
                let more = self.within(to, whole, depth + 1);
                sum = [0, 1].map(|i| sum[i].saturating_add(more[i]));
            }
        }
        self.known.insert((top.id(), all), sum);
        sum
    }

    fn target(&self, n: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
        let href = n.attribute((XLINK, "href")).or(n.attribute("href"))?;
        self.ids.get(href.trim().strip_prefix('#')?).copied()
    }

    /// Several spaces are one letter, unless the file wants them all.
    fn letters(&self, text: &str) -> u64 {
        let mut before = false;
        let set = text.chars().filter(|c| {
            let space = c.is_ascii_whitespace();
            let again = space && std::mem::replace(&mut before, space);
            before = space;
            self.spaces || !again
        });
        set.count() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    const LINKS: &str = r#"xmlns:xlink="http://www.w3.org/1999/xlink""#;

    fn load(inside: &str) -> Load {
        let file = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {LINKS}>{inside}</svg>"#);
        Load::of(&parse(file.as_bytes()).expect("a file"))
    }

    fn takes(inside: &str) -> Result<(), Error> {
        let file = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {LINKS}>{inside}</svg>"#);
        Room::default().take(&parse(file.as_bytes()).expect("a file"))
    }

    #[test]
    fn letters_are_counted_as_often_as_they_are_set() {
        let text = r#"<text id="t">one  <tspan>two</tspan>
            <a>six</a></text>"#;
        // Spaces beside each other are one.
        assert_eq!(load(text).letters, 11);
        let long = "a word that nobody sees ".repeat(5000);
        let hidden = format!("<title>{long}</title><metadata><x>{long}</x></metadata>");
        assert_eq!(load(&format!("{hidden}{text}")).letters, 11);
        let kept = r#"<text xml:space="preserve">a    b</text>"#;
        assert_eq!(load(kept).letters, 6);

        // Twice ten times ten times, by either way of pointing.
        let ten = |to: &str| format!(r##"<use xlink:href="#{to}"/><use href="#{to}"/>"##).repeat(5);
        let many = format!(
            r#"<defs><text id="a">12345</text><g id="b">{}</g></defs>{}"#,
            ten("a"),
            ten("b")
        );
        assert_eq!(load(&many).letters, 5 + 10 * 5 + 10 * 10 * 5);
        let whole = r##"<desc id="d">12345</desc><text><tref xlink:href="#d"/></text>"##;
        assert_eq!(load(whole).letters, 5);
        // What shows itself has an end here.
        let loops =
            r##"<g id="g"><text>12</text><use href="#h"/></g><g id="h"><use href="#g"/></g>"##;
        assert!(load(loops).letters >= 2);
    }

    #[test]
    fn a_drawing_as_programs_write_it_fits() {
        let rules: String = (0..3000)
            .map(|i| format!(".st{i}, .cls-{i} {{ fill: #{i:06x}; font-family: a, b; }}\n"))
            .collect();
        let figures: String = (0..20_000)
            .map(|i| {
                format!(
                    r#"<path class="st{}" style="fill:none;stroke:red" d="M0 0h1"/>"#,
                    i % 3000
                )
            })
            .collect();
        let words = "<text>A place on a map</text>".repeat(2000);
        let file = format!("<style>{rules}</style>{figures}{words}");
        assert_eq!(takes(&file), Ok(()));
        assert_eq!(load(&format!("<style>{rules}</style>")).matches, 6000 * 2);
    }

    #[test]
    fn what_takes_minutes_is_refused() {
        let letters = "a".repeat(1_000_000);
        assert_eq!(
            takes(&format!("<text>{letters}</text>")),
            Err(Error::TooManyLetters)
        );
        let few = format!(
            r#"<defs><text id="a">{}</text></defs>{}"#,
            "a".repeat(1000),
            r##"<use href="#a"/>"##.repeat(100)
        );
        assert_eq!(takes(&few), Err(Error::TooManyLetters));

        // Many rules, one rule of many values, and the same as an attribute.
        let rules: String = (0..200_000).map(|i| format!(".c{i}{{fill:red}}")).collect();
        let values = "fill:red;".repeat(200_000);
        for file in [
            format!("<style>{rules}</style><rect/>"),
            format!("<style>.a{{{values}}}</style><rect/>"),
            format!(r#"<rect style="{values}"/>"#),
        ] {
            assert_eq!(takes(&file), Err(Error::TooMuchStyle));
        }
        // Not long, but held against very many elements.
        let rules: String = (0..5000).map(|i| format!(".c{i}{{x:y}}")).collect();
        let file = format!("<style>{rules}</style>{}", "<g/>".repeat(300_000));
        assert_eq!(takes(&file), Err(Error::TooMuchStyle));
    }
}
