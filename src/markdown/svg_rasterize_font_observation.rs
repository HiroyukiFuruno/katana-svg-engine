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
