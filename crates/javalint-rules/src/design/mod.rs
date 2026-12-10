pub mod class_too_long;
pub mod collection_initial_size;
pub mod cyclomatic_complexity;
pub mod deep_nesting;
pub mod method_too_long;
pub mod string_concat_in_loop;
pub mod too_many_parameters;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(cyclomatic_complexity::CyclomaticComplexity),
        Arc::new(method_too_long::MethodTooLong),
        Arc::new(class_too_long::ClassTooLong),
        Arc::new(too_many_parameters::TooManyParameters),
        Arc::new(deep_nesting::DeepNesting),
        Arc::new(string_concat_in_loop::StringConcatInLoop),
        Arc::new(collection_initial_size::CollectionInitialSize),
    ]
}
