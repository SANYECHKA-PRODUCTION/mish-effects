// SPDX-License-Identifier: GPL-3.0-only
//! A mesh that lies over a layer and is pulled out of shape: what its nodes are, and where every
//! place of the layer goes.
//!
//! Each cell is a bicubic Bezier patch. Its edges are the curves that the two nodes at their ends
//! make with their handles, as those of a path do, and the four control points inside follow from
//! the edges, so that there is nothing to set that nobody sees. Two cells share the curve between
//! them, and where the handles on both sides of a node lie on one line, the picture goes over from
//! one cell to the next without a bend.

use serde::{Deserialize, Serialize};

/// A mesh has at most this many cells each way.
pub const MAX_CELLS: u32 = 32;

/// A handle is as long as this part of the way to the next node if the mesh is even there.
const THIRD: f64 = 1.0 / 3.0;

/// A node of a mesh: its place on the layer, and the ends of its handles as seen from there. Those
/// that point out of the mesh are not used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub at: [f64; 2],
    pub left: [f64; 2],
    pub right: [f64; 2],
    pub up: [f64; 2],
    pub down: [f64; 2],
}

/// Cells across and down, and their nodes: row by row, one more each way than there are cells.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub across: u32,
    pub down: u32,
    pub nodes: Vec<Node>,
}

/// The control points of a cell, row by row.
pub type Patch = [[[f64; 2]; 4]; 4];

fn add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn by(a: [f64; 2], f: f64) -> [f64; 2] {
    a.map(|v| v * f)
}

fn between(a: [f64; 2], b: [f64; 2], f: f64) -> [f64; 2] {
    [0, 1].map(|i| a[i] + (b[i] - a[i]) * f)
}

/// How much each of four control points counts at `t`, and how fast that changes. Before 0 and
/// after 1 a curve goes on straight, the way it went there.
pub fn weights(t: f64) -> ([f64; 4], [f64; 4]) {
    let on = t.clamp(0.0, 1.0);
    let (s, beyond) = (1.0 - on, t - on);
    let speed = [
        -3.0 * s * s,
        3.0 * s * (s - 2.0 * on),
        3.0 * on * (2.0 * s - on),
        3.0 * on * on,
    ];
    let there = [s * s * s, 3.0 * s * s * on, 3.0 * s * on * on, on * on * on];
    ([0, 1, 2, 3].map(|i| there[i] + speed[i] * beyond), speed)
}

/// The control points of a cell, each as often as it counts across and down.
pub fn sum(p: &Patch, x: [f64; 4], y: [f64; 4]) -> [f64; 2] {
    let mut out = [0.0; 2];
    for (row, y) in p.iter().zip(y) {
        for (point, x) in row.iter().zip(x) {
            out = add(out, by(*point, x * y));
        }
    }
    out
}

/// Where the place `[u, v]` of a cell goes, both from 0 to 1, and how far that moves for a step of
/// `u` and one of `v`. Beyond its edges it goes on straight.
pub fn on_patch(p: &Patch, [u, v]: [f64; 2]) -> ([f64; 2], [[f64; 2]; 2]) {
    let ((x, dx), (y, dy)) = (weights(u), weights(v));
    (sum(p, x, y), [sum(p, dx, y), sum(p, x, dy)])
}

impl Mesh {
    /// One that changes nothing, over a layer of `size`.
    pub fn even(across: u32, down: u32, size: [f64; 2]) -> Mesh {
        let (across, down) = (across.clamp(1, MAX_CELLS), down.clamp(1, MAX_CELLS));
        let cell = [size[0] / f64::from(across), size[1] / f64::from(down)];
        let node = |i: u32, j: u32| Node {
            at: [
                size[0] * f64::from(i) / f64::from(across),
                size[1] * f64::from(j) / f64::from(down),
            ],
            left: [-cell[0] * THIRD, 0.0],
            right: [cell[0] * THIRD, 0.0],
            up: [0.0, -cell[1] * THIRD],
            down: [0.0, cell[1] * THIRD],
        };
        let rows = (0..=down).flat_map(|j| (0..=across).map(move |i| (i, j)));
        Mesh {
            across,
            down,
            nodes: rows.map(|(i, j)| node(i, j)).collect(),
        }
    }

