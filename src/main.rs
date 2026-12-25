use anyhow::{Result, bail};
use log::{error, info};

mod defs;
mod mount;
mod sync;

fn main() -> Result<()> {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("meta-overlayfs"),
    );

    // Dual-directory support: metadata + content
    let metadata_dir = std::env::var("MODULE_METADATA_DIR")
        .unwrap_or_else(|_| defs::MODULE_METADATA_DIR.to_string());
    let content_dir = std::env::var("MODULE_CONTENT_DIR")
        .unwrap_or_else(|_| defs::MODULE_CONTENT_DIR.to_string());

    info!(
        "meta-overlayfs v{}: metadata in {metadata_dir}, content in {content_dir}",
        env!("CARGO_PKG_VERSION")
    );

    match std::env::args().nth(1).as_deref() {
        Some("sync") => sync::sync_modules(&metadata_dir, &content_dir),
        Some("mount") => mount::mount_modules_systemlessly(&metadata_dir, &content_dir),
        Some("umount") => mount::umount_partitions(),
        _ => bail!("Usage: meta-overlayfs <sync|mount|umount>"),
    }
    .inspect_err(|e| error!("{e:#}"))
}
