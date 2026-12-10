use super::{SvgRasterizeOps, font::observation};

impl SvgRasterizeOps {
    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    pub fn font_work_enabled() -> bool {
        observation::enabled()
    }

    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    pub fn font_work_frame_scope() -> observation::FrameScope {
        observation::FrameScope::enter()
    }

    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    pub fn observe_font_work(domain: &str, value: serde_json::Value) {
        observation::work_value(domain, value);
    }
}

#[cfg(test)]
mod tests {
    use super::{SvgRasterizeOps, observation};
    use sha2::{Digest, Sha256};

    #[test]
    fn font_work_records_the_rendered_svg_fixture_and_closes_the_frame() -> Result<(), String> {
        let svg = include_str!("../../assets/test-fixtures/font-probes/native-class-ja-probe.svg");
        assert!(!SvgRasterizeOps::font_work_enabled());
        let observer = observation::Scope::enter();
        assert!(SvgRasterizeOps::font_work_enabled());
        {
            let _frame = SvgRasterizeOps::font_work_frame_scope();
            let image =
                SvgRasterizeOps::rasterize_html_svg(svg, 1.0).map_err(|error| error.to_string())?;
            assert!(!image.rgba.is_empty());
            let rgba_sha256 = Sha256::digest(&image.rgba)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            SvgRasterizeOps::observe_font_work(
                "frame",
                serde_json::json!({
                    "width": image.width,
                    "height": image.height,
                    "rgbaSha256": rgba_sha256,
                }),
            );
        }
        let snapshot = observer.snapshot();
        let counters = snapshot.operation_counters();
        assert!(snapshot.complete());
        assert_eq!(counters["work"]["frameAttempts"], 1);
        assert_eq!(counters["work"]["frameEndpoints"], 1);
        assert_eq!(counters["work"]["storedFrames"], 1);
        drop(observer);
        assert!(!SvgRasterizeOps::font_work_enabled());
        Ok(())
    }
}
