// Mirror module content from the modules directory into the image

use anyhow::{Context, Result};
use log::{info, warn};
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, OsStr};
use std::fs::{self, Metadata, Permissions};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, lchown, symlink};
use std::path::Path;

use rustix::fs::{
    AtFlags, CWD, FileType, Mode, Timespec, Timestamps, UTIME_OMIT, XattrFlags, lgetxattr,
    llistxattr, llistxattr_query, lremovexattr, lsetxattr, mknodat, syncfs, utimensat,
};
use rustix::io::Errno;

use crate::defs::{DISABLE_FILE_NAME, PARTITIONS, SKIP_MOUNT_FILE_NAME};

/// Records which version of the source file a copy was made from
const STAMP_XATTR: &CStr = c"trusted.meta_overlayfs.stamp";

const SELINUX_XATTR: &CStr = c"security.selinux";
const CAPABILITY_XATTR: &CStr = c"security.capability";
const OVERLAY_XATTR_PREFIX: &[u8] = b"trusted.overlay.";

/// Make `content_dir` match the modules in `metadata_dir`
///
/// A module that can't be copied is removed from `content_dir`, so that it is
/// never mounted with only part of its files.
pub fn sync_modules(metadata_dir: &str, content_dir: &str) -> Result<()> {
    let metadata_dir = Path::new(metadata_dir);
    let content_dir = Path::new(content_dir);

    for entry in fs::read_dir(content_dir)
        .with_context(|| format!("Failed to read {}", content_dir.display()))?
    {
        let entry = entry?;
        let name = entry.file_name();
        if name != "lost+found" && !has_content(&metadata_dir.join(&name)) {
            info!("Removing {}", name.display());
            remove(&entry.path())?;
        }
    }

    for entry in fs::read_dir(metadata_dir)
        .with_context(|| format!("Failed to read {}", metadata_dir.display()))?
    {
        let entry = entry?;
        let module = entry.path();
        if !has_content(&module) || module.join(DISABLE_FILE_NAME).exists() {
            continue;
        }

        let dest = content_dir.join(entry.file_name());
        if let Err(e) = sync_module(&module, &dest) {
            warn!("Failed to copy {}, skipping: {e:#}", module.display());
            remove(&dest)?;
        }
    }

    // With /data full, copying succeeds and only the writeback fails
    let image = fs::File::open(content_dir)?;
    syncfs(&image).with_context(|| "Failed to write the image")
}

fn has_content(module: &Path) -> bool {
    module.join("module.prop").exists()
        && !module.join(SKIP_MOUNT_FILE_NAME).exists()
        && PARTITIONS.iter().any(|part| module.join(part).is_dir())
}

fn is_real_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn sync_module(module: &Path, dest: &Path) -> Result<()> {
    make_dir(dest)?;

    let mut copied = 0;
    for part in PARTITIONS {
        let (src, dst) = (module.join(part), dest.join(part));
        // Some modules have vendor -> system/vendor, so follow links here
        if src.is_dir() {
            copied += sync_tree(&src, &dst)?;
        } else {
            remove(&dst)?;
        }
    }
    sync_attrs(module, dest, &module.symlink_metadata()?)?;

    if copied > 0 {
        info!("Copied {copied} file(s) from {}", module.display());
    }
    Ok(())
}

/// Returns the number of entries that had to be copied
fn sync_tree(src: &Path, dst: &Path) -> Result<usize> {
    let meta = src
        .symlink_metadata()
        .with_context(|| format!("Failed to stat {}", src.display()))?;

    if !meta.is_dir() {
        return copy_entry(src, dst, &meta).with_context(|| format!("copy {}", src.display()));
    }

    make_dir(dst)?;
    for entry in fs::read_dir(dst)? {
        let entry = entry?;
        if src.join(entry.file_name()).symlink_metadata().is_err() {
            remove(&entry.path())?;
        }
    }

    let mut copied = 0;
    for entry in fs::read_dir(src)? {
        let name = entry?.file_name();
        copied += sync_tree(&src.join(&name), &dst.join(&name))?;
    }
    sync_attrs(src, dst, &meta)?;
    Ok(copied)
}

