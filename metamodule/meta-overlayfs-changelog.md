# v1.4.2 Changelog

- `/data` is unmounted cleanly at shutdown again, with or without modules
- The image is no longer mounted when no module uses it

# v1.4.1

- Modules are no longer mounted when `/data` is too full to write their files to the image
- Modules with partition symlinks, such as `vendor -> system/vendor`, are mounted again
- A FIFO or socket no longer prevents a module from being mounted
- The root of the image has an SELinux label again

# v1.4.0

- Module files are copied to the image at boot, so updates only apply after a reboot and leave no old files behind
- Uninstalled modules are removed from the image
- `REPLACE` works again
- The image is read-only while the system runs, and is rebuilt if it gets corrupted
- "Umount modules" in the app profile works again
- Emulated soft reboot no longer stacks mounts
- When two modules provide the same file, the module whose ID sorts first wins
- Logs are in logcat, under the `meta-overlayfs` tag

Updating from v1.3.1 doesn't require reinstalling the modules.
