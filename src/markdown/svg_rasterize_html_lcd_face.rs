use resvg::usvg::fontdb;
use skia_safe::{Data, Font, GlyphId, Path, Typeface, utils::CustomTypefaceBuilder};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{
        DrawSettings, Engine, GlyphStyles, HintingInstance, HintingOptions, OutlineGlyphCollection,
        OutlineGlyphFormat, SmoothMode,
    },
};
use std::cell::RefCell;
use std::collections::{HashMap, hash_map::Entry};

#[path = "svg_rasterize_html_lcd_pen.rs"]
mod pen;

#[cfg(test)]
#[path = "svg_rasterize_html_lcd_face_tests.rs"]
mod tests;

pub(super) struct Face {
    pub(super) native: Typeface,
    data: Data,
    index: u32,
    styles: GlyphStyles,
    sizes: RefCell<HashMap<u32, SizedOutlines>>,
}

struct SizedOutlines {
    hint: HintingInstance,
    paths: HashMap<GlyphId, Path>,
}

impl Face {
    pub(super) fn load(face: &fontdb::FaceInfo) -> Option<Self> {
        let data = match &face.source {
            fontdb::Source::Binary(bytes) | fontdb::Source::SharedFile(_, bytes) => {
                Data::new_copy(bytes.as_ref().as_ref())
            }
            fontdb::Source::File(path) => Data::from_filename(path)?,
        };
        let native = skia_safe::FontMgr::default().new_from_data(data.clone(), face.index)?;
        let tables = native.read_table_tags()?;
        [*b"COLR", *b"CBDT", *b"sbix", *b"SVG ", *b"fvar"]
            .into_iter()
            .all(|tag| !tables.contains(&u32::from_be_bytes(tag)))
            .then_some(())?;
        let outlines = FontRef::from_index(&data, face.index)
            .ok()?
            .outline_glyphs();
        let styles = GlyphStyles::new(&outlines);
        Some(Self {
            native,
            data,
            index: face.index,
            styles,
            sizes: RefCell::default(),
        })
    }

    pub(super) fn source(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data, self.index).ok()
    }

    pub(super) fn prepare(&self, font: &mut Font, glyphs: &mut [GlyphId]) -> Option<()> {
        let size = font.size();
        let outlines = self.source()?.outline_glyphs();
        let mut sizes = self.sizes.borrow_mut();
        let scaled = match sizes.entry(size.to_bits()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                entry.insert(SizedOutlines::new(&outlines, &self.styles, size)?)
            }
        };
        let mut builder = CustomTypefaceBuilder::new();
        builder.set_font_style(self.native.font_style());
        // 同じ字形は一度だけ登録する。元の大きな文字番号に合わせて空の配列を確保しない。
        let mut ids = HashMap::new();
        for id in glyphs {
            let slot = ids.len();
            *id = *match ids.entry(*id) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let dense = GlyphId::try_from(slot).ok()?;
                    let path = scaled.path(&outlines, *id, size)?;
                    // 文字位置と字送りは組版済みの座標を使う。
                    builder.set_glyph(dense, 0.0, path);
                    entry.insert(dense)
                }
            };
        }
        font.set_typeface(builder.detach()?);
        Some(())
    }
}

impl SizedOutlines {
    fn new(outlines: &OutlineGlyphCollection<'_>, styles: &GlyphStyles, size: f32) -> Option<Self> {
        // Chromium の Linux 版と同じく、軽いヒンティングで TrueType の縦方向を揃える。
        let engine = match outlines.format()? {
            OutlineGlyphFormat::Glyf => Engine::Auto(Some(styles.clone())),
            _ => Engine::AutoFallback,
        };
        let options = HintingOptions {
            engine,
            target: SmoothMode::Light.into(),
        };
        let hint = HintingInstance::new(outlines, Size::new(size), LocationRef::default(), options)
            .ok()?;
        Some(Self {
            hint,
            paths: HashMap::new(),
        })
    }

    fn path(
        &mut self,
        outlines: &OutlineGlyphCollection<'_>,
        id: GlyphId,
        size: f32,
    ) -> Option<&Path> {
        Some(match self.paths.entry(id) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let mut pen = pen::GlyphPen::new(size);
                outlines
                    .get(skrifa::GlyphId::new(u32::from(id)))?
                    .draw(DrawSettings::hinted(&self.hint, false), &mut pen)
                    .ok()?;
                entry.insert(pen.finish())
            }
        })
    }
}
