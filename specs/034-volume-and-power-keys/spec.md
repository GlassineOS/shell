# Feature Specification: The volume and power keys on a PC

**Feature Branch**: `pc-buttons`
**Status**: Draft
**Input**: "Wire up the volume and power buttons."
**Builds on**: `keys.conf`, `glassine-powerd` (GlassineOS/packages), Settings > Power & sleep.

## Context

A tablet PC's volume buttons changed the volume, and nothing on the screen said so: the
session shows no volume, because on e-ink every key press would be a refresh. Its power
button shut it down at once, whatever Settings said.

## User scenarios

### Scenario 1 – Volume (Priority: P1)

**Given** a display the kernel drives (`display.conf` `kind=drm`),
**When** a volume key or the mute key is pressed, on the device or on a keyboard,
**Then** the volume is shown low on the screen, also over an app that fills it, and goes by
itself. It takes no touches.

### Scenario 2 – E-ink (Priority: P1)

**Given** an e-ink screen, **When** a volume key is pressed,
**Then** the volume changes and nothing is drawn, as before.

### Scenario 3 – Power (Priority: P1)

**Given** a PC with a battery, **When** the power button is pressed,
**Then** it does what Settings says (Sleep or Nothing), and another press wakes it.

## Requirements

- **FR-001**: `glassine-shell volume` shows the volume as PipeWire has it then, for 1.5 s
  after the last key. Keys held down ask once at a time, never once a repeat.
- **FR-002**: Nothing is shown over quick settings (their slider moves), the shutdown
  screen or the sleep picture, or without a sound device.
- **FR-003**: The power key itself is `glassine-powerd`'s; the shell doesn't bind it.
