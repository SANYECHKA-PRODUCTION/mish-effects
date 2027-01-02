// SPDX-License-Identifier: GPL-3.0-only
//! Draws the brush of an effect: how much of each pixel it covers.

use super::{COMMON, Engine, Held, Run, clear_only, full_view, uniform_entry};
use crate::brush::Stroke;
use wgpu::util::DeviceExt;

const BRUSH: &str = include_str!("../shaders/brush.wgsl");

/// How much is covered, and how high it is. A half has enough steps for a part of one. Not every
/// graphics card can keep the larger of two full floats.
pub(super) const COVER: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BrushU {
    r0: [f32; 4],
    r1: [f32; 4],
    pixel: [f32; 4],
    corner: [f32; 2],
    size: [f32; 2],
    softness: f32,
    flat: f32,
    pad: [f32; 2],
}

#[derive(Debug)]
pub(super) struct BrushPipe {
    layout: wgpu::BindGroupLayout,
    pipe: wgpu::RenderPipeline,
}

impl BrushPipe {
    pub fn new(d: &wgpu::Device) -> BrushPipe {
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("brush"),
            entries: &[wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..uniform_entry(0)
            }],
        });
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("brush"),
            source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{BRUSH}").into()),
        });
        let pipes = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("brush"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let most = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("brush"),
            layout: Some(&pipes),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_brush"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4,
                        1 => Float32x2,
                        2 => Float32x2
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_brush"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("STORE_HALF", 1.0)],
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format: COVER,
                    blend: Some(wgpu::BlendState {
                        color: most,
                        alpha: most,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        BrushPipe { layout, pipe }
    }
}

impl Engine {
    /// What the brush covers in a picture of this `size`, `shrink` times smaller than that of the
    /// effect.
    pub(super) fn brushed(
        &mut self,
        s: &Stroke,
        size: [u32; 2],
        shrink: u32,
        run: &mut Run<'_>,
    ) -> Held {
        let out = self.acquire(size[0], size[1], COVER, 1);
        self.brushed_on(&out, s, size, shrink, run);
        Held::Pooled(out)
    }

    /// The same in the corner of a picture that may be larger.
    pub(super) fn brushed_on(
        &mut self,
        out: &wgpu::Texture,
        s: &Stroke,
        size: [u32; 2],
        shrink: u32,
        run: &mut Run<'_>,
    ) {
        let target = full_view(out);
        self.stats.effect_passes += 1;
        run.waiting += 1;
        let to = s.to.map(|v| v / f64::from(shrink));
        let back = crate::plan::invert(&to).filter(|_| !s.pieces.is_empty());
        let Some([a, b, x, d, e, y]) = back else {
            clear_only(&mut run.enc, &target, wgpu::Color::TRANSPARENT);
            return;
        };
        let u = BrushU {
            r0: [to[0], to[1], to[2], 0.0].map(|v| v as f32),
            r1: [to[3], to[4], to[5], 0.0].map(|v| v as f32),
            pixel: [a, d, b, e].map(|v| v as f32),
            corner: [x, y].map(|v| v as f32),
            size: size.map(|n| n as f32),
            softness: s.softness as f32,
            flat: f32::from(u8::from(s.flat)),
            pad: [0.0; 2],
        };
        let device = &self.gpu.device;
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let uniform = buffer("brush", bytemuck::bytes_of(&u), wgpu::BufferUsages::UNIFORM);
        let pieces = bytemuck::cast_slice(&s.pieces);
        let pieces = buffer("brush pieces", pieces, wgpu::BufferUsages::VERTEX);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("brush"),
            layout: &self.brush.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let mut pass = run.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("brush"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.brush.pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, pieces.slice(..));
        let [w, h] = size.map(|n| n as f32);
        pass.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
        pass.draw(0..6, 0..s.pieces.len() as u32);
    }
}
