// SPDX-License-Identifier: GPL-3.0-only
//! Drawing shapes and masks: coverage is computed on the CPU and uploaded, the rest is
//! done on the GPU. Finished pictures stay in the engine's cache.

use super::{Engine, Held, Run, clear_only, draw, full_view, pipeline, tex_entry, uniform_entry};
use super::{letters, stamps};
use crate::plan::Key;
use crate::vector::{Fill, Filled, MaskItem, MaskPlan, ShapePlan, feather_weights};
use mish_core::drawing::{FillRule, LineCap, LineJoin};
use mish_core::value::Gradient;
use mish_vector::feather::soften;
use mish_vector::geometry::{Line, largest_scale, outline};
use mish_vector::kurbo::Affine;
use mish_vector::{Coverage, Part, TILE, Tiles, coverage, coverage_in_tiles};
use wgpu::util::DeviceExt;

const VECTOR: &str = include_str!("../shaders/vector.wgsl");

/// Masks are numbers of full precision, whatever the project works in.
const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// The numbers of the tiles of a coverage.
const PLACES: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;

/// Tiles in a row of the texture with the pixels of tiles: each is a run of its pixels, so
/// they are handed on as they lie.
// NOTE: the shader knows this number and the side of a tile (`covered` in vector.wgsl).
const IN_A_ROW: usize = 16;

/// The bit of the flags that says whether the coverage is in tiles.
fn in_tiles(places: &Option<impl Sized>) -> u32 {
    u32::from(places.is_some()) << 4
}

/// Colours of a gradient that are worked out; between them it is straight.
const RAMP: usize = 2048;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct VectorU {
    kind: u32,
    flags: u32,
    reach: u32,
    pad: u32,
    origin: [i32; 2],
    opacity: f32,
    base: f32,
    color: [f32; 4],
    r0: [f32; 4],
    r1: [f32; 4],
    weights: [[f32; 4]; 8],
}

#[derive(Debug)]
pub(super) struct VectorPipes {
    layout: wgpu::BindGroupLayout,
    /// By the format it paints on.
    paint: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    soften: wgpu::RenderPipeline,
    join: wgpu::RenderPipeline,
    /// For a coverage that is not in tiles.
    no_places: wgpu::Texture,
}

/// A coverage on the GPU.
struct Cover {
    pixels: wgpu::Texture,
    /// The numbers of its tiles, if `pixels` are those of tiles.
    places: Option<wgpu::Texture>,
    origin: [i32; 2],
}

/// What a mask covers: in tiles, unless its edge was made soft point by point.
enum Covered {
    Pixels(Coverage),
    Tiles(Tiles),
}

