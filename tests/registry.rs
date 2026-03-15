use std::path::Path;

use chrono::TimeZone;
use pretty_assertions::assert_eq;
use tempfile::tempdir;

use codex_login_manager::accounts::{ProfileMetadata, ProfileRecord, ProfileRegistry};

#[test]
fn new_registry_defaults() {
    let registry = ProfileRegistry::default();
    assert_eq!(registry.version, 1);
    assert_eq!(registry.active_profile, None);
    assert!(registry.profiles.is_empty());
}

#[test]
fn save_and_load_roundtrip() {
    let temp = tempdir().unwrap();
    let mut registry = ProfileRegistry::default();
    registry.add(sample_record("work")).unwrap();
    registry.set_active_profile(Some("work")).unwrap();

    registry.save(temp.path()).unwrap();
    let loaded = ProfileRegistry::load(temp.path()).unwrap();

    assert_eq!(loaded, registry);
}

#[test]
fn duplicate_profile_ids_are_rejected() {
    let mut registry = ProfileRegistry::default();
    registry.add(sample_record("work")).unwrap();

    let err = registry.add(sample_record("work")).unwrap_err();
    assert!(err.to_string().contains("already exists"));
}

#[test]
fn active_profile_updates_validate_membership() {
    let mut registry = ProfileRegistry::default();
    registry.add(sample_record("work")).unwrap();
    registry.set_active_profile(Some("work")).unwrap();
    assert_eq!(registry.active_profile.as_deref(), Some("work"));

    let err = registry.set_active_profile(Some("missing")).unwrap_err();
    assert!(err.to_string().contains("missing"));
}

#[test]
fn profile_id_sanitization_is_stable() {
    assert_eq!(
        ProfileRegistry::sanitize_profile_id(" Work Account @ Example.Com "),
        "work-account-example-com"
    );
}

#[test]
fn profile_metadata_roundtrip() {
    let temp = tempdir().unwrap();
    let metadata = ProfileMetadata::from_record(&sample_record("work"));

    metadata.save(meta_dir(temp.path(), "work").as_path()).unwrap();
    let loaded = ProfileMetadata::load(meta_dir(temp.path(), "work").as_path()).unwrap();

    assert_eq!(loaded, metadata);
}

fn sample_record(id: &str) -> ProfileRecord {
    ProfileRecord {
        id: id.to_string(),
        label: format!("{id} label"),
        email: Some(format!("{id}@example.com")),
        account_id: Some(format!("acct_{id}")),
        plan_type: Some("pro".to_string()),
        created_at: chrono::Utc.with_ymd_and_hms(2026, 3, 13, 12, 0, 0).unwrap(),
        last_used_at: None,
    }
}

fn meta_dir(root: &Path, profile_id: &str) -> std::path::PathBuf {
    root.join(profile_id)
}
