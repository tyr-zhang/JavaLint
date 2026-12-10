pub mod hardcoded_credential;
pub mod insecure_deserialization;
pub mod predictable_random;
pub mod sql_injection_concat;
pub mod weak_encryption;
pub mod weak_hash;
pub mod xxe_unsafe_xml;

use std::sync::Arc;

use javalint_core::rule::Rule;

pub fn rules() -> Vec<Arc<dyn Rule>> {
    vec![
        Arc::new(hardcoded_credential::HardcodedCredential),
        Arc::new(weak_hash::WeakHash),
        Arc::new(weak_encryption::WeakEncryption),
        Arc::new(predictable_random::PredictableRandom),
        Arc::new(sql_injection_concat::SqlInjectionConcat),
        Arc::new(insecure_deserialization::InsecureDeserialization),
        Arc::new(xxe_unsafe_xml::XxeUnsafeXml),
    ]
}
