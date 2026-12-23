use super::{Face, Font, fontdb};
use crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES;

const CJK: &[u8] = include_bytes!("../../tests/fixtures/fonts/han-kerning/NotoSansCJKjp-han14.otf");

fn load(data: &[u8]) -> Result<Face, String> {
    let mut db = fontdb::Database::new();
    db.load_font_data(data.to_vec());
    let info = db.faces().next().ok_or("fixture has no face")?;
    Face::load(info).ok_or_else(|| "no static outlines".to_owned())
}

#[test]
fn repeated_glyphs_reuse_paths_within_their_size_and_face() -> Result<(), String> {
    let face = load(FONT_BYTES)?;
    for size in [16.0_f32, 16.0, 32.0] {
        let mut font = Font::new(face.native.clone(), size);
        let mut ids = [2, 1, 2];
        face.prepare(&mut font, &mut ids).ok_or("missing subset")?;
        assert_eq!(ids, [0, 1, 0]);
        assert_eq!(font.typeface().count_glyphs(), 2);
        assert_eq!(font.size(), size);
    }
    let sizes = face.sizes.borrow();
    assert_eq!(sizes.len(), 2);
    assert!(sizes.values().all(|entry| entry.paths.len() == 2));
    Ok(())
}

#[test]
fn postscript_outlines_preserve_font_scaling_and_missing_glyphs_are_rejected() -> Result<(), String>
{
    let face = load(CJK)?;
    let mut font = Font::new(face.native.clone(), 22.0);
    font.set_scale_x(0.75);
    face.prepare(&mut font, &mut [1, 2])
        .ok_or("missing CFF subset")?;
    assert_eq!(font.scale_x(), 0.75);
    assert!(face.prepare(&mut font, &mut [u16::MAX]).is_none());
    Ok(())
}
