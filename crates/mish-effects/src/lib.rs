// SPDX-License-Identifier: GPL-3.0-only
//! Built-in effects.
//!
//! An effect is one [`Description`]: its parameters, how far it reaches, its passes and its
//! shader. All else follows from that: the properties with their keyframes, the controls, the
//! shader's uniforms, the tests with random parameters and the page in docs/EFFECTS.md.
//!
//! A new effect is a file here, a shader in `shaders/`, a line in [`ALL`], its names in
//! `mish-app/i18n/{en,ru}/effects.ftl`, and a test against its formula or a reference image.
#![forbid(unsafe_code)]

mod bend;
mod blur;
mod blurs;
mod cards;
mod channel;
mod color;
mod control;
mod curve;
mod draw;
mod enlarge;
mod flow;
mod generate;
mod grade;
mod grain;
mod iris;
mod key;
mod lens;
mod light;
mod live;
mod marks;
mod matte;
mod median;
mod mesh;
mod modes;
mod motion;
mod noise;
mod outline;
#[cfg(any(test, feature = "probe"))]
mod probe;
mod shader;
mod shades;
mod shutter;
mod soft;
mod sound;
mod surface;
mod time;
mod tint;
mod tones;
mod values;
mod warp;
mod wipes;
mod written;

pub use curve::POINTS;
#[cfg(any(test, feature = "probe"))]
pub use flow::SHOWN;
pub use flow::{BETWEEN, NEXT};
pub use key::{COLOURS, shows_colours};
pub use live::{replace_shader, shader_text, shader_version};
pub use mesh::{mesh_of, params_of};
pub use modes::MODE_NAMES;
#[cfg(any(test, feature = "probe"))]
pub use probe::PROBE;
pub use shader::{FxU, INPUTS, InputU, param_block, wgsl, wgsl_with};
pub use sound::{Along, Listen, RATE, Style};
pub use surface::{NUMBERS, Piece, Surface, VS_SURFACE};
pub use values::{Chosen, Clock, OUTLINE, Picture, Shape, Values};

use mish_core::mesh::Mesh;
use mish_core::property::{PropGroup, Property};
use mish_core::value::{BezierPath, Value, ValueKind};
use mish_core::{Id, Time};

