pub mod empty_catch;
pub mod equals_without_hashcode;
pub mod missing_override_annotation;
pub mod no_catch_runtime_exception;
pub mod no_print_stack_trace;
pub mod switch_without_default;
pub mod system_out_print;
pub mod throw_generic_exception;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(empty_catch::EmptyCatch),
        Arc::new(equals_without_hashcode::EqualsWithoutHashcode),
        Arc::new(switch_without_default::SwitchWithoutDefault),
        Arc::new(system_out_print::SystemOutPrint),
        Arc::new(missing_override_annotation::MissingOverrideAnnotation),
        Arc::new(no_catch_runtime_exception::NoCatchRuntimeException),
        Arc::new(throw_generic_exception::ThrowGenericException),
        Arc::new(no_print_stack_trace::NoPrintStackTrace),
    ]
}
