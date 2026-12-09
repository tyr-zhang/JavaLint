pub mod empty_catch;
pub mod equals_without_hashcode;
pub mod missing_override_annotation;
pub mod switch_without_default;
pub mod system_out_print;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(empty_catch::EmptyCatch),
        Arc::new(equals_without_hashcode::EqualsWithoutHashcode),
        Arc::new(switch_without_default::SwitchWithoutDefault),
        Arc::new(system_out_print::SystemOutPrint),
        Arc::new(missing_override_annotation::MissingOverrideAnnotation),
    ]
}
