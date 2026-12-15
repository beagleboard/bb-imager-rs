use std::path::PathBuf;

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