    pub fn is_well_formed(&self) -> bool {
        let cells = 1..=MAX_CELLS;
        let finite = |n: &Node| {
            let all = [n.at, n.left, n.right, n.up, n.down];
            all.iter().flatten().all(|v| v.is_finite())
        };
        cells.contains(&self.across)
            && cells.contains(&self.down)
            && self.nodes.len() == (self.across as usize + 1) * (self.down as usize + 1)
            && self.nodes.iter().all(finite)
    }

    /// The numbers that all nodes are made of.
    pub fn numbers_mut(&mut self) -> impl Iterator<Item = &mut f64> {
        fn one(n: &mut Node) -> [&mut [f64; 2]; 5] {
            [&mut n.at, &mut n.left, &mut n.right, &mut n.up, &mut n.down]
        }
        self.nodes.iter_mut().flat_map(one).flatten()
    }

    /// The place of a node in the list: `i` to the right, `j` down.
    pub fn index(&self, i: u32, j: u32) -> usize {
        j as usize * (self.across as usize + 1) + i as usize
    }

    fn node(&self, i: u32, j: u32) -> Node {
        let node = self.nodes.get(self.index(i, j));
        node.copied().unwrap_or_default()
    }

    /// The control points of the cell `i` to the right and `j` down.
    pub fn patch(&self, i: u32, j: u32) -> Patch {
        let (a, b) = (self.node(i, j), self.node(i + 1, j));
        let (c, d) = (self.node(i, j + 1), self.node(i + 1, j + 1));
        let edge = |from: [f64; 2], first: [f64; 2], last: [f64; 2], to: [f64; 2]| {
            [from, add(from, first), add(to, last), to]
        };
        let (upper, lower) = (
            edge(a.at, a.right, b.left, b.at),
            edge(c.at, c.right, d.left, d.at),
        );
        let (left, right) = (
            edge(a.at, a.down, c.up, c.at),
            edge(b.at, b.down, d.up, d.at),
        );
        // A control point inside makes a parallelogram with the corner next to it and the two
        // beside that on the edges: then the cell does not twist at its corners.
        let inner = |x: [f64; 2], y: [f64; 2], corner: [f64; 2]| sub(add(x, y), corner);
        [
            upper,
            [
                left[1],
                inner(upper[1], left[1], a.at),
                inner(upper[2], right[1], b.at),
                right[1],
            ],
            [
                left[2],
                inner(lower[1], left[2], c.at),
                inner(lower[2], right[2], d.at),
                right[2],
            ],
            lower,
        ]
    }

    /// Where the place `[u, v]` of the layer goes, both counted in cells from its upper left
    /// corner, and how far that moves for a step of one cell each way.
    pub fn place(&self, [u, v]: [f64; 2]) -> ([f64; 2], [[f64; 2]; 2]) {
        let cell = |at: f64, cells: u32| {
            let i = at.floor().clamp(0.0, f64::from(cells.max(1) - 1));
            (i as u32, at - i)
        };
        let ((i, u), (j, v)) = (cell(u, self.across), cell(v, self.down));
        on_patch(&self.patch(i, j), [u, v])
    }

    /// The mesh somewhere else: `map` leads there, the rows of a 2×3 matrix.
    #[must_use]
    pub fn mapped(&self, [a, b, c, d, e, f]: [f64; 6]) -> Mesh {
        let way = |[x, y]: [f64; 2]| [a * x + b * y, d * x + e * y];
        let one = |n: &Node| Node {
            at: add(way(n.at), [c, f]),
            left: way(n.left),
            right: way(n.right),
            up: way(n.up),
            down: way(n.down),
        };
        Mesh {
            nodes: self.nodes.iter().map(one).collect(),
            ..*self
        }
    }

    /// Whether it takes every place where `other` does, but for what nobody sees.
    pub fn is_like(&self, other: &Mesh) -> bool {
        let near = |a: [f64; 2], b: [f64; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < 1e-6);
        let (last, lowest) = (self.across as usize, self.down as usize);
        let wide = last + 1;
        (self.across, self.down) == (other.across, other.down)
            && self.nodes.len() == other.nodes.len()
            && self
                .nodes
                .iter()
                .zip(&other.nodes)
                .enumerate()
                .all(|(n, (a, b))| {
                    let (i, j) = (n % wide, n / wide);
                    // A handle that points out of the mesh says nothing.
                    near(a.at, b.at)
                        && (i == 0 || near(a.left, b.left))
                        && (i == last || near(a.right, b.right))
                        && (j == 0 || near(a.up, b.up))
                        && (j == lowest || near(a.down, b.down))
                })
    }

