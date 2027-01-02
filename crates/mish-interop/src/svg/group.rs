// SPDX-License-Identifier: GPL-3.0-only
//! Groups of an SVG file, and what is done to one as a whole.

use super::draft::{Body, Carry, Draft, Part, Reader, Step};
use super::{Picture, What, clean, even, paint};
use mish_core::layer::BlendMode;
use mish_vector::kurbo::{Affine, Rect};
use std::sync::Arc;

/// Groups are kept as groups this deep; what is deeper is put straight into the last of them.
/// Shapes nest 32 deep at most (`mish_core::drawing::MAX_SHAPE_DEPTH`), a figure takes three
/// levels of that, the copies of a pattern three more and a sheet one.
const MAX_GROUPS: usize = 24;

fn push(parts: &mut Vec<Part>, part: Part) {
    match (parts.last_mut(), part) {
        (Some(Part::Run(a)), Part::Run(b)) => a.append(b),
        (_, part) => parts.push(part),
    }
}

impl Reader<'_> {
    /// What a group draws, in the space that `carry` leads to. Several parts if something in
    /// it needs a layer of its own. `given` is the name of a group around it that holds
    /// nothing else.
    pub fn group(&mut self, g: &usvg::Group, carry: Carry, depth: usize, given: &str) -> Vec<Part> {
        let full = carry.by * paint::affine(g.transform());
        // Pressed flat, it draws nothing.
        if !paint::turns_back(full) || self.is_over() {
            return Vec::new();
        }
        let at = name_of(g);
        let kids = g.children();
        let named = !g.id().is_empty();
        // A figure alone in a group takes its name and its place: one group, not two.
        let lone = lone(g);
        let title = if named { g.id() } else { given };
        let keep =
            depth < MAX_GROUPS && !lone && (named || (kids.len() > 1 && full != Affine::IDENTITY));
        let opacity = paint::part(g.opacity());
        // One fill or stroke is as transparent as its group; more of them are not, where they
        // lie over each other, and only a layer is transparent as a whole.
        let many = brushes(g, 2) > 1;
        let whole = opacity < 1.0 && many && self.own_left > 0;
        let inner = Carry {
            by: if keep { Affine::IDENTITY } else { full },
            opacity: match (whole, keep) {
                (true, _) => 1.0,
                (false, true) => 1.0,
                (false, false) => carry.opacity * opacity,
            },
            place: if keep {
                carry.place * full
            } else {
                carry.place
            },
        };
        let mut parts: Vec<Part> = Vec::new();
        for node in kids {
            if self.is_over() {
                break;
            }
            let more = match node {
                usvg::Node::Group(child) => {
                    let given = if lone { title } else { "" };
                    self.group(child, inner, depth + usize::from(keep), given)
                }
                usvg::Node::Path(p) => {
                    let name = if lone { title } else { p.id() };
                    self.figure(p, inner, name)
                }
                usvg::Node::Image(i) => {
                    let name = if lone { title } else { i.id() };
                    self.picture(i, inner, depth + 1, name)
                }
                usvg::Node::Text(t) => {
                    let name = if lone { title } else { t.id() };
                    self.text(t, inner, depth + 1, name)
                }
            };
            for part in more {
                push(&mut parts, part);
            }
        }
        if keep {
            let name = if named { g.id() } else { self.names.group };
            let own = if whole { 1.0 } else { carry.opacity * opacity };
            for part in &mut parts {
                match part {
                    Part::Run(run) => self.wrap(run, name, full, own),
                    Part::Own(draft) => self.moved(draft, name, full, own),
                }
            }
        }
        if parts.is_empty() {
            return parts;
        }
        let place = carry.place;
        if g.should_isolate() && self.blends(&parts) && self.room(&parts) {
            let all = std::mem::take(&mut parts);
            let sheet = self.nest(all, place, self.canvas, at);
            parts.push(Part::Own(Box::new(sheet)));
        } else if g.should_isolate() {
            self.isolate(&mut parts, Some(at));
        }
        for f in g.filters() {
            self.filter(&mut parts, g, f, full, place, at);
        }
        if let Some(clip) = g.clip_path() {
            self.clip(&mut parts, clip, full, carry, depth, at);
        }
        if let Some(mask) = g.mask() {
            // A mask that is the same everywhere is how cairo writes the opacity of a group.
            let area = full.inverse() * place.inverse();
            let area = area.transform_rect_bbox(self.canvas);
            let own = g.layer_bounding_box().map(|b| paint::rect(b.to_rect()));
            let area = area.intersect(own.unwrap_or(Rect::ZERO));
            match even::mask(mask, area) {
                Some(v) if v < 1e-4 => parts.clear(),
                Some(v) if v > 1.0 - 1e-4 => {}
                Some(v) if !parts.is_empty() => {
                    match self.one(&mut parts, Step::Opacity, place, at) {
                        Some(draft) => draft.opacity *= v,
                        None => self.note(What::GroupOpacity, at),
                    }
                }
                _ => self.mask(&mut parts, mask, full, carry, depth, at),
            }
        }
        if parts.is_empty() {
            return parts;
        }
        if whole {
            if let Some(draft) = self.one(&mut parts, Step::Opacity, place, at) {
                draft.opacity *= opacity;
            } else {
                self.note(What::GroupOpacity, at);
                for draft in self.own(&mut parts, at) {
                    draft.opacity *= opacity;
                }
            }
        } else if opacity < 1.0 && many {
            // No layer left for it: its parts are transparent each for itself.
            self.note(What::GroupOpacity, at);
        }
        if g.blend_mode() != usvg::BlendMode::Normal {
            let mode = paint::blend(g.blend_mode());
            if let Some(draft) = self.one(&mut parts, Step::Blend, place, at) {
                draft.blend = mode;
            } else {
                self.note(What::GroupBlend, at);
                if self.own_left > 0 {
                    for draft in self.own(&mut parts, at) {
                        draft.blend = mode;
                    }
                }
            }
        }
        parts
    }

    /// Whether any but the lowest of `parts` is blended with those below it.
    fn blends(&self, parts: &[Part]) -> bool {
        parts
            .iter()
            .skip(1)
            .any(|p| matches!(p, Part::Own(d) if d.blend != BlendMode::Normal))
    }

    /// What `parts` are blended with ends at their group, or with the picture if they are all
    /// of it. The lowest has nothing under it there, so it is as it is. The others would need
    /// the group as a picture of its own, and there is no room for it; `at` is its name.
    pub fn isolate(&mut self, parts: &mut [Part], at: Option<&str>) {
        for (i, part) in parts.iter_mut().enumerate() {
            let Part::Own(draft) = part else { continue };
            if draft.blend == BlendMode::Normal {
                continue;
            }
            if i == 0 {
                draft.blend = BlendMode::Normal;
            } else if let Some(at) = at
                && !draft.leaks
            {
                draft.leaks = true;
                let at = if at.is_empty() { &draft.name } else { at };
                let at = at.to_owned();
                self.note(What::Isolation, &at);
            }
        }
    }

    /// A picture inside the file.
    fn picture(&mut self, i: &usvg::Image, carry: Carry, depth: usize, name: &str) -> Vec<Part> {
        if !i.is_visible() {
            return Vec::new();
        }
        let (kind, data) = match i.kind() {
            usvg::ImageKind::JPEG(d) => ("jpg", d),
            usvg::ImageKind::PNG(d) => ("png", d),
            usvg::ImageKind::GIF(d) => ("gif", d),
            usvg::ImageKind::WEBP(d) => ("webp", d),
            // A drawing inside the drawing, as large as it says and not larger.
            usvg::ImageKind::SVG(tree) => {
                let mut parts = self.group(tree.root(), carry, depth, name);
                let (w, h) = (
                    paint::wide(i.size().width()),
                    paint::wide(i.size().height()),
                );
                let frame = Rect::new(0.0, 0.0, w, h);
                self.crop(&mut parts, frame, carry.by, carry.place, name);
                return parts;
            }
        };
        if self.own_left == 0 {
            self.note(What::Picture, name);
            return Vec::new();
        }
        self.own_left -= 1;
        let known = |p: &Picture| Arc::ptr_eq(&p.data, data) || p.data == *data;
        let number = match self.pictures.iter().position(known) {
            Some(n) => n,
            None => {
                let id = self.id();
                let n = self.pictures.len() + 1;
                let title = if name.is_empty() {
                    format!("{} {n}", self.names.picture)
                } else {
                    name.to_owned()
                };
                self.pictures.push(Picture {
                    id,
                    name: clean(&title),
                    kind,
                    data: data.clone(),
                });
                n - 1
            }
        };
        let title = self.pictures[number].name.clone();
        let title = if name.is_empty() { &title } else { name };
        let mut draft = Draft::new(Body::Picture(number), carry.by, title);
        draft.opacity = carry.opacity;
        vec![Part::Own(Box::new(draft))]
    }
}

