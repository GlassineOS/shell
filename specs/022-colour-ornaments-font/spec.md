# Feature Specification: Colour, ornaments and the person's font

**Feature Branch**: `scrapbook-warmer`
**Status**: Draft
**Input**: GlassineOS/ui spec 005 (underlays and decorations) and spec 006 (the scheme of the
display, the person's font). This says what the session, its popups, Settings and the first-run
setup do with them.

## Context

A theme has two forms, greys for e-ink and colours for a colour screen. It has drawings of its
own: small stickers, and faint watermarks that text stays legible on. And a person who wrote
handwriting samples has a font made from them, Autograph.

## Requirements

### Colour

- **FR-001**: On a colour screen (`/etc/glassine/display.conf` with `kind=drm`, spec 016) the bar,
  the popups, the window handles, Settings, the setup, the on-screen keyboard and the GTK 3 and
  GTK 4 apps wear the theme in its colours. On e-ink, also without the file, they wear its greys.
  It is the same theme with the same name; nobody chooses a form.
- **FR-002**: What says "this much" or "this one" wears the theme's accent: a slider's and a
  meter's filled part, a switch that is on, the chosen segment.

### Ornaments

- **FR-010**: A page has at most one sticker and one watermark: each popup with a title (quick
  settings, power, the overview, notifications), each page of Settings, each step of the setup.
- **FR-011**: The watermark lies in the corner of the card under everything else. The sticker
  stands after the title, only where the whole of it fits beside the title and the buttons; it
  never covers or moves text or a control. A sub-page of Settings, whose header has the way back,
  has none.
- **FR-012**: A page keeps its drawing from one time to the next, and the tabs of Settings beside
  each other have different ones. Which drawings there are, or that there are none, is the theme's
  business.
- **FR-013**: An empty list of notifications shows a larger sticker over its line, and then none
  after its title.

### The person's font

- **FR-020**: Settings, Appearance has "Text font" with "The theme's own" and "Autograph" where an
  Autograph is installed; without one the item is absent. The choice is the person's, for every
  theme, and is kept in `~/.config/glassine/font` (ui spec 006).
- **FR-021**: A choice is seen at once, without a restart, in the bar and the popups, in Settings
  and the setup, and in the GTK apps (their interface font). It is one redraw for each.
- **FR-022**: The GTK apps get Autograph at the size at which its small letters are as high as
  those of the theme's font. Text in the fixed-width font and the letters on the on-screen
  keyboard's keys keep theirs.
- **FR-023**: With Autograph chosen but not installed everything wears the theme's own font.

## Success criteria

- **SC-001**: A test runs the theme script with and without `kind=drm` and shows the form each
  gets, and the font with and without the choice.
- **SC-002**: A test renders Settings in both forms and with Autograph chosen; the item is there
  only with an Autograph, and the choice is kept in the file.
- **SC-003**: The popups and Settings drawn in every theme and both forms show no sticker over
  text or a control.
