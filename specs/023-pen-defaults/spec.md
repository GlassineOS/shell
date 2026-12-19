# Feature Specification: Default pen ink

**Feature Branch**: `pen-defaults`
**Status**: Draft
**Input**: "Pen stroke settings in Settings: the default ink when no app or ink area sets
a brush of its own. Stroke width, a choice of pen, brush, charcoal and calligraphy, each with the few
settings that make sense for it, an ink area on the page to try it, and the same look on
what an app draws itself after the stroke."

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

The preview is only the first picture of a stroke. When the pen pauses, the app draws the
finished stroke itself, and an app that draws a stroke as a plain line of one width would
turn the chosen look into a generic ink the moment the preview goes. So the choice is also
read by the apps that draw the person's strokes (the settings' own try-out area, the
handwriting app's writing areas): they paint the finished stroke with the same look,
through the shared painter of GlassineOS/ui (`glassine_ui.penstyle`). That is **display
only**. The points a pen reports (position, pressure, time) are what the app receives, keeps,
recognizes and stores, with or without the choice; the choice only decides how those
points are painted on the screen.

## Where it lives

A **Pen** page of its own, a tab after Appearance, not a section of Appearance.
Appearance holds the theme, the rotation and the window behaviour: things that change how
the *screen* looks and fold into one short page. The pen needs a live sample, a try-out
area, a choice of four kinds, and up to three more rows that depend on that choice: together a page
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

### Scenario 3 – A brush that tapers (Priority: P1)

**When** the person chooses Brush, **Then** a stroke starts as a fine point that swells to
the full width over a short run (the hairs of a brush touching the paper), keeps a width that
follows the pressure, and ends in a fine point (the hairs leaving). A light touch makes a
thinner stroke. The edge is crisp, and the stroke is full ink everywhere (a grey line shows as
dots on the panel).

### Scenario 3b – Charcoal (Priority: P2)

**When** the person chooses Charcoal, a softness and a density, **Then** strokes have the
grainy, soft-edged look of charcoal: the edge breaks up into specks that grow with the softness,
and the density says how much of the stroke's body is ink: at 100 % the body is solid, lower
leaves more of it as grain. Every speck is full ink; the stroke is never a uniform grey.

### Scenario 3c – Try it right on the page (Priority: P1)

**Given** the Pen page, **When** the person writes in its try-out area, **Then** the stroke
appears at once as the panel daemon's preview and, when the pen pauses, as the page's own
drawing in the same look (not as a line of one width). Changing a row changes how the strokes
already in the area look. A button clears the area, and so does leaving the page. Nothing
written there is kept.

### Scenario 3d – The handwriting app writes in the chosen ink (Priority: P1)

**Given** the person's pen choice, **When** they write in the handwriting app, **Then** the
finished strokes it draws have the look the preview had, with the full taper at the end of a
brush stroke. The strokes the app receives, stores, recognizes and neatens are the same points
as without any choice, and recognition and saved samples do not depend on the choice.

### Scenario 4 – An app's own brush still wins (Priority: P1)

**Given** an app that sets a brush through the ink protocol, or whose line in the profiles
has a `brush=`, **When** the person changes the Pen page, **Then** that app draws what it
set, and the setting is not shown to have any effect there.

## Requirements

- **FR-001**: The Pen page shows, in this order: a sample stroke; the try-out area; Kind
  (Pen, Brush, Charcoal, Calligraphy); Width; then only the rows of the chosen kind.
- **FR-002**: Width is in millimetres, 0.4 to 2.0 mm in steps of 0.1 up to 1.2 and then 0.2,
  and means the line's diameter at full pressure (a light touch is thinner). Pen: nothing
  more; its pressure response is the built-in one. Brush: nothing more (its taper is fixed).
  Charcoal: Softness (Firm, Medium, Soft) and Density (20 to 100 % in steps of 10, default
  100 %). Calligraphy: Nib (Broad, Medium, Round: the nib's thickness as a part of its width, 20, 35
  and 60 %) and Angle (0 to 165° in steps of 15°, the slope of the nib on the page
  counter-clockwise from horizontal, default 45°).
- **FR-003**: Defaults, shown when nothing was chosen: Pen, 0.8 mm. A device where nothing
  was chosen draws exactly what it drew before this feature (3 to 7 px on the Note Air).
