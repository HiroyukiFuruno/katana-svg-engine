pub use katana_js_runtime::DiagramRuntimeScript;
use katana_js_runtime::{ExecutionScope, JsRuntime};

#[path = "diagram_bridge_registration.rs"]
mod diagram_bridge_registration;
#[path = "diagram_color_bridge.rs"]
mod diagram_color_bridge;
#[path = "diagram_font_bridge.rs"]
mod diagram_font_bridge;
#[path = "diagram_geometry_bridge.rs"]
mod diagram_geometry_bridge;
#[path = "diagram_svg_font_bridge.rs"]
mod diagram_svg_font_bridge;

pub(crate) type DiagramTryCatchScope<'pin, 'scope, 'object, 'isolate> =
    ExecutionScope<'pin, 'scope, 'object, 'isolate>;

fn throw_bridge_error(scope: &mut v8::PinScope, message: &str) {
    let message = v8::String::new(scope, message);
    throw_bridge_error_with_message(scope, message);
}

fn throw_bridge_error_with_message<'scope>(
    scope: &mut v8::PinScope<'scope, '_>,
    message: Option<v8::Local<'scope, v8::String>>,
) {
    if let Some(message) = message {
        let error = v8::Exception::error(scope, message);
        scope.throw_exception(error);
    }
}

#[path = "diagram_bridge_result.rs"]
mod diagram_bridge_result;
use diagram_bridge_result::return_completed_bridge_object;

fn set_bridge_number_property(
    scope: &mut v8::PinScope,
    object: v8::Local<v8::Object>,
    name: &str,
    value: f64,
    allocation_error: &'static str,
    write_error: &'static str,
) -> Result<(), &'static str> {
    let key = v8::String::new(scope, name).ok_or(allocation_error)?;
    let value = v8::Number::new(scope, value);
    /* WHY: 結果辞書の値をprototype setterに奪わせず、書込み不能も検出する。 */
    if object.create_data_property(scope, key.into(), value.into()) != Some(true) {
        return Err(write_error);
    }
    Ok(())
}

pub struct DiagramV8Runtime;

impl DiagramV8Runtime {
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_empty_try_catch<R>(
        assert_empty: impl for<'pin, 'scope, 'object, 'isolate> FnOnce(
            &mut DiagramTryCatchScope<'pin, 'scope, 'object, 'isolate>,
        ) -> R,
    ) -> R {
        JsRuntime::with_context(assert_empty)
    }

    pub fn render(scripts: &[DiagramRuntimeScript<'_>]) -> Result<String, String> {
        JsRuntime::with_context(|scope| {
            // 元実装の登録順を維持する。font bridgeはSVG font bridgeも登録する。
            diagram_font_bridge::install(scope)?;
            diagram_geometry_bridge::install(scope)?;

            let mut rendered = String::new();
            for script in scripts {
                rendered = JsRuntime::evaluate(scope, script)?;
            }
            Ok(rendered)
        })
    }

    pub fn ensure_initialized() {
        JsRuntime::initialize();
    }
}

#[cfg(test)]
#[path = "diagram_js_runtime_tests.rs"]
mod tests;

use crate::private_v8 as v8;