/// The effects there are, by category and name.
pub static ALL: &[&Description] = &[
    &soft::BOX,
    &soft::CHANNEL,
    &blurs::DIRECTIONAL,
    &blurs::GAUSSIAN,
    &lens::LENS,
    &blurs::MAP,
    &blurs::SHARPEN,
    &blurs::SPIN,
    &soft::SURFACE,
    &blurs::ZOOM,
    &channel::CHANNEL_SPACE,
    &channel::CHANNELS,
    &channel::INVERT,
    &channel::LAYER_MATTE,
    &channel::UNMULT,
    &tones::AUTO,
    &shades::BLACK_WHITE,
    &shades::BRIGHTNESS_CONTRAST,
    &shades::CHANGE_COLOR,
    &shades::CHANNEL_MIXER,
    &color::COLOR_BALANCE,
    &shades::COLOR_CYCLE,
    &color::CURVES,
    &tones::EQUALIZE,
    &color::EXPOSURE,
    &shades::GAMMA_GAIN,
    &grade::GRADE,
    &color::HUE_SATURATION,
    &shades::LEAVE_COLOR,
    &color::LEVELS,
    &color::LUT,
    &color::PHOTO_FILTER,
    &shades::REPLACE_COLOR,
    &shades::SELECTIVE_COLOR,
    &tones::SHADOWS_HIGHLIGHTS,
    &tint::TINT,
    &color::TRITONE,
    &shades::VIBRANCE,
    &control::ANGLE,
    &control::CHECKBOX,
    &control::COLOR,
    &control::MENU,
    &control::LAYER,
    &control::POINT,
    &control::SLIDER,
    &bend::BEND,
    &mesh::BEZIER_WARP,
    &warp::BULGE,
    &warp::CORNER_PIN,
    &warp::DISPLACEMENT_MAP,
    &enlarge::ENLARGE,
    &warp::LENS_DISTORTION,
    &warp::MAGNIFY,
    &mesh::MESH_WARP,
    &motion::MIRROR,
    &motion::MOTION_TILE,
    &motion::OFFSET,
    &warp::POLAR,
    &outline::RESHAPE,
    &warp::RIPPLE,
    &shutter::ROLLING_SHUTTER,
    &outline::SMEAR,
    &warp::SPHERIZE,
    &motion::TRANSFORM,
    &warp::TURBULENT_DISPLACE,
    &warp::TWIRL,
    &warp::WAVE,
    &draw::BEAM,
    &draw::CELLS,
    &draw::CHECKERBOARD,
    &draw::ELLIPSE,
    &generate::FILL,
    &generate::FOUR_COLORS,
    &generate::GRADIENT,
    &draw::GRID,
    &draw::LENS_FLARE,
    &draw::LIGHTNING,
    &draw::MASK_STROKE,
    &written::NUMBERS,
    &marks::RINGS,
    &marks::RUNNING_LIGHTS,
    &marks::SCRIBBLE,
    &sound::SPECTRUM,
    &sound::WAVE,
    &written::TIMECODE,
    &marks::WRITE_ON,
    &key::COLOR_KEY,
    &key::CRYPTOMATTE,
    &key::DIFFERENCE_KEY,
    &key::LUMA_KEY,
    &matte::MATTE_CLEAN,
    &matte::MATTE_EDGE,
    &matte::MATTE_STEADY,
    &key::RANGE_KEY,
    &key::SCREEN_KEY,
    &key::SPILL,
    &noise::CURL_NOISE,
    &median::DUST_AND_SCRATCHES,
    &noise::FRACTAL_NOISE,
    &grain::GRAIN,
    &grain::MATCH_GRAIN,
    &median::MEDIAN,
    &grain::NOISE,
    &grain::REMOVE_GRAIN,
    &noise::TURBULENT_NOISE,
    &light::DROP_SHADOW,
    &light::GLOW,
    &time::ECHO,
    &flow::MOTION,
    &time::POSTERIZE_TIME,
    &time::TIME_DISPLACEMENT,
    &wipes::BLINDS,
    &wipes::BLOCK_DISSOLVE,
    &cards::CARDS,
    &wipes::GRADIENT,
    &iris::IRIS,
    &wipes::LINEAR,
    &wipes::RADIAL,
];

/// The description of the effect that a project calls `kind`.
pub fn find(kind: &str) -> Option<&'static Description> {
    #[cfg(any(test, feature = "probe"))]
    if kind == PROBE.id {
        return Some(&PROBE);
    }
    #[cfg(any(test, feature = "probe"))]
    if kind == SHOWN.id {
        return Some(&SHOWN);
    }
    ALL.iter().find(|d| d.id == kind).copied()
}

/// Left, top, right and bottom.
pub type Area = [f64; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Blur,
    Channel,
    Color,
    /// They only hold values for expressions, and may be on a layer without a picture.
    Control,
    Distort,
    Generate,
    /// They make parts of the layer transparent by its colours.
    Key,
    Noise,
    Stylize,
    /// They read other moments of the layer.
    Time,
    Transition,
}

impl Category {
    /// The end of its key in the translations, `effects-category-<name>`.
    pub fn name(self) -> &'static str {
        match self {
            Category::Blur => "blur",
            Category::Channel => "channel",
            Category::Color => "color",
            Category::Control => "control",
            Category::Distort => "distort",
            Category::Generate => "generate",
            Category::Key => "key",
            Category::Noise => "noise",
            Category::Stylize => "stylize",
            Category::Time => "time",
            Category::Transition => "transition",
        }
    }
}

