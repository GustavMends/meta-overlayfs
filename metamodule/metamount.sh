#!/system/bin/sh
# meta-overlayfs Module Mount Handler
# This script is the entry point for dual-directory module mounting

# ksud runs us with umask 0
umask 022

MODDIR="${0%/*}"
IMG_FILE="$MODDIR/modules.img"
IMG_SIZE_MB=2048
MNT_DIR="$MODDIR/mnt"
RW_ROOT="/data/adb/modules/.rw"
PARTITIONS="system vendor product system_ext odm oem"

# Exists while the image is writable. It only holds copies, so if we find
# this at boot, the last sync was interrupted and the image is rebuilt.
DIRTY_FILE="$MODDIR/modules.img.dirty"

# Binary path (architecture-specific binary selected during installation)
BINARY="$MODDIR/meta-overlayfs"

export MODULE_METADATA_DIR="/data/adb/modules"
export MODULE_CONTENT_DIR="$MNT_DIR"

# Log function
log() {
    /system/bin/log -t meta-overlayfs "$1"
}

die() {
    log "ERROR: $1"
    exit 1
}

create_image() {
    log "Creating modules image"
    rm -f "$IMG_FILE"

    # Sparse file, it only takes the space the modules need
    truncate -s "${IMG_SIZE_MB}M" "$IMG_FILE" || return 1

    # No journal, to prevent creating jbd2 sysfs node
    # Larger inodes, so that the attributes fit in them
    /system/bin/mke2fs -t ext4 -O ^has_journal -I 512 -m 0 -F "$IMG_FILE" >/dev/null 2>&1
}

mount_image() {
    chcon u:object_r:ksu_file:s0 "$IMG_FILE" 2>/dev/null
    mount -t ext4 -o loop,rw,noatime,discard "$IMG_FILE" "$MNT_DIR"
}

log "Starting module mount process"

[ -f "$BINARY" ] || die "Binary not found: $BINARY"
mkdir -p "$MNT_DIR"

# Only if emulated-soft-reboot.sh didn't run or failed
if mountpoint -q "$MNT_DIR"; then
    die "Image is already mounted at $MNT_DIR"
fi

if [ ! -f "$IMG_FILE" ] || [ -f "$DIRTY_FILE" ]; then
    create_image || die "Failed to create image"
fi

touch "$DIRTY_FILE" && fsync "$DIRTY_FILE" || die "Failed to create $DIRTY_FILE"

if ! mount_image; then
    log "Failed to mount image, rebuilding it"
    create_image && mount_image || die "Failed to mount image"
fi

# mke2fs leaves it unlabeled
chcon u:object_r:system_file:s0 "$MNT_DIR" 2>/dev/null

if ! "$BINARY" sync; then
    umount "$MNT_DIR"
    die "Failed to copy the modules to the image"
fi

# Nothing writes to the image from here on
if ! mount -o remount,ro "$MNT_DIR"; then
    umount "$MNT_DIR"
    die "Failed to make the image read-only"
fi
rm -f "$DIRTY_FILE"

# Special .rw handling
if [ -d "$RW_ROOT" ]; then
    log "Applying SELinux contexts for RW partition structures"

    for part in $PARTITIONS; do
        PART_DIR="$RW_ROOT/$part"
        REFERENCE_PATH="/$part"
        if [ -d "$PART_DIR" ] && [ -e "$REFERENCE_PATH" ]; then
            chcon --reference="$REFERENCE_PATH" "$PART_DIR" 2>/dev/null
            UPPER_DIR="$PART_DIR/upperdir"
            if [ -d "$UPPER_DIR" ]; then
                chcon --reference="$PART_DIR" "$UPPER_DIR" 2>/dev/null
            fi
            WORK_DIR="$PART_DIR/workdir"
            if [ -d "$WORK_DIR" ]; then
                chcon --reference="$PART_DIR" "$WORK_DIR" 2>/dev/null
            fi
        fi
    done
fi

"$BINARY" mount || die "Mount failed"

# No overlay uses the image, so don't keep /data busy for nothing
if ! grep -q "^KSU " /proc/mounts; then
    umount "$MNT_DIR"
fi

log "Mount completed successfully"
exit 0