/// The name of a group, or of the one thing in it if that has one: an element that is clipped
/// or transparent comes in a group without a name.
fn name_of(g: &usvg::Group) -> &str {
    match g.children() {
        _ if !g.id().is_empty() => g.id(),
        [usvg::Node::Group(c)] => name_of(c),
        [n] => n.id(),
        _ => "",
    }
}

/// Whether a group holds one figure and nothing else, maybe in groups that do the same, and
/// neither it nor they have a name or anything but a place and a transparency.
fn lone(g: &usvg::Group) -> bool {
    match g.children() {
        [usvg::Node::Group(c)] => {
            let plain = c.clip_path().is_none()
                && c.mask().is_none()
                && c.filters().is_empty()
                && c.blend_mode() == usvg::BlendMode::Normal;
            c.id().is_empty() && plain && lone(c)
        }
        [n] => n.id().is_empty(),
        _ => false,
    }
}

/// How many fills and strokes a group draws with, counted up to `enough`. What a filter makes
/// of one may be several.
fn brushes(g: &usvg::Group, enough: usize) -> usize {
    if !g.filters().is_empty() {
        return enough;
    }
    let mut n = 0;
    for node in g.children() {
        n += match node {
            usvg::Node::Group(child) => brushes(child, enough - n),
            usvg::Node::Path(p) if p.is_visible() => {
                usize::from(p.fill().is_some()) + usize::from(p.stroke().is_some())
            }
            usvg::Node::Path(_) => 0,
            usvg::Node::Image(i) => match i.kind() {
                usvg::ImageKind::SVG(tree) => brushes(tree.root(), enough - n),
                _ => usize::from(i.is_visible()),
            },
            usvg::Node::Text(t) => brushes(t.flattened(), enough - n),
        };
        if n >= enough {
            break;
        }
    }
    n
}

/// How many points the figures of a group have, and one for each thing in it.
pub(super) fn weight(g: &usvg::Group) -> usize {
    let of = |n: &usvg::Node| match n {
        usvg::Node::Group(c) => weight(c),
        usvg::Node::Path(p) => p.data().len(),
        usvg::Node::Image(_) => 0,
        usvg::Node::Text(t) => weight(t.flattened()),
    };
    g.children().iter().map(|n| 1 + of(n)).sum()
}
