# Settings' Accounts page against the real calendar and contacts service (GlassineOS/pim): pim's
# test dependencies (test/apk-deps there: Radicale, pimsync, the secret storage, a session bus)
# and what Settings draws with
FROM alpine:3.24
RUN apk add --no-cache python3 py3-gobject3 libsecret radicale dbus dbus-x11 gnome-keyring py3-pytest iproute2 strace \
        evolution-data-server pimsync py3-dnspython openssl pango cairo librsvg libxkbcommon wayland-libs-client adwaita-icon-theme font-dejavu >/dev/null