    /// The same form with another number of cells. What lies between the nodes of a mesh with
    /// fewer of them is lost, and the more there are the nearer it comes.
    pub fn with_cells(&self, across: u32, down: u32) -> Mesh {
        let (across, down) = (across.clamp(1, MAX_CELLS), down.clamp(1, MAX_CELLS));
        if (across, down) == (self.across, self.down) || !self.is_well_formed() {
            return self.clone();
        }
        let wide = f64::from(self.across) / f64::from(across);
        let high = f64::from(self.down) / f64::from(down);
        let node = |(i, j): (u32, u32)| {
            let at = [f64::from(i) * wide, f64::from(j) * high];
            let (place, [x, y]) = self.place(at);
            // A corner in the old mesh has another way on each side.
            let side = |by: [f64; 2]| self.towards(at, by);
            let old = |at: f64| (at - at.round()).abs() < 1e-9;
            let (left, right) = match old(at[0]) {
                true => (side([-1.0, 0.0]), side([1.0, 0.0])),
                false => (by(x, -1.0), x),
            };
            let (up, down) = match old(at[1]) {
                true => (side([0.0, -1.0]), side([0.0, 1.0])),
                false => (by(y, -1.0), y),
            };
            Node {
                at: place,
                left: by(left, wide * THIRD),
                right: by(right, wide * THIRD),
                up: by(up, high * THIRD),
                down: by(down, high * THIRD),
            }
        };
        let rows = (0..=down).flat_map(|j| (0..=across).map(move |i| (i, j)));
        Mesh {
            across,
            down,
            nodes: rows.map(node).collect(),
        }
    }

    /// How far a place moves for a step of one cell, looked at from a place on a line of the mesh to
    /// one side. At the edge the way back is that of the other side.
    fn towards(&self, at: [f64; 2], way: [f64; 2]) -> [f64; 2] {
        let inside = |v: f64, cells: u32| v > 0.0 && v < f64::from(cells);
        let (axis, step) = if way[0] == 0.0 {
            (1, way[1])
        } else {
            (0, way[0])
        };
        let cells = [self.across, self.down][axis];
        let beside = at[axis] + step * 0.5;
        // The cell on that side, or the only one there is.
        let sign = if inside(beside, cells) { 1.0 } else { -1.0 };
        let i = (at[axis] + step * sign * 0.5).floor();
        let i = i.clamp(0.0, f64::from(cells - 1));
        let mut cell = at.map(f64::floor);
        cell[axis] = i;
        let limits = [self.across, self.down].map(|c| f64::from(c - 1));
        let cell = [0, 1].map(|k| cell[k].clamp(0.0, limits[k]));
        let patch = self.patch(cell[0] as u32, cell[1] as u32);
        let (_, ways) = on_patch(&patch, sub(at, cell));
        by(ways[axis], step)
    }

