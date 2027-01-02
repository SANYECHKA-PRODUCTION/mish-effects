// SPDX-License-Identifier: GPL-3.0-only
//! Draws an effect that paints: its strokes one after the other, each over those below it.

use super::brush::COVER;
use super::{
    Engine, Held, RenderError, Run, clear_only, full_view, pipeline, tex_entry, uniform_entry,
};
use crate::effects::{Pixels, Step, size_of};
use crate::paint::Coat;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

const PAINT: &str = include_str!("../shaders/paint.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CoatU {
    color: [f32; 4],
    corner: [i32; 2],
    covered: [i32; 2],
    shrink: i32,
    how: u32,
    pad: [u32; 2],
}

#[derive(Debug)]
pub(super) struct PaintPipes {
    layout: wgpu::BindGroupLayout,
    made: HashMap<(&'static str, wgpu::TextureFormat), wgpu::RenderPipeline>,
}

impl PaintPipes {
    pub fn new(d: &wgpu::Device) -> PaintPipes {
        PaintPipes {
            layout: d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("paint"),
                entries: &[uniform_entry(0), tex_entry(1), tex_entry(2)],
            }),
            made: HashMap::new(),
        }
    }
}

/// The size of a picture that has room for so many pixels of one of this `size`. There are few such
/// sizes, so the pictures of one stroke serve the next.
fn room(pixels: [u32; 2], size: [u32; 2]) -> [u32; 2] {
    [0, 1].map(|i| pixels[i].next_power_of_two().max(64).min(size[i]))
}

impl Engine {
    /// The strokes of this step over `source`, which lies at `from`.
    pub(super) fn painted(
        &mut self,
        step: &Step,
        source: &wgpu::Texture,
        from: Pixels,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        let size = size_of(step.rect);
        let out = self.acquire(size[0], size[1], format, 1);
        // The places in the menu of the effect.
        let (inside, alone) = match step.values.choice("blend") {
            0 => (false, false),
            1 => (true, false),
            _ => (false, true),
        };
        if alone {
            clear_only(&mut run.enc, &full_view(&out), wgpu::Color::TRANSPARENT);
        } else {
            let u = CoatU {
                color: [0.0; 4],
                corner: [0, 1].map(|i| (step.rect[i] - from[i]) as i32),
                covered: [1; 2],
                shrink: 1,
                how: 0,
                pad: [0; 2],
            };
            let none = self.dummy.clone();
            self.lay(("fs_under", u), [source, &none], (&out, size), format, run);
        }
        for c in &step.coats {
            if run.cancel.is_cancelled() {
                self.release(Held::Pooled(out));
                return Err(RenderError::Cancelled);
            }
            self.coat(c, inside, (&out, size), format, run);
        }
        Ok(Held::Pooled(out))
    }

    /// Lays one stroke over `out`.
    fn coat(
        &mut self,
        c: &Coat,
        inside: bool,
        (out, size): (&wgpu::Texture, [u32; 2]),
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) {
        let [left, top, w, h] = c.rect;
        let small = [w, h].map(|n| n.div_ceil(c.shrink));
        let [cw, ch] = room(small, size);
        let cover = self.acquire(cw, ch, COVER, 1);
        self.brushed_on(&cover, &c.stroke, small, c.shrink, run);
        let [r, g, b] = c.color.unwrap_or_default();
        let u = CoatU {
            color: [r, g, b, c.opacity],
            corner: [left as i32, top as i32],
            covered: small.map(|n| n as i32),
            shrink: c.shrink as i32,
            how: match c.color {
                None => 2,
                Some(_) => inside.into(),
            },
            pad: [0; 2],
        };
        let [pw, ph] = room([w, h], size);
        let part = self.acquire(pw, ph, format, 1);
        self.lay(("fs_coat", u), [out, &cover], (&part, [w, h]), format, run);
        run.enc.copy_texture_to_texture(
            part.as_image_copy(),
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: left,
                    y: top,
                    z: 0,
                },
                ..out.as_image_copy()
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.release(Held::Pooled(cover));
        self.release(Held::Pooled(part));
        self.passed(run);
    }

    /// A pass over `size` pixels of `target`, from its corner.
    fn lay(
        &mut self,
        (entry, u): (&'static str, CoatU),
        [below, cover]: [&wgpu::Texture; 2],
        (target, size): (&wgpu::Texture, [u32; 2]),
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) {
        self.stats.effect_passes += 1;
        run.waiting += 1;
        let (device, pipes) = (&self.gpu.device, &mut self.paint);
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("paint"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let views = [below, cover, target].map(full_view);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("paint"),
            layout: &pipes.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
            ],
        });
        let layout = &pipes.layout;
        let new = || pipeline(device, PAINT, entry, &[layout], format);
        let pipe = pipes.made.entry((entry, format)).or_insert_with(new);
        let mut pass = run.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("paint"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &views[2],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let [w, h] = size.map(|n| n as f32);
        pass.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
