pub use katana_js_runtime::private_v8;

pub mod diagram_js_runtime;
pub use diagram_js_runtime::DiagramV8Runtime;

// 既存bridge testの元crateパスを保持し、移植時のimport差分を最小化する。
pub mod markdown {
    pub use crate::diagram_js_runtime;
    pub use katana_svg_engine::markdown::svg_rasterize;
}

pub mod system {
    pub use katana_render_support::process::ProcessService;
}

// 既存testが使うcompile入口を共通runtimeへ委譲する。
pub mod v8_script {
    pub struct ScriptCompiler;

    impl ScriptCompiler {
        pub fn compile_with_origin<'scope>(
            scope: &mut crate::private_v8::PinScope<'scope, '_>,
            source: crate::private_v8::Local<'scope, crate::private_v8::String>,
            origin_name: crate::private_v8::Local<'scope, crate::private_v8::String>,
        ) -> Option<crate::private_v8::Local<'scope, crate::private_v8::Script>> {
            katana_js_runtime::JsRuntime::compile_with_origin(scope, source, origin_name)
        }
    }
}
