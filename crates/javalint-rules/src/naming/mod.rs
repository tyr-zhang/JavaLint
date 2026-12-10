pub mod abstract_class_prefix;
pub mod boolean_pojo_no_is_prefix;
pub mod class_name_pascal_case;
pub mod constant_name_upper_snake;
pub mod exception_class_suffix;
pub mod method_name_camel_case;
pub mod package_name_lowercase;
pub mod variable_name_camel_case;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(class_name_pascal_case::ClassNamePascalCase),
        Arc::new(method_name_camel_case::MethodNameCamelCase),
        Arc::new(constant_name_upper_snake::ConstantNameUpperSnake),
        Arc::new(variable_name_camel_case::VariableNameCamelCase),
        Arc::new(package_name_lowercase::PackageNameLowercase),
        Arc::new(boolean_pojo_no_is_prefix::BooleanPojoNoIsPrefix),
        Arc::new(abstract_class_prefix::AbstractClassPrefix),
        Arc::new(exception_class_suffix::ExceptionClassSuffix),
    ]
}
