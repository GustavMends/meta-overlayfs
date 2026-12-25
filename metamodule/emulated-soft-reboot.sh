#!/system/bin/sh
# ksud runs this before it restarts userspace without rebooting the kernel.
# metamount.sh runs again after that, and needs the stock partitions back.

MODDIR="${0%/*}"

sh "$MODDIR/shutdown.sh"

# Running processes may still use the old image, so leave it to them
rm -f "$MODDIR/modules.img"
