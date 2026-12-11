use std::sync::Arc;

use fontdb::Database;
use svg_harfrust::{ShaperData, ShaperInstance};

use super::{
    FontOpticalSizing, Glyph, ResolvedFont, shape_visual_runs, shaping_features, shaping_variations,
};
use crate::svg_engine::usvg::FontVariation;

struct ShapeInput<'a> {
    text: &'a str,
    font: &'a Arc<ResolvedFont>,
    small_caps: bool,
    apply_kerning: bool,
    variations: &'a [FontVariation],
    font_size: f32,
    font_optical_sizing: FontOpticalSizing,
    fontdb: &'a Database,
}

pub(super) fn shape_text_with_font(
    text: &str,
    font: Arc<ResolvedFont>,
    small_caps: bool,
    apply_kerning: bool,
    variations: &[crate::svg_engine::usvg::FontVariation],
    font_size: f32,
    font_optical_sizing: crate::svg_engine::usvg::FontOpticalSizing,
    fontdb: &fontdb::Database,
) -> Option<Vec<Glyph>> {
    let input = ShapeInput {
        text,
        font: &font,
        small_caps,
        apply_kerning,
        variations,
        font_size,
        font_optical_sizing,
        fontdb,
    };
    #[cfg(target_os = "macos")]
    if let Some(shaped) = try_cached_shape(&input) {
        return shaped;
    }
    shape_default(&input)
}

fn shape_default(input: &ShapeInput<'_>) -> Option<Vec<Glyph>> {
    input
        .fontdb
        .with_face_data(input.font.id, |font_data, face_index| {
            let hr_font = svg_harfrust::FontRef::from_index(font_data, face_index).ok()?;
            let variations = shaping_variations(
                input.variations,
                input.font,
                input.font_size,
                input.font_optical_sizing,
            );
            Some(shape_with_font_ref(input, &hr_font, &variations))
        })?
}

fn shape_with_font_ref(
    input: &ShapeInput<'_>,
    hr_font: &svg_harfrust::FontRef<'_>,
    variations: &[svg_harfrust::Variation],
) -> Vec<Glyph> {
    let bidi_info = unicode_bidi::BidiInfo::new(input.text, Some(unicode_bidi::Level::ltr()));
    let paragraph = &bidi_info.paragraphs[0];
    let instance_data =
        (!variations.is_empty()).then(|| ShaperInstance::from_variations(hr_font, variations));
    let shaper_data = ShaperData::new(hr_font);
    let shaper = shaper_data
        .shaper(hr_font)
        .instance(instance_data.as_ref())
        .build();
    let features = shaping_features(input.small_caps, input.apply_kerning);
    shape_visual_runs(
        input.text,
        input.font,
        &shaper,
        &features,
        input.font_size,
        &bidi_info,
        paragraph,
    )
}

#[cfg(target_os = "macos")]
fn try_cached_shape(input: &ShapeInput<'_>) -> Option<Option<Vec<Glyph>>> {
    super::super::font_loader::with_font(input.fontdb, input.font.id, |base| {
        if super::cached_shaping::prefers_validated_legacy_ascii(
            input.text,
            input.small_caps,
            || !base.axes().is_empty(),
            input.variations,
        ) && let Some(glyphs) = shape_default(input)
            && !glyphs.is_empty()
            && !glyphs.iter().any(Glyph::is_missing)
        {
            return Some(glyphs);
        }
        super::cached_shaping::shape(
            base,
            input.text,
            input.font,
            input.small_caps,
            input.apply_kerning,
            input.variations,
            input.font_size,
            input.font_optical_sizing,
        )
    })
}
