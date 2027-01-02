// SPDX-License-Identifier: GPL-3.0-only
//! A picture on a mesh, as [`crate::Pass::on`] draws it: the cells of the mesh and what lies around
//! them, each a patch that the graphics card divides into triangles.

use crate::Area;
use mish_core::mesh::{Mesh, Patch, sum, weights};

/// How many pixels a triangle may lie off the surface. `surface.wgsl` finds the place of each pixel
/// from there, and that takes few steps from so near.
const OFF: f64 = 0.25;
/// Around the picture there is a little more, for its edge to go over into nothing.
const AROUND: f64 = 2.0;
/// The layer goes on for at most this many of its cells.
const FARTHEST: f64 = 1e4;

/// A part of the surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The control points of the cell, in pixels of the picture.
    pub patch: Patch,
    /// Where the cell begins on the layer, and how large it is, in parts of that.
    pub cell: [f64; 4],
    /// What is drawn of it: from 0 to 1 the cell itself, and the rest is what lies beside.
    pub part: Area,
}

/// The function of `surface.wgsl` that places the triangles of the pieces.
pub const VS_SURFACE: &str = "vs_surface";

/// How many numbers a [`Piece`] is for the graphics card.
pub const NUMBERS: usize = 40;

impl Piece {
    /// The control points across, those down, then the rest.
    pub fn numbers(&self) -> [f32; NUMBERS] {
        let all = (0..2).flat_map(|k| self.patch.iter().flatten().map(move |p| p[k]));
        let mut all = all.chain(self.cell).chain(self.part);
        std::array::from_fn(|_| all.next().unwrap_or_default() as f32)
    }

    /// Points that have all of it between them: a curve never leaves its control points.
    fn hull(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        let along = |from: f64, to: f64| -> Vec<[f64; 4]> {
            if (from, to) == (0.0, 1.0) {
                let one = |i: usize| std::array::from_fn(|k| f64::from(u8::from(k == i)));
                (0..4).map(one).collect()
            } else {
                // Straight.
                vec![weights(from).0, weights(to).0]
            }
        };
        let [x0, y0, x1, y1] = self.part;
        let (across, down) = (along(x0, x1), along(y0, y1));
        let each = move |y: [f64; 4]| {
            let all = across.clone().into_iter();
            all.map(move |x| sum(&self.patch, x, y))
        };
        down.into_iter().flat_map(each)
    }

    /// How far its curves are from straight ones at most, in pixels.
    fn bent(&self) -> f64 {
        let p = &self.patch;
        let at = |j: usize, i: usize| p[j][i];
        // The size of a sum of control points whose shares add up to nothing.
        let size = |all: &[([f64; 2], f64)]| {
            let one = |k: usize| all.iter().map(|(p, by)| p[k] * by).sum::<f64>();
            one(0).hypot(one(1))
        };
        let (mut curved, mut twisted) = (0.0f64, 0.0f64);
        for j in 0..4 {
            for i in 0..2 {
                let line = [(at(j, i), 1.0), (at(j, i + 1), -2.0), (at(j, i + 2), 1.0)];
                let down = [(at(i, j), 1.0), (at(i + 1, j), -2.0), (at(i + 2, j), 1.0)];
                curved = curved.max(size(&line)).max(size(&down));
            }
        }
        for j in 0..3 {
            for i in 0..3 {
                let all = [
                    (at(j, i), 1.0),
                    (at(j, i + 1), -1.0),
                    (at(j + 1, i), -1.0),
                    (at(j + 1, i + 1), 1.0),
                ];
                twisted = twisted.max(size(&all));
            }
        }
        // A cubic changes its speed by six times that, and the twist is nine times this.
        (2.0 * 6.0 * curved + 2.0 * 9.0 * twisted) / 8.0
    }
}

/// A mesh with a picture on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    /// In the order they are drawn: what lies beside first, for the layer itself covers it.
    pub pieces: Vec<Piece>,
    /// Into how many parts each is divided each way. It is the same for all, or there would be gaps
    /// between them.
    pub steps: u32,
}

impl Surface {
    /// `mesh` is where the cells of the layer are in the picture, `layer` where the layer itself
    /// lies, see [`crate::Values::layer`], and `area` what is there to be seen of it and around it.
    pub fn new(mesh: &Mesh, layer: [[f64; 2]; 3], area: Area) -> Surface {
        let nothing = Surface {
            pieces: Vec::new(),
            steps: 1,
        };
        let Some(out) = beyond(mesh, layer, area).filter(|_| mesh.is_well_formed()) else {
            return nothing;
        };
        let size = [1.0 / f64::from(mesh.across), 1.0 / f64::from(mesh.down)];
        let piece = |i: u32, j: u32, part: Area| Piece {
            patch: mesh.patch(i, j),
            cell: [
                f64::from(i) * size[0],
                f64::from(j) * size[1],
                size[0],
                size[1],
            ],
            part,
        };
        let [left, top, right, bottom] = out;
        let rows = (0..mesh.down).flat_map(|j| (0..mesh.across).map(move |i| (i, j)));
        let mut pieces = Vec::new();
        for (i, j) in rows.clone() {
            // What lies beside the cell, each way and at the corners.
            let mut ways = [vec![[0.0, 1.0]], vec![[0.0, 1.0]]];
            let last = [mesh.across - 1, mesh.down - 1];
            for (k, (at, [before, after])) in [(i, [left, right]), (j, [top, bottom])]
                .into_iter()
                .enumerate()
            {
                if at == 0 {
                    ways[k].push([-before, 0.0]);
                }
                if at == last[k] {
                    ways[k].push([1.0, 1.0 + after]);
                }
            }
            let [across, down] = &ways;
            for (a, x) in across.iter().enumerate() {
                for (b, y) in down.iter().enumerate() {
                    if (a, b) != (0, 0) {
                        pieces.push(piece(i, j, [x[0], y[0], x[1], y[1]]));
                    }
                }
            }
        }
        pieces.extend(rows.map(|(i, j)| piece(i, j, [0.0, 0.0, 1.0, 1.0])));
        let bent = pieces.iter().map(Piece::bent).fold(0.0, f64::max);
        let most = (256 / mesh.across.max(mesh.down)).clamp(4, 64);
        Surface {
            steps: ((bent / OFF).sqrt().ceil() as u32).clamp(1, most),
            pieces,
        }
    }

