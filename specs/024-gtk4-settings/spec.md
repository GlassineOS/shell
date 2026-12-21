# Feature Specification: Settings drawn at the display's own scale

**Feature Branch**: `gtk4-settings`
**Created**: 2026-12-19
**Status**: Draft
**Input**: The owner: the tablet runs at output scale 1.608333 (Interface size 80 %). Settings
drew at the next whole scale and the compositor shrank the picture, so text and lines were
fuzzy (79 % grey pixels on a one-pixel stripe test). Settings must draw on the display's own
pixels. GlassineOS/ui spec 008 gives the program the toolkit parts.

## Context

Settings draws itself on one drawing area with cairo (design pixels, scaled by the session's
factor for the display). Under a whole scale N the toolkit asked for N times the window's
pixels and the compositor scaled N down to the output's scale. With the toolkit that reports
the fractional scale, the same drawing lands on the output's pixels.

## User scenarios

### Scenario 1 – A one-pixel line is one pixel (Priority: P1)

**Given** a display at scale 1.608333 (or any fractional scale),
**When** Settings shows a page,
**Then** its hairlines and edges fall on device pixels (the drawing's own snapping at the
output's scale), and the compositor does not resample the window.

### Scenario 2 – Everything else works as before (Priority: P1)

**Given** any page, theme, window size or display,
**When** Settings is used by finger, pen, mouse or keyboard,
**Then** layout, sizes (design pixels over the display's factor), taps (acting on release,
the pressed target kept across a repaint), the drag of a held control, Tab / Enter / arrow
keys / Escape, the drawn text fields with the system's input method (purpose and hints,
surrounding text, preedit; a password gives out nothing), the copy to the clipboard, the
file chooser for imports, the on-screen keyboard and the theme and display-size watchers
behave as they did.

### Scenario 3 – The repaint is named (Priority: P1)

**Given** an e-ink panel and the session's compositor,
**When** the person taps a control,
**Then** the repaint that answers it is a page, a drag is motion, as before (ui spec 008);
the window announces no ink area, except the Pen page's try-out area (spec 023) while that page is open: the window announces it itself, as the pen's ink area, and withdraws it when the page is left.

### Scenario 4 – Other displays, other scales (Priority: P2)

**Given** the window is moved to a display with another factor, or the factor changes,
**When** it is drawn again,
**Then** it is drawn at that display's factor, once, as before.

## Requirements

- **FR-001**: The window's device scale is the surface's fractional scale; the design-to-window
  factor is the session's factor for the display over that scale (1 when the two do not belong
  together: the factor is applied only where it matches the surface's scale within the
  compositor's rounding, 1/120).
- **FR-002**: The drawing receives the device scale as a fractional number.
- **FR-003**: Pointer, touch, pen and key input arrive through event controllers with the same
  meaning; coordinates are divided by the factor as before.
- **FR-004**: The renders without a window (`--render`, the host tests) give the same pictures
  as before.
- **FR-005**: The system's input method serves the drawn text fields of Accounts as before.
- **FR-006**: The tests that open a window run on the toolkit's Wayland or X11 backend.
