// SPDX-License-Identifier: GPL-3.0-only
//! Runs the effects of a layer.

use super::{
    COMMON, Engine, Held, Look, RenderError, Run, clear_only, draw, full_view, mip_levels, picture,
    tex_entry, uniform_entry,
};
use crate::effects::{EffectsPlan, Pixels, Step, size_of};
use mish_color::Conversion;
use mish_core::{Id, Time};
use mish_effects::{
    Description, FxU, INPUTS, Input, InputU, NUMBERS, Surface, VS_SURFACE, param_block, wgsl,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use wgpu::naga;
use wgpu::util::DeviceExt;

/// A pass of an effect, and what it draws into.
type Shown = (&'static Description, &'static str, wgpu::TextureFormat);

/// Which pass of which shader, and what it draws into.
type Which = (&'static str, u64, &'static str, wgpu::TextureFormat);

#[derive(Debug)]
pub(super) struct EffectPipes {
    layout: wgpu::BindGroupLayout,
    made: HashMap<Which, wgpu::RenderPipeline>,
}

impl EffectPipes {
    pub fn new(d: &wgpu::Device) -> EffectPipes {
        // A surface is placed by what the pass is told, too.
        let fx = wgpu::BindGroupLayoutEntry {
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ..uniform_entry(0)
        };
        let mut entries = vec![fx, uniform_entry(1)];
        entries.extend((0..INPUTS as u32).map(|i| tex_entry(i + 2)));
        EffectPipes {
            layout: d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("effect"),
                entries: &entries,
            }),
            made: HashMap::new(),
        }
    }
}

impl Engine {
    /// What the effects make of the layer, or of `below`: a picture that lies at the last
    /// step's place. With mip levels if it is going to be drawn smaller.
    pub(super) fn effects_source(
        &mut self,
        (layer, e): (Id, &EffectsPlan),
        below: Option<&wgpu::Texture>,
        mips: bool,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        // What is below an adjustment layer is not part of the key.
        let key = below.is_none().then_some(e.key ^ u64::from(mips));
        if let Some(t) = key.and_then(|k| self.cache.get(k)) {
            self.stats.cache_hits += 1;
            return Ok(Held::Shared(t));
        }
        let mut now = match (&e.input, below) {
            (Some(c), _) => self.render_comp(c, run)?,
            (None, Some(t)) => Held::Shared(t.clone()),
            (None, None) => Held::Shared(self.dummy.clone()),
        };
        let mut from = e.from;
        self.time(run, |c, finish| {
            c.part(finish);
        });
        for step in &e.steps {
            if run.cancel.is_cancelled() {
                self.release(now);
                return Err(RenderError::Cancelled);
            }
            let map = match &step.map {
                Some(m) => match self.render_comp(&m.comp, run) {
                    Ok(t) => Some((t, m.to)),
                    Err(e) => {
                        self.release(now);
                        return Err(e);
                    }
                },
                None => None,
            };
            let next = self.effect(step, now.tex(), from, map.as_ref(), format, run);
            if let Some((t, _)) = map {
                self.release(t);
            }
            let next = match next {
                Ok(next) => next,
                Err(e) => {
                    self.release(now);
                    return Err(e);
                }
            };
            self.release(std::mem::replace(&mut now, next));
            from = step.rect;
            if let Some(effect) = step.values.effect() {
                self.time(run, |c, finish| c.effect(layer, effect, finish));
            }
        }
        if mips && mip_levels(now.tex().width(), now.tex().height()) > 1 {
            let mipped = self.with_mips(now.tex(), format, run);
            self.release(std::mem::replace(&mut now, Held::Pooled(mipped)));
        }
        if let (Some(k), Held::Pooled(t)) = (key, &now)
            && !run.incomplete
            && self.cache_prefixes
        {
            let t = t.clone();
            self.cache.insert(k, t.clone(), e.work());
            now = Held::Shared(t);
        }
        Ok(now)
    }