/// What the number of a parameter counts, and what the shader gets for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// The number as it is: `f32`.
    None,
    /// Parts of the whole: 100 comes as an `f32` of 1.
    Percent,
    /// Degrees that are no direction on the layer, for a hue: an `f32` in radians. Unlike
    /// [`ParamKind::Angle`] they do not turn with it.
    Degrees,
    /// Degrees that go on counting, for what has another look after a whole turn: an `f32` in
    /// turns, 720 comes as 2.
    Turns,
    /// Pixels of the layer. They come as a `vec2<f32>`, the pixels of the picture that is
    /// worked on across and down: it may be of half the size, or its pixels not square.
    Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamKind {
    Number {
        default: f64,
        /// It never leaves this range: what is beyond, typed or between keyframes, counts as
        /// its end. All in it must give a picture without a NaN.
        range: [f64; 2],
        /// What a slider goes over.
        slider: [f64; 2],
        unit: Unit,
    },
    /// Degrees clockwise, any number of turns. An `f32` in radians.
    Angle { default: f64 },
    /// A place on the layer. The default is in parts of its size, `[0.5, 0.5]` the middle. A
    /// `vec2<f32>` in pixels of the picture.
    Point { default: [f64; 2] },
    /// A `vec4<f32>` in the working space, not premultiplied.
    Color { default: [f64; 4] },
    /// A `u32` of 0 or 1.
    Switch { default: bool },
    /// One of several by its place in the list, a `u32`. The list may get longer, but what is
    /// in it keeps its place: projects store the number.
    Menu {
        default: u32,
        items: &'static [&'static str],
    },
    /// What becomes of the numbers from 0 to 1: a smooth line through at most [`POINTS`]
    /// points, a path whose tangents do not count. A new one changes nothing. The shader calls
    /// `along_<id>(x)`.
    Curve,
    /// How the layer is pulled out of shape, a mesh in its pixels. A new one changes nothing and has
    /// this many cells across and down. An effect has one at most; the shader does not see it, and a
    /// pass draws on it with [`Pass::on`].
    Mesh { cells: [u32; 2] },
    /// A place on a colour wheel, in percent of its radius from the middle: to the right and up.
    /// Red is on the right, and the hues go round against the clock. A `vec2<f32>` that is at
    /// most 1 long.
    Wheel,
    /// The path of a colour table that [`Pass::table`] applies. An effect has one at most, and
    /// it is called [`FILE`](mish_core::effect::FILE). The shader does not see it.
    File,
    /// The names of what a [`ParamKind::Choice`] has, one in a line. The shader does not see
    /// them.
    Names { default: &'static str },
    /// One of several that the user has named in the parameter `names`, by its place there. A
    /// `u32`.
    Choice { default: u32, names: &'static str },
    /// Another layer of the composition, or none. The shader does not see which; a pass reads
    /// its picture as [`Input::Layer`], if the effect also has [`PLACE`].
    Layer,
    /// A layer of the composition that sounds, or none, which is the one that has the effect. The
    /// shader does not see which: a pass gets what is heard with a [`Listen`].
    Sound,
    /// A layer whose file has objects, or none, which is the one that has the effect. The shader
    /// does not see which: a pass reads what [`Values::objects`] asks for as [`Input::Layer`].
    ObjectLayer,
    /// The name of a set of objects in that file. The first one if it is empty.
    ObjectSet,
    /// The names of the chosen objects, one in a line.
    Objects,
    /// A mask of the layer that has the effect, or none, which is all of them. The shader does not
    /// see which: a pass goes along it with a [`Brush`].
    Mask,
    /// A mask of the layer that has the effect, or none. The shader gets its line: an array of
    /// [`OUTLINE`] places in pixels of the picture, at even distances, with 1 in `z` if there is
    /// such a mask and in `w` if it is closed.
    Outline {
        /// The points are not at even distances but where those of this other outline go if one
        /// becomes the other. The second name is a parameter that takes them on along it, in percent.
        like: Option<(&'static str, &'static str)>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    /// Its name in projects, in the shader (`param.<id>`) and in the translations
    /// (`effect-<effect>-<id>`). It never changes.
    pub id: &'static str,
    pub kind: ParamKind,
}

impl Param {
    pub const fn new(id: &'static str, kind: ParamKind) -> Param {
        Param { id, kind }
    }

    /// Percent from 0 to 100.
    pub const fn percent(id: &'static str, default: f64) -> Param {
        Param::new(
            id,
            ParamKind::Number {
                default,
                range: [0.0, 100.0],
                slider: [0.0, 100.0],
                unit: Unit::Percent,
            },
        )
    }

    /// A number that counts `unit`: its default, where it ends, and what a slider goes over.
    pub const fn of(
        id: &'static str,
        unit: Unit,
        default: f64,
        range: [f64; 2],
        slider: [f64; 2],
    ) -> Param {
        Param::new(
            id,
            ParamKind::Number {
                default,
                range,
                slider,
                unit,
            },
        )
    }

    /// A number without a unit: from `range[0]` to `range[1]`, and what a slider goes over.
    pub const fn number(
        id: &'static str,
        default: f64,
        range: [f64; 2],
        slider: [f64; 2],
    ) -> Param {
        let unit = Unit::None;
        Param::new(
            id,
            ParamKind::Number {
                default,
                range,
                slider,
                unit,
            },
        )
    }

    /// Percent, also below zero.
    pub const fn signed(id: &'static str) -> Param {
        Param::new(
            id,
            ParamKind::Number {
                default: 0.0,
                range: [-100.0, 100.0],
                slider: [-100.0, 100.0],
                unit: Unit::Percent,
            },
        )
    }

    pub fn value_kind(&self) -> ValueKind {
        match self.kind {
            ParamKind::Number { .. } | ParamKind::Angle { .. } => ValueKind::Scalar,
            ParamKind::Point { .. } | ParamKind::Wheel => ValueKind::Vec2,
            ParamKind::Color { .. } => ValueKind::Color,
            ParamKind::Switch { .. } | ParamKind::Menu { .. } | ParamKind::Choice { .. } => {
                ValueKind::Enum
            }
            ParamKind::Curve => ValueKind::Path,
            ParamKind::Mesh { .. } => ValueKind::Mesh,
            ParamKind::File
            | ParamKind::Names { .. }
            | ParamKind::ObjectSet
            | ParamKind::Objects => ValueKind::Text,
            ParamKind::Layer | ParamKind::Sound | ParamKind::ObjectLayer => ValueKind::Layer,
            ParamKind::Mask | ParamKind::Outline { .. } => ValueKind::Mask,
        }
    }

    /// The value it has in a new effect on a layer of `size`.
    pub fn default_value(&self, size: [f64; 2]) -> Value {
        match self.kind {
            ParamKind::Number { default, .. } | ParamKind::Angle { default } => {
                Value::Scalar(default)
            }
            ParamKind::Point { default } => {
                Value::Vec2([default[0] * size[0], default[1] * size[1]])
            }
            ParamKind::Wheel => Value::Vec2([0.0; 2]),
            ParamKind::Color { default } => Value::Color(default),
            ParamKind::Switch { default } => Value::Enum(default.into()),
            ParamKind::Menu { default, .. } | ParamKind::Choice { default, .. } => {
                Value::Enum(default)
            }
            ParamKind::Curve => Value::Path(BezierPath {
                vertices: vec![[0.0, 0.0], [1.0, 1.0]],
                in_tangents: vec![[0.0; 2]; 2],
                out_tangents: vec![[0.0; 2]; 2],
                ..BezierPath::default()
            }),
            ParamKind::Mesh { cells: [x, y] } => Value::Mesh(Mesh::even(x, y, size)),
            ParamKind::File | ParamKind::ObjectSet | ParamKind::Objects => {
                Value::Text(String::new())
            }
            ParamKind::Names { default } => Value::Text(default.into()),
            ParamKind::Layer | ParamKind::Sound | ParamKind::ObjectLayer => Value::Layer(None),
            ParamKind::Mask | ParamKind::Outline { .. } => Value::Mask(None),
        }
    }
}

/// Where the other layer lies that an effect reads: stretched over this one, or where it is in
/// the composition.
pub const PLACE: Param = Param::new(
    "place",
    ParamKind::Menu {
        default: 0,
        items: &["stretched", "in_place"],
    },
);

/// Where the pixels of a pass come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The layer as the effect gets it.
    Source,
    /// The other layer that the effect names, with its masks and effects: `map0(p)` and so on.
    /// Nothing if it is not there at this time.
    Layer,
    /// What an earlier pass made, by its number.
    Pass(usize),
    /// What [`Input::Source`] is at another time of the composition: the layer with its masks and
    /// the effects above this one, or all that is below an adjustment layer. Nothing while the
    /// layer is not there. Which moments a pass reads must not depend on the [`Picture`].
    Moment(Time),
}

/// A round brush that goes along the masks of the layer, whether they cut it or not. Lengths are in
/// pixels of the layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    /// The mask it goes along, all of them if there is none. With one that is gone nothing is drawn.
    pub mask: Option<Id>,
    /// All masks are one line, and not each a line of its own.
    pub in_turn: bool,
    pub width: f64,
    /// The part of the brush, from its edge inwards, over which it goes to nothing.
    pub softness: f64,
    /// From one dab to the next, in widths. A whole line if it is 0.
    pub spacing: f64,
    /// The part of the line that is drawn, from 0 to 1, in either order.
    pub part: [f64; 2],
    pub way: Way,
}

