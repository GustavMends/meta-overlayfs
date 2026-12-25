#!/system/bin/sh
# Restores the stock partitions and releases the modules image.
# init runs this at shutdown, and emulated-soft-reboot.sh uses it too.

MODDIR="${0%/*}"
MNT_DIR="$MODDIR/mnt"

# For ksud, which isn't in init's PATH
export PATH="$PATH:/data/adb/ksu/bin"

"$MODDIR/meta-overlayfs" umount

if mountpoint -q "$MNT_DIR"; then
    ksud kernel umount del "$MNT_DIR"
    umount -l "$MNT_DIR"
fi
