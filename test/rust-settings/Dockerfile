# The trial of specs/025-rust-settings: the Rust toolchain, the Python Settings' needs and a
# headless compositor in one image, so that both are built, drawn and measured alike.
FROM rust:1.99-alpine3.24
RUN apk add --no-cache musl-dev make git build-base pkgconf cairo-dev pango-dev librsvg-dev glib-dev fontconfig-dev \
        wayland-dev libxkbcommon-dev adwaita-icon-theme gtk-update-icon-cache fontconfig \
        python3 py3-gobject3 py3-cairo gtk4.0 py3-numpy py3-qrcode sway grim wtype wl-clipboard dbus wayland-protocols wlr-protocols \
    && rustup component add rustfmt clippy
# without the file capability (SYS_NICE), which a container does not have
RUN cp /usr/bin/sway /usr/local/bin/sway && chmod a+w /etc/passwd   # (dbus-daemon wants a name for its user: live.py)
