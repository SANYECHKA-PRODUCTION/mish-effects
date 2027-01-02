// SPDX-License-Identifier: GPL-3.0-only
// After `places.wgsl`. Draws the pieces of a surface, see `surface.rs`. Each has sixteen control
// points and is divided into triangles; from where a pixel lies in one of them it is not far to where
// it lies on the surface itself.

struct Piece {
    // The control points: how far to the right, row by row, and how far down.
    @location(0) x0: vec4<f32>,
    @location(1) x1: vec4<f32>,
    @location(2) x2: vec4<f32>,
    @location(3) x3: vec4<f32>,
    @location(4) y0: vec4<f32>,
    @location(5) y1: vec4<f32>,
    @location(6) y2: vec4<f32>,
    @location(7) y3: vec4<f32>,
    // Where it begins on the layer, and how large it is, in parts of that.
    @location(8) cell: vec4<f32>,
    // What is drawn of it, 0 to 1 being the cell itself.
    @location(9) part: vec4<f32>,
};

struct Spot {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) x0: vec4<f32>,
    @location(1) @interpolate(flat) x1: vec4<f32>,
    @location(2) @interpolate(flat) x2: vec4<f32>,
    @location(3) @interpolate(flat) x3: vec4<f32>,
    @location(4) @interpolate(flat) y0: vec4<f32>,
    @location(5) @interpolate(flat) y1: vec4<f32>,
    @location(6) @interpolate(flat) y2: vec4<f32>,
    @location(7) @interpolate(flat) y3: vec4<f32>,
    @location(8) @interpolate(flat) cell: vec4<f32>,
    @location(9) on: vec2<f32>,
};

// How fast the shares of four control points change at `t`.
fn speeds(t: f32) -> vec4<f32> {
    let a = clamp(t, 0.0, 1.0);
    let s = 1.0 - a;
    return 3.0 * vec4<f32>(-s * s, s * (s - 2.0 * a), a * (2.0 * s - a), a * a);
}

// Their shares. Beyond its ends a curve goes on straight.
fn shares(t: f32) -> vec4<f32> {
    let a = clamp(t, 0.0, 1.0);
    let s = 1.0 - a;
    let there = vec4<f32>(s * s * s, 3.0 * s * s * a, 3.0 * s * a * a, a * a * a);
    return there + speeds(t) * (t - a);
}

// Where a place of the cell goes, and how far that moves for a step to the right and one down.
struct Way {
    at: vec2<f32>,
    across: vec2<f32>,
    down: vec2<f32>,
};

fn laid(x: mat4x4<f32>, y: mat4x4<f32>, on: vec2<f32>) -> Way {
    let u = shares(on.x);
    let v = shares(on.y);
    let du = speeds(on.x);
    let dv = speeds(on.y);
    let rows = vec2<f32>(dot(u * x, v), dot(u * y, v));
    let across = vec2<f32>(dot(du * x, v), dot(du * y, v));
    return Way(rows, across, vec2<f32>(dot(u * x, dv), dot(u * y, dv)));
}

// The step on the cell that moves its place by `d`.
fn back(w: Way, d: vec2<f32>) -> vec2<f32> {
    let whole = w.across.x * w.down.y - w.across.y * w.down.x;
    // Where the surface is folded there is none.
    let size = max(abs(whole), 1e-4);
    let to = vec2<f32>(d.x * w.down.y - d.y * w.down.x, w.across.x * d.y - w.across.y * d.x);
    return to / select(-size, size, whole >= 0.0);
}

@vertex
fn vs_surface(@builtin(vertex_index) i: u32, p: Piece) -> Spot {
    let n = u32(fx.numbers.x);
    let quad = i / 6u;
    // Two triangles: the upper left half, then the other one.
    let corner = vec2<u32>(26u, 52u) >> vec2<u32>(i % 6u) & vec2<u32>(1u);
    let part = vec2<f32>(vec2<u32>(quad % n, quad / n) + corner) / f32(n);
    let on = mix(p.part.xy, p.part.zw, part);
    let x = mat4x4<f32>(p.x0, p.x1, p.x2, p.x3);
    let y = mat4x4<f32>(p.y0, p.y1, p.y2, p.y3);
    let to = laid(x, y, on).at / fx.size * 2.0 - 1.0;
    let pos = vec4<f32>(to.x, -to.y, 0.0, 1.0);
    return Spot(pos, p.x0, p.x1, p.x2, p.x3, p.y0, p.y1, p.y2, p.y3, p.cell, on);
}

@fragment
fn fs_surface(s: Spot) -> @location(0) vec4<f32> {
    let p = place(s.pos);
    let x = mat4x4<f32>(s.x0, s.x1, s.x2, s.x3);
    let y = mat4x4<f32>(s.y0, s.y1, s.y2, s.y3);
    var on = s.on;
    var way = laid(x, y, on);
    for (var i = 0; i < 2; i = i + 1) {
        let nearer = on + back(way, p - way.at);
        let there = laid(x, y, nearer);
        // At a fold a step may lead away.
        if (!(distance(p, there.at) < distance(p, way.at))) {
            break;
        }
        on = nearer;
        way = there;
    }
    let seen = from_layer(s.cell.xy + on * s.cell.zw);
    // How far the picture moves from this pixel to the next one, across and down.
    let one = back(way, vec2<f32>(1.0, 0.0)) * s.cell.zw;
    let two = back(way, vec2<f32>(0.0, 1.0)) * s.cell.zw;
    let right = fx.across * one.x + fx.down * one.y;
    let below = fx.across * two.x + fx.down * two.y;
    let wide = vec2<f32>(length(right), length(below));
    // What is beyond all numbers is nowhere on the layer.
    if (!(max(wide.x, wide.y) < 1e6) || !(max(abs(seen.x), abs(seen.y)) < 1e7)) {
        return vec4<f32>(0.0);
    }
    let n = places(wide, 5.0);
    var sum = vec4<f32>(0.0);
    for (var j = 0; j < n.y; j = j + 1) {
        for (var i = 0; i < n.x; i = i + 1) {
            let to = one_of(i, j, n, wide);
            var there = on;
            if (any(to != vec2<f32>(0.0))) {
                // The surface is bent within a pixel, too: straight on, then one step back to it.
                there = on + back(way, to);
                there = there + back(way, p + to - laid(x, y, there).at);
            }
            sum = sum + at0(from_layer(s.cell.xy + there * s.cell.zw));
        }
    }
    return finished(sum / f32(n.x * n.y));
}
