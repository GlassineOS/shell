# Feature Specification: Quick settings, Power and Settings show what the device has

**Feature Branch**: `light-capability`
**Status**: Draft
**Input**: A small e-ink reader with one light of one colour, no Bluetooth and no sound:
the quick settings showed four controls it does not have, the light's slider moved
nothing, and the card was wider than the screen.

## Context

The quick settings and the Power card were made on one device: two light colours,
Bluetooth, speakers, a panel daemon, a second system. Its light was found by that device's
own names. On other devices the controls were drawn all the same and did nothing. A control
that does nothing is worse than none: the person can't tell it from a fault.

## User scenarios

### Scenario 1 – A reader with one light (Priority: P1)

**Given** a device with a single backlight and no way to change its colour, **When** the
person opens the quick settings, **Then** there is a Front light slider and no Warmth, and
the light follows the slider.

### Scenario 2 – Nothing that isn't there (Priority: P1)

**Given** a device without Bluetooth, sound, light or panel daemon, **When** the person
opens the quick settings, **Then** the matching buttons, sliders and rows are missing and
the card is shorter; what remains is laid out evenly.

### Scenario 3 – A small screen (Priority: P1)

**Given** a screen narrower than the card's usual width, **When** a card opens, **Then**
it is as wide as the screen less a margin, and all of it is on the screen.

### Scenario 4 – The first device stays as it was (Priority: P1)

**Given** a device with every one of these, **Then** its quick settings are unchanged.

### Scenario 5 – Settings on the reader (Priority: P1)

**Given** a device without Bluetooth, sound or a pen, whose e-ink panel the kernel draws,
and a system without Flatpak or Android apps, **When** the person opens Settings, **Then**
there are no pages for Bluetooth, Sound, Pen and E-ink, the Apps page doesn't speak of
Flatpak or Android, and an app's page has no choices for the panel daemon or a graphics chip.

### Scenario 6 – A panel with its own controller (Priority: P1)

**Given** a reader whose panel's controller plays the waveforms itself, **When** the person
opens the E-ink page or an app's e-ink section, **Then** every control there changes
something: no Fluidity, anti-ghosting, rail hammer or graphics chip, and no text promises
what only another panel does.

### Scenario 7 – The reading app's page flash (Priority: P1)

**Given** such a reader, **When** the person opens the reading app's page, **Then** the E-ink
row says how its pages are shown and after how many a full flash comes, and inside it they
can change that number.

## Requirements

- **FR-001**: The light is found by what the kernel offers, in this order: a warm and a
  cool bank, a brightness and a colour control, else one ordinary backlight (a firmware's
  before a platform's before a raw one). With none there is no light control.
- **FR-002**: Warmth is shown only where the colour can be changed; the keys for warmer and
  cooler do nothing elsewhere.
- **FR-003**: A single backlight's steps look even: a light whose own scale is already
  even to the eye is set in proportion, any other along a curve. Any value above 0 is on.
- **FR-004**: The saved value has the same meaning on every device (`light_br` 0 to 28).
  Where nothing was saved yet, the slider shows what the light is at.
- **FR-005**: On a screen that is only readable by its own light, the slider is called
  Brightness and does not go below 5 %.
- **FR-006**: Bluetooth is shown where the kernel has a Bluetooth radio; Mute and Volume
  where there is a sound card or Bluetooth; Ink fluidity where there is a panel daemon.
- **FR-007**: "Restart into" lists only what the boot loader can start once. With nothing
  to list, its heading goes too.
- **FR-008**: No card is wider than the screen less 12 units on each side.

- **FR-009**: Settings has a page only for what is there: Bluetooth and Sound as in FR-006,
  Light as in FR-001, E-ink where there is a panel daemon, Pen where an input device knows a
  pen. An app's own e-ink choices follow the E-ink page.
- **FR-010**: Settings speaks of Flatpak and Android apps only where the system can run them.
  The first-run setup offers no pack that needs Flatpak without it.
- **FR-011**: The choice of graphics chip or processor is shown unless there is no graphics
  chip and either the kernel draws the panel or the panel program writes FR-016's file.
- **FR-012**: What only serves sound (PipeWire and its helpers) or a pen (finding the ink
  areas of apps) starts once the device has sound or Bluetooth, or a pen. Hardware
  that appears later is found within a minute, and nothing looks more often than that for
  long. A device that can never have one of them names it in `/etc/glassine/never-there`
  (`sound`, `bluetooth`, `pen`): nothing is started or looked for. On a reader with
  512 MB the two took about 60 MB. A device without sound has no PipeWire for screen
  sharing either.
- **FR-013**: The screen follows the device only where the kernel has an accelerometer; without
  one, Settings and the quick settings offer the four orientations and no "Auto". An
  orientation is counted from the panel's upright one, however the panel is mounted.
- **FR-014**: Gestures and the setup's tips speak of three and four fingers only where a
  touchscreen or touchpad tells that many apart. One that doesn't say is no limit.
- **FR-015**: What is about the pen (the ink's page under Appearance) follows FR-009's pen.

- **FR-016**: The panel program may say in `/run/glassine-epdd-desktop.caps` which settings have
  an effect on its panel (GlassineOS/epd, "Per-app settings"). Without the file, Settings is
  as before. With it, the E-ink page and an app's e-ink section show a control only where
  the file lists its setting, and a heading with nothing under it goes. A file that lists no
  whole-panel setting (an older program) leaves those of the E-ink page as before.
- **FR-017**: A switch or choice without a line in `eink.conf` shows what the file says holds
  then. No text there claims a measurement, a graphics chip or a way of painting that the
  panel at hand hasn't got.
- **FR-018**: Where the file lists a page count (`pages=N`), an app whose Content is Pages
  has a choice of the pages between two full flashes. The number stays when Content is set
  to Pages again. The folded E-ink row says the content and the count.

## Success criteria

- **SC-001**: The shell's test draws both cards on a screen of the small reader's size with
  one light and nothing else: every control is on the screen, and the light's file holds
  what the slider says.
- **SC-002**: The same test with every capability finds the controls it found before.
- **SC-003**: With the file of a panel with its own controller, Settings' test finds on the
  E-ink page and an app's page only the controls of FR-016, and a chosen page count stays
  and goes on the app's line.

## Out of scope

The rest of the first-run setup, which asks only what it needs (spec 025).
