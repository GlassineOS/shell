FROM alpine:3.24 AS stock
RUN apk add --no-cache sway foot font-dejavu python3 json-c-dev cairo-dev wayland-dev wayland-protocols gcc musl-dev pkgconf wtype shellcheck wvkbd \
    make pango-dev librsvg-dev glib-dev >/dev/null

# first.sh: what a sway-glassine needs beside the package's own libraries
FROM stock AS glassine
RUN apk add --no-cache basu libseat libdisplay-info libliftoff xcb-util-wm xcb-util-renderutil xwayland lcms2 mesa-gles mesa-egl mesa-gbm libinput-libs hwdata-pnp >/dev/null
