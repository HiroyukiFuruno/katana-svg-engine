use super::{
    GeneratedClipProvenance, GeneratedHtmlTextProvenance, RasterizedSvg, SvgRasterizeError,
    SvgRasterizeOps,
};

impl SvgRasterizeOps {
    #[cfg(any(test, feature = "test-support"))]
    pub fn rasterize_html_svg(
        svg_text: &str,
        scale: f32,
    ) -> Result<RasterizedSvg, SvgRasterizeError> {
        Self::rasterize_html_svg_with_provenance(
            svg_text,
            scale,
            &GeneratedClipProvenance::default(),
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn rasterize_html_svg_with_provenance(
        svg_text: &str,
        scale: f32,
        provenance: &GeneratedClipProvenance,
    ) -> Result<RasterizedSvg, SvgRasterizeError> {
        Self::rasterize_html_svg_with_text_provenance(
            svg_text,
            scale,
            provenance,
            &GeneratedHtmlTextProvenance::default(),
        )
    }

    pub fn rasterize_html_svg_with_text_provenance(
        svg_text: &str,
        scale: f32,
        provenance: &GeneratedClipProvenance,
        html_text: &GeneratedHtmlTextProvenance,
    ) -> Result<RasterizedSvg, SvgRasterizeError> {
        #[cfg(target_os = "macos")]
        {
            use super::font::platform::{PlatformFontStrategy, font_platform};
            // 単独描画でもシステム書体の初期化から個々の書体の復号・描画までを同じ解放範囲に含める。
            font_platform().with_temporary_font_objects(|| {
                super::font::rasterize_html_known_or_eager(svg_text, scale, provenance, html_text)
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = html_text;
            super::html_resvg::rasterize(svg_text, scale, provenance)
        }
    }
}