/// Where a [`Brush`] goes. The picture has in green how strong it is there, 1 if nothing else is
/// said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Along the masks.
    Masks,
    /// Only on some stretches of each line, one after the other.
    Lights {
        count: u32,
        /// How long each is, in parts of the way from one to the next.
        long: f64,
        /// How far they have gone, in lengths of the line.
        from: f64,
        /// How far each may be from its place, in parts of the way to the next.
        uneven: f64,
        seed: u32,
        /// How much weaker the end is than the front.
        tail: f64,
    },
    /// To and fro inside the masks.
    Scribble {
        /// In radians, on the layer.
        angle: f64,
        /// From one stroke to the next.
        gap: f64,
        /// How far a stroke may end from the edge, in parts of half its length.
        wander: f64,
        /// How round the turns are, from 0 to 1.
        round: f64,
        /// What wanders comes round after a whole turn.
        evolution: f64,
        seed: u32,
    },
    /// Where a point of the effect has been until now.
    Trail {
        /// The parameter.
        point: &'static str,
        /// How long ago it begins. From the beginning of the layer if it is 0.
        seconds: f64,
        /// How much weaker the oldest end is.
        fade: f64,
    },
}

/// What a pass fills, with sharp edges.
#[derive(Clone, Debug, PartialEq)]
pub enum Inside {
    /// A mask of the layer, or all of them if there is none.
    Masks(Option<Id>),
    Text(Written),
}

