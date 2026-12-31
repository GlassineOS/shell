# Feature Specification: Power modes on a PC

**Feature Branch**: `pc-power-mode`
**Status**: Draft
**Input**: "The device runs really hot during even light games, much thanks to the lack of
active cooling. Can this be mitigated without losing game performance completely? Wire it
sensibly into the settings' power profiles."
**Builds on**: Settings' power mode (Power & sleep), `glassine-settings-root ddr`.

## Context

Settings offers Power saver, Balanced and Performance only where the kernel has the memory
vote of one device. On a PC it says there is no such control. A tablet without a fan can
have firmware that allows its processor three times the power it is rated for.

## User scenarios

### Scenario 1 – A cooler tablet by default (Priority: P1)

**Given** a PC with a small processor whose firmware allows much more than its rating,
**When** it starts and the person never chose a mode,
**Then** it runs in Balanced: long loads are limited, short bursts stay fast.

### Scenario 2 – Choosing (Priority: P1)

**Given** Settings > Power & sleep on a PC,
**When** the person picks a mode,
**Then** it applies at once, stays after a restart, and the text says what it does there.

### Scenario 3 – A PC with a fan (Priority: P1)

**Given** a desktop or laptop processor, **When** it is in Balanced,
**Then** its limits are the firmware's.

## Requirements

- **FR-001**: The device's `glassine-ddr` applies the modes. No device name and no fixed
  wattage: the limits come from the processor's rating and the firmware's limits.
- **FR-002**: No mode sets a limit above the firmware's. Performance is the firmware's own.
- **FR-003**: Where the tool applied a mode to the processor it writes
  `/run/glassine-power-mode` (`processor LEVEL`). Settings offers the modes where that
  file or the memory vote exists, with the text that fits, else says there are none.
- **FR-004**: Without a saved mode Settings shows the one that was applied.
- **FR-005**: A device with the memory vote behaves as before.

## Out of scope

Limits for the graphics clock, a mode per app or per power source, sleep on a PC (its
firmware may put its limits back on waking; there is no sleep service on a PC yet).
