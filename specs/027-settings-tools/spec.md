# Feature Specification: Settings tools

**Feature Branch**: `settings-tools`
**Status**: Draft
**Input**: The assistant's tools (GlassineOS/assistant specs/003-tools FR-014): the settings offer
the screen light, the size of text, the Wi-Fi, and how the device is doing.

## Context

The assistant can change nothing by itself: the person confirms each change, in words the settings
write. A change made this way is the same change the Settings app would make, and Settings shows it.

## User scenarios

### Scenario 1 – A change (Priority: P1)

**Given** the screen light is at 40 %, **When** the person asks for a brighter light and allows the
change, **Then** they were told the old and the new level, and the light is at the new one.

### Scenario 2 – The wrong tool (Priority: P1)

**Given** the Wi-Fi is on, **When** the person writes that it should go off and the model asks for it
to be turned on, **Then** nothing is offered and the model is told the person asked for the opposite.

### Scenario 3 – Nothing to change (Priority: P2)

**Given** the text is at its largest size, **When** bigger text is asked for, **Then** the request
fails in plain words and nothing is asked of the person.

## Requirements

- **FR-001**: The settings tell the battery, the screen light, the text size and the Wi-Fi.
- **FR-002**: They set the screen light to a level, make it brighter or darker or turn it off, make the text one
  step bigger or smaller, and turn the Wi-Fi on or off.
- **FR-003**: What the person confirms names the old and the new value, and exactly that is done.
- **FR-004**: A change that doesn't take effect is reported as failed.
- **FR-005**: A light that follows the time of day keeps doing so: the change shifts its schedule,
  within the levels Settings allows.
- **FR-006**: A percentage the person said is the level of the light, whatever the model passed.
- **FR-007**: A call whose direction is clearly the opposite of the person's words (German or
  English) is refused.
- **FR-008**: A call for one of the light, the text size or the Wi-Fi is refused when the person's
  words name only one of the three and it is another one.
- **FR-009**: When the person says to turn the light off and the model asks for a darker one, what
  is offered is turning it off.
- **FR-010**: What the person reads is in the device's language (spec 028); what the model is told is
  English.

## Out of scope

Every other setting, and joining or forgetting networks.