/// A line of text that an effect writes.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub text: String,
    /// One of the fonts that come with the program.
    pub font: &'static str,
    /// In pixels of the layer.
    pub size: f64,
    pub tracking: f64,
    /// 0 if it begins at its place, 1 if that is the middle, 2 if it ends there.
    pub justify: u32,
    /// Where it is in the picture. The line that the letters stand on is `down` pixels of the layer
    /// below that.
    pub at: [f64; 2],
    pub down: f64,
}

/// One run of a fragment shader over a whole picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    /// The function of the shader.
    pub entry: &'static str,
    /// What it reads, [`INPUTS`] at most: `texel0`, `at0` for the first and so on, `soft0` for
    /// one that is smaller, so that its pixels do not show, `map0` for [`Input::Layer`].
    pub inputs: Vec<Input>,
    /// Its picture is this many times smaller each way: a power of two, 64 at most. The last one must
    /// have 1.
    pub shrink: u32,
    /// Numbers for this pass alone, `fx.numbers`: a direction, a step.
    pub numbers: [f32; 4],
    /// About how much longer than copying the picture it takes, for what is worth keeping.
    pub work: f64,
    /// Not the shader is run but the colour table of the effect's file, on its first input:
    /// colours as a screen gets them, not premultiplied. It gives the same.
    pub table: bool,
    /// Not the shader is run but this brush, and it reads nothing: the picture has how much of each
    /// pixel is covered. An effect has one such pass at most.
    pub brush: Option<Brush>,
    /// Not the shader is run but this is heard, and it reads nothing: the picture is a row of
    /// numbers, in red, or what [`Along`] says. An effect has one such pass at most, and which does not depend on the
    /// [`Picture`].
    pub sound: Option<Listen>,
    /// Not the shader is run but this is filled, and it reads nothing: the picture has in red how
    /// much of each pixel is inside. An effect has one such pass at most.
    pub inside: Option<Inside>,
    /// The shader is run on a [`Surface`] and not on the whole picture: this is where the cells of
    /// the layer go. An effect has one such pass at most.
    pub mesh: Option<Mesh>,
}

