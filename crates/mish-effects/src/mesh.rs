// SPDX-License-Identifier: GPL-3.0-only
//! Effects whose picture lies on a mesh that is pulled out of shape: the whole layer as one patch
//! with a point at each corner and two on each edge, or as many cells as are wanted.

use crate::surface::Surface;
use crate::{Area, Category, Description, Param, ParamKind, Pass, Picture, Values, grown};
use mish_core::mesh::{Mesh, Node};

const EVERYWHERE: Area = [-1e7, -1e7, 1e7, 1e7];
/// Farther than this no picture reaches.
const FAR: f64 = 1e6;

const SHADER: &str = concat!(
    include_str!("shaders/places.wgsl"),
    include_str!("shaders/surface.wgsl")
);

const A: f64 = 1.0 / 3.0;
const B: f64 = 2.0 / 3.0;

/// The corners and the points on the edges between them, once around from the upper left.
const AROUND: [(&str, [f64; 2]); 12] = [
    ("upper_left", [0.0, 0.0]),
    ("upper_edge_left", [A, 0.0]),
    ("upper_edge_right", [B, 0.0]),
    ("upper_right", [1.0, 0.0]),
    ("right_edge_upper", [1.0, A]),
    ("right_edge_lower", [1.0, B]),
    ("lower_right", [1.0, 1.0]),
    ("lower_edge_right", [B, 1.0]),
    ("lower_edge_left", [A, 1.0]),
    ("lower_left", [0.0, 1.0]),
    ("left_edge_lower", [0.0, B]),
    ("left_edge_upper", [0.0, A]),
];

const fn point(i: usize) -> Param {
    let (id, default) = AROUND[i];
    Param::new(id, ParamKind::Point { default })
}

/// The patch between the twelve points, as a mesh of one cell.
fn patch(v: &Values) -> Mesh {
    let p = AROUND.map(|(id, _)| v.pair(id));
    let way = |from: usize, to: usize| [p[to][0] - p[from][0], p[to][1] - p[from][1]];
    let corner = |at: usize| Node {
        at: p[at],
        ..Node::default()
    };
    Mesh {
        across: 1,
        down: 1,
        nodes: vec![
            Node {
                right: way(0, 1),
                down: way(0, 11),
                ..corner(0)
            },
            Node {
                left: way(3, 2),
                down: way(3, 4),
                ..corner(3)
            },
            Node {
                right: way(9, 8),
                up: way(9, 10),
                ..corner(9)
            },
            Node {
                left: way(6, 7),
                up: way(6, 5),
                ..corner(6)
            },
        ],
    }
}

/// The mesh that leaves the layer as it is, in the picture.
fn still(v: &Values, [across, down]: [u32; 2]) -> Mesh {
    let [corner, x, y] = v.layer();
    Mesh::even(across, down, [1.0; 2]).mapped([x[0], y[0], corner[0], x[1], y[1], corner[1]])
}

fn covered(v: &Values, mesh: &Mesh, area: Area) -> Area {
    if area.iter().any(|v| v.abs() > FAR) {
        return EVERYWHERE;
    }
    let all = Surface::new(mesh, v.layer(), area).covers();
    all.map_or(EVERYWHERE, |a| grown(a, [1.0; 2]))
}

fn passes(v: &Values, mesh: Mesh) -> Vec<Pass> {
    if mesh.is_like(&still(v, [mesh.across, mesh.down])) {
        return Vec::new();
    }
    vec![Pass::on(mesh)]
}

/// One patch: the corners and two points on each edge are pulled.
pub static BEZIER_WARP: Description = Description {
    id: "bezier_warp",
    category: Category::Distort,
    params: &[
        point(0),
        point(1),
        point(2),
        point(3),
        point(4),
        point(5),
        point(6),
        point(7),
        point(8),
        point(9),
        point(10),
        point(11),
    ],
    shader: SHADER,
    covers: |v, a| covered(v, &patch(v), a),
    reads: |_, _| EVERYWHERE,
    passes: |v, _: &Picture| passes(v, patch(v)),
};

/// As many cells as are wanted, whose corners are pulled and have handles.
pub static MESH_WARP: Description = Description {
    id: "mesh_warp",
    category: Category::Distort,
    params: &[Param::new("mesh", ParamKind::Mesh { cells: [4, 4] })],
    shader: SHADER,
    covers: |v, a| covered(v, v.mesh(), a),
    reads: |_, _| EVERYWHERE,
    passes: |v, _: &Picture| passes(v, v.mesh().clone()),
};

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::value::Value;

    fn values(of: &'static Description, set: &[(&str, Value)]) -> Values {
        let get = |id: &str| set.iter().find(|(n, _)| *n == id).map(|(_, v)| v.clone());
        Values::new(of, [300.0, 200.0], get, |c| c)
    }

    #[test]
    fn nothing_happens_until_something_is_pulled() {
        let one = Picture {
            size: [300, 200],
            scale: [1.0; 2],
        };
        // Also turned, and where the layer does not begin at its origin.
        let map = [0.3, -0.4, 50.0, 0.8, 0.6, -20.0];
        for of in [&BEZIER_WARP, &MESH_WARP] {
            let v = values(of, &[]);
            assert!((of.passes)(&v, &one).is_empty(), "{}", of.id);
            let there = v.in_picture(map);
            assert!((of.passes)(&there, &one).is_empty(), "{} turned", of.id);
        }
        let v = values(&BEZIER_WARP, &[("upper_edge_left", Value::Vec2([0.0; 2]))]);
        assert_eq!((BEZIER_WARP.passes)(&v, &one).len(), 1);
    }

    #[test]
    fn the_points_are_the_corners_and_handles_of_the_patch() {
        let pulled = Value::Vec2([40.0, -30.0]);
        for (i, (id, [x, y])) in AROUND.into_iter().enumerate() {
            let v = values(&BEZIER_WARP, &[(id, pulled.clone())]);
            let p = patch(&v).patch(0, 0);
            // Its place among the control points: on the edge, clockwise.
            let on = |part: f64| (part * 3.0).round() as usize;
            assert_eq!(p[on(y)][on(x)], [40.0, -30.0], "{i}: {id}");
        }
    }
}
