pub mod unused_import;
pub mod unused_local_variable;
pub mod unused_private_field;
pub mod unused_private_method;
pub mod unused_private_nested_class;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(unused_import::UnusedImport),
        Arc::new(unused_local_variable::UnusedLocalVariable),
        Arc::new(unused_private_field::UnusedPrivateField),
        Arc::new(unused_private_method::UnusedPrivateMethod),
        Arc::new(unused_private_nested_class::UnusedPrivateNestedClass),
    ]
}
