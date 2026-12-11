use std::sync::Arc;

use harfrust::{Buffer, Direction, Feature, Font, ShapeOptions, ShaperFont, Tag};

use super::{
    FontOpticalSizing, Glyph, GlyphRecord, ResolvedFont, append_glyph_records, shaping_features,
    shaping_variations,
};
use crate::svg_engine::usvg::FontVariation;

pub(super) fn shape(
    base: &Font,
    text: &str,
    font: &Arc<ResolvedFont>,
    small_caps: bool,
    apply_kerning: bool,
    variations: &[FontVariation],
    size: f32,
    optical_sizing: FontOpticalSizing,
) -> Option<Vec<Glyph>> {
    let variations = shaping_variations(variations, font, size, optical_sizing);
    let instance = (!variations.is_empty()).then(|| {
        base.instance_builder()
            .variations(variations.into_iter().map(|variation| {
                (
                    Tag::from_be_bytes(variation.tag.to_be_bytes()),
                    variation.value,
                )
            }))
            .build()
    });
    let shaper = ShaperFont::new(instance.as_ref().unwrap_or(base));
    let features = shaping_features(small_caps, apply_kerning)
        .into_iter()
        .map(|feature| Feature {
            tag: Tag::from_be_bytes(feature.tag.to_be_bytes()),
            value: feature.value,
            start: feature.start,
            end: feature.end,
        })
        .collect::<Vec<_>>();
    let bidi = unicode_bidi::BidiInfo::new(text, Some(unicode_bidi::Level::ltr()));
    let paragraph = &bidi.paragraphs[0];
    let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
    let mut glyphs = Vec::new();
    for run in runs {
        let sub_text = &text[run.clone()];
        let ltr = levels[run.start].is_ltr();
        let direction = if ltr {
            Direction::LeftToRight
        } else {
            Direction::RightToLeft
        };
        let mut buffer = Buffer::new();
        buffer.push_str(sub_text);
        buffer.set_direction(direction);
        buffer.guess_segment_properties();
        harfrust::shape(
            &shaper,
            &mut buffer,
            ShapeOptions::new()
                .point_size(Some(size))
                .features(&features),
        )
        .ok()?;
        let infos = buffer.glyph_infos();
        let positions = buffer.glyph_positions();
        append_glyph_records(
            buffer.len(),
            sub_text,
            run.start,
            ltr,
            font,
            &mut glyphs,
            |index| {
                let info = infos.get(index)?;
                let position = positions.get(index)?;
                Some(GlyphRecord {
                    id: info.glyph_id,
                    cluster: info.cluster as usize,
                    dx: position.x_offset,
                    dy: position.y_offset,
                    width: position.x_advance,
                })
            },
        );
    }
    Some(glyphs)
}
