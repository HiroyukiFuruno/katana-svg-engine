use resvg::usvg;
use skia_safe::{AlphaType, ColorType, ImageInfo, PixelGeometry, SurfaceProps, SurfacePropsFlags};
use tiny_skia::{PixmapMut, Transform};

const GLYPH_EDGE_PADDING: f32 = 2.0;
const RGBA_CHANNELS: usize = 4;
// Chromium の skia/BUILD.gn は Linux の文字マスクに Skia 単体と異なる値を指定する。
const LINUX_TEXT_CONTRAST: f32 = 0.2;
const LINUX_TEXT_GAMMA: f32 = 1.2;

pub(super) struct OpaqueBounds {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

pub(super) fn paint_opaque_text(
    pixmap: &mut PixmapMut<'_>,
    bounds: OpaqueBounds,
    paint: impl FnOnce(&skia_safe::Canvas),
) -> Result<(), String> {
    let dimensions = (bounds.width as i32, bounds.height as i32);
    let input = ImageInfo::new(dimensions, ColorType::RGBA8888, AlphaType::Opaque, None);
    /* WHY: SkiaのCPU描画はネイティブN32以外のバッファでは文字のLCDマスクを使わない。 */
    let native = ImageInfo::new_n32(dimensions, AlphaType::Opaque, None);
    let props = SurfaceProps::new_with_text_properties(
        SurfacePropsFlags::empty(),
        PixelGeometry::RGBH,
        LINUX_TEXT_CONTRAST,
        LINUX_TEXT_GAMMA,
    );
    let mut surface =
        skia_safe::surfaces::raster(&native, None, Some(&props)).ok_or("LCD surface allocation")?;
    let pitch = pixmap.width() as usize * RGBA_CHANNELS;
    let offset = bounds.y * pitch + bounds.x * RGBA_CHANNELS;
    let pixels = pixmap.data_mut().get_mut(offset..).ok_or("LCD pixels")?;
    surface
        .canvas()
        .write_pixels(&input, pixels, pitch, (0, 0))
        .then_some(())
        .ok_or("LCD background copy failed")?;
    surface
        .canvas()
        .translate((-(bounds.x as f32), -(bounds.y as f32)));
    paint(surface.canvas());
    surface
        .read_pixels(&input, pixels, pitch, (0, 0))
        .then_some(())
        .ok_or("LCD text copy failed")
        .map_err(String::from)
}

pub(super) fn opaque_bounds(
    text: &usvg::Text,
    map: Transform,
    pixmap: &PixmapMut<'_>,
) -> Option<OpaqueBounds> {
    let bounds = text_bounds(text, map, pixmap)?;
    let pitch = pixmap.width() as usize;
    let pixels = pixmap.as_ref().pixels();
    (bounds.y..bounds.y + bounds.height)
        .all(|y| {
            let start = y * pitch + bounds.x;
            pixels
                .get(start..start + bounds.width)
                .is_some_and(|row| row.iter().all(|pixel| pixel.alpha() == u8::MAX))
        })
        .then_some(bounds)
}

fn text_bounds(text: &usvg::Text, map: Transform, pixmap: &PixmapMut<'_>) -> Option<OpaqueBounds> {
    let bounds = text.bounding_box();
    let x0 = (bounds.x() * map.sx + map.tx - GLYPH_EDGE_PADDING)
        .floor()
        .max(0.0) as usize;
    let y0 = (bounds.y() * map.sy + map.ty - GLYPH_EDGE_PADDING)
        .floor()
        .max(0.0) as usize;
    let width = pixmap.width() as usize;
    let x1 = (bounds.right() * map.sx + map.tx + GLYPH_EDGE_PADDING)
        .ceil()
        .min(width as f32) as usize;
    let y1 = (bounds.bottom() * map.sy + map.ty + GLYPH_EDGE_PADDING)
        .ceil()
        .min(pixmap.height() as f32) as usize;
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    Some(OpaqueBounds {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

#[cfg(test)]
#[test]
fn lcd_canvas_uses_chromium_linux_text_blending() -> Result<(), String> {
    let mut image = tiny_skia::Pixmap::new(4, 4).ok_or("missing canvas")?;
    image.fill(tiny_skia::Color::WHITE);
    let bounds = OpaqueBounds {
        x: 1,
        y: 1,
        width: 2,
        height: 2,
    };
    let result = paint_opaque_text(&mut image.as_mut(), bounds, |canvas| {
        let props = canvas.top_props();
        assert_eq!(props.pixel_geometry(), PixelGeometry::RGBH);
        assert!((props.text_contrast() - 0.2).abs() < f32::EPSILON);
        assert!((props.text_gamma() - 1.2).abs() < f32::EPSILON);
    });
    assert_eq!(result, Ok(()));
    assert!(image.pixels().iter().all(|pixel| pixel.red() == 255));
    Ok(())
}

#[cfg(test)]
#[test]
fn lcd_paints_only_after_a_valid_background_copy() -> Result<(), String> {
    let mut image = tiny_skia::Pixmap::new(4, 4).ok_or("missing canvas")?;
    image.fill(tiny_skia::Color::WHITE);
    let original = image.data().to_vec();
    for (y, width, expected) in [
        (0, 0, Err("LCD surface allocation")),
        (5, 2, Err("LCD pixels")),
        (3, 2, Err("LCD background copy failed")),
        (0, 2, Ok(())),
    ] {
        let bounds = OpaqueBounds {
            x: 0,
            y,
            width,
            height: 2,
        };
        let mut painted = false;
        let result = paint_opaque_text(&mut image.as_mut(), bounds, |canvas| {
            painted = true;
            canvas.clear(skia_safe::Color::BLACK);
        });
        assert_eq!(result, expected.map_err(str::to_owned));
        assert_eq!(painted, expected.is_ok());
        if painted {
            assert_eq!(image.pixels()[0].red(), 0);
            assert_eq!(image.pixels()[2].red(), 255);
        } else {
            assert_eq!(image.data(), original.as_slice());
        }
    }
    Ok(())
}