impl VectorPipes {
    pub fn new(d: &wgpu::Device) -> VectorPipes {
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vector"),
            entries: &[
                uniform_entry(0),
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let no_places = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("no tiles"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PLACES,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        VectorPipes {
            no_places,
            soften: pipeline(d, VECTOR, "fs_soften", &[&layout], MASK),
            join: pipeline(d, VECTOR, "fs_join", &[&layout], MASK),
            paint: Vec::new(),
            layout,
        }
    }

    fn paint(&mut self, d: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        if let Some((_, p)) = self.paint.iter().find(|(f, _)| *f == format) {
            return p.clone();
        }
        let p = pipeline(d, VECTOR, "fs_paint", &[&self.layout], format);
        self.paint.push((format, p.clone()));
        p
    }
}

/// The rows of a map as the shader takes them.
pub(super) fn rows(a: Affine) -> ([f32; 4], [f32; 4]) {
    let c = a.as_coeffs().map(|v| v as f32);
    ([c[0], c[2], c[4], 0.0], [c[1], c[3], c[5], 0.0])
}

impl Engine {
    fn upload(&self, c: &Coverage) -> Cover {
        Cover {
            pixels: self.texture(MASK, c.width, c.height, bytemuck::cast_slice(&c.data)),
            places: None,
            origin: [c.x, c.y],
        }
    }

    /// Only the tiles with an edge in them go as pixels: of a figure as large as the frame
    /// that is a few hundredths of what all of its pixels would be.
    fn upload_tiles(&self, mut t: Tiles) -> Cover {
        let side = TILE * TILE * IN_A_ROW;
        let rows = (t.edges.len().div_ceil(side)).max(1);
        let down = t.index.len() / t.across;
        let most = self.gpu.device.limits().max_texture_dimension_2d as usize;
        if rows.max(t.across).max(down) > most {
            // More edges than a texture has rows: a picture of noise, as large as they come.
            return self.upload(&t.dense());
        }
        t.edges.resize(rows * side, 0.0);
        let places = bytemuck::cast_slice(&t.index);
        Cover {
            pixels: self.texture(MASK, side, rows, bytemuck::cast_slice(&t.edges)),
            places: Some(self.texture(PLACES, t.across, down, places)),
            origin: [t.x, t.y],
        }
    }

    fn texture(
        &self,
        format: wgpu::TextureFormat,
        w: usize,
        h: usize,
        data: &[u8],
    ) -> wgpu::Texture {
        self.gpu.device.create_texture_with_data(
            &self.gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("coverage"),
                size: wgpu::Extent3d {
                    width: w as u32,
                    height: h as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            data,
        )
    }

    fn vector_pass(
        &self,
        pipe: &wgpu::RenderPipeline,
        u: &VectorU,
        textures: [Option<&wgpu::Texture>; 3],
        places: Option<&wgpu::Texture>,
        target: &wgpu::Texture,
        run: &mut Run<'_>,
    ) {
        let d = &self.gpu.device;
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vector"),
            contents: bytemuck::bytes_of(u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let views = textures.map(|t| full_view(t.unwrap_or(&self.dummy)));
        let places = full_view(places.unwrap_or(&self.vector.no_places));
        let texture = |i: usize| wgpu::BindGroupEntry {
            binding: i as u32 + 1,
            resource: wgpu::BindingResource::TextureView(&views[i]),
        };
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vector"),
            layout: &self.vector.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                },
                texture(0),
                texture(1),
                texture(2),
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&places),
                },
            ],
        });
        let clear = wgpu::Color::TRANSPARENT;
        draw(&mut run.enc, pipe, &[&group], &full_view(target), clear);
    }

    /// The shapes of a layer as one picture. One paint is written in the working format;
    /// several are written one over the other, and halves would be rounded every time, so
    /// they get full precision.
    pub(super) fn shape_source(
        &mut self,
        plan: &ShapePlan,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Held {
        let format = match plan.items.len() {
            0 | 1 => format,
            _ => wgpu::TextureFormat::Rgba32Float,
        };
        let key = plan.key ^ format_salt(format);
        if let Some(t) = self.cache.get(key) {
            self.stats.cache_hits += 1;
            return Held::Shared(t);
        }
        let g = &plan.grid;
        let pipe = self.vector.paint(&self.gpu.device, format);
        let clip = [0, 0, g.width as i32, g.height as i32];
        let mut done: Option<wgpu::Texture> = None;
        // A few at a time, so that a drawing of many shapes does not fill the memory.
        let covered = plan.items.chunks(workers()).flat_map(|some| {
            let all = coverages(some, g.to_px, clip);
            some.iter().zip(all)
        });
        for (item, c) in covered {
            // Nobody wants it any more: what there is of it goes no further and is not kept.
            if run.cancel.is_cancelled() {
                run.incomplete = true;
                break;
            }
            let size = [g.width, g.height];
            let pixels = match &item.fill {
                Fill::Pictures(all) => {
                    let to = stamps::Into {
                        engine: &*self.color,
                        conversion: all.conversion.as_ref(),
                        linear: all.linear,
                    };
                    Some(stamps::draw(&all.stamps, g.to_px, size, &to))
                }
                Fill::Letters(all) => Some(letters::draw(all, g.to_px, size)),
                _ => None,
            };
            let (mut u, cover, ramp) = if let Some(s) = pixels {
                let Some(s) = s else { continue };
                let format = wgpu::TextureFormat::Rgba32Float;
                let t = self.texture(format, s.width, s.height, bytemuck::cast_slice(&s.data));
                let u = VectorU {
                    kind: 3,
                    opacity: item.opacity as f32,
                    origin: [s.x, s.y],
                    ..VectorU::default()
                };
                (u, None, Some(t))
            } else {
                let Some(c) = c else { continue };
                let cover = self.upload_tiles(c);
                let (mut u, ramp) = self.paint_of(item);
                u.origin = cover.origin;
                (u, Some(cover), ramp)
            };
            let places = cover.as_ref().and_then(|c| c.places.as_ref());
            u.flags = u32::from(done.is_some()) | in_tiles(&places);
            let next = self.acquire(g.width, g.height, format, 1);
            let pixels = cover.as_ref().map(|c| &c.pixels);
            let textures = [pixels, done.as_ref(), ramp.as_ref()];
            self.vector_pass(&pipe, &u, textures, places, &next, run);
            self.passed(run);
            if let Some(old) = done.replace(next) {
                self.release(Held::Pooled(old));
            }
        }
        let t = done.unwrap_or_else(|| {
            let t = self.acquire(g.width, g.height, format, 1);
            clear_only(&mut run.enc, &full_view(&t), wgpu::Color::TRANSPARENT);
            t
        });
        if run.cancel.is_cancelled() {
            return Held::Pooled(t);
        }
        let work = crate::plan::drawing_work(t.width(), t.height(), plan.items.len());
        self.cache.insert(key, t.clone(), work);
        Held::Shared(t)
    }

    fn paint_of(&self, item: &Filled) -> (VectorU, Option<wgpu::Texture>) {
        let mut u = VectorU {
            opacity: item.opacity as f32,
            ..VectorU::default()
        };
        match &item.fill {
            Fill::Color(c) => {
                u.color = c.map(|v| v as f32);
                (u, None)
            }
            Fill::Gradient {
                radial,
                stops,
                linear,
                to_unit,
            } => {
                u.kind = 1 + u32::from(*radial);
                (u.r0, u.r1) = rows(*to_unit);
                let ramp = ramp(stops, *linear);
                let format = wgpu::TextureFormat::Rgba32Float;
                let t = self.texture(format, RAMP, 1, bytemuck::cast_slice(&ramp));
                (u, Some(t))
            }
            // They have no paint, only pixels.
            Fill::Pictures(_) | Fill::Letters(_) => (u, None),
        }
    }

    /// How much of each pixel of a picture is inside one of these areas: a picture of the part that has
    /// something, and where that begins.
    pub(super) fn filled(
        &mut self,
        shape: &crate::effects::Shape,
        size: [u32; 2],
    ) -> (Held, [i32; 2]) {
        let part = |path| Part {
            path,
            rule: FillRule::NonZero,
        };
        let parts: Vec<Part<'_>> = shape.paths.iter().map(part).collect();
        let clip = [0, 0, size[0] as i32, size[1] as i32];
        match coverage(&parts, shape.to, clip, |i| i.iter().any(|i| *i)) {
            Some(c) => (Held::Shared(self.upload(&c).pixels), [c.x, c.y]),
            None => (Held::Shared(self.dummy.clone()), [i32::MIN / 4; 2]),
        }
    }

    /// The masks of a layer put together: how much is left of each pixel.
    pub(super) fn mask_picture(&mut self, plan: &MaskPlan, run: &mut Run<'_>) -> Held {
        if let Some(t) = self.cache.get(plan.key) {
            self.stats.cache_hits += 1;
            return Held::Shared(t);
        }
        let g = &plan.grid;
        let mut done: Option<wgpu::Texture> = None;
        for item in &plan.items {
            if run.cancel.is_cancelled() {
                run.incomplete = true;
                break;
            }
            let grid = item.soft.map_or(*g, |(s, _)| s);
            let cover = mask_coverage(item, grid.to_px, [grid.width, grid.height]);
            let cover = cover.map(|c| match c {
                Covered::Pixels(c) => self.upload(&c),
                Covered::Tiles(t) => self.upload_tiles(t),
            });
            let mut origin = cover.as_ref().map_or([0; 2], |c| c.origin);
            // In tiles until a pass has made plain pixels of it.
            let mut places = cover.as_ref().and_then(|c| c.places.clone());
            let covered = cover.is_some();
            // Without coverage the mask is empty: one pixel of nothing, looked up nowhere.
            let mut mask = Held::Shared(match cover {
                Some(c) => c.pixels,
                None => self.dummy.clone(),
            });
            if let (Some((s, width)), true) = (&item.soft, covered) {
                let soft = width.iter().map(|wide| feather_weights(*wide)).enumerate();
                let mut passes: Vec<_> = soft.filter(|(_, weights)| weights.len() > 1).collect();
                // A soft edge looks every pixel up many times, and a look into tiles is two
                // into textures: they are laid out as plain pixels first, one look for each.
                if places.is_some() && !passes.is_empty() {
                    passes.insert(0, (0, vec![1.0]));
                }
                for (axis, weights) in passes {
                    let from = places.take();
                    let mut u = VectorU {
                        flags: ((axis as u32) << 3) | in_tiles(&from),
                        reach: weights.len() as u32,
                        origin,
                        ..VectorU::default()
                    };
                    for (i, w) in weights.iter().enumerate() {
                        u.weights[i / 4][i % 4] = *w;
                    }
                    let next = self.acquire(s.width, s.height, MASK, 1);
                    let pipe = self.vector.soften.clone();
                    let textures = [Some(mask.tex()), None, None];
                    self.vector_pass(&pipe, &u, textures, from.as_ref(), &next, run);
                    self.passed(run);
                    self.release(std::mem::replace(&mut mask, Held::Pooled(next)));
                    origin = [0; 2];
                }
            }
            if !covered {
                origin = [i32::MAX / 2; 2];
            }
            let mut u = VectorU {
                kind: item.mode as u32,
                flags: u32::from(done.is_some())
                    | u32::from(item.inverted) << 1
                    | u32::from(item.soft.is_some() && covered) << 2
                    | in_tiles(&places),
                origin,
                opacity: item.opacity as f32,
                base: plan.base as f32,
                ..VectorU::default()
            };
            (u.r0, u.r1) = rows(grid.to_px * g.to_px.inverse());
            let next = self.acquire(g.width, g.height, MASK, 1);
            let pipe = self.vector.join.clone();
            let textures = [Some(mask.tex()), done.as_ref(), None];
            self.vector_pass(&pipe, &u, textures, places.as_ref(), &next, run);
            self.passed(run);
            self.release(mask);
            if let Some(old) = done.replace(next) {
                self.release(Held::Pooled(old));
            }
        }
        // There is at least one, or there would be no plan.
        let t = match done {
            Some(t) if run.cancel.is_cancelled() => return Held::Pooled(t),
            Some(t) => t,
            None => return Held::Shared(self.dummy.clone()),
        };
        let work = crate::plan::drawing_work(t.width(), t.height(), 1);
        self.cache.insert(plan.key, t.clone(), work);
        Held::Shared(t)
    }
}

