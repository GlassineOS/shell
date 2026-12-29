# Feature Specification: The session on any display

**Feature Branch**: `display-kind`
**Status**: Draft
**Input**: GlassineOS/images spec 005 (the desktop on PCs): the same session on a PC whose
display the kernel drives, with no e-ink panel and no panel daemon.

## Context

The session was written for an e-ink panel: it starts the panel's daemon, gives the
compositor one output that hands frames to it, and judges itself healthy only with the
daemon up. A PC has an ordinary display. The programs of the desktop (compositor, window
model, shell, keyboard, settings, setup) are the same; what differs is where the
compositor's frames go. The system says which kind of display it has in
`/etc/glassine/display.conf`, written by the device's stage (images spec 005 FR-003).

## Requirements

- **FR-001**: `/etc/glassine/display.conf` holds `kind=epd` or `kind=drm`. Without the
  file, or with another value, the session is the e-ink session: nothing of it changes.
- **FR-002**: With `kind=drm` the session starts the seat daemon and the compositor but no
  panel daemon, the compositor uses its own display and input backends (no panel output),
  and renders on the GPU unless a GPU session died in this boot (then in software, as on
  e-ink devices). The panel's tuning (its defaults files, Mesa flags of one GPU, the grey
  output) is not applied.
- **FR-003**: With `kind=drm` the session does not end because there is no panel daemon,
  and the deployment's health check (boot's `health.d`) does not ask for the daemon or the
  panel link; it still asks for the compositor, the window model and the shell (or the
  first-run setup), up and stable.
- **FR-004**: Both sway configurations include `/etc/glassine/sway.d/*.conf`, after their
  own lines, for what a device's stage says about its outputs (scale, transform). No
  such file is needed.
- **FR-005**: Touch and the pen follow the display kind. On `kind=epd` (also without the
  file) both are mapped to the panel's output `EPD-1` with the panel's rotation matrices.
  On `kind=drm` no `EPD-1` mapping exists: both are mapped to the built-in screen (the
  first `eDP-*`, `LVDS-*` or `DSI-*` output, also when it is not the only one) with identity
  calibration, and stay unmapped (sway's default: the whole layout) when the PC has no
  built-in screen.

- **FR-006**: An e-ink panel the kernel drives (a small reader whose panel controller has a
  kernel driver): `kind=epd` with a second line, `panel=kernel`. The look, and everything
  else that asks for the kind, is the e-ink one. The session runs as in FR-002 and FR-003
  (no panel daemon, the compositor's own backends, a health check that doesn't ask for the
  daemon), but renders in software unless the person turned the GPU on. Touch and the pen
  are mapped as on `kind=drm`, and to the only output when none has a built-in screen's
  name: the kernel may call such a panel `Unknown-1`. Without the line, or with another
  value, nothing changes; with `kind=drm` it says nothing.

- **FR-007**: A panel drawn by the panel daemon (`kind=epd` without `panel=kernel`) may be
  of any size. The session tells the compositor's panel output what the device's adapter
  file `/etc/glassine/epd.conf` says: the size in pixels as the desktop sees it (width and
  height swapped for `rotation=cw` and `ccw`, the latter also without the key, not for
  `none`) and the size in mm, turned the same way and rounded. What the file doesn't say
  isn't said, and the compositor keeps its own size.
- **FR-008**: A system without a render node (`/dev/dri/renderD*`) renders in software,
  whatever the display kind and the person's switch say. The fast defaults, which tune a
  graphics chip and the engine that draws with it, are not applied there, and not marked
  as applied.
- **FR-009**: A device's `/etc/glassine/input-epd.conf`, where it exists, takes the place
  of the shell's mapping of touch and pen to `EPD-1` (FR-005).

## Open

- The Settings page of the panel daemon is still offered with `panel=kernel`, where there
  is no daemon to talk to.

## Success criteria

- **SC-001**: A test runs the session script with and without `kind=drm` and shows the
  difference of FR-002 and that the e-ink session is unchanged.
- **SC-003**: The same test shows FR-005: the e-ink session's input configuration holds
  exactly the `EPD-1` mapping, a PC's none, and the mapping tool picks the built-in screen.
- **SC-002**: The health check's test covers FR-003 and FR-006.
- **SC-004**: The tests of SC-001 and SC-003 cover FR-006 too.
- **SC-005**: The test of SC-001 covers FR-007 to FR-009.
