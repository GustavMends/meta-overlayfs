#!/system/bin/sh

MODDIR="${0%/*}"

mountpoint -q "$MODDIR/mnt" || exit 0

ksud kernel nuke-ext4-sysfs "$MODDIR/mnt"

# The kernel ignores the umount list until it's told that modules are mounted
ksud kernel umount add "$MODDIR/mnt" --flags 2
ksud kernel notify-module-mounted
