use url::Url;

/// Download remote config `id` from `url` and merge it into `db`.
pub async fn add_remote_config(
    db: bb_imager_db::Db,
    downloader: bb_downloader::Downloader,
    id: i64,
    url: Url,
) -> anyhow::Result<()> {
    let cfg: bb_config::config::Config = downloader.download_json_no_cache(url).await?;
    tracing::debug!("Update Config: {:#?}", cfg);

    tokio::task::spawn_blocking(move || db.add_config(cfg, Some(id)))
        .await
        .unwrap()
        .map_err(Into::into)
}

/// Download remote sublist `id` from `url` and store its items in `db`.
pub async fn resolve_remote_sublist(
    db: bb_imager_db::Db,
    downloader: bb_downloader::Downloader,
    id: i64,
    url: Url,
) -> std::io::Result<()> {
    let items: Box<[bb_config::config::OsListItem]> =
        downloader.download_json_no_cache(url).await?;

    tokio::task::spawn_blocking(move || db.os_remote_sublist_resolve(id, &items).unwrap())
        .await
        .unwrap();
    Ok(())
}
