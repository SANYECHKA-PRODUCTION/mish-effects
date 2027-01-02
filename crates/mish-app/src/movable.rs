// SPDX-License-Identifier: GPL-3.0-only
//! Windows over the program that can be moved aside by their title, to see what is behind them.
//! Until then, and again after a double click on the title, a window is at its usual place. Where
//! it was left is kept until the program ends.

use egui::{
    Align2, Context, CursorIcon, Frame, Id, Modal, ModalResponse, PointerButton, Pos2, Rect, Sense,
    Ui, Vec2, pos2,
};

/// A modal window with a title; see [`title_ends`].
#[must_use]
pub struct Window {
    id: Id,
    usual: (Align2, Vec2),
    frame: Frame,
}

/// What is known about a window, also while it is closed.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    /// Where its corner at the top left was put, if it was moved. In less room it is shown nearer,
    /// and goes back there when there is more again.
    put: Option<Pos2>,
    /// While it is dragged: from its corner to the pointer.
    held: Option<Vec2>,
    /// How large it was when it was last drawn, and how far down its title went.
    size: Vec2,
    title: f32,
}

/// The lower edge of the title, on the screen, as the window being drawn said it.
fn edge(window: Id) -> Id {
    window.with("title-edge")
}

/// What takes the pointer on the title.
fn handle(window: Id) -> Id {
    window.with("title")
}

/// Everything in this window from its upper edge down to `y` is its title.
pub fn title_ends(ui: &Ui, y: f32) {
    let window = ui.layer_id().id;
    ui.data_mut(|d| d.insert_temp(edge(window), y));
}

impl Window {
    /// Usually in the middle of the program.
    pub fn new(id: Id) -> Window {
        Window {
            id,
            usual: (Align2::CENTER_CENTER, Vec2::ZERO),
            frame: Frame::NONE,
        }
    }

    /// Another usual place.
    pub fn usually(mut self, anchor: Align2, offset: Vec2) -> Window {
        self.usual = (anchor, offset);
        self
    }

    pub fn frame(mut self, frame: Frame) -> Window {
        self.frame = frame;
        self
    }

    pub fn show<T>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> T) -> ModalResponse<T> {
        let Window { id, usual, frame } = self;
        let mut place: Place = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        let screen = ctx.content_rect();
        place.drag(ctx, id, screen);
        let at = place.shown(screen);
        let area = Modal::default_area(id);
        let area = match at {
            // It may go over the edge of the program, but not all of it.
            Some(at) => area
                .anchor(Align2::LEFT_TOP, at - screen.min)
                .constrain(false),
            None => area.anchor(usual.0, usual.1),
        };
        let edges = frame.total_margin();
        let shown = Modal::new(id).area(area).frame(frame).show(ctx, |ui| {
            // Before all else in the window: what lies on the title takes the pointer first.
            let corner = ui.min_rect().min - Vec2::new(edges.left, edges.top);
            let title = Rect::from_min_size(corner, Vec2::new(place.size.x, place.title));
            // Not for the keyboard, which reaches everything wherever the window is.
            ui.interact(title, handle(id), Sense::CLICK | Sense::DRAG);
            let inner = add(ui);
            let end: Option<f32> = ui.data_mut(|d| d.remove_temp(edge(id)));
            place.title = end.map_or(0.0, |y| y - corner.y);
            inner
        });
        place.size = shown.response.rect.size();
        if at != place.shown(screen) {
            // It is not as large as it was.
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(id, place));
        shown
    }
}

impl Place {
    /// What the pointer does with the title, before the window is drawn: it must not lag behind.
    fn drag(&mut self, ctx: &Context, id: Id, screen: Rect) {
        let held = self.held.take();
        let Some(title) = ctx.read_response(handle(id)) else {
            // It was closed, maybe in the middle of a drag.
            return;
        };
        if title.double_clicked() {
            self.put = None;
            return;
        }
        if title.hovered() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        let window = ctx.memory(|m| m.area_rect(id));
        let (pointer, moved) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.delta()));
        if let (Some(window), Some(pointer)) = (window, pointer)
            && title.dragged_by(PointerButton::Primary)
        {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            let held = held.unwrap_or(pointer - moved - window.min);
            self.held = Some(held);
            self.put = Some(self.reachable(pointer - held, screen));
        }
    }

    /// Where it is now, if it is not at its usual place.
    fn shown(&self, screen: Rect) -> Option<Pos2> {
        self.put.map(|at| self.reachable(at, screen))
    }

    /// The place nearest to `at` where the window can be taken by its title: all of the title's
    /// height and half of its width are on the screen. What is at its ends, such as a button,
    /// leaves enough of that.
    fn reachable(&self, at: Pos2, screen: Rect) -> Pos2 {
        let half = self.size.x / 2.0;
        let lowest = (screen.bottom() - self.title).max(screen.top());
        pos2(
            at.x.clamp(screen.left() - half, screen.right() - half),
            at.y.clamp(screen.top(), lowest),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn a_title_cannot_leave_the_screen() {
        let place = Place {
            size: vec2(400.0, 300.0),
            title: 36.0,
            ..Place::default()
        };
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let at = |x, y| place.reachable(pos2(x, y), screen);
        assert_eq!(at(120.0, 80.0), pos2(120.0, 80.0));
        assert_eq!(at(-900.0, -900.0), pos2(-200.0, 0.0));
        assert_eq!(at(5000.0, 5000.0), pos2(800.0, 564.0));
        // Nothing is as small as this, but it must not stop the program.
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0));
        let at = place.reachable(pos2(50.0, 50.0), screen);
        assert_eq!(at, pos2(-190.0, 0.0));
    }
}
