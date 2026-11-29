# glassine-settings host renders: the device's Python/GTK stack (Alpine 3.22), fonts, icon themes; a compiler for the real glassine-predict (kb_typing.py); a display server for the windows drawn by GTK (dpi.py); the sign-in code and a reader for it (Accounts)
FROM alpine:3.24
RUN apk add --no-cache python3 py3-gobject3 py3-cairo gtk+3.0 adwaita-icon-theme font-eb-garamond font-dejavu curl librsvg tzdata gcc musl-dev xvfb py3-qrcode zbar imagemagick >/dev/null
