pub mod braces_required;
pub mod class_javadoc_required;
pub mod comment_space;
pub mod import_order;
pub mod indentation_tabs;
pub mod line_too_long;
pub mod long_suffix_uppercase;
pub mod missing_newline_at_eof;
pub mod trailing_whitespace;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(import_order::ImportOrder),
        Arc::new(line_too_long::LineTooLong),
        Arc::new(indentation_tabs::IndentationTabs),
        Arc::new(trailing_whitespace::TrailingWhitespace),
        Arc::new(missing_newline_at_eof::MissingNewlineAtEof),
        Arc::new(braces_required::BracesRequired),
        Arc::new(class_javadoc_required::ClassJavadocRequired),
        Arc::new(comment_space::CommentSpace),
        Arc::new(long_suffix_uppercase::LongSuffixUppercase),
    ]
}