- **FR-004**: The sample is drawn by the page, at the real size (millimetres of the
  panel), by the shared painter (FR-013): it shows the thickness, the brush's taper, the
  charcoal's grain, the nib's contrast and the pressure thinning. It is a guide, not the
  daemon's own picture.
- **FR-005**: The choice is kept in `/etc/glassine/eink.conf`, which Settings already edits and the
  panel daemon already re-reads, as the global lines `@pen=pen|brush|charcoal|calligraphy`,
  `@pen_width=MM`, `@pen_soft=PERCENT` (charcoal's edge), `@pen_density=PERCENT` (charcoal's body),
  `@pen_nib=PERCENT`, `@pen_angle=DEGREES`. Changing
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

- **FR-012**: The brush's taper. The first dabs of a stroke are a fine point (a tenth of the
  width) that grows to the full size over a run of two and a half widths of path, along an
  ease-out curve; the last run of a finished stroke shrinks the same way. A stroke shorter than
  five widths tapers over half of its length at each end. The panel daemon's preview applies
  the start from the distance the stroke has run; it cannot know where a stroke ends, so its
  end is only as thin as the pressure makes it. The finished stroke, whose points are all
  known, gets the full end taper. Pressure and taper multiply. The brush's light-touch width
  is a seventh of the full width, never below 1.5 px.
- **FR-013**: One painter, `glassine_ui.penstyle` of GlassineOS/ui, draws a finished stroke
  for every app that draws the person's ink: it reads the choice from `eink.conf` (the keys of
  FR-005, read as the panel daemon reads them: whole words, last one wins, clamped), converts
  the width to the app's pixels with the app's own pixels per millimetre, and uses the panel
  daemon's numbers for every shape. It paints the coverage of a dab the way the daemon does:
  a dab never adds to what a dab before it painted (the darker wins), and a stroke is never
  painted grey where the daemon paints full ink. Without a `@pen=` line (or with
  `@pen=default`) it paints what an app drew before this feature: a line of one width.
  Without the package an app draws as it did.
- **FR-014**: Charcoal's density. A stroke's body is full-ink grain of the chosen density: a
  fixed pattern of specks, each full ink or nothing, whose union over the overlapping dabs
  has the chosen share of ink at the centre of the line; the edge's specks thin out with the
  softness. At 100 % no speck is missing in the body.
- **FR-015**: The Pen page's try-out area is the Settings window's only ink area: the panel daemon previews the pen there and nowhere else on the
  page. The page draws a stroke while it is being written without the end taper, and the
  finished one with it. Touch does not write in it. Leaving the page, or the window closing,
  forgets the strokes; the area is empty when the page opens. Every point the pen reports while it is down reaches
  the area (a stroke of many motion events keeps all of them), so the finished stroke is the written one.
- **FR-016**: Display only. The painter reads points and draws; it does not change, sort,
  filter, resample or store them, and the pen events an app receives are the same with every
  kind. A test shows, for every kind, that the handwriting app's stored strokes and its
  recognizer requests are identical to those without a choice.

## Out of scope

- Colour and grey of the ink, opacity, scatter and custom tips: apps that want them set their
  own brush.
- A per-app choice here: the Apps pages' per-app lines stay what they are.
- The preview on the X session, which is gone from the product.

## Success criteria

- **SC-001**: The panel daemon's host test covers the keys (whole words, clamping, last wins),
  the mapping to a brush for each kind and rotation, the density, and renders strokes of
  each kind in every direction, through the engine's dither as the panel shows it: no gaps, a
  nib's thick/thin contrast, a brush that tapers at its start, a charcoal whose body is solid at
  100 % and has fewer ink pixels at lower densities, never a grey that dithers to dots.
- **SC-002**: Settings' host test renders the page for each kind in every theme and window
  size, and its backend test shows the lines written and read back. The painter's test compares
  its widths and its charcoal pattern with the panel daemon's numbers.
- **SC-003**: Not verified on a device with this code: that a stroke in a real app takes the
  new look at once, that the try-out area gets the daemon's preview, and how the brush's taper
  and the charcoal's grain look on the panel's dithering and when the app's own frame replaces
  the preview.
