// SPDX-License-Identifier: GPL-3.0-only
// One piece of a line, or a dab, that a round brush leaves. Where several meet the most counts: that
// is right along a line, and a little too weak in the one pixel where two edges cross.

struct Brush {
    // From the layer to the pixels of the picture.
    r0: vec4<f32>,
    r1: vec4<f32>,
    // The way on the layer from one pixel to the next: across, and down. And where the first is.
    pixel: vec4<f32>,
    corner: vec2<f32>,
    size: vec2<f32>,
    softness: f32,
    // 1 if a piece ends straight, and not round.
    straight: f32,
    pad: vec2<f32>,
};
@group(0) @binding(0) var<uniform> brush: Brush;

struct Piece {
    @builtin(position) pos: vec4<f32>,
    // On the layer.
    @location(0) @interpolate(flat) ends: vec4<f32>,
    // How high its ends are.
    @location(1) @interpolate(flat) high: vec2<f32>,
    // How far the brush reaches there.
    @location(2) @interpolate(flat) radii: vec2<f32>,
};

@vertex
fn vs_brush(@builtin(vertex_index) i: u32, @location(0) ends: vec4<f32>,
    @location(1) high: vec2<f32>, @location(2) radii: vec2<f32>) -> Piece {
    let way = ends.zw - ends.xy;
    let long = length(way);
    var along = vec2<f32>(1.0, 0.0);
    if (long > 0.0) {
        along = way / long;
    }
    // And a pixel around it for the edge.
    let out = max(radii.x, radii.y) + length(brush.pixel.xy) + length(brush.pixel.zw);
    let right = (i & 1u) == 1u;
    let below = i >= 2u && i <= 4u;
    let end = select(ends.xy - along * out, ends.zw + along * out, right);
    let at = end + vec2<f32>(-along.y, along.x) * select(-out, out, below);
    let p = vec2<f32>(dot(brush.r0.xyz, vec3<f32>(at, 1.0)), dot(brush.r1.xyz, vec3<f32>(at, 1.0)));
    let q = p / brush.size * 2.0 - 1.0;
    return Piece(vec4<f32>(q.x, -q.y, 0.0, 1.0), ends, high, radii);
}

@fragment
fn fs_brush(p: Piece) -> @location(0) vec4<f32> {
    // Counted from the pixel itself. What comes from the corners of a piece is off by hundredths of
    // a pixel, for graphics cards round those, each in its own way.
    let at = brush.corner + brush.pixel.xy * p.pos.x + brush.pixel.zw * p.pos.y;
    let way = p.ends.zw - p.ends.xy;
    let whole = dot(at - p.ends.xy, way) / max(dot(way, way), 1e-12);
    // The edge of a brush that gets wider on its way leans: what is nearest to a place lies
    // farther on by as much. One that gets wider faster than it goes has only its wider end.
    let long = max(length(way), 1e-9);
    let wider = (p.radii.y - p.radii.x) / long;
    var t = select(0.0, 1.0, wider > 0.0);
    if (abs(wider) < 1.0) {
        let beside = abs((at.x - p.ends.x) * way.y - (at.y - p.ends.y) * way.x) / long;
        t = clamp(whole + beside * wider / sqrt(1.0 - wider * wider) / long, 0.0, 1.0);
    }
    // To the piece itself, or to the line that it is a part of.
    let d = at - (p.ends.xy + way * mix(t, whole, brush.straight));
    let far = length(d);
    // How large a pixel is on the way to the edge.
    var fine = max(length(brush.pixel.xy), length(brush.pixel.zw));
    if (far > 1e-6) {
        fine = length(vec2<f32>(dot(d, brush.pixel.xy), dot(d, brush.pixel.zw))) / far;
    }
    fine = max(fine, 1e-9);
    let r = p.radii.x + (p.radii.y - p.radii.x) * t;
    let soft = r * brush.softness;
    // Half a pixel around a hard edge, and hardly anything around a soft one.
    let more = 0.5 * fine * fine / (soft + fine);
    let s = clamp((r + more - far) / (soft + 2.0 * more), 0.0, 1.0);
    // A soft edge goes over smoothly, one of a pixel is that part of it that is covered.
    var part = mix(s, s * s * (3.0 - 2.0 * s), soft / (soft + fine));
    // Thinner than a pixel it is as much weaker.
    if (2.0 * r < fine) {
        let wide = r + 0.5 * fine;
        part = part * 2.0 * r * fine / (wide * wide);
    }
    if (brush.straight > 0.5) {
        // What is between its ends, and shorter than a pixel as much less.
        let dir = way / long;
        let one = max(length(vec2<f32>(dot(dir, brush.pixel.xy), dot(dir, brush.pixel.zw))), 1e-9);
        let inside = min(whole, 1.0 - whole) * long;
        part = part * clamp(inside / one + 0.5, 0.0, 1.0) * clamp(long / one, 0.0, 1.0);
    }
    let high = select(0.0, abs(mix(p.high.x, p.high.y, t)), part > 0.0);
    return stored(vec4<f32>(part, high, 0.0, 0.0));
}
