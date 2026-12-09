//! SVGの依存実装を同じ配布物へ収容する内部境界。

#[cfg(test)]
/* WHY: 外部vendorのallow継承を打ち消し、KRR所有SVGモデルテストへ厳格lintを適用する。 */
macro_rules! owned_svg_model_tests {
    ($path:literal) => {
        #[deny(
            dead_code,
            unused_imports,
            clippy::all,
            clippy::cognitive_complexity,
            clippy::too_many_lines,
            clippy::unwrap_used,
            clippy::wildcard_imports
        )]
        #[path = $path]
        mod model_tests;
    };
}

#[cfg(test)]
pub(crate) use owned_svg_model_tests;

#[cfg(test)]
fn init_test_logger() {
    static LOGGER: std::sync::Once = std::sync::Once::new();
    LOGGER.call_once(|| {
        if let Err(error) = env_logger::Builder::new()
            .is_test(true)
            .filter_level(log::LevelFilter::Warn)
            .try_init()
        {
            assert!(log::log_enabled!(log::Level::Warn), "{error}");
        }
    });
}

#[rustfmt::skip]
#[path = "../vendor/svg-engine/resvg/lib.rs"]
pub mod resvg;

#[rustfmt::skip]
#[path = "../vendor/svg-engine/usvg/lib.rs"]
pub mod usvg;

#[cfg(test)]
#[path = "svg_engine_truncated_outline_fixture.rs"]
mod truncated_outline_fixture;

#[cfg(test)]
#[path = "svg_engine_writer_tests.rs"]
mod writer_tests;
