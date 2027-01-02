// SPDX-License-Identifier: GPL-3.0-only
// Lays a stroke of paint over what is below it.

struct Coat {
    // Not premultiplied, and how strong it is.
    color: vec4<f32>,
    // Where the pixels of this picture are in the one below.
    corner: vec2<i32>,
    // How large the picture of the stroke is, and how many times smaller it was drawn.
    covered: vec2<i32>,
    shrink: i32,
    // 0 over what is below, 1 only as far as that is there, 2 takes it away.
    how: u32,
    pad: vec2<u32>,
};
@group(0) @binding(0) var<uniform> coat: Coat;
@group(0) @binding(1) var below: texture_2d<f32>;
// How much of each pixel the stroke covers, and how strong it is there.
@group(0) @binding(2) var cover: texture_2d<f32>;

fn under(pos: vec4<f32>) -> vec4<f32> {
    let c = vec2<i32>(pos.xy) + coat.corner;
    if (any(c < vec2<i32>(0)) || any(c >= vec2<i32>(textureDimensions(below)))) {
        return vec4<f32>(0.0);
    }
    return textureLoad(below, c, 0);
}

fn covered(c: vec2<i32>) -> f32 {
    let v = textureLoad(cover, clamp(c, vec2<i32>(0), coat.covered - 1), 0);
    return v.x * v.y;
}

// What is below, before the first stroke.
@fragment
fn fs_under(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return stored(under(pos));
}

@fragment
fn fs_coat(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let own = under(pos);
    var part = 0.0;
    if (coat.shrink == 1) {
        part = covered(vec2<i32>(pos.xy));
    } else {
        // Straight between the pixels of the smaller picture.
        let p = pos.xy / f32(coat.shrink) - 0.5;
        let t = fract(p);
        let k = vec2<i32>(floor(p));
        let a = mix(covered(k), covered(k + vec2<i32>(1, 0)), t.x);
        let b = mix(covered(k + vec2<i32>(0, 1)), covered(k + vec2<i32>(1, 1)), t.x);
        part = mix(a, b, t.y);
    }
    let a = clamp(part, 0.0, 1.0) * coat.color.a;
    if (coat.how == 2u) {
        return stored(own * (1.0 - a));
    }
    if (coat.how == 1u) {
        return stored(vec4<f32>(mix(own.rgb, coat.color.rgb * own.a, a), own.a));
    }
    return stored(own * (1.0 - a) + vec4<f32>(coat.color.rgb * a, a));
}