fn copy_entry(src: &Path, dst: &Path, meta: &Metadata) -> Result<usize> {
    // Zips often carry fixed timestamps, so the mtime can't tell two versions
    // of a file apart. The ctime can't be set and covers attributes as well.
    let stamp = format!("{}.{}", meta.ctime(), meta.ctime_nsec());
    if get_xattr(dst, STAMP_XATTR)?.is_some_and(|v| v == stamp.as_bytes()) {
        return Ok(0);
    }
    remove(dst)?;

    let file_type = meta.file_type();
    if file_type.is_file() {
        fs::copy(src, dst)?;
    } else if file_type.is_symlink() {
        symlink(fs::read_link(src)?, dst)?;
    } else {
        // Mostly overlayfs whiteouts, which are 0:0 character devices
        let node_type = FileType::from_raw_mode(meta.mode());
        mknodat(CWD, dst, node_type, Mode::empty(), meta.rdev())?;
    }
    sync_attrs(src, dst, meta)?;

    // Last, so that an incomplete copy is never taken as valid
    lsetxattr(dst, STAMP_XATTR, stamp.as_bytes(), XattrFlags::empty())?;
    Ok(1)
}

fn sync_attrs(src: &Path, dst: &Path, meta: &Metadata) -> Result<()> {
    let old = dst.symlink_metadata()?;

    if (old.uid(), old.gid()) != (meta.uid(), meta.gid()) {
        lchown(dst, Some(meta.uid()), Some(meta.gid()))?;
    }
    if !meta.is_symlink() {
        fs::set_permissions(dst, Permissions::from_mode(meta.mode() & 0o7777))?;
    }

    // After chown(), which drops file capabilities
    let wanted = copied_xattrs(src)?;
    let current = copied_xattrs(dst)?;
    for (name, value) in &wanted {
        if current.get(name) == Some(value) {
            continue;
        }
        match lsetxattr(dst, name, value, XattrFlags::empty()) {
            // The file still works with the default label
            Err(e) if name.as_c_str() == SELINUX_XATTR => {
                warn!("Failed to label {}: {e}", dst.display());
            }
            result => result.with_context(|| format!("set {name:?} on {}", dst.display()))?,
        }
    }
    for name in current.keys() {
        if name.as_c_str() != SELINUX_XATTR && !wanted.contains_key(name) {
            lremovexattr(dst, name)?;
        }
    }

    let times = Timestamps {
        last_access: Timespec {
            tv_sec: 0,
            tv_nsec: UTIME_OMIT,
        },
        last_modification: Timespec {
            tv_sec: meta.mtime(),
            tv_nsec: meta.mtime_nsec() as _,
        },
    };
    utimensat(CWD, dst, &times, AtFlags::SYMLINK_NOFOLLOW)?;
    Ok(())
}

fn copied_xattrs(path: &Path) -> Result<BTreeMap<CString, Vec<u8>>> {
    let mut names = vec![0; llistxattr_query(path)?];
    let len = llistxattr(path, &mut names[..])?;

    let mut xattrs = BTreeMap::new();
    for name in names[..len].split_inclusive(|b| *b == 0) {
        let name = CStr::from_bytes_with_nul(name)?;
        if (name == SELINUX_XATTR
            || name == CAPABILITY_XATTR
            || name.to_bytes().starts_with(OVERLAY_XATTR_PREFIX))
            && let Some(value) = get_xattr(path, name)?
        {
            xattrs.insert(name.to_owned(), value);
        }
    }
    Ok(xattrs)
}

fn get_xattr(path: &Path, name: &CStr) -> Result<Option<Vec<u8>>> {
    let mut value = vec![0; 1024];
    match lgetxattr(path, name, &mut value[..]) {
        Ok(len) => {
            value.truncate(len);
            Ok(Some(value))
        }
        Err(Errno::NODATA | Errno::NOENT) => Ok(None),
        Err(e) => {
            let name = OsStr::from_bytes(name.to_bytes());
            Err(e).with_context(|| format!("get {} from {}", name.display(), path.display()))
        }
    }
}

fn make_dir(path: &Path) -> Result<()> {
    if !is_real_dir(path) {
        remove(path)?;
        fs::create_dir(path).with_context(|| format!("Failed to create {}", path.display()))?;
    }
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
    let result = match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => return Ok(()),
    };
    result.with_context(|| format!("Failed to remove {}", path.display()))
}
