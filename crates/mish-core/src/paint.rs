// SPDX-License-Identifier: GPL-3.0-only
//! Strokes of paint on a layer.
//!
//! They belong to an effect of the kind [`PAINT`], so that they lie between the other effects of
//! the layer, and each is a line of its own that can be changed later. What can be animated is
//! with the parameters of the effect, `effects.<id>.strokes.<stroke>.<name>`.

use crate::Id;
use crate::layer::props;
use crate::property::{PropGroup, Property};
use crate::value::{BezierPath, Value};
use serde::{Deserialize, Serialize};

/// The kind of effect that has strokes.
pub const PAINT: &str = "paint";

/// An effect with more strokes than this is refused.
pub const MAX_STROKES: usize = 10_000;

/// What a stroke does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Tool {
    /// It lays its colour over what is below.
    Brush,
    /// It takes away what is below: the strokes and the layer.
    Eraser,
}

impl Tool {
    pub const ALL: [Tool; 2] = [Tool::Brush, Tool::Eraser];

    /// The properties such a stroke has, with the values of a new one.
    pub fn defaults(self) -> Vec<(&'static str, Property)> {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let path = Property::new(Value::Path(BezierPath::default()));
        let mut all = vec![
            (props::PATH, path),
            (props::STROKE_WIDTH, n(20.0)),
            (props::SOFTNESS, n(20.0)),
            (props::OPACITY, n(100.0)),
            (props::TRIM_START, n(0.0)),
            (props::TRIM_END, n(100.0)),
        ];
        if self == Tool::Brush {
            let red = Value::Color([0.85, 0.32, 0.27, 1.0]);
            all.push((props::COLOR, Property::new(red)));
        }
        all
    }
}

/// A stroke. Its path, width, softness, colour and the like are properties.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    /// Unique among the strokes of the effect.
    pub id: Id,
    /// What the user called it. Empty: the name of the tool in the language of the program.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub visible: bool,
    pub tool: Tool,
}

impl Stroke {
    pub fn new(id: Id, tool: Tool) -> Stroke {
        Stroke {
            id,
            name: String::new(),
            visible: true,
            tool,
        }
    }

    /// The path of one of the properties of a stroke of `effect` in its layer.
    pub fn prop(effect: Id, stroke: Id, name: &str) -> Vec<String> {
        let mut path = Stroke::group(effect, stroke);
        path.push(name.to_owned());
        path
    }

    /// The path of the group that has all of them.
    pub fn group(effect: Id, stroke: Id) -> Vec<String> {
        let (effect, stroke) = (effect.0.to_string(), stroke.0.to_string());
        vec![
            props::EFFECTS.to_owned(),
            effect,
            props::STROKES.to_owned(),
            stroke,
        ]
    }