/// How many coverages are computed side by side.
pub(super) fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
}

/// What each of the shapes covers, none for one out of sight.
fn coverages(items: &[Filled], to_px: Affine, clip: [i32; 4]) -> Vec<Option<Tiles>> {
    let one = |item: &Filled| {
        let part = Part {
            path: &item.outline,
            rule: if item.even_odd {
                FillRule::EvenOdd
            } else {
                FillRule::NonZero
            },
        };
        coverage_in_tiles(&[part], to_px, clip, |i| i[0])
    };
    // Threads cost more than small drawings do.
    let area = i64::from(clip[2]) * i64::from(clip[3]);
    if items.len() < 2 || area < 512 * 512 {
        return items.iter().map(one).collect();
    }
    std::thread::scope(|s| {
        let all: Vec<_> = items.iter().map(|i| s.spawn(move || one(i))).collect();
        let done = all.into_iter().map(|t| match t.join() {
            Ok(c) => c,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        done.collect()
    })
}

fn format_salt(format: wgpu::TextureFormat) -> u64 {
    let mut k = Key::new();
    k.str(&format!("{format:?}"));
    k.finish()
}

/// What a mask covers, soft where its vertices say so.
fn mask_coverage(item: &MaskItem, to_px: Affine, size: [u32; 2]) -> Option<Covered> {
    let clip = [0, 0, size[0] as i32, size[1] as i32];
    match &item.edge {
        // Out of sight there is no path left.
        Some(edge) if !item.path.is_empty() => {
            let hard = hard_coverage(item, to_px, |parts, inside| {
                coverage(parts, to_px, clip, inside)
            });
            soften(edge, item.expansion, hard, to_px, clip).map(Covered::Pixels)
        }
        _ => {
            let hard = hard_coverage(item, to_px, |parts, inside| {
                coverage_in_tiles(parts, to_px, clip, inside)
            });
            hard.map(Covered::Tiles)
        }
    }
}

/// What a mask covers with a hard edge, grown or shrunk by its expansion. `cover` works out
/// what is inside of paths, as pixels or as tiles.
fn hard_coverage<C>(
    item: &MaskItem,
    to_px: Affine,
    cover: impl Fn(&[Part<'_>], fn(&[bool]) -> bool) -> Option<C>,
) -> Option<C> {
    let of = |path| Part {
        path,
        rule: FillRule::NonZero,
    };
    let path = of(&item.path);
    let grow = item.expansion;
    if grow == 0.0 {
        return cover(&[path], |i| i[0]);
    }
    // Everything within that distance of the path itself.
    let line = Line {
        width: 2.0 * grow.abs(),
        cap: LineCap::Round,
        join: LineJoin::Round,
        ..Line::default()
    };
    let edge = outline(&item.path, &line, largest_scale(to_px));
    let parts = [path, of(&edge)];
    if grow > 0.0 {
        cover(&parts, |i| i[0] || i[1])
    } else {
        cover(&parts, |i| i[0] && !i[1])
    }
}

/// The colours of a gradient from its start to its end, premultiplied, in working space.
fn ramp(stops: &Gradient, linear: bool) -> Vec<[f32; 4]> {
    let color = |i: usize| {
        let [r, g, b, a] = stops.color_at(i as f64 / (RAMP - 1) as f64);
        let a = a.clamp(0.0, 1.0);
        let of = |v: f64| if linear { mish_color::srgb_to_linear(v) } else { v } * a;
        [of(r), of(g), of(b), a].map(|v| v as f32)
    };
    (0..RAMP).map(color).collect()
}
