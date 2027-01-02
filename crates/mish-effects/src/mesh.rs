// SPDX-License-Identifier: GPL-3.0-only
//! Effects whose picture lies on a mesh that is pulled out of shape: the whole layer as one patch
//! with a point at each corner and two on each edge, or as many cells as are wanted.

use crate::surface::Surface;
use crate::{Area, Category, Description, Param, ParamKind, Pass, Picture, Values, grown};
use mish_core::mesh::{Mesh, Node};
use mish_core::value::Value;

const EVERYWHERE: Area = [-1e7, -1e7, 1e7, 1e7];
/// Farther than this no picture reaches.
const FAR: f64 = 1e6;

/// The one parameter of [`MESH_WARP`].
const MESH: &str = "mesh";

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
fn patch(p: [[f64; 2]; 12]) -> Mesh {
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

/// The way back from there.
fn points(m: &Mesh) -> Option<[[f64; 2]; 12]> {
    let [a, b, d, c] = m.nodes[..] else {
        return None;
    };
    let end = |n: Node, way: [f64; 2]| [n.at[0] + way[0], n.at[1] + way[1]];
    Some([
        a.at,
        end(a, a.right),
        end(b, b.left),
        b.at,
        end(b, b.down),
        end(c, c.up),
        c.at,
        end(c, c.left),
        end(d, d.right),
        d.at,
        end(d, d.up),
        end(a, a.down),
    ])
}

/// The mesh that an effect of this kind lays the layer on, made of its parameters. None for one that
/// has no mesh, and for one that lacks a parameter.
pub fn mesh_of(kind: &str, get: impl Fn(&str) -> Option<Value>) -> Option<Mesh> {
    if kind == MESH_WARP.id {
        return match get(MESH) {
            Some(Value::Mesh(m)) if m.is_well_formed() => Some(m),
            _ => None,
        };
    }
    if kind != BEZIER_WARP.id {
        return None;
    }
    let mut all = [[0.0; 2]; 12];
    for (to, (id, _)) in all.iter_mut().zip(AROUND) {
        let Some(Value::Vec2(at)) = get(id) else {
            return None;
        };
        *to = at;
    }
    Some(patch(all))
}

/// The parameters that an effect of this kind has for such a mesh.
pub fn params_of(kind: &str, mesh: Mesh) -> Vec<(&'static str, Value)> {
    if kind == MESH_WARP.id {
        return vec![(MESH, Value::Mesh(mesh))];
    }
    let all = points(&mesh).filter(|_| kind == BEZIER_WARP.id);
    let named = |all: [[f64; 2]; 12]| AROUND.into_iter().zip(all);
    let all = all.into_iter().flat_map(named);
    all.map(|((id, _), at)| (id, Value::Vec2(at))).collect()
}

/// The mesh that leaves the layer as it is, in the picture.
fn still(v: &Values, [across, down]: [u32; 2]) -> Mesh {
    let [corner, x, y] = v.layer();
    Mesh::even(across, down, [1.0; 2]).mapped([x[0], y[0], corner[0], x[1], y[1], corner[1]])
}

fn pulled(v: &Values) -> Mesh {
    patch(AROUND.map(|(id, _)| v.pair(id)))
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
    covers: |v, a| covered(v, &pulled(v), a),
    reads: |_, _| EVERYWHERE,
    passes: |v, _: &Picture| passes(v, pulled(v)),
};

/// As many cells as are wanted, whose corners are pulled and have handles.
pub static MESH_WARP: Description = Description {
    id: "mesh_warp",
    category: Category::Distort,
    params: &[Param::new(MESH, ParamKind::Mesh { cells: [4, 4] })],
    shader: SHADER,
    covers: |v, a| covered(v, v.mesh(), a),
    reads: |_, _| EVERYWHERE,
    passes: |v, _: &Picture| passes(v, v.mesh().clone()),
};

#[cfg(test)]
mod tests {
    use super::*;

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
            let p = pulled(&v).patch(0, 0);
            // Its place among the control points: on the edge, clockwise.
            let on = |part: f64| (part * 3.0).round() as usize;
            assert_eq!(p[on(y)][on(x)], [40.0, -30.0], "{i}: {id}");
        }
    }

    #[test]
    fn a_mesh_becomes_the_parameters_it_is_made_of() {
        for of in [&BEZIER_WARP, &MESH_WARP] {
            let mut i = 0.0;
            let set: Vec<(&str, Value)> = of
                .params
                .iter()
                .map(|p| {
                    i += 1.0;
                    let other = Value::Vec2([i * 7.0, 100.0 - i]);
                    match p.default_value([300.0, 200.0]) {
                        Value::Vec2(_) => (p.id, other),
                        own => (p.id, own),
                    }
                })
                .collect();
            let get = |id: &str| set.iter().find(|(n, _)| *n == id).map(|(_, v)| v.clone());
            let mesh = mesh_of(of.id, get).expect("it has one");
            assert_eq!(params_of(of.id, mesh), set);
            assert_eq!(mesh_of(of.id, |_| None), None);
        }
        let even = Mesh::even(1, 1, [1.0; 2]);
        assert!(mesh_of("tint", |_| Some(Value::Mesh(even.clone()))).is_none());
        assert!(params_of("tint", even).is_empty());
    }
}