impl Pass {
    /// A pass over the source that looks at each pixel once.
    pub fn new(entry: &'static str) -> Pass {
        Pass {
            entry,
            inputs: vec![Input::Source],
            shrink: 1,
            numbers: [0.0; 4],
            work: 1.0,
            table: false,
            brush: None,
            sound: None,
            inside: None,
            mesh: None,
        }
    }

    /// A pass that goes along the masks with this brush.
    pub fn along(brush: Brush) -> Pass {
        Pass {
            inputs: Vec::new(),
            brush: Some(brush),
            ..Pass::new("brush")
        }
    }

    /// A pass that fills something.
    pub fn filling(inside: Inside) -> Pass {
        Pass {
            inputs: Vec::new(),
            inside: Some(inside),
            ..Pass::new("inside")
        }
    }

    /// A pass that lays the source on a mesh, `shaders/surface.wgsl`.
    pub fn on(mesh: Mesh) -> Pass {
        Pass {
            work: 8.0,
            mesh: Some(mesh),
            ..Pass::new("fs_surface")
        }
    }

    /// A pass that listens.
    pub fn hearing(sound: Listen) -> Pass {
        Pass {
            inputs: Vec::new(),
            work: 0.0,
            sound: Some(sound),
            ..Pass::new("sound")
        }
    }
}

/// An effect.
#[derive(Debug)]
pub struct Description {
    /// Its name in projects and in the translations (`effect-<id>`). It never changes.
    pub id: &'static str,
    pub category: Category,
    pub params: &'static [Param],
    /// WGSL. A pass reads each pixel at most about a hundred times, whatever the values are:
    /// a graphics card that takes seconds for one is reset by the system. Around it comes what [`wgsl`] adds. Colours are premultiplied, and every pass
    /// ends with `finished(..)`.
    pub shader: &'static str,
    /// The area the effect fills if its input fills this one: a blur makes it larger. Both
    /// and the values are in the same pixels, those of the picture that is worked on, but
    /// counted from the corner of the layer or of the frame.
    pub covers: fn(&Values, Area) -> Area,
    /// The part of the input that is needed to work this area out.
    pub reads: fn(&Values, Area) -> Area,
    /// What to run, the last one giving the result. The values are in pixels of the picture.
    /// Nothing if the effect changes nothing with these values, whatever the picture is.
    pub passes: fn(&Values, &Picture) -> Vec<Pass>,
}

/// The moments that an effect with these values reads, each once.
pub fn moments(v: &Values) -> Vec<Time> {
    let one = Picture {
        size: [1; 2],
        scale: v.scale(),
    };
    let mut out = Vec::new();
    for i in (v.of().passes)(v, &one).iter().flat_map(|p| &p.inputs) {
        if let Input::Moment(t) = i
            && !out.contains(t)
        {
            out.push(*t);
        }
    }
    out
}

/// What an effect with these values hears, if it listens.
pub fn heard(v: &Values) -> Option<Listen> {
    let one = Picture {
        size: [1; 2],
        scale: v.scale(),
    };
    (v.of().passes)(v, &one).iter().find_map(|p| p.sound)
}

/// For [`Description::covers`] and [`Description::reads`] of an effect that looks at no other
/// pixel than its own.
pub fn same(_: &Values, area: Area) -> Area {
    area
}

/// An area with this much more on the left and right, and above and below.
pub fn grown(area: Area, by: [f64; 2]) -> Area {
    [
        area[0] - by[0],
        area[1] - by[1],
        area[2] + by[0],
        area[3] + by[1],
    ]
}

