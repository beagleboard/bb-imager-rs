//! Writing an image to its destinations.

use std::sync::{Arc, mpsc};

use bb_config::config;
#[cfg(feature = "sd")]
use bb_flasher::BBFlasherTarget;
use bb_flasher::{Destination, DownloadFlashingStatus};

use crate::customization::FlashingCustomization;
use crate::img::{Bmap, BoardImage, RemoteSource, SelectedImage};

pub const fn flasher_supported(flasher: config::Flasher) -> bool {
    match flasher {
        #[cfg(feature = "sd")]
        config::Flasher::SdCard
        | config::Flasher::SdCardBootfs
        | config::Flasher::SdCardNoBootloader => true,
        #[cfg(feature = "bcf_cc1352p7")]
        config::Flasher::BeagleConnectFreedom => true,
        #[cfg(feature = "bcf_msp430")]
        config::Flasher::Msp430Usb => true,
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        config::Flasher::Mspm0 => true,
        _ => false,
    }
}

pub fn destinations(
    flasher: config::Flasher,
    filter: bool,
    search: Arc<str>,
) -> Box<[Destination]> {
    let filter_func = move |t: &Destination| {
        search.is_empty() || t.to_string().to_lowercase().contains(search.as_ref())
    };

    match flasher {
        #[cfg(feature = "sd")]
        config::Flasher::SdCard
        | config::Flasher::SdCardBootfs
        | config::Flasher::SdCardNoBootloader => bb_flasher::sd::Target::destinations(filter)
            .map(Destination::SdCard)
            .filter(filter_func)
            .collect(),
        #[cfg(feature = "bcf_cc1352p7")]
        config::Flasher::BeagleConnectFreedom => {
            bb_flasher::bcf::cc1352p7::Target::destinations(filter)
                .map(Destination::BeagleConnectFreedom)
                .filter(filter_func)
                .collect()
        }
        #[cfg(feature = "bcf_msp430")]
        config::Flasher::Msp430Usb => bb_flasher::bcf::msp430::Target::destinations(filter)
            .map(Destination::Msp430)
            .filter(filter_func)
            .collect(),
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        config::Flasher::Mspm0 => bb_flasher::mspm0::Target::destinations(filter)
            .map(Destination::Mspm0)
            .filter(filter_func)
            .collect(),
        _ => unimplemented!(),
    }
}

/// SD cards that can be formatted, matching `search` like [`destinations`].
#[cfg(feature = "sd")]
pub fn format_destinations(filter: bool, search: Arc<str>) -> Box<[bb_flasher::sd::Target]> {
    bb_flasher::sd::Target::destinations(filter)
        .filter(|t| search.is_empty() || t.to_string().to_lowercase().contains(search.as_ref()))
        .collect()
}

/// Format every SD card at once.
///
/// Returns each card that failed, with its error.
#[cfg(feature = "sd")]
pub async fn format(
    dsts: Box<[bb_flasher::sd::Target]>,
) -> Vec<(bb_flasher::sd::Target, Box<str>)> {
    let mut set = tokio::task::JoinSet::new();

    for d in dsts {
        set.spawn_blocking(move || {
            let res = bb_flasher::sd::FormatFlasher::new(d.clone()).flash();
            (d, res)
        });
    }

    let mut failures = Vec::new();

    while let Some(res) = set.join_next().await {
        let (d, res) = res.unwrap();
        if let Err(e) = res {
            tracing::error!("Formatting {d} failed with error: {e:#?}");
            failures.push((d, e.to_string().into()));
        }
    }

    failures
}

