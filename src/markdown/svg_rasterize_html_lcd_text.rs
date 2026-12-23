use super::composite::TextRasterizer;
use paint::span_paint;
use resvg::usvg::{self, fontdb};
use skia_safe::{Font, GlyphId, Paint as SkiaPaint, Point};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use tiny_skia::{PixmapMut, Transform};

#[path = "svg_rasterize_html_lcd_advance.rs"]
mod advance;
#[path = "svg_rasterize_html_lcd_face.rs"]
mod face;
#[path = "svg_rasterize_html_lcd_font.rs"]
mod font;
#[path = "svg_rasterize_html_lcd_paint.rs"]
mod paint;
#[path = "svg_rasterize_html_lcd_surface.rs"]
mod surface;

pub(super) struct LinuxLcdText<'a> {
    database: &'a fontdb::Database,
    faces: RefCell<HashMap<fontdb::ID, Option<Rc<face::Face>>>>,
}

struct GlyphRun {
    face_id: fontdb::ID,
    font: Font,
    glyphs: Vec<GlyphId>,
    points: Vec<Point>,
}

struct PaintSpan {
    paint: SkiaPaint,
    underline: Option<paint::Underline>,
    runs: Vec<GlyphRun>,
}

impl<'a> LinuxLcdText<'a> {
    pub(super) fn new(database: &'a fontdb::Database) -> Self {
        Self {
            database,
            faces: RefCell::new(HashMap::new()),
        }
    }

    fn face(&self, id: fontdb::ID) -> Option<Rc<face::Face>> {
        self.faces
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| face::Face::load(self.database.face(id)?).map(Rc::new))
            .clone()
    }

    fn prepare_span(
        &self,
        (span, weight): font::WeightedSpan<'_>,
        text: &usvg::Text,
        map: Transform,
    ) -> Option<PaintSpan> {
        let paint = span_paint(span)?;
        let mut runs: Vec<GlyphRun> = Vec::new();
        for glyph in &span.positioned_glyphs {
            let transform = glyph.transform();
            let scale_x = glyph_horizontal_scale(transform)?;
            let face = self.face(glyph.font)?;
            let size = face.native.units_per_em()? as f32 * transform.sy * map.sy;
            let id = GlyphId::try_from(glyph.id.0).ok()?;
            if runs.last().is_none_or(|run| {
                run.face_id != glyph.font
                    || run.font.size() != size
                    || run.font.scale_x() != scale_x
            }) {
                let font = font::for_span(face.native.clone(), size, scale_x, weight);
                runs.push(GlyphRun::new(glyph.font, font));
            }
            let run = runs.last_mut()?;
            run.glyphs.push(id);
            run.points.push(Point::new(
                transform.tx * map.sx + map.tx,
                transform.ty * map.sy + map.ty,
            ));
        }
        let mut advances = advance::Advances::for_text(text, span.font_size.get(), map.sx);
        for run in &mut runs {
            let face = self.face(run.face_id)?;
            if let Some(adjustment) = &mut advances {
                adjustment.apply(face.source()?, &run.glyphs, &mut run.points)?;
            }
            face.prepare(&mut run.font, &mut run.glyphs)?;
        }
        let underline = match &span.underline {
            Some(path) => Some(paint::Underline::prepare(path, span, text, map)?),
            None => None,
        };
        Some(PaintSpan {
            paint,
            underline,
            runs,
        })
    }
}

impl TextRasterizer for LinuxLcdText<'_> {
    fn render(
        &self,
        text: &usvg::Text,
        transform: Transform,
        pixmap: &mut PixmapMut<'_>,
    ) -> Result<bool, String> {
        let map = transform.pre_concat(text.flattened().transform());
        if !axis_aligned(map) {
            return Ok(false);
        }
        let Some(bounds) = surface::opaque_bounds(text, map, pixmap) else {
            return Ok(false);
        };
        /* WHY: 描画開始後にresvgへ戻ると部分的に描いた字が二重になる。 */
        let Some(spans) = font::spans(text).and_then(|spans| {
            spans
                .map(|span| self.prepare_span(span, text, map))
                .collect::<Option<Vec<_>>>()
        }) else {
            return Ok(false);
        };
        surface::paint_opaque_text(pixmap, bounds, |canvas| {
            for span in spans {
                span.draw(canvas);
            }
        })
        .map(|()| true)
    }
}

impl PaintSpan {
    fn draw(self, canvas: &skia_safe::Canvas) {
        if let Some(line) = self.underline {
            line.draw(canvas);
        }
        for run in self.runs {
            canvas.draw_glyphs_at(
                &run.glyphs,
                run.points.as_slice(),
                Point::default(),
                &run.font,
                &self.paint,
            );
        }
    }
}

impl GlyphRun {
    fn new(face_id: fontdb::ID, font: Font) -> Self {
        Self {
            face_id,
            font,
            glyphs: Vec::new(),
            points: Vec::new(),
        }
    }
}

fn axis_aligned(transform: Transform) -> bool {
    transform.sx == transform.sy && has_positive_diagonal(transform)
}

fn glyph_horizontal_scale(transform: Transform) -> Option<f32> {
    if !has_positive_diagonal(transform) {
        return None;
    }
    /* WHY: SVGのlengthAdjustで字幅だけを調整しても、グリフの高さと配置は維持する。 */
    let scale = transform.sx / transform.sy;
    (scale.is_finite() && scale > 0.0).then_some(scale)
}

fn has_positive_diagonal(transform: Transform) -> bool {
    transform.kx == 0.0
        && transform.ky == 0.0
        && transform.sx.is_finite()
        && transform.sx > 0.0
        && transform.sy.is_finite()
        && transform.sy > 0.0
        && transform.tx.is_finite()
        && transform.ty.is_finite()
}

#[cfg(test)]
#[path = "svg_rasterize_html_lcd_text_tests.rs"]
mod tests;
