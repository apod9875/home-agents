//! Where an agent's credential is kept. One file per profile, readable only by
//! the current user, so several agents can share a computer.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Profile {
    pub server: String,
    pub token: String,
}

fn folder() -> io::Result<PathBuf> {
    if let Some(folder) = env::var_os("HA_CONFIG_DIR") {
        return Ok(folder.into());
    }
    let base = if cfg!(windows) { env::var_os("APPDATA") } else { env::var_os("XDG_CONFIG_HOME") };
    base.map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".config")))
        .map(|base| base.join("home-agents"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder found, set HA_CONFIG_DIR"))
}

pub fn path(name: &str) -> io::Result<PathBuf> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a profile name can only have letters, digits, - and _",
        ));
    }
    Ok(folder()?.join(format!("{name}.json")))
}

pub fn load(path: &Path) -> io::Result<Profile> {
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

/// Written to a private temporary file first, so a failure never leaves half a profile.
pub fn save(path: &Path, profile: &Profile) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(&serde_json::to_vec_pretty(profile)?)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        // Best effort: the error worth reporting is the first one.
        drop(fs::remove_file(&temporary));
    }
    written
}