    /// An area that has all of it.
    pub fn covers(&self) -> Option<Area> {
        let all = self.pieces.iter().flat_map(Piece::hull);
        all.fold(None, |a: Option<Area>, [x, y]| {
            let [x0, y0, x1, y1] = a.unwrap_or([x, y, x, y]);
            Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)])
        })
    }
}

/// How far `area` goes out of the layer to the left, above, to the right and below, in cells.
fn beyond(mesh: &Mesh, [corner, across, down]: [[f64; 2]; 3], area: Area) -> Option<Area> {
    let size = across[0] * down[1] - across[1] * down[0];
    if size.abs() < 1e-9 {
        return None;
    }
    let cells = [f64::from(mesh.across), f64::from(mesh.down)];
    let more = [across, down].map(|[x, y]| AROUND / x.hypot(y));
    let mut out = [more[0], more[1], more[0], more[1]];
    for [x, y] in crate::motion::corners(area) {
        let (x, y) = (x - corner[0], y - corner[1]);
        let part = [
            (x * down[1] - y * down[0]) / size,
            (across[0] * y - across[1] * x) / size,
        ];
        for k in 0..2 {
            out[k] = out[k].max(more[k] - part[k]);
            out[k + 2] = out[k + 2].max(more[k] + part[k] - 1.0);
        }
    }
    Some(std::array::from_fn(|i| {
        (out[i] * cells[i % 2]).min(FARTHEST)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYER: [[f64; 2]; 3] = [[10.0, 20.0], [300.0, 0.0], [0.0, 200.0]];

    fn even(across: u32, down: u32) -> Mesh {
        Mesh::even(across, down, [300.0, 200.0]).mapped([1.0, 0.0, 10.0, 0.0, 1.0, 20.0])
    }

    #[test]
    fn every_cell_is_there_once_and_what_lies_beside() {
        let s = Surface::new(&even(3, 2), LAYER, [10.0, 20.0, 310.0, 220.0]);
        let own = s
            .pieces
            .iter()
            .filter(|p| p.part == [0.0, 0.0, 1.0, 1.0])
            .count();
        assert_eq!((s.pieces.len(), own), (6 + 2 * 3 + 2 * 2 + 4, 6));
        // The layer itself covers what lies beside.
        let cells = &s.pieces[s.pieces.len() - 6..];
        assert!(cells.iter().all(|p| p.part == [0.0, 0.0, 1.0, 1.0]));
        assert_eq!(s.steps, 1, "it is flat");
        let near = |a: Area, b: Area| (0..4).all(|i| (a[i] - b[i]).abs() < 1e-6);
        let covers = s.covers().expect("something");
        assert!(near(covers, [8.0, 18.0, 312.0, 222.0]), "{covers:?}");
        // A shadow lies to the lower right of it.
        let s = Surface::new(&even(3, 2), LAYER, [40.0, 50.0, 350.0, 240.0]);
        let covers = s.covers().expect("something");
        assert!(near(covers, [8.0, 18.0, 352.0, 242.0]), "{covers:?}");
        // One that has no size has no place on it either.
        let flat = [LAYER[0], LAYER[1], [0.0; 2]];
        assert!(Surface::new(&even(1, 1), flat, [0.0; 4]).pieces.is_empty());
    }

    #[test]
    fn triangles_lie_near_the_surface_and_inside_of_what_it_covers() {
        let mut m = even(2, 2);
        for (n, node) in m.nodes.iter_mut().enumerate() {
            node.at[0] += 40.0 * (n as f64 * 1.7).sin();
            node.at[1] += 30.0 * (n as f64 * 2.9).cos();
            node.right = [node.right[0], 50.0 * (n as f64 * 0.8).sin()];
        }
        let s = Surface::new(&m, LAYER, [-20.0, -10.0, 340.0, 260.0]);
        let [x0, y0, x1, y1] = s.covers().expect("something");
        let n = f64::from(s.steps);
        assert!(s.steps > 8 && s.steps < 64, "{}", s.steps);
        for p in &s.pieces {
            let at = |u: f64, v: f64| {
                let [a, b, c, d] = p.part;
                let (u, v) = (a + (c - a) * u, b + (d - b) * v);
                sum(&p.patch, weights(u).0, weights(v).0)
            };
            for k in 0..s.steps * s.steps {
                let (i, j) = (f64::from(k % s.steps), f64::from(k / s.steps));
                let [a, b, c] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]
                    .map(|[x, y]: [f64; 2]| at((i + x) / n, (j + y) / n));
                let flat = [0, 1].map(|i| (a[i] + b[i] + c[i]) / 3.0);
                let on = at((i + 1.0 / 3.0) / n, (j + 1.0 / 3.0) / n);
                let off = (flat[0] - on[0]).hypot(flat[1] - on[1]);
                assert!(off <= OFF, "{off} pixels off");
                assert!(on[0] >= x0 && on[0] <= x1 && on[1] >= y0 && on[1] <= y1);
            }
        }
    }
}