/// Flash every destination, reporting each one's progress on `chan`, tagged with its index in
/// `dsts`.
///
/// A remote image is downloaded once, with every destination streaming from the same download.
/// Its download details are looked up in `db` here rather than carried through the pages.
///
/// Returns each destination that failed, with its error. If the image cannot be opened, every
/// destination fails with that error.
#[expect(clippy::too_many_arguments)]
#[cfg_attr(not(feature = "sd"), expect(unused_variables))]
pub async fn flash(
    board: i64,
    img: BoardImage,
    customization: FlashingCustomization,
    dsts: Box<[Destination]>,
    db: bb_imager_db::Db,
    downloader: bb_downloader::Downloader,
    chan: mpsc::SyncSender<(usize, DownloadFlashingStatus)>,
    cancel_sync: bb_helper::cancel::CancellationToken,
) -> Vec<(Destination, Box<str>)> {
    let flasher = img.flasher();

    let opened = resolve_img(board, img, downloader, db, flasher).await;
    let (bootfs, img, bmap) = match opened {
        Ok(x) => x,
        Err(e) => {
            tracing::error!("Failed to open the image: {e:#?}");
            let e: Box<str> = e.to_string().into();
            return dsts.into_iter().map(|d| (d, e.clone())).collect();
        }
    };

    let mut set = tokio::task::JoinSet::new();
    for (i, dst) in dsts.into_iter().enumerate() {
        let (tx, rx) = mpsc::sync_channel(2);
        let chan = chan.clone();
        // Tags this destination's progress; ends once its flash drops `tx`.
        tokio::task::spawn_blocking(move || {
            while let Ok(x) = rx.recv() {
                let _ = chan.try_send((i, x));
            }
        });

        let img = img.clone();
        let customization = customization.clone();
        let bootfs = bootfs.clone();
        let bmap = bmap.clone();
        let cancel_sync = cancel_sync.clone();

        set.spawn_blocking(move || {
            let res = flash_inner(
                img,
                customization,
                dst.clone(),
                flasher,
                bootfs,
                bmap,
                tx,
                cancel_sync,
            );
            (dst, res)
        });
    }

    let mut failures = Vec::new();

    while let Some(res) = set.join_next().await {
        let (d, res) = res.unwrap();
        if let Err(e) = res {
            tracing::error!("Flashing {} failed with error: {e:#?}", d.label());
            failures.push((d, e.to_string().into()));
        }
    }

    failures
}

#[expect(clippy::too_many_arguments)]
#[cfg_attr(not(feature = "sd"), expect(unused_variables))]
fn flash_inner(
    img: SelectedImage,
    customization: FlashingCustomization,
    dst: Destination,
    flasher: config::Flasher,
    bootfs: Option<RemoteSource>,
    bmap: Option<Bmap>,
    chan: mpsc::SyncSender<DownloadFlashingStatus>,
    cancel_sync: bb_helper::cancel::CancellationToken,
) -> anyhow::Result<()> {
    match (img, customization, dst) {
        #[cfg(feature = "sd")]
        (img, customization, Destination::LocalFile(f))
            if matches!(
                flasher,
                config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
            ) =>
        {
            bb_flasher::sd::Flasher::with_file_dest(
                img.into_image_fn(),
                bootfs.map(|x| x.into_archive_fn(None)),
                bmap.map(|x| x.into_fn()),
                f.into(),
                customization.sd_customization(),
            )
            .flash(Some(chan), Some(cancel_sync))
            .map_err(Into::into)
        }
        #[cfg(feature = "sd")]
        (img, customization, Destination::SdCard(t))
            if matches!(
                flasher,
                config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
            ) =>
        {
            bb_flasher::sd::Flasher::new(
                img.into_image_fn(),
                bootfs.map(|x| x.into_archive_fn(None)),
                bmap.map(|x| x.into_fn()),
                t,
                customization.sd_customization(),
                // TODO: Impl properly
                false,
            )
            .flash(Some(chan), Some(cancel_sync))
            .map_err(Into::into)
        }
        #[cfg(feature = "sd")]
        (img, _, Destination::SdCard(t)) if flasher == config::Flasher::SdCardBootfs => {
            let tx = reader_chan(chan);
            bb_flasher::sd::UpdateBootFlasher::new(
                img.into_archive_fn(Some(tx)),
                t,
                Some(cancel_sync),
            )
            .flash()
            .map_err(Into::into)
        }
        #[cfg(feature = "sd")]
        (img, _, Destination::LocalFile(t)) if flasher == config::Flasher::SdCardBootfs => {
            let tx = reader_chan(chan);
            bb_flasher::sd::UpdateBootFlasher::with_file_dest(
                img.into_archive_fn(Some(tx)),
                t.into(),
                Some(cancel_sync),
            )
            .flash()
            .map_err(Into::into)
        }
        #[cfg(feature = "bcf_cc1352p7")]
        (img, FlashingCustomization::Bcf, Destination::BeagleConnectFreedom(t)) => {
            bb_flasher::bcf::cc1352p7::Flasher::new(img.into_image_fn(), t, true, Some(cancel_sync))
                .flash(Some(chan))
                .map_err(Into::into)
        }
        #[cfg(feature = "bcf_msp430")]
        (img, FlashingCustomization::Msp430, Destination::Msp430(t)) => {
            bb_flasher::bcf::msp430::Flasher::new(img.into_image_fn(), t)
                .flash(Some(chan))
                .map_err(Into::into)
        }
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        (img, FlashingCustomization::Zepto, Destination::Mspm0(t)) => {
            bb_flasher::mspm0::Flasher::no_prep(img.into_image_fn(), t, true, Some(cancel_sync))
                .flash(Some(chan))
                .map_err(Into::into)
        }
        (img, _, Destination::LocalFile(t)) => {
            let cb = img.into_image_fn();
            let (img, size) = cb()?;
            let mut dest = std::fs::File::create(t)?;

            let tx = reader_chan(chan);
            let mut img_reader =
                bb_helper::reader_progress::ReaderWithProgress::new(img, size, Some(tx));

            std::io::copy(&mut img_reader, &mut dest)?;
            dest.sync_all().map_err(Into::into)
        }
        _ => unimplemented!(),
    }
}

