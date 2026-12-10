pub mod empty_catch;
pub mod equals_constant_first;
pub mod equals_without_hashcode;
pub mod foreach_no_add_remove;
pub mod missing_override_annotation;
pub mod no_catch_runtime_exception;
pub mod no_print_stack_trace;
pub mod pojo_tostring_required;
pub mod switch_without_default;
pub mod system_out_print;
pub mod thread_create_directly;
pub mod thread_pool_not_executors;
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
        Arc::new(thread_pool_not_executors::ThreadPoolNotExecutors),
        Arc::new(thread_create_directly::ThreadCreateDirectly),
        Arc::new(foreach_no_add_remove::ForeachNoAddRemove),
        Arc::new(equals_constant_first::EqualsConstantFirst),
        Arc::new(pojo_tostring_required::PojoToStringRequired),
    ]
}
