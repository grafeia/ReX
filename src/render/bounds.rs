//! Measuring: a [`Backend`] that draws nothing and only accumulates the box the layout
//! occupies.
//!
//! The GPU backends need the page size before they can be set up (a `wgpu` texture, a
//! `vello_cpu` pixmap), and `Renderer::size` only reports the layout's ascent/descent
//! hints — this walks the same draw calls the real backends see and unions the actual
//! ink. Render once into this, then render again into the real backend with a transform
//! that fits the box.

use super::bez::{outline_to_bez, rect_at, symbol_transform};
use super::{Backend, Cursor, Role};
use crate::font::MathFont;
use crate::parser::color::RGBA;
use font::{outline_impl::flatten, Font, GlyphId};
use geom::{kurbo, Affine, AffineF, RectF};

pub struct BoundsBackend {
    transform: AffineF,
    bounds: Option<RectF>,
}

impl BoundsBackend {
    pub fn new() -> Self {
        BoundsBackend::with_transform(Affine::IDENTITY)
    }

    pub fn with_transform(transform: AffineF) -> Self {
        BoundsBackend {
            transform,
            bounds: None,
        }
    }

    /// The union of everything drawn, in layout space; `None` if nothing was drawn.
    pub fn bounds(&self) -> Option<RectF> {
        self.bounds
    }

    fn add(&mut self, rect: RectF) {
        if !(rect.width().is_finite() && rect.height().is_finite()) {
            return;
        }
        self.bounds = Some(match self.bounds {
            Some(b) => b.union(rect),
            None => rect,
        });
    }
}

impl Default for BoundsBackend {
    fn default() -> Self {
        BoundsBackend::new()
    }
}

impl Backend for BoundsBackend {
    fn symbol(&mut self, pos: Cursor, gid: u16, scale: f64, ctx: &MathFont) {
        let outline = match flatten(ctx, GlyphId(gid as u32)) {
            Some(outline) => outline,
            None => return,
        };
        let tr = self.transform * symbol_transform(pos, scale, ctx.font_matrix());
        self.add(transformed_bounds(&outline_to_bez(&outline), tr));
    }

    fn rule(&mut self, pos: Cursor, width: f64, height: f64) {
        self.add(self.transform.transform_rect(rect_at(pos, width, height)));
    }

    fn bbox(&mut self, _pos: Cursor, _width: f64, _height: f64, _role: Role) {
        // Debug boxes are not content, and including them would make the page the size
        // of the outermost box.
    }

    fn begin_color(&mut self, _color: RGBA) {}

    fn end_color(&mut self) {}
}

/// The box `path` covers after `transform`, as a rect (`RectF` is y-down, so `y0`/`y1`
/// are top/bottom).
fn transformed_bounds(path: &kurbo::BezPath, transform: AffineF) -> RectF {
    let mut path = path.clone();
    path.apply_affine(transform.into());
    let bb = kurbo::Shape::bounding_box(&path);
    RectF::from_points(
        geom::PointF::new(bb.x0 as f32, bb.y0 as f32),
        geom::PointF::new(bb.x1 as f32, bb.y1 as f32),
    )
}