/// The smallest area that has both in it.
pub fn union(a: Area, b: Area) -> Area {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

impl PartialEq for Description {
    fn eq(&self, other: &Description) -> bool {
        self.id == other.id
    }
}

impl Description {
    /// The name of the section that begins with this parameter, in an effect with so many that
    /// they are shown in sections.
    pub fn section(&self, param: &str) -> Option<&'static str> {
        let all = match self.id {
            id if id == grade::GRADE.id => grade::SECTIONS,
            id if id == shades::SELECTIVE_COLOR.id => shades::INKS,
            _ => &[],
        };
        all.iter().find(|(first, _)| *first == param).map(|s| s.1)
    }

    pub fn param(&self, id: &str) -> Option<&'static Param> {
        self.params.iter().find(|p| p.id == id)
    }

    /// The properties of a new effect on a layer of `size`.
    pub fn props(&self, size: [f64; 2]) -> PropGroup {
        let mut g = PropGroup::default();
        for p in self.params {
            let value = p.default_value(size);
            let prop = match p.kind {
                // Along a path, like a position.
                ParamKind::Point { .. } => Property::spatial(value),
                _ => Property::new(value),
            };
            g.insert(&[p.id.to_owned()], prop);
        }
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::effect::is_kind;
    use std::collections::BTreeSet;

    #[test]
    fn descriptions_are_in_order() {
        let mut seen = BTreeSet::new();
        for d in ALL {
            assert!(is_kind(d.id) && !d.id.contains('.'), "{}", d.id);
            assert!(seen.insert(d.id), "{} is there twice", d.id);
            assert_eq!(find(d.id), Some(*d));
            let mut own = BTreeSet::new();
            for p in d.params {
                let what = format!("{}.{}", d.id, p.id);
                assert!(is_kind(p.id) && !p.id.contains('.'), "{what}");
                assert!(own.insert(p.id), "{what} is there twice");
                assert_eq!(p.default_value([4.0; 2]).kind(), p.value_kind(), "{what}");
                match p.kind {
                    ParamKind::Number {
                        default,
                        range: [a, b],
                        slider: [c, d],
                        ..
                    } => {
                        assert!(a.is_finite() && b.is_finite() && c < d, "{what}");
                        assert!(a <= c && d <= b && (a..=b).contains(&default), "{what}");
                    }
                    ParamKind::File => assert_eq!(p.id, mish_core::effect::FILE, "{what}"),
                    ParamKind::Layer if d.category != Category::Control => {
                        assert!(d.param(PLACE.id).is_some_and(|p| *p == PLACE), "{what}");
                        let all = d.params.iter().filter(|p| p.kind == ParamKind::Layer);
                        assert_eq!(all.count(), 1, "{what}");
                    }
                    ParamKind::Sound => {
                        let all = d.params.iter().filter(|p| p.kind == ParamKind::Sound);
                        assert_eq!(all.count(), 1, "{what}");
                    }
                    ParamKind::Mask => {
                        let all = d.params.iter().filter(|p| p.kind == ParamKind::Mask);
                        assert_eq!(all.count(), 1, "{what}");
                    }
                    ParamKind::Menu { default, items } => {
                        assert!((default as usize) < items.len(), "{what}");
                        let all: BTreeSet<_> = items.iter().collect();
                        assert_eq!(all.len(), items.len(), "{what}");
                    }
                    ParamKind::Choice { names, .. } => {
                        let names = d.param(names).map(|p| p.kind);
                        assert!(matches!(names, Some(ParamKind::Names { .. })), "{what}");
                    }
                    _ => {}
                }
            }
        }
        let order: Vec<_> = ALL.iter().map(|d| (d.category, d.id)).collect();
        assert!(order.is_sorted(), "{order:?}");
    }

    #[test]
    fn a_new_effect_has_all_its_parameters() {
        for d in ALL {
            let g = d.props([1920.0, 1080.0]);
            assert_eq!(g.0.len(), d.params.len());
            for (_, p) in g.walk() {
                mish_core::validate::property(p).expect("valid");
            }
        }
    }
}
