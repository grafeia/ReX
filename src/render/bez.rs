//! Geometry shared by the renderers: our [`Outline`] as a kurbo [`BezPath`], and the
//! little transforms every backend would otherwise spell out itself.
//!
//! A glyph arrives as `geom::outline::Outline` (see [`crate::font`]); the backends take
//! kurbo paths, so this is the one place that converts. Our path keeps a quadratic a
//! quadratic, and so does kurbo, so nothing is approximated.

use geom::outline::Outline;
use geom::prelude::*;
use geom::{kurbo, AffineF, BezPath, PointF, RectF, Size};

use super::Cursor;

/// One outline as a path of ours, untransformed.
pub fn outline_bez(outline: &Outline) -> BezPath<f32> {
    outline.to_bez_path()
}

/// One outline as a kurbo path, untransformed — for the backends that take kurbo.
pub fn outline_to_bez(outline: &Outline) -> kurbo::BezPath {
    outline.to_bez_path().into()
}

/// One of our affines as a kurbo affine.
pub fn transform_to_affine(transform: AffineF) -> kurbo::Affine {
    transform.into()
}

/// A place on the page, given the f64 a cursor is measured in.
pub fn point(x: f64, y: f64) -> PointF {
    PointF::new(x as f32, y as f32)
}

/// The chain a symbol is drawn with: where it sits, the y flip into rex's y-down
/// space, then the font's own matrix.
pub fn symbol_transform(pos: Cursor, scale: f64, font_matrix: AffineF) -> AffineF {
    Affine::translate(Vec2::new(pos.x as f32, pos.y as f32))
        * Affine::scale_non_uniform(Vec2::new(scale as f32, -scale as f32))
        * font_matrix
}

/// A box at `pos`, `width` by `height`.
pub fn rect_at(pos: Cursor, width: f64, height: f64) -> RectF {
    RectF::from_origin_size(point(pos.x, pos.y), Size::new(width as f32, height as f32))
}

/// A box as a closed path.
pub fn rect_path(rect: RectF) -> BezPath<f32> {
    use kurbo::Shape;
    let kurbo_rect: kurbo::Rect = rect.into();
    kurbo_rect.to_path(0.01).into()
}

/// `rect` drawn as a stroke of `line_width`, expanded into a fillable path — what the
/// debug bounding boxes of every backend draw.
///
/// kurbo's stroker does the work, so the boxes do not need the backend's own stroke
/// support and the SVG, vello and CPU output agree exactly.
pub fn stroked_rect(rect: RectF, line_width: f32) -> BezPath<f32> {
    use kurbo::{Cap, Join, Stroke};

    let style = Stroke::new(line_width as f64)
        .with_caps(Cap::Square)
        .with_join(Join::Bevel);
    let path: kurbo::BezPath = rect_path(rect).into();
    kurbo::stroke(&path, &style, &Default::default(), 0.01).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rect_is_four_corners_and_a_close() {
        let path = rect_path(RectF::from_origin_size(
            PointF::new(0.0, 0.0),
            Size::new(10.0, 20.0),
        ));
        assert_eq!(path.elements().len(), 5);
        assert_eq!(path.elements()[0], PathEl::MoveTo(Point::new(0.0, 0.0)));
        assert_eq!(path.elements()[2], PathEl::LineTo(Point::new(10.0, 20.0)));
        assert_eq!(path.elements()[4], PathEl::ClosePath);
    }

    #[test]
    fn a_stroked_rect_is_wider_than_the_rect() {
        let rect = RectF::from_origin_size(PointF::new(0.0, 0.0), Size::new(10.0, 10.0));
        let path: kurbo::BezPath = stroked_rect(rect, 2.0).into();
        let bb = kurbo::Shape::bounding_box(&path);
        assert!(bb.x0 < -0.9 && bb.x0 > -1.1, "{:?}", bb);
        assert!(bb.x1 > 10.9 && bb.x1 < 11.1, "{:?}", bb);
    }

    #[test]
    fn a_symbol_sits_where_its_cursor_says_and_is_flipped() {
        let tr = symbol_transform(Cursor { x: 3.0, y: 7.0 }, 2.0, Affine::scale(0.001));
        let at_origin = tr * geom::Point::new(0.0, 0.0);
        assert_eq!(at_origin, geom::Point::new(3.0, 7.0));
        // a glyph is y-up, the page y-down: one unit up lands above the cursor
        let up = tr * geom::Point::new(0.0, 1000.0);
        assert!(up.y < at_origin.y);
    }
}