    /// The picture below an adjustment layer with its effects, as large as it was.
    pub(super) fn adjusted(
        &mut self,
        (layer, e): (Id, &EffectsPlan),
        below: &wgpu::Texture,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        let all = self.effects_source((layer, e), Some(below), false, format, run)?;
        let to = e.steps.last().map_or(e.from, |s| s.rect);
        if to == e.from {
            return Ok(all);
        }
        let [w, h] = [below.width(), below.height()];
        let part = self.acquire(w, h, format, 1);
        let at = [0, 1].map(|i| (e.from[i] - to[i]).max(0) as u32);
        run.enc.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: at[0],
                    y: at[1],
                    z: 0,
                },
                ..all.tex().as_image_copy()
            },
            part.as_image_copy(),
            wgpu::Extent3d {
                width: w.min(all.tex().width() - at[0]),
                height: h.min(all.tex().height() - at[1]),
                depth_or_array_layers: 1,
            },
        );
        self.release(all);
        Ok(Held::Pooled(part))
    }

    /// One effect. `source` lies at `from`; `map` is the other layer that it reads, with the way
    /// to its pixels.
    fn effect(
        &mut self,
        step: &Step,
        source: &wgpu::Texture,
        from: Pixels,
        map: Option<&(Held, [f64; 6])>,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        let d = step.values.of();
        let params = self.uniform("effect parameters", &param_block(&step.values));
        let size = size_of(step.rect);
        // Those that a later pass still reads, and the last one.
        let mut made: Vec<Option<(Held, u32)>> = Vec::new();
        // Where the picture of what is filled begins: it is only as large as that.
        let mut begins = [0i32; 2];
        let [mx, my] = map.map_or([[0.0; 4]; 2], |(_, m)| {
            [[m[0], m[1], m[2], 0.0], [m[3], m[4], m[5], 0.0]].map(|row| row.map(|v| v as f32))
        });
        for (i, p) in step.passes.iter().enumerate() {
            if p.table {
                let input = match p.inputs.first() {
                    Some(Input::Pass(n)) => made.get(*n).and_then(Option::as_ref),
                    _ => None,
                };
                let input = input.map_or_else(|| self.dummy.clone(), |(t, _)| t.tex().clone());
                made.push(Some((self.table(step, input, format, run), 1)));
                self.release_read(&mut made, &step.passes, i);
                continue;
            }
            let shrink = p.shrink.max(1);
            let [w, h] = size.map(|n| n.div_ceil(shrink));
            if let (Some(_), Some(s)) = (&p.brush, &step.stroke) {
                made.push(Some((self.brushed(s, [w, h], shrink, run), shrink)));
                continue;
            }
            if let (Some(_), Some(shape)) = (&p.inside, &step.inside) {
                let (part, from) = self.filled(shape, size);
                begins = from;
                made.push(Some((part, 1)));
                continue;
            }
            if let Some(l) = &p.sound {
                let (row, all) = crate::heard::numbers(l, &step.sounds, run.media);
                run.incomplete |= !all;
                let drawn = l.along.as_ref().zip(step.rail.as_ref());
                made.push(Some(match drawn {
                    Some((a, r)) => {
                        let s = r.stroke(a, &row);
                        (self.brushed(&s, [w, h], shrink, run), shrink)
                    }
                    None => (Held::Shared(self.row(&row)), 1),
                }));
                continue;
            }
            // Other moments are drawn when a pass reads them, and are not kept for longer: there
            // may be dozens. The cache has them as long as there is room.
            let mut moments: Vec<(Time, Held)> = Vec::new();
            for input in &p.inputs {
                let Input::Moment(t) = input else {
                    continue;
                };
                let own = step.moments.iter().find(|(of, _)| of == t);
                let Some((_, comp)) = own.filter(|_| moments.iter().all(|(of, _)| of != t)) else {
                    continue;
                };
                match self.render_comp(comp, run) {
                    Ok(tex) => moments.push((*t, tex)),
                    Err(e) => {
                        let made = made.into_iter().flatten().map(|(t, _)| t);
                        for t in made.chain(moments.into_iter().map(|(_, t)| t)) {
                            self.release(t);
                        }
                        return Err(e);
                    }
                }
            }
            let [corner, across, down] = step.values.layer().map(|p| p.map(|v| v as f32));
            let mut u = FxU {
                size: size.map(|n| n as f32),
                scale: step.picture.scale.map(|v| v as f32),
                numbers: p.numbers,
                shrink: shrink as f32,
                linear: f32::from(u8::from(step.values.is_linear())),
                origin: step.origin.map(|v| v as f32),
                inputs: [InputU::default(); INPUTS],
                corner,
                across,
                down,
                rest: [0.0; 2],
                map_x: mx,
                map_y: my,
            };
            let mut views = Vec::new();
            for (at, input) in u.inputs.iter_mut().zip(&p.inputs) {
                let t = match input {
                    Input::Source | Input::Moment(_) => {
                        at.scale = [1.0; 2];
                        at.offset = [0, 1].map(|i| (step.rect[i] - from[i]) as f32);
                        match input {
                            Input::Moment(t) => {
                                let own = moments.iter().find(|(of, _)| of == t);
                                own.map_or(&self.dummy, |(_, tex)| tex.tex())
                            }
                            _ => source,
                        }
                    }
                    Input::Layer => map.map_or(&self.dummy, |(t, _)| t.tex()),
                    Input::Pass(n) => match made.get(*n).and_then(Option::as_ref) {
                        Some((t, shrink)) => {
                            at.scale = [1.0 / *shrink as f32; 2];
                            if step.passes[*n].inside.is_some() {
                                at.offset = begins.map(|v| -v as f32);
                            }
                            t.tex()
                        }
                        None => &self.dummy,
                    },
                };
                views.push(t.create_view(&wgpu::TextureViewDescriptor {
                    mip_level_count: Some(1),
                    ..Default::default()
                }));
            }
            views.resize_with(INPUTS, || full_view(&self.dummy));
            let uniform = self.uniform("effect", bytemuck::cast_slice(&floats(&u)));
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ];
            entries.extend(views.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry {
                binding: i as u32 + 2,
                resource: wgpu::BindingResource::TextureView(v),
            }));
            let group = self
                .gpu
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("effect"),
                    layout: &self.effects.layout,
                    entries: &entries,
                });
            let out = self.acquire(w, h, format, 1);
            self.stats.effect_passes += 1;
            run.waiting += 1;
            let target = full_view(&out);
            match step.surface.as_ref().filter(|_| p.mesh.is_some()) {
                Some(s) => self.laid(s, (d, p.entry, format), &group, &target, run),
                None => draw(
                    &mut run.enc,
                    self.effect_pipe((d, p.entry, format), super::Vertex::Whole),
                    &[&group],
                    &target,
                    wgpu::Color::TRANSPARENT,
                ),
            }
            made.push(Some((Held::Pooled(out), shrink)));
            for (_, t) in moments {
                self.release(t);
            }
            self.release_read(&mut made, &step.passes, i);
        }
        let last = made.pop().flatten();
        for (t, _) in made.into_iter().flatten() {
            self.release(t);
        }
        // The plan has no steps without passes.
        Ok(last.map_or_else(|| Held::Shared(source.clone()), |(t, _)| t))
    }

    /// Runs a pass on a surface. Around that there is nothing.
    fn laid(
        &mut self,
        s: &Surface,
        which: Shown,
        group: &wgpu::BindGroup,
        target: &wgpu::TextureView,
        run: &mut Run<'_>,
    ) {
        if s.pieces.is_empty() {
            clear_only(&mut run.enc, target, wgpu::Color::TRANSPARENT);
            return;
        }
        let pieces: Vec<[f32; NUMBERS]> = s.pieces.iter().map(|p| p.numbers()).collect();
        let desc = wgpu::util::BufferInitDescriptor {
            label: Some("pieces of a surface"),
            contents: bytemuck::cast_slice(pieces.as_flattened()),
            usage: wgpu::BufferUsages::VERTEX,
        };
        let pieces = self.gpu.device.create_buffer_init(&desc);
        let each = super::Vertex::Each(VS_SURFACE, NUMBERS as u32 / 4);
        let pipe = self.effect_pipe(which, each);
        let mut pass = run.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("surface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, pieces.slice(..));
        pass.draw(0..6 * s.steps * s.steps, 0..s.pieces.len() as u32);
    }

    /// Gives back what passes made that none after pass `i` reads: an effect of many would hold
    /// a picture for each of them.
    fn release_read(
        &mut self,
        made: &mut [Option<(Held, u32)>],
        passes: &[mish_effects::Pass],
        i: usize,
    ) {
        for (n, t) in made.iter_mut().enumerate().take(i) {
            let mut later = passes[i + 1..].iter().flat_map(|p| &p.inputs);
            if t.is_some()
                && !later.any(|input| *input == Input::Pass(n))
                && let Some((t, _)) = t.take()
            {
                self.release(t);
            }
        }
    }

    /// The colour table of an effect on a picture. A file that is not there or cannot be read
    /// leaves the colours as they are, and the frame is not worth keeping.
    fn table(
        &mut self,
        step: &Step,
        input: wgpu::Texture,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Held {
        let [w, h] = [input.width(), input.height()];
        let out = self.acquire(w, h, format, 1);
        let target = full_view(&out);
        let table = step.values.file().map(|path| Conversion::Lut {
            path: path.to_owned(),
            inverse: false,
        });
        self.stats.effect_passes += 1;
        run.waiting += 1;
        let source = picture::Source::Picture(input);
        // Not premultiplied, neither before nor after.
        let as_it_is = (1 | 1 << 4, Look::default());
        if self
            .convert_into(&source, &target, &table, as_it_is, format, run)
            .is_err()
        {
            run.incomplete = true;
            let done = self.convert_into(&source, &target, &None, as_it_is, format, run);
            debug_assert!(done.is_ok(), "nothing is read for it");
        }
        Held::Pooled(out)
    }

    /// A picture of one row that has these numbers in red.
    fn row(&self, all: &[f32]) -> wgpu::Texture {
        let px: Vec<f32> = all.iter().flat_map(|v| [*v, 0.0, 0.0, 1.0]).collect();
        let desc = wgpu::TextureDescriptor {
            label: Some("numbers"),
            size: wgpu::Extent3d {
                width: (all.len() as u32).max(1),
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        let order = wgpu::util::TextureDataOrder::LayerMajor;
        let (d, q) = (&self.gpu.device, &self.gpu.queue);
        d.create_texture_with_data(q, &desc, order, bytemuck::cast_slice(&px))
    }

    fn uniform(&self, label: &str, bytes: &[u8]) -> wgpu::Buffer {
        let d = &self.gpu.device;
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        })
    }

    fn effect_pipe(
        &mut self,
        (d, entry, format): Shown,
        vertex: super::Vertex,
    ) -> &wgpu::RenderPipeline {
        let version = mish_effects::shader_version(d);
        let pipes = &mut self.effects;
        // Those of a shader that was changed since are not needed any more.
        pipes.made.retain(|k, _| k.0 != d.id || k.1 == version);
        let device = &self.gpu.device;
        let layout = &pipes.layout;
        pipes
            .made
            .entry((d.id, version, entry, format))
            .or_insert_with(|| {
                super::pipeline_on(device, &wgsl(d), (entry, vertex), &[layout], format)
            })
    }
}

/// The uniforms as they lie in memory: all of them are floats.
fn floats(u: &FxU) -> Vec<f32> {
    let mut out = Vec::new();
    out.extend(u.size);
    out.extend(u.scale);
    out.extend(u.numbers);
    out.extend([u.shrink, u.linear]);
    out.extend(u.origin);
    for i in &u.inputs {
        out.extend(i.scale);
        out.extend(i.offset);
    }
    for v in [u.corner, u.across, u.down, u.rest] {
        out.extend(v);
    }
    out.extend(u.map_x);
    out.extend(u.map_y);
    out
}

/// Says what is wrong with a shader for this effect, if anything is.
pub fn check_shader(d: &Description, text: &str) -> Result<(), String> {
    let whole = format!("{COMMON}\n{}", mish_effects::wgsl_with(d, text));
    let module = naga::front::wgsl::parse_str(&whole).map_err(|e| e.emit_to_string(&whole))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| e.emit_to_string(&whole))?;
    // The passes that are there now have to be there still.
    let before = format!("{COMMON}\n{}", mish_effects::wgsl_with(d, d.shader));
    let before = naga::front::wgsl::parse_str(&before).map_err(|e| e.to_string())?;
    for e in &before.entry_points {
        if !module.entry_points.iter().any(|n| n.name == e.name) {
            return Err(format!("there is no {} any more", e.name));
        }
    }
    Ok(())
}

