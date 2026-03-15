mod meta;
mod registry;
mod service;
mod switch;

pub use meta::ProfileMetadata;
pub use registry::{ProfileRecord, ProfileRegistry};
pub use service::{finalize_added_profile, remove_profile};
pub use switch::use_profile;
