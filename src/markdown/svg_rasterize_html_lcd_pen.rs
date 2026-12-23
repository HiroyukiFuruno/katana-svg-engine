use skia_safe::{Path, PathBuilder};
use skrifa::outline::OutlinePen;

pub(super) struct GlyphPen {
    path: PathBuilder,
    size: f32,
}

impl GlyphPen {
    pub(super) fn new(size: f32) -> Self {
        Self {
            path: PathBuilder::new(),
            size,
        }
    }

    pub(super) fn finish(mut self) -> Path {
        self.path.detach()
    }

    // Skrifa の上向きのピクセル座標を、Skia がフォントサイズを掛ける前の座標に戻す。
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (x / self.size, -y / self.size)
    }
}

impl OutlinePen for GlyphPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.point(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.point(x, y));
    }

    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.path.quad_to(self.point(a, b), self.point(x, y));
    }

    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.path
            .cubic_to(self.point(a, b), self.point(c, d), self.point(x, y));
    }

    fn close(&mut self) {
        self.path.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_pen_maps_curves_to_normalized_skia_coordinates() {
        let mut pen = GlyphPen::new(16.0);
        pen.move_to(0.0, 0.0);
        pen.line_to(8.0, 16.0);
        pen.quad_to(10.0, 8.0, 16.0, 0.0);
        pen.curve_to(12.0, -4.0, 4.0, -4.0, 0.0, 0.0);
        pen.close();
        assert_eq!(
            *pen.finish().bounds(),
            skia_safe::Rect::new(0.0, -1.0, 1.0, 0.25)
        );
    }
}
