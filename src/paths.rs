use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

pub fn resolve_codex_home(explicit: Option<PathBuf>) -> Result<PathBuf> {
    match explicit {
        Some(path) => canonicalize_existing_dir(&path, "explicit --codex-home"),
        None => match env::var("CODEX_HOME").ok().filter(|value| !value.is_empty()) {
            Some(path) => canonicalize_existing_dir(Path::new(&path), "CODEX_HOME"),
            None => Ok(default_codex_home()?),
        },
    }
}

pub fn manager_home(codex_home: &Path) -> PathBuf {
    codex_home.join("external-login-manager")
}

pub fn profiles_dir(codex_home: &Path) -> PathBuf {
    manager_home(codex_home).join("profiles")
}

pub fn registry_file(codex_home: &Path) -> PathBuf {
    manager_home(codex_home).join("registry.json")
}

pub fn profile_dir(codex_home: &Path, profile_id: &str) -> PathBuf {
    profiles_dir(codex_home).join(profile_id)
}

pub fn profile_auth_file(codex_home: &Path, profile_id: &str) -> PathBuf {
    profile_dir(codex_home, profile_id).join("auth.json")
}

pub fn profile_meta_file(codex_home: &Path, profile_id: &str) -> PathBuf {
    profile_dir(codex_home, profile_id).join("meta.json")
}

fn canonicalize_existing_dir(path: &Path, label: &str) -> Result<PathBuf> {
    let metadata = std::fs::metadata(path).with_context(|| {
        format!("failed to read {label} at {}", path.display())
    })?;

    if !metadata.is_dir() {
        bail!("{label} at {} is not a directory", path.display());
    }

    path.canonicalize()
        .with_context(|| format!("failed to canonicalize {label} at {}", path.display()))
}

fn default_codex_home() -> Result<PathBuf> {
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        return Ok(home.join(".codex"));
    }

    if let Some(profile) = env::var_os("USERPROFILE").map(PathBuf::from) {
        return Ok(profile.join(".codex"));
    }

    let home_drive = env::var_os("HOMEDRIVE");
    let home_path = env::var_os("HOMEPATH");
    match (home_drive, home_path) {
        (Some(drive), Some(path)) => Ok(PathBuf::from(format!(
            "{}{}",
            drive.to_string_lossy(),
            path.to_string_lossy()
        ))
        .join(".codex")),
        _ => bail!("could not determine home directory for default CODEX_HOME"),
    }
}
