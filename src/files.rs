//! Percorsi di OpenCode e scritture locali condivise dalla UI.
use std::{
    env,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn home() -> PathBuf {
    env::home_dir().expect("Cartella personale non disponibile")
}

pub fn config() -> PathBuf {
    env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}

pub fn database() -> PathBuf {
    let dir = env_path("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"));
    dir.join("opencode")
        .join(env_path("OPENCODE_DB").unwrap_or_else(|| "opencode.db".into()))
}

pub fn models() -> PathBuf {
    env_path("XDG_CACHE_HOME")
        .unwrap_or_else(|| home().join(".cache"))
        .join("opencode/models.json")
}

pub fn tray() -> PathBuf {
    #[cfg(windows)]
    if let Some(dir) = env_path("APPDATA") {
        return dir.join("opencode-tray");
    }
    home().join(".config/opencode-tray")
}

fn staged(path: &Path, contents: &str) -> io::Result<NamedTempFile> {
    let mut file = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    file.write_all(contents.as_bytes())?;
    file.as_file().sync_all()?;
    Ok(file)
}

/// Un altro avvio può aver già creato il file. Non sovrascriverlo.
pub fn create(path: &Path, contents: &str) -> io::Result<bool> {
    if path.try_exists()? {
        if path.is_file() {
            return Ok(false);
        }
        return Err(io::Error::other(format!(
            "{} non è un file",
            path.display()
        )));
    }
    match staged(path, contents)?.persist_noclobber(path) {
        Ok(_) => Ok(true),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists && path.is_file() => Ok(false),
        Err(e) => Err(e.error),
    }
}

/// Il file temporaneo è privato (0600 su Unix) e sullo stesso volume.
pub fn replace(path: &Path, contents: &str) -> io::Result<()> {
    staged(path, contents)?.persist(path).map_err(|e| e.error)?;
    Ok(())
}

pub fn move_item(source: &Path, dest: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        renameat_with(CWD, source, CWD, dest, RenameFlags::NOREPLACE)?;
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        if dest.try_exists()? || dest.is_symlink() {
            return Err(io::Error::other("Destinazione già esistente"));
        }
        std::fs::rename(source, dest)
    }
}