    /// Between two meshes of as many cells, at `f` of the way.
    pub fn between(&self, other: &Mesh, f: f64) -> Option<Mesh> {
        let same = (self.across, self.down) == (other.across, other.down)
            && self.nodes.len() == other.nodes.len();
        same.then(|| {
            let one = |(a, b): (&Node, &Node)| Node {
                at: between(a.at, b.at, f),
                left: between(a.left, b.left, f),
                right: between(a.right, b.right, f),
                up: between(a.up, b.up, f),
                down: between(a.down, b.down, f),
            };
            Mesh {
                across: self.across,
                down: self.down,
                nodes: self.nodes.iter().zip(&other.nodes).map(one).collect(),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f64; 2] = [300.0, 200.0];

    fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    /// Pulled about, its handles turned and made longer, but straight through every node.
    fn pulled(across: u32, down: u32) -> Mesh {
        let mut m = Mesh::even(across, down, SIZE);
        for (n, node) in m.nodes.iter_mut().enumerate() {
            let k = n as f64;
            node.at = add(node.at, [9.0 * (k * 1.7).sin(), 7.0 * (k * 2.3).cos()]);
            let (turn, long) = (0.4 * (k * 0.9).sin(), 1.0 + 0.3 * (k * 1.1).cos());
            let bent = |h: [f64; 2]| {
                let (s, c) = turn.sin_cos();
                [(h[0] * c - h[1] * s) * long, (h[0] * s + h[1] * c) * long]
            };
            node.left = bent(node.left);
            node.right = bent(node.right);
            node.up = bent(node.up);
            node.down = bent(node.down);
        }
        m
    }

    fn places(across: u32, down: u32) -> impl Iterator<Item = [f64; 2]> {
        let at = |k: u32, cells: u32| f64::from(cells) * f64::from(k) / 23.0;
        (0..=23).flat_map(move |j| (0..=23).map(move |i| [at(i, across), at(j, down)]))
    }

    #[test]
    fn an_even_mesh_leaves_every_place_where_it_is() {
        for (across, down) in [(1, 1), (3, 2), (MAX_CELLS, 5)] {
            let m = Mesh::even(across, down, SIZE);
            assert!(m.is_well_formed());
            let beyond = [[-0.5, 0.5], [0.3, f64::from(down) + 2.0], [-1.0, -1.0]];
            for [u, v] in places(across, down).chain(beyond) {
                let want = [
                    u / f64::from(across) * SIZE[0],
                    v / f64::from(down) * SIZE[1],
                ];
                let (got, ways) = m.place([u, v]);
                assert!(far(got, want) < 1e-9, "{got:?}, not {want:?}");
                let cell = [SIZE[0] / f64::from(across), SIZE[1] / f64::from(down)];
                assert!(far(ways[0], [cell[0], 0.0]) < 1e-9);
                assert!(far(ways[1], [0.0, cell[1]]) < 1e-9);
            }
        }
    }

    #[test]
    fn two_meshes_are_alike_by_what_is_seen_of_them() {
        let even = Mesh::even(2, 2, SIZE);
        assert!(even.is_like(&even) && !pulled(2, 2).is_like(&even));
        assert!(!even.is_like(&Mesh::even(2, 3, SIZE)));
        // What points out of it says nothing.
        let mut m = even.clone();
        m.nodes[0].left = [5.0, 5.0];
        assert!(m.is_like(&even));
        m.nodes[0].right = [5.0, 5.0];
        assert!(!m.is_like(&even));
    }

    #[test]
    fn a_mesh_is_taken_somewhere_else_as_a_whole() {
        let m = pulled(3, 2);
        let map = [0.5, -2.0, 7.0, 1.5, 0.25, -30.0];
        let there = m.mapped(map);
        for [u, v] in places(3, 2).chain([[-0.7, 1.2], [3.5, 2.5]]) {
            let [x, y] = m.place([u, v]).0;
            let want = [
                map[0] * x + map[1] * y + map[2],
                map[3] * x + map[4] * y + map[5],
            ];
            assert!(far(there.place([u, v]).0, want) < 1e-9);
        }
    }

    #[test]
    fn beyond_the_edge_it_goes_on_straight() {
        let m = pulled(3, 2);
        for (on, out) in [([0.0, 0.7], [-1.0, 0.0]), ([1.4, 2.0], [0.0, 1.0])] {
            let (at, [x, y]) = m.place(on);
            let way = add(by(x, out[0]), by(y, out[1]));
            for far_out in [0.1, 1.0, 8.0] {
                let there = m.place(add(on, by(out, far_out))).0;
                assert!(far(there, add(at, by(way, far_out))) < 1e-9);
            }
        }
    }

    #[test]
    fn nodes_are_where_they_were_put_and_edges_are_their_curves() {
        let m = pulled(4, 3);
        for j in 0..=3 {
            for i in 0..=4 {
                let (at, _) = m.place([f64::from(i), f64::from(j)]);
                assert!(far(at, m.nodes[m.index(i, j)].at) < 1e-9);
            }
        }
        // The middle of an edge, as de Casteljau finds it.
        let (a, b) = (m.nodes[m.index(1, 1)], m.nodes[m.index(2, 1)]);
        let half = |a, b| between(a, b, 0.5);
        let (p, q) = (add(a.at, a.right), add(b.at, b.left));
        let (r, s, t) = (half(a.at, p), half(p, q), half(q, b.at));
        let want = half(half(r, s), half(s, t));
        assert!(far(m.place([1.5, 1.0]).0, want) < 1e-9);
    }

    #[test]
    fn the_picture_does_not_break_or_bend_from_one_cell_to_the_next() {
        let m = pulled(4, 3);
        for k in 0..=40 {
            let v = 3.0 * f64::from(k) / 40.0;
            for i in 1..4 {
                let u = f64::from(i);
                let (a, before) = m.place([u - 1e-9, v]);
                let (b, after) = m.place([u, v]);
                assert!(far(a, b) < 1e-6);
                // The handles of a node are as long on both sides here, so the speed is, too.
                assert!(far(before[0], after[0]) < 1e-5, "{before:?} {after:?}");
                assert!(far(before[1], after[1]) < 1e-5);
            }
        }
    }

    #[test]
    fn ways_are_those_of_a_small_step() {
        let m = pulled(4, 3);
        let h = 1e-6;
        for [u, v] in places(4, 3) {
            let (u, v) = (u.clamp(0.01, 3.98), v.clamp(0.01, 2.98));
            let (at, ways) = m.place([u, v]);
            let x = by(sub(m.place([u + h, v]).0, at), 1.0 / h);
            let y = by(sub(m.place([u, v + h]).0, at), 1.0 / h);
            assert!(far(x, ways[0]) < 1e-2 && far(y, ways[1]) < 1e-2);
        }
    }

    #[test]
    fn more_cells_keep_the_form() {
        let m = pulled(3, 2);
        let off = |other: &Mesh| {
            let wide = f64::from(other.across) / 3.0;
            let high = f64::from(other.down) / 2.0;
            places(3, 2)
                .map(|[u, v]| far(m.place([u, v]).0, other.place([u * wide, v * high]).0))
                .fold(0.0, f64::max)
        };
        assert_eq!(m.with_cells(3, 2), m);
        // All that a new node does not know of the old form is how it twists there. That counts
        // for `s (1 - s) t (1 - t)` of a cell at most, which is a sixteenth in its middle.
        let twist = |cells: u32| {
            let h = 1e-5;
            let at =
                |k: u32, old: u32| (f64::from(k) / f64::from(cells)).clamp(h, f64::from(old) - h);
            let nodes = (0..=2 * cells).flat_map(|j| (0..=3 * cells).map(move |i| (i, j)));
            nodes
                .map(|(i, j)| {
                    let (u, v) = (at(i, 3), at(j, 2));
                    let way = |v: f64| m.place([u, v]).1[0];
                    far(way(v + h), way(v - h)) / (2.0 * h)
                })
                .fold(0.0, f64::max)
        };
        for cells in [2, 4, 8] {
            let finer = m.with_cells(3 * cells, 2 * cells);
            assert!(finer.is_well_formed());
            let (off, most) = (off(&finer), twist(cells) / f64::from(16 * cells * cells));
            assert!(off < most + 1e-6, "{cells}: {off}, and {most} at most");
        }
        let twice = m.with_cells(6, 4);
        // There and back again the nodes are the old ones.
        for (a, b) in twice.with_cells(3, 2).nodes.iter().zip(&m.nodes) {
            assert!(far(a.at, b.at) < 1e-9);
        }
        // An even one stays even, whatever the numbers are.
        let even = Mesh::even(5, 7, SIZE).with_cells(3, 2);
        assert!(even.is_like(&Mesh::even(3, 2, SIZE)));
        // A corner of the picture stays one.
        let mut bent = Mesh::even(2, 1, SIZE);
        bent.nodes[1].right = [30.0, 40.0];
        let finer = bent.with_cells(4, 1);
        let node = finer.nodes[finer.index(2, 0)];
        assert!(
            far(node.right, by(bent.nodes[1].right, 0.5)) < 1e-9,
            "{node:?}"
        );
        assert!(far(node.left, by(bent.nodes[1].left, 0.5)) < 1e-9);
    }

    #[test]
    fn half_way_between_two_meshes() {
        let (a, b) = (Mesh::even(3, 2, SIZE), pulled(3, 2));
        let half = a.between(&b, 0.5).expect("as many cells");
        for [u, v] in places(3, 2) {
            let want = between(a.place([u, v]).0, b.place([u, v]).0, 0.5);
            assert!(far(half.place([u, v]).0, want) < 1e-9);
        }
        assert_eq!(a.between(&b, 0.0).as_ref(), Some(&a));
        assert!(a.between(&Mesh::even(2, 2, SIZE), 0.5).is_none());
    }

    #[test]
    fn what_is_no_mesh_is_found_out() {
        let good = Mesh::even(2, 2, SIZE);
        let mut short = good.clone();
        short.nodes.pop();
        let mut none = good.clone();
        none.nodes[3].up[1] = f64::NAN;
        let large = Mesh {
            across: MAX_CELLS + 1,
            ..good.clone()
        };
        for bad in [Mesh::default(), short.clone(), none, large] {
            assert!(!bad.is_well_formed());
        }
        // And asking it does not stop the program.
        let _ = (short.place([1.9, 1.9]), Mesh::default().place([0.5, 0.5]));
        assert_eq!(short.with_cells(5, 5), short);
    }
}