/// Looks for changed shaders in a folder, `<effect>.wgsl`, for those who write effects.
#[derive(Debug)]
pub struct ShaderFolder {
    path: PathBuf,
    seen: HashMap<&'static str, String>,
}

/// An effect whose shader was changed, and what is wrong with it if it was not taken.
pub type Reloaded = (&'static str, Result<(), String>);

impl ShaderFolder {
    pub fn new(path: impl Into<PathBuf>) -> ShaderFolder {
        ShaderFolder {
            path: path.into(),
            seen: HashMap::new(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Takes the shaders that changed since the last time. One with a mistake is reported
    /// once and the last good one stays.
    pub fn look(&mut self) -> Vec<Reloaded> {
        let mut out = Vec::new();
        for d in mish_effects::ALL.iter().copied() {
            let file = self.path.join(format!("{}.wgsl", d.id));
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let known = self.seen.get(d.id).map_or(d.shader, String::as_str);
            // Git may have written it with other line ends.
            let text = text.replace("\r\n", "\n");
            if text == known.replace("\r\n", "\n") {
                continue;
            }
            self.seen.insert(d.id, text.clone());
            let good = check_shader(d, &text);
            if good.is_ok() {
                mish_effects::replace_shader(d, text);
            }
            out.push((d.id, good));
        }
        out
    }
}
