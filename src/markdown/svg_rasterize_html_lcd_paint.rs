use resvg::usvg::{self, layout::Span};
use skia_safe::{Canvas, Paint, Rect};
use tiny_skia::Transform;

#[cfg(test)]
#[path = "svg_rasterize_html_lcd_baseline_tests.rs"]
mod baseline_tests;

pub(super) fn span_paint(span: &Span) -> Option<Paint> {
    if !span.visible
        || span.stroke.is_some()
        || span.overline.is_some()
        || span.line_through.is_some()
    {
        return None;
    }
    opaque_paint(span.fill.as_ref()?)
}

fn opaque_paint(fill: &usvg::Fill) -> Option<Paint> {
    let usvg::Paint::Color(color) = fill.paint() else {
        return None;
    };
    if fill.opacity().get() != 1.0 {
        return None;
    }
    let mut paint = Paint::default();
    paint.set_argb(u8::MAX, color.red, color.green, color.blue);
    Some(paint)
}

pub(super) struct Underline {
    rect: Rect,
    paint: Paint,
}

impl Underline {
    pub(super) fn prepare(
        path: &usvg::Path,
        span: &Span,
        text: &usvg::Text,
        map: Transform,
    ) -> Option<Self> {
        // 折れ線や複数区間を外接矩形で塗らない。対応外なら文字列ごと通常の描画へ戻す。
        let [a, b, c, d] = path.data().points() else {
            return None;
        };
        if path.stroke().is_some() || a.y != b.y || b.x != c.x || c.y != d.y || d.x != a.x {
            return None;
        }
        let bounds = path.data().bounds();
        let baseline = underline_baseline(text)?;
        // HTML の自動下線はフォントの post テーブルではなく、文字サイズと基準線で決まる。
        let thickness = (span.font_size.get() / 10.0).max(1.0);
        let gap = (thickness / 2.0).ceil();
        let top = ((baseline + gap) * map.sy + map.ty).round();
        let rect = Rect::new(
            bounds.left() * map.sx + map.tx,
            top,
            bounds.right() * map.sx + map.tx,
            top + (thickness * map.sy).floor().max(1.0),
        );
        Some(Self {
            rect,
            paint: opaque_paint(path.fill()?)?,
        })
    }

    pub(super) fn draw(self, canvas: &Canvas) {
        canvas.draw_rect(self.rect, &self.paint);
    }
}

// 先頭字形の座標は結合記号の配置を含む。下線には組版前の行の基準線だけを使う。
fn underline_baseline(text: &usvg::Text) -> Option<f32> {
    let [chunk] = text.chunks() else {
        return None;
    };
    let simple = text.writing_mode() == usvg::WritingMode::LeftToRight
        && matches!(chunk.text_flow(), usvg::TextFlow::Linear)
        && text.dy().iter().all(|&dy| dy == 0.0)
        && chunk.spans().iter().all(|span| {
            span.baseline_shift().is_empty()
                && span.dominant_baseline() == usvg::DominantBaseline::Auto
                && matches!(
                    span.alignment_baseline(),
                    usvg::AlignmentBaseline::Auto | usvg::AlignmentBaseline::Baseline
                )
        });
    chunk.y().filter(|y| simple && y.is_finite())
}

#[cfg(test)]
mod tests {
    use super::super::{LinuxLcdText, TextRasterizer, tests::text_tree};
    use super::*;
    use tiny_skia::{Color, Pixmap};

    fn text_node(tree: &usvg::Tree) -> Option<&usvg::Text> {
        tree.root().children().iter().find_map(|node| match node {
            usvg::Node::Text(text) => Some(text.as_ref()),
            _ => None,
        })
    }

    #[test]
    fn non_rectangular_or_stroked_decorations_keep_the_original_path_renderer() {
        let options = usvg::Options {
            fontdb: text_tree("").expect("label SVG").fontdb().clone(),
            ..Default::default()
        };
        for (attrs, supported) in [
            ("d='M1 2 H6 V4 Z'", false),
            ("d='M1 2 L6 3 V4 H1 Z'", false),
            ("d='M1 2 H6 V4 H1 Z' stroke='red'", false),
            ("d='M1 2 H6 V4 H1 Z' fill-opacity='.4'", false),
            ("d='M1 2 H6 V4 H1 Z' fill='red'", true),
        ] {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='64' height='32'>
                 <path {attrs}/><text font-family='Noto Sans' x='5' y='20' font-size='16'>AV</text>
                 </svg>"
            );
            let paths = usvg::Tree::from_str(&svg, &options).expect("decorated label");
            let text = text_node(&paths).expect("label");
            let span = text.layouted().first().expect("label span");
            let mut results = Vec::new();
            for node in paths.root().children() {
                if let usvg::Node::Path(path) = node {
                    results.push(
                        Underline::prepare(path, span, text, Transform::identity()).is_some(),
                    );
                }
            }
            assert_eq!(results, [supported], "{attrs}");
        }
    }

    #[test]
    fn underlined_links_use_the_same_glyphs_and_a_transformed_baseline() {
        for scale in [1, 2] {
            let draw = |attributes| {
                let tree = text_tree(attributes).expect("link SVG");
                let text = text_node(&tree).expect("link label");
                let mut canvas = Pixmap::new(64 * scale, 32 * scale).expect("canvas");
                canvas.fill(Color::WHITE);
                let transform = Transform::from_scale(scale as f32, scale as f32);
                let render = LinuxLcdText::new(tree.fontdb());
                assert_eq!(
                    render.render(text, transform, &mut canvas.as_mut()),
                    Ok(true)
                );
                canvas
            };
            let plain = draw("");
            let link = draw(r#"text-decoration="underline""#);
            let y = 21 * scale;
            assert_eq!(
                plain.pixels()[..(y * plain.width()) as usize],
                link.pixels()[..(y * link.width()) as usize]
            );
            assert!(
                link.pixel(10 * scale, y)
                    .is_some_and(|pixel| pixel.red() == 0)
            );
            assert_ne!(plain.pixel(10 * scale, y), link.pixel(10 * scale, y));
        }
    }
}
