use super::DiagramV8Runtime;

#[test]
fn bridge_error_ignores_unavailable_v8_message_allocation() {
    DiagramV8Runtime::ensure_initialized();
    DiagramV8Runtime::with_empty_try_catch(|scope| {
        super::throw_bridge_error_with_message(scope, None);
        assert!(scope.exception().is_none());
    });
}
