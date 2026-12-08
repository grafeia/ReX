//! A `Backend` that records what the renderer draws, so two layouts of the same
//! formula can be compared object by object.
//!
//! The old harness implemented a `Renderer` trait that no longer exists: rendering
//! is `Renderer::render(&layout, &mut impl Backend)` now, and the colour nesting a
//! closure used to give is `begin_color`/`end_color`, so the recorder keeps its own
//! stack of colour groups.

use serde_derive::{Deserialize, Serialize};

use rex::parser::color::RGBA;
use rex::render::{Backend, Cursor, MathFont};

type Objects = Vec<Object>;

/// One formula: its source, the measured extent, and everything drawn.
///
/// `width`/`height` are layout units at `common::FONT_SIZE` px per em. A formula the
/// library refuses has an empty `render` and the reason in `error`.
#[derive(Serialize, Deserialize)]
#[derive(Debug, Clone, PartialEq)]
pub struct Equation {
    pub tex: String,
    pub description: String,
    pub width: f64,
    pub height: f64,
    pub render: Objects,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    Symbol(DebugSymbol),
    Rule(DebugRule),
    Color(RGBA, Vec<Object>),
}

#[derive(Serialize, Deserialize)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugSymbol {
    pub scale: f64,
    /// Glyph id in the font the layout was made with. It is not a `char`: the
    /// renderer draws glyphs, and two codepoints can share one glyph.
    pub gid: u16,
    pub x: f64,
    pub y: f64,
}

#[derive(Serialize, Deserialize)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugRule {
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
}

/// Records a layout into a `Vec<Object>`.
#[derive(Clone, Default)]
pub struct DebugRenderer {
    out: Objects,
    /// Open colour groups, innermost last; objects go into the innermost one.
    groups: Vec<(RGBA, Objects)>,
}

impl DebugRenderer {
    pub fn new() -> Self {
        DebugRenderer::default()
    }

    fn push(&mut self, object: Object) {
        match self.groups.last_mut() {
            Some((_, objects)) => objects.push(object),
            None => self.out.push(object),
        }
    }

    /// Take what was recorded, leaving the recorder empty for the next formula.
    pub fn take(&mut self) -> Objects {
        self.groups.clear();
        std::mem::replace(&mut self.out, Vec::new())
    }
}

impl Backend for DebugRenderer {
    fn symbol(&mut self, pos: Cursor, gid: u16, scale: f64, _ctx: &MathFont) {
        self.push(Object::Symbol(DebugSymbol {
            gid,
            scale,
            x: pos.x,
            y: pos.y,
        }));
    }

    fn rule(&mut self, pos: Cursor, width: f64, height: f64) {
        self.push(Object::Rule(DebugRule {
            width,
            height,
            x: pos.x,
            y: pos.y,
        }));
    }

    fn begin_color(&mut self, color: RGBA) {
        self.groups.push((color, Vec::new()));
    }

    fn end_color(&mut self) {
        if let Some((color, inner)) = self.groups.pop() {
            self.push(Object::Color(color, inner));
        }
    }
}
