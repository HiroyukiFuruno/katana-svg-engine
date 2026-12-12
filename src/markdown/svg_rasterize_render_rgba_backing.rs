use super::super::{
    GeneratedClipProvenance, GeneratedHtmlTextProvenance, RasterizedSvg, SvgRasterizeError,
    SvgRasterizeOps,
};
use std::cell::RefCell;
use tiny_skia::{IntSize, Pixmap};

const RGBA_BYTES_PER_PIXEL: usize = 4;

struct ReusableRgba {
    size: IntSize,
    pixels: Vec<u8>,
    preserve_on_failure: bool,
}

thread_local! {
    static BACKING: RefCell<Option<ReusableRgba>> = const { RefCell::new(None) };
}

struct RestoreBacking(Option<ReusableRgba>);

impl Drop for RestoreBacking {
    fn drop(&mut self) {
        BACKING.with(|slot| {
            let _ = slot.replace(self.0.take());
        });
    }
}

impl SvgRasterizeOps {
    /// SVG/HTML所有側の接続口。既存画素は再利用せず、実出力寸法に合う確保領域だけを再利用する。
    #[doc(hidden)]
    pub fn rasterize_html_svg_reusing_rgba(
        svg_text: &str,
        scale: f32,
        provenance: &GeneratedClipProvenance,
        html_text: &GeneratedHtmlTextProvenance,
        viewport: (u32, u32),
        pixels: Vec<u8>,
    ) -> Result<RasterizedSvg, SvgRasterizeError> {
        with_reusable_rgba(viewport.0, viewport.1, pixels, || {
            Self::rasterize_html_svg_with_text_provenance(svg_text, scale, provenance, html_text)
        })
    }
}

impl SvgRasterizeOps {
    #[doc(hidden)]
    pub fn rasterize_html_svg_preserving_backing(
        svg_text: &str,
        scale: f32,
        provenance: &GeneratedClipProvenance,
        html_text: &GeneratedHtmlTextProvenance,
        viewport: (u32, u32),
        pixels: Vec<u8>,
    ) -> (Result<RasterizedSvg, SvgRasterizeError>, Option<Vec<u8>>) {
        with_preserved_rgba(viewport, pixels, || {
            Self::rasterize_html_svg_with_text_provenance(svg_text, scale, provenance, html_text)
        })
    }
}

fn with_preserved_rgba<R>(
    viewport: (u32, u32),
    pixels: Vec<u8>,
    operation: impl FnOnce() -> R,
) -> (R, Option<Vec<u8>>) {
    let Some(size) = IntSize::from_wh(viewport.0, viewport.1) else {
        return (operation(), Some(pixels));
    };
    let next = ReusableRgba {
        size,
        pixels,
        preserve_on_failure: true,
    };
    let restore = RestoreBacking(BACKING.with(|slot| slot.replace(Some(next))));
    let result = operation();
    let unused = BACKING.with(|slot| slot.borrow_mut().take().map(|entry| entry.pixels));
    drop(restore);
    (result, unused)
}

fn with_reusable_rgba<R>(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    operation: impl FnOnce() -> R,
) -> R {
    let next = IntSize::from_wh(width, height).map(|size| ReusableRgba {
        size,
        pixels,
        preserve_on_failure: false,
    });
    /* WHY: 一回の同期描画だけに渡す。失敗時や未使用時にも領域を次の描画へ持ち越さない。 */
    let _restore = RestoreBacking(BACKING.with(|slot| slot.replace(next)));
    operation()
}

#[cfg(test)]
pub(super) fn take(width: u32, height: u32) -> Option<Pixmap> {
    take_for_path(width, height, false)
}

pub(super) fn has_preserved_backing() -> bool {
    BACKING.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|entry| entry.preserve_on_failure)
    })
}

pub(super) fn take_for_path(width: u32, height: u32, infallible: bool) -> Option<Pixmap> {
    let size = IntSize::from_wh(width, height)?;
    let bytes = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(RGBA_BYTES_PER_PIXEL)?;
    let mut backing = BACKING.with(|slot| {
        let mut slot = slot.borrow_mut();
        let current = slot.as_ref()?;
        if current.size != size
            || current.pixels.capacity() < bytes
            || (current.preserve_on_failure
                && (!infallible
                    || tiny_skia::PixmapRef::from_bytes(&current.pixels, width, height).is_none()))
        {
            return None;
        }
        slot.take()
    })?;
    backing.pixels.clear();
    backing.pixels.resize(bytes, 0);
    Pixmap::from_vec(backing.pixels, size)
}

#[cfg(test)]
#[path = "svg_rasterize_render_rgba_backing_tests.rs"]
mod tests;
