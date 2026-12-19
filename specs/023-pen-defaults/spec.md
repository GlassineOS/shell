# Feature Specification: Default pen ink

**Feature Branch**: `pen-defaults`
**Status**: Draft
**Input**: "Pen stroke settings in Settings: the default ink when no app or ink area sets
a brush of its own. Stroke width, a choice of pen, brush and calligraphy, each with the few
settings that make sense for it."

## Context

Where the pen may ink, the panel daemon draws the stroke at once, before the app has
rendered it (the preview; the app's own drawing replaces it when the pen pauses). The
look of that stroke comes from the first of these that exists: the brush the app (or one
of its ink areas) sets through the ink protocol, the brush on the app's own line in the
panel daemon's profiles, and a built-in brush: a hard black round tip, 3 to 7 px wide
by pressure. People with apps that set no brush (a terminal, a browser page, a web
canvas) get the built-in one and cannot change it. This feature puts a person's own
choice in the third place.

The choice is for the whole device, like every other setting in `eink.conf`. It does not
change what an app that sets its own brush draws.

## Where it lives

A **Pen** page of its own, a tab after Appearance, not a section of Appearance.
Appearance holds the theme, the rotation and the window behaviour: things that change how
the *screen* looks and fold into one short page. The pen needs a live sample, a choice
of three kinds, and up to three more rows that depend on that choice: together a page
that is taller than a tiled half, so it needs its own page to fold and page cleanly,
and it is something people look for by its name. Appearance gets a one-line row that
opens it, so the person who looks there finds it.

## User scenarios

### Scenario 1 – Make the pen thicker (Priority: P1)

**Given** an app without a brush of its own, **When** the person sets the width on the
Pen page, **Then** the next stroke in that app is drawn at that width, with no restart of
the session, the panel daemon or the app.

### Scenario 2 – Write with a calligraphy nib (Priority: P1)

**Given** the Pen page, **When** the person chooses Calligraphy, a nib shape and an angle,
**Then** strokes are thick across the nib and thin along it, the angle being the nib's
slope on the page (it turns with the page when the screen rotates).

### Scenario 3 – A softer brush (Priority: P2)

**When** the person chooses Brush and a softness, **Then** strokes have a soft edge
that grows with the softness, and a light touch makes a thinner stroke. The middle of the
line stays full ink at any touch (a grey line shows as dots on the panel).

### Scenario 4 – An app's own brush still wins (Priority: P1)

**Given** an app that sets a brush through the ink protocol, or whose line in the profiles
has a `brush=`, **When** the person changes the Pen page, **Then** that app draws what it
set, and the setting is not shown to have any effect there.

## Requirements

- **FR-001**: The Pen page shows, in this order: a sample stroke; Kind (Pen, Brush,
  Calligraphy); Width; then only the rows of the chosen kind.
- **FR-002**: Width is in millimetres, 0.4 to 2.0 mm in steps of 0.1 up to 1.2 and then 0.2,
  and means the line's diameter at full pressure (a light touch is thinner). Pen: nothing
  more; its pressure response is the built-in one. Brush: Softness (Firm, Medium, Soft).
  Calligraphy: Nib (Broad, Medium, Round: the nib's thickness as a part of its width, 20, 35
  and 60 %) and Angle (0 to 165° in steps of 15°, the slope of the nib on the page
  counter-clockwise from horizontal, default 45°).
- **FR-003**: Defaults, shown when nothing was chosen: Pen, 0.8 mm. A device where nothing
  was chosen draws exactly what it drew before this feature (3 to 7 px on the Note Air).
- **FR-004**: The sample is drawn by the page, at the real size (millimetres of the
  panel), with the same shape rules as the panel daemon: it shows the thickness, the nib's
  contrast, the soft edge and the pressure thinning. It is a guide, not the daemon's own
  picture.
- **FR-005**: The choice is kept in `/etc/glassine/eink.conf`, which Settings already edits and the
  panel daemon already re-reads, as the global lines `@pen=pen|brush|calligraphy`,
  `@pen_width=MM`, `@pen_soft=PERCENT`, `@pen_nib=PERCENT`, `@pen_angle=DEGREES`. Changing
  a row writes `@pen=` and that row's line. No `@pen=` line, or `@pen=default`, means the
  built-in brush. The file is on the migrate list, so the choice survives updates.
- **FR-006**: The panel daemon draws the preview of a stroke that starts after the change
  with the choice, in this order of precedence: the app's brush (ink protocol), the brush on
  the app's own profile line, the person's choice, the built-in brush. A `brush=` on the
  `*` line (every other app) gives way to the choice.
- **FR-007**: Width is converted with the panel's density: `panel_width` over
  `panel_width_mm` of the device adapter (`/etc/glassine/epd.conf`), else the Note Air's
  9 px per mm. The nib's angle is on the page: it is turned by the output's rotation
  (`/run/glassine-rotation`) whenever the ink areas are rebuilt, as the angles of brushes
  that apps set.
- **FR-008**: Thickness is never below 2 px at full pressure, nor above 60 px; a nib's
  strokes along its length stay unbroken.
- **FR-009**: The eraser end of the pen is not part of this; it keeps its own rule.
- **FR-010**: Appearance has a row "Pen" that opens the page, with the chosen kind and
  width as its line.

- **FR-011**: With the Pen tab there are more tabs than a short window's rail shows; opening a
  page from another tab (Appearance's row, a deep link) shows the rail at the page that holds
  that page's tab, not at the page the person had turned to.

## Out of scope

- Colour and grey of the ink, opacity, scatter and custom tips: apps that want them set their
  own brush.
- A per-app choice here: the Apps pages' per-app lines stay what they are.
- The preview on the X session, which is gone from the product.

## Success criteria

- **SC-001**: The panel daemon's host test covers the keys (whole words, clamping, last wins),
  the mapping to a brush for each kind and rotation, the density, and renders strokes of
  each kind in every direction: no gaps, a nib's thick/thin contrast, a soft edge.
- **SC-002**: Settings' host test renders the page for each kind in every theme and window
  size, and its backend test shows the lines written and read back.
- **SC-003**: Not verified on a device with this code: that a stroke in a real app takes the
  new look at once, and how calligraphy and soft brushes look on the panel's dithering.
