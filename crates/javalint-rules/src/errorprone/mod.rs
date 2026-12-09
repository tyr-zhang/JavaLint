pub mod empty_catch;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![Arc::new(empty_catch::EmptyCatch)]
}
