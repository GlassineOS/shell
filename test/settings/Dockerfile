# glassine-settings host renders: the device's Python/GTK stack (Alpine 3.24; GTK 4 for Settings, GTK 3 for the first-run setup), fonts, icon themes; a compiler for the real glassine-predict (kb_typing.py); a display server for the windows drawn by GTK (dpi.py); the sign-in code and a reader for it (Accounts)
FROM alpine:3.24
RUN apk add --no-cache python3 py3-gobject3 py3-cairo gtk4.0 wayland-libs-client gtk+3.0 adwaita-icon-theme font-eb-garamond font-dejavu curl librsvg tzdata gcc musl-dev xvfb sway wtype grim py3-qrcode zbar imagemagick >/dev/null
