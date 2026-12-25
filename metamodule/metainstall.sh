#!/system/bin/sh
############################################
# meta-overlayfs metainstall.sh
# Module content is copied to the image by metamount.sh on the next boot
############################################

# REPLACE
mark_replace() {
	replace_target="$1"
	mkdir -p "$replace_target"
	setfattr -n trusted.overlay.opaque -v y "$replace_target"
}

install_module
