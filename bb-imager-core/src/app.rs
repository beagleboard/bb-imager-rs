use std::path::PathBuf;

use bb_imager_persistence::GuiConfiguration;

use crate::constants::PACKAGE_QUALIFIER;

pub fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from(
        PACKAGE_QUALIFIER.0,
        PACKAGE_QUALIFIER.1,
        PACKAGE_QUALIFIER.2,
    )
}

pub fn config_path() -> Option<PathBuf> {
    Some(project_dirs()?.config_local_dir().join("config.json"))
}

/// The saved app configuration, or the defaults if there is none yet or it cannot be read.
pub fn load_config() -> GuiConfiguration {
    config_path()
        .ok_or(std::io::ErrorKind::NotFound.into())
        .and_then(|p| GuiConfiguration::load(&p))
        .inspect_err(|e| {
            // A missing file is just a first run.
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("Failed to load GUI configuration, using defaults: {e}");
            }
        })
        .unwrap_or_default()
}

/// Save the app configuration to [`config_path`].
pub fn save_config(config: &GuiConfiguration) -> std::io::Result<()> {
    config.save(&config_path().ok_or(std::io::ErrorKind::NotFound)?)
}

pub fn log_file_path() -> PathBuf {
    let dirs = project_dirs().unwrap();
    dirs.cache_dir().with_file_name(format!(
        "{}.{}.{}.log",
        PACKAGE_QUALIFIER.0, PACKAGE_QUALIFIER.1, PACKAGE_QUALIFIER.2
    ))
}

/// The session log, for the fail pages. On error, a line saying why it could not be read.
pub async fn read_logs() -> Box<str> {
    let path = log_file_path();
    tokio::fs::read(&path).await.map_or_else(
        |e| {
            tracing::warn!("Failed to read logs at {}: {e}", path.display());
            format!("Failed to read the log file {}: {e}", path.display()).into()
        },
        |x| String::from_utf8_lossy(&x).into(),
    )
}

pub fn downloader() -> std::io::Result<bb_downloader::Downloader> {
    bb_downloader::Downloader::new(project_dirs().unwrap().cache_dir().to_path_buf())
}
