#!/system/bin/sh
# ksud runs this before it restarts userspace without rebooting the kernel.
# metamount.sh runs again after that, and needs the stock partitions back.

MODDIR="${0%/*}"
MNT_DIR="$MODDIR/mnt"

"$MODDIR/meta-overlayfs" umount

if mountpoint -q "$MNT_DIR"; then
    ksud kernel umount del "$MNT_DIR"
    umount -l "$MNT_DIR"
    # Running processes may still use the old image, so leave it to them
    rm -f "$MODDIR/modules.img"
fi