    /// The properties of a new stroke along this path.
    pub fn props(tool: Tool, path: BezierPath) -> PropGroup {
        let mut g = PropGroup::default();
        for (name, p) in tool.defaults() {
            g.insert(&[name.to_owned()], p);
        }
        g.insert(&[props::PATH.to_owned()], Property::new(Value::Path(path)));
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::Effect;
    use crate::layer::{Layer, LayerKind};
    use crate::project::{CompSettings, MotionBlur};
    use crate::{CmdError, Command, Doc, FrameRate, Keyframe, LayerRef, Project, Time};

    const AT: LayerRef = LayerRef {
        comp: Id(1),
        layer: Id(2),
    };

    /// A layer with an effect that paints, the third id.
    fn setup() -> Doc {
        let mut doc = Doc::new(Project::new());
        let settings = CompSettings {
            width: 100,
            height: 100,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(1000),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: MotionBlur::default(),
        };
        let layer = Layer::new("l", LayerKind::Null, Time::ZERO, Time(1000));
        for c in [
            Command::AddComp {
                id: AT.comp,
                name: "c".into(),
                parent: None,
                settings,
            },
            Command::AddLayer {
                comp: AT.comp,
                id: AT.layer,
                index: 0,
                layer: Box::new(layer),
            },
            Command::AddEffect {
                at: AT,
                index: 0,
                effect: Effect::new(Id(3), PAINT),
                props: PropGroup::default(),
            },
        ] {
            doc.apply(c).expect("applies");
        }
        doc
    }

    fn line(x: f64) -> BezierPath {
        BezierPath {
            vertices: vec![[x, 0.0], [x, 9.0]],
            in_tangents: vec![[0.0; 2]; 2],
            out_tangents: vec![[0.0; 2]; 2],
            pressure: vec![1.0, 0.5],
            ..BezierPath::default()
        }
    }

    fn add(id: u64, tool: Tool) -> Command {
        Command::AddStroke {
            at: AT,
            effect: Id(3),
            index: 0,
            stroke: Stroke::new(Id(id), tool),
            props: Stroke::props(tool, line(id as f64)),
        }
    }

    fn layer(doc: &Doc) -> &Layer {
        &doc.project().comp(AT.comp).expect("comp").layers[&AT.layer]
    }

    fn order(doc: &Doc) -> Vec<u64> {
        layer(doc).effects[0]
            .strokes
            .iter()
            .map(|s| s.id.0)
            .collect()
    }

    #[test]
    fn a_stroke_takes_its_keyframes_along_and_away() {
        let mut doc = setup();
        assert_eq!(doc.project().peek_id(), Id(4));
        doc.apply(add(4, Tool::Brush)).expect("paints");
        doc.apply(add(5, Tool::Eraser)).expect("erases");
        assert_eq!(doc.project().peek_id(), Id(6), "the next one is free");
        assert_eq!(order(&doc), [5, 4], "the last one lies on top");
        let path = Stroke::prop(Id(3), Id(4), props::PATH);
        for (t, x) in [(0, 1.0), (500, 8.0)] {
            let key = Keyframe::linear(Time(t), Value::Path(line(x)), 1);
            let set = Command::SetKey {
                at: AT,
                path: path.clone(),
                key,
            };
            doc.apply(set).expect("a key");
        }
        let up = Command::MoveStroke {
            at: AT,
            effect: Id(3),
            stroke: Id(4),
            index: 0,
        };
        doc.apply(up).expect("moves");
        assert_eq!(order(&doc), [4, 5]);
        let keys = |doc: &Doc| layer(doc).props.get(&path).map(|p| p.keys.len());
        assert_eq!(keys(&doc), Some(2));
        // An effect that gets a name keeps what was painted.
        let named = Effect {
            name: "Retouch".into(),
            ..Effect::new(Id(3), PAINT)
        };
        let set = Command::SetEffect {
            at: AT,
            effect: named,
        };
        doc.apply(set).expect("a name");
        assert_eq!(order(&doc), [4, 5]);
        for stroke in [Id(4), Id(5)] {
            let gone = Command::RemoveStroke {
                at: AT,
                effect: Id(3),
                stroke,
            };
            doc.apply(gone).expect("goes");
        }
        assert_eq!(keys(&doc), None);
        let all = [props::EFFECTS.to_owned(), "3".to_owned()];
        let effect = layer(&doc).props.clone().remove(&all);
        assert_eq!(
            effect,
            Some(crate::property::PropNode::Group(PropGroup::default()))
        );
        doc.undo();
        doc.undo();
        assert_eq!((order(&doc), keys(&doc)), (vec![4, 5], Some(2)));
    }

    #[test]
    fn what_is_no_stroke_is_refused() {
        let mut doc = setup();
        doc.apply(add(4, Tool::Brush)).expect("paints");
        let tint = Command::AddEffect {
            at: AT,
            index: 0,
            effect: Effect::new(Id(5), "tint"),
            props: PropGroup::default(),
        };
        doc.apply(tint).expect("applies");
        let with = |f: &dyn Fn(&mut Id, &mut Id, &mut usize, &mut PropGroup)| {
            let mut c = add(6, Tool::Eraser);
            if let Command::AddStroke {
                effect,
                index,
                stroke,
                props,
                ..
            } = &mut c
            {
                f(effect, &mut stroke.id, index, props);
            }
            c
        };
        let bad = [
            with(&|effect, _, _, _| *effect = Id(9)),
            with(&|effect, _, _, _| *effect = Id(5)),
            with(&|_, id, _, _| *id = Id(4)),
            with(&|_, id, _, _| *id = Id(0)),
            with(&|_, _, index, _| *index = 2),
            // An eraser has no colour.
            with(&|_, _, _, own| {
                let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
                own.insert(&[props::COLOR.to_owned()], Property::new(red));
            }),
            with(&|_, _, _, own| {
                let wide = Property::new(Value::Vec2([1.0; 2]));
                own.insert(&[props::STROKE_WIDTH.to_owned()], wide);
            }),
            Command::SetStroke {
                at: AT,
                effect: Id(3),
                stroke: Stroke::new(Id(4), Tool::Eraser),
            },
            Command::RemoveStroke {
                at: AT,
                effect: Id(3),
                stroke: Id(6),
            },
            Command::InsertProperty {
                at: AT,
                path: Stroke::prop(Id(3), Id(6), props::OPACITY),
                prop: Property::new(Value::Scalar(1.0)),
            },
            Command::InsertProperty {
                at: AT,
                path: Stroke::prop(Id(5), Id(4), props::OPACITY),
                prop: Property::new(Value::Scalar(1.0)),
            },
        ];
        for c in bad {
            let before = doc.project().clone();
            let e = doc.apply(c.clone()).expect_err(&format!("{c:?}"));
            assert!(
                matches!(e, CmdError::Invalid(_) | CmdError::IdInUse(_)),
                "{e}"
            );
            assert_eq!(*doc.project(), before);
        }
        doc.apply(add(6, Tool::Eraser)).expect("the good one");
    }

    /// Run with `cargo test --release -p mish-core many_strokes -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn many_strokes_are_changed_quickly() {
        let mut doc = setup().with_undo_limit(10);
        for count in [100, 1000, 5000] {
            for id in order(&doc).len() as u64..count {
                doc.apply(add(id + 4, Tool::Brush)).expect("paints");
            }
            let begun = std::time::Instant::now();
            for i in 0..50 {
                let set = Command::SetValue {
                    at: AT,
                    path: Stroke::prop(Id(3), Id(count + 3), props::PATH),
                    value: Value::Path(line(f64::from(i))),
                };
                doc.apply(set).expect("paints on");
            }
            println!("{count} strokes: {:?} a command", begun.elapsed() / 50);
        }
    }
}