async fn resolve_bootfs(
    db: bb_imager_db::Db,
    flasher: config::Flasher,
    downloader: bb_downloader::Downloader,
    board: i64,
) -> anyhow::Result<Option<RemoteSource>> {
    // Every SD flash is handed the board's archive; only images that carry no bootloader of
    // their own may have it written over their boot partition.
    if cfg!(feature = "sd") && flasher == config::Flasher::SdCardNoBootloader {
        let db = db.clone();
        let downloader = downloader.clone();
        let bootfs = tokio::task::spawn_blocking(move || {
            let bootfs = db
                .board_by_id(board)?
                .bootfs
                .ok_or(anyhow::anyhow!("No bootloader available for this board"))?;
            Ok::<_, anyhow::Error>(RemoteSource::new(
                bootfs.url,
                bootfs.image_download_sha256,
                bootfs.image_download_size,
                downloader,
            ))
        })
        .await
        .unwrap()?;
        Ok(Some(bootfs))
    } else {
        Ok(None)
    }
}

async fn resolve_board_img(
    img: BoardImage,
    downloader: bb_downloader::Downloader,
    db: bb_imager_db::Db,
    flasher: config::Flasher,
) -> Result<(SelectedImage, Option<Bmap>), bb_imager_db::Error> {
    match img {
        BoardImage::Local { img, .. } => Ok((SelectedImage::from(img), None)),
        BoardImage::Remote { id, .. } => tokio::task::spawn_blocking(move || {
            let image = db.os_image_by_id(id)?;
            let img = RemoteSource::from_img(&image, downloader.clone(), flasher);

            let bmap = if cfg!(feature = "sd") {
                image.bmap.map(|url| Bmap::new(*url, downloader))
            } else {
                None
            };

            Ok((img.into(), bmap))
        })
        .await
        .unwrap(),
    }
}

async fn resolve_img(
    board: i64,
    img: BoardImage,
    downloader: bb_downloader::Downloader,
    db: bb_imager_db::Db,
    flasher: config::Flasher,
) -> anyhow::Result<(Option<RemoteSource>, SelectedImage, Option<Bmap>)> {
    let bootfs = resolve_bootfs(db.clone(), flasher, downloader.clone(), board).await?;
    let (img, bmap) = resolve_board_img(img, downloader, db, flasher).await?;

    Ok::<_, anyhow::Error>((bootfs, img, bmap))
}

fn reader_chan(chan: mpsc::SyncSender<DownloadFlashingStatus>) -> mpsc::SyncSender<f32> {
    let (tx, rx) = std::sync::mpsc::sync_channel(4);
    std::thread::spawn(move || {
        rx.iter()
            .map(DownloadFlashingStatus::Writing)
            .for_each(|x| {
                let _ = chan.try_send(x);
            });
    });

    tx
}
