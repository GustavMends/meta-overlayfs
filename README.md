# meta-overlayfs

A reference implementation of the overlayfs mount handler for KernelSU metamodules. This is not intended to be a state-of-the-art implementation, but rather a starting point for developers to understand and build upon.

## Installation

```bash
adb push meta-overlayfs-v1.4.1.zip /sdcard/
adb shell su -c 'ksud module install /sdcard/meta-overlayfs-v1.4.1.zip'
adb reboot
```

Or install via KernelSU Manager → Modules.

**Note**: The metamodule is now installed as a regular module to `/data/adb/modules/meta-overlayfs/`, with a symlink created at `/data/adb/metamodule` pointing to it.

## How It Works

Uses dual-directory architecture for ext4 image support:

- **Metadata**: `/data/adb/modules/` - Contains the installed modules, including the `disable` and `skip_mount` markers
- **Content**: `/data/adb/metamodule/mnt/` - Contains a copy of their `system/`, `vendor/` etc. directories, in an ext4 image

`/data` can't be an overlayfs layer on devices where it supports casefolding, so the content has to live in an image.

At boot, `metamount.sh`:

1. Creates the image if there is none, or if the last sync was interrupted
2. Mounts it and copies only what changed in `/data/adb/modules/`, removing what is gone
3. Makes the image read-only
4. Mounts the content of the enabled modules as overlayfs layers

At shutdown, `initrc/meta-overlayfs.rc` makes init run `shutdown.sh`, which removes the overlays and the image. Otherwise `/data` can't be unmounted.

The image only holds copies, so it's safe to delete `modules.img`: the next boot creates it again.

When two modules provide the same file, the module whose ID sorts first wins.

The mounts are also added to KernelSU's umount list, so apps with "Umount modules" enabled see the stock partitions.

### Supported Partitions

system, vendor, product, system_ext, odm, oem

### Read-Write Layer

Optional upperdir/workdir support via `/data/adb/modules/.rw/`:

```bash
mkdir -p /data/adb/modules/.rw/system/{upperdir,workdir}
```

## Environment Variables

- `MODULE_METADATA_DIR` - Metadata location (default: `/data/adb/modules/`)
- `MODULE_CONTENT_DIR` - Content location (default: `/data/adb/metamodule/mnt/`)

## Logs

Both the script and the binary log to logcat:

```bash
adb logcat -s meta-overlayfs
```

## Architecture

Automatically selects aarch64 or x86_64 binary during installation (~500KB).

## Building

```bash
./build.sh
```

Output: `target/meta-overlayfs-v1.4.1.zip`

## License

GPL-3.0
