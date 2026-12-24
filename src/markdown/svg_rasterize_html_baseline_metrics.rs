use super::{PlatformFontStrategy, font_platform};
use resvg::usvg::fontdb::{Database, ID};

#[derive(Clone, Copy)]
pub(in crate::markdown::svg_rasterize) struct BaselineMetrics {
    units_per_em: u16,
    ascender: i16,
    descender: i16,
}

impl BaselineMetrics {
    pub(in crate::markdown::svg_rasterize) fn read(database: &Database, id: ID) -> Option<Self> {
        database.with_face_data(id, |data, index| {
            let face = rustybuzz::ttf_parser::Face::parse(data, index).ok()?;
            Some(Self {
                units_per_em: face.units_per_em(),
                ascender: face.ascender(),
                descender: face.descender(),
            })
        })?
    }

    pub(in crate::markdown::svg_rasterize) fn baseline(
        self,
        family: &str,
        size: f32,
        line_height: f32,
    ) -> f32 {
        let scale = size / f32::from(self.units_per_em);
        let ascent = (f32::from(self.ascender) * scale).round();
        let descent = (-f32::from(self.descender) * scale).round();
        let ascent = font_platform().web_font_ascent(family, ascent, descent);
        ascent + ((line_height - ascent - descent) / 2.0).floor()
    }
}
