# Feature Specification: Text input — suggestions and handwriting

**Feature Branch**: `text-input-spec`
**Status**: Draft
**Input**: Make typing on the on-screen keyboard closer to a contemporary phone keyboard,
and let the pen write text into a field: word suggestions from the text before the
cursor, and handwriting written directly above the field and turned into text.

## Context

The on-screen keyboard (GlassineOS/wvkbd, started by the session through
`glassine-wvkbd`) is a small, hackable base. As the session's input method it commits
typed text to the focused field, so any character arrives whatever the keymap; apps
without text input get key events. The compositor
(sway 1.10) supports the input-method protocol (`input-method-v2`) towards the keyboard
and the text-input protocol (`text-input-v3`) towards apps, which together give the
keyboard the focused field's purpose, the text around the cursor, and a popup placed at
the cursor.

The pen draws with low latency where a window has announced an ink area
(`glassine_ink_v1`, spec 003).

## User scenarios

### Scenario 1 – Suggestions while typing (Priority: P1)

**Given** a focused text field in an app that supports text input, **When** the person
types, **Then** a row above the keys shows up to three words: completions of the word
being typed or, after a space, likely next words given the text before the cursor.

### Scenario 2 – Picking a suggestion (Priority: P1)

**Given** suggestions on screen, **When** the person taps one, **Then** it replaces the
partly typed word (or is inserted at the cursor) followed by a space, in one step that
the app sees as one edit. Inserted right after a digit or punctuation that ends something
(`, . ; : ! ? ) ] }`, a closing typographic quote, an ellipsis), it gets a space before it
too; after a space, an opening bracket or quote, a dash or a slash it doesn't.
In email fields no space follows. A web-address field also takes searches (a browser's
address bar): there no space follows only while the text being typed looks like an
address (since the last space it has a `.`, `/`, `:` or `@`), and nothing is put before
the word then either; a plain word gets its space like anywhere else. When the app
selected text (its own completion after the typed text, or a word the person selected),
the pick replaces the selection and the word typed right before it; with such a word it
takes two edits (the word over the selection, then the typed word and it replaced),
because apps resolve a deletion around a selection differently.

### Scenario 3 – Any character arrives (Priority: P1)

**Given** an app that supports text input, **When** the person types a character that
the keymap lacks (an umlaut from the layout, a held alternate, an emoji), **Then** the
app receives exactly that character, in every toolkit and browser the images ship.

### Scenario 4 – Private fields stay private (Priority: P1)

**Given** a password or PIN field, or a field the app marks as sensitive, **When** the
person types, **Then** no suggestions appear, nothing typed there is learned or stored,
and no handwriting is offered.

### Scenario 5 – The keyboard fits the field (Priority: P2)

**Given** a field whose app states its purpose (number, phone, PIN, email, URL),
**When** the keyboard appears, **Then** it opens on the matching layer (digits for
number/phone/PIN, a layer with `@` and `.` for email, `/` and `.` for URLs); a field
that asks for no automatic capitals gets none.

### Scenario 6 – Learning the person's words (Priority: P2)

**Given** a word the base dictionary doesn't know, **When** the person has typed or
picked it a few times outside private fields, **Then** it is suggested like a known
word. The settings show that learning is on, turn it off, and erase what was learned.

**Given** a suggested word the person doesn't want (a typo that was learned, a word they
never use), **When** they hold it in the strip, **Then** the strip asks in place whether
to remove it; removing it stops it being suggested at once, and it isn't learned again
from later typing. **When** they open the learned words in the settings, **Then** they
see how many words were learned in each language and in all, how many were removed and
when a word was last learned, can open the folder that holds the words, and can forget
all learned words. **Given** that folder, **When** they change the words file in a text
editor while the keyboard is in use, **Then** their change is kept and words typed after
it are learned as usual.

### Scenario 7 – Writing above the field (Priority: P2)

**Given** an empty text field, **When** the person taps it with the pen, **Then** a
writing area opens at once just below the field's cursor (above it near the bottom
edge), instead of the keys. The same happens from the keyboard's handwriting key in any
field. **When** the person writes, **Then** the ink appears at pen latency; after a short pause the
recognized text shows in the field as pending (underlined) text, the ink dims, and the
paper offers the text and two alternatives along its top edge; writing on, tapping an
alternative, switching to keys or putting the paper away commits it; the ink clears
after it is committed.

**Given** the keys showing in a field that offers handwriting, **When** the person brings
the pen near the screen anywhere but over the keys, **Then** the paper opens in place of
the keys; a pen that comes to hover over the keys taps them as before, and the paper
never goes back to the keys by itself. **While** the paper is open, a hand resting on the
screen changes nothing: only the paper's controls, the keys and the shell's top bar take
a finger, and the pen works everywhere.

**Given** text pending from handwriting, **When** the person taps the paper's Backspace,
**Then** the pending text loses its last character (the ink stays, the pending text is
the edited one); with no pending text it deletes the character before the cursor as the
keys' Backspace does, and held, it repeats. **When** the person taps discard instead,
**Then** the pending text and its ink go and nothing is written into the field.

### Scenario 8 – Editing with the pen (Priority: P3)

**Given** handwriting mode and text before the cursor, **When** the person strikes
through a word in the writing area, **Then** the last word is deleted; a caret mark
inserts a space; a scratch-out of pending text discards it.

### Scenario 8a – Correcting teaches the recognizer (Priority: P2)

**Given** pending text from handwriting, **When** the person picks an alternative, or
opens the read text with the correction control after the alternatives (an edit field on
the paper and the on-screen keyboard, the paper still showing the ink and the keyboard's
suggestion strip showing the alternatives), changes it with the keys and commits it with
Use or Enter, **Then** the corrected text goes into the field, and the ink with the confirmed text
is kept as a lesson for this device's recognizer; a short note on the paper says so.
From the first day, recognition improves with use.

### Scenario 9 – Apps without text input (Priority: P1)

**Given** an app that doesn't support text input (terminals without it, X11 apps),
**When** the person types, **Then** the keyboard works as plain keys; there are no
suggestions and no handwriting popup, and nothing is learned there.

## Requirements

- **FR-001**: The keyboard acts as the session's input method. With an active field it
  sends text as committed text (and pending text where Scenario 7 needs it), and
  deletions through the input method; keys without a text meaning (Enter, Tab, Escape,
  arrows, Backspace with nothing to replace, modifier combinations) stay key events.
  Without an active field everything is key events, as without this feature.
- **FR-002**: The keyboard tells the session when a text field gains or loses the focus,
  with the field's purpose, and when the focused field reports a change; the session
  decides when the keyboard shows and hides. A focused field brings the keyboard up,
  except a terminal field, while a physical keyboard is attached, or when the person
  turned the automatic keyboard off in the settings. A field that an app focuses as it
  opens from the shell holds the keyboard back until the person taps with the field
  still focused, or the field reports a change after a short settling time. When the
  field loses the focus the keyboard goes if it came up by itself; shown by the person
  (the bar's keyboard button), it stays. Attaching a physical keyboard hides a keyboard
  that came up by itself. An app's own drawn text field (no text input behind it, as in
  settings and setup) asks the session the same way and follows the same rules. The keyboard's hide key and the session's own show/hide
  commands keep working and win until the next focus change.
- **FR-003**: Suggestions come from the text before the cursor as the app reports it
  (bounded by the protocol, about 4 KB) plus what the person typed since. If the app
  reports no surrounding text, suggestions use only what was typed into that field since
  it was focused. When the app reports that the text changed by other means, the
  keyboard drops its own view of the word being typed. Apps report the text after the
  keyboard's own edits late, half-way through an edit, or one edit behind; a report of
  text the field had before or during an edit still on its way is taken as late, never
  as the field's text, and the keyboard asks the app for its newest text then.
- **FR-004**: Suggestion strip: one row above the keys, as tall as a key row: the pen
  key (FR-010) over the first key column, up to three words, the most likely in the
  middle, and a hide key over the last column. With nothing to suggest, or in a private
  field, the words stay empty and the strip keeps its place (no jump of the keys); the
  pen key is hidden where handwriting isn't offered. Updating it costs no full-panel
  refresh.
- **FR-004a**: Keys: each letter key shows its long-press alternate small in its upper
  right corner; holding a key 0.4 s types the alternate, a shorter tap the letter. A key
  that is down shows inverted, with no popup (one panel update less per key). The layouts
  are the keyboard's own layers (letters with a number row and a nav row; a symbols
  layer); the design is the `shell.keyboard` board in GlassineOS/ui.
- **FR-005**: Prediction runs in a separate, replaceable program behind a line-based
  contract (context in, ranked candidates out); the keyboard works when it is missing or
  slow (an empty strip that keeps its place, no blocking). The default predictor combines a per-language base model
  with the person's learned words.
- **FR-006**: Suggestions come from one or more languages the person chooses in the
  settings. Until the person chooses, they come from the language of the active keyboard
  layout when its dictionary is installed, otherwise from the installed languages (up to
  four), so changing the layout never leaves the person without suggestions; a layout
  language without a dictionary adds nothing, not even its learned words, until its
  dictionary is installed. Changing the layout never installs anything. With several, the
  strip mixes their words in one ranking, leaning to the language the text before the
  cursor reads like, so a person who writes in two languages gets both without
  switching. A word is learned into the language it was suggested from; a typed word
  into the language whose dictionary knows it, else the one the text reads like. A
  removed word is not suggested in any language. Each language's dictionary is a
  package; the settings' languages page lists the installed ones with their switches
  and offers the others to install through the system's package installer, with a way
  to the full list where installed ones can be removed. A language is shown as on only
  when its dictionary is installed: the keyboard layout's language and a chosen language
  without a dictionary are offered first among those to install, each with a line saying
  why, and when no language that is on has a dictionary the page says suggestions come
  only from learned words. After choosing a layout whose language has no dictionary but
  one is available, the keyboard settings say so with a shortcut to install it. Images
  ship one language.
- **FR-007**: Private fields (purpose password or PIN, or the sensitive or hidden-text
  hint): no suggestions, no learning, no handwriting, nothing about the field written
  anywhere. Fields with purpose digits, number, phone, date, time or date and time: no
  suggestions and no learning. Fields with purpose terminal, or a purpose or hint the
  keyboard doesn't know: suggestions, but no learning.
- **FR-007a**: Email and web-address fields follow a setting with three choices: off (no
  suggestions, no learning), suggest (suggestions from the base dictionary and the
  learned words, nothing typed there is learned; the default) and suggest and learn (as
  any other field).
- **FR-008**: Learned words live in the person's data directory, readable only by them,
  never leave the device, and are erased by one action in the settings. The settings
  app's keyboard page has: suggestions on or off, learning on or off (on by default),
  handwriting on or off, the suggestion languages (FR-006), the choice for email and
  web addresses (FR-007a), the learned words (FR-008a), and one action that erases what was learned (words and handwriting
  samples). That action and the handwriting counts cover the person's own samples only;
  when the handwriting samples app keeps guest writers' samples (`GlassineOS/handwriting`
  spec 002 FR-024), the page says that they are kept there and are removed in that app.
- **FR-008a**: Removing words. Holding a word in the strip turns the strip into a
  question in the same row (remove the word, or keep it); no popup. A removed word is
  never suggested again and isn't learned again, whether it was learned or comes from
  the base dictionary; typing it stays possible. The settings' learned words page shows
  counts, not the words: the learned words per language (the active and installed
  languages, and any other with learned words) and in all, the number of removed words,
  and the day a word was last learned. It opens the folder that holds the words in the
  file manager when the system has one that opens folders, and otherwise shows the
  folder's path to copy; before the first word is learned there is no folder, the page
  creates none and says that nothing is learned yet. One action forgets all learned
  words after a confirmation; it also clears the removed list. The words are one plain
  text file that may be changed in a text editor, also while the keyboard runs: the
  change wins for every word it changed, added or deleted, words learned after it count,
  and lines the keyboard doesn't understand are kept as they are. A removed word comes
  back by deleting its line, or by forgetting all learned words. The designs are the
  `shell.keyboard.remove` and `settings.keyboard.words` boards in GlassineOS/ui.
- **FR-009**: Field purpose selects the opening layer per Scenario 5: number and phone
  open a keypad (3 × 3 digits, 0 below, the purpose's extra keys in a fourth column, a key
  back to the letters), PIN a keypad of digits, Backspace and Enter only; email and URL
  keep the letters and change the bottom row (`@ . -`; `/ . .com`). The
  auto-capitalization hint switches capitals after a sentence end on or off. In a private
  field (FR-007) the strip shows a lock and says nothing is suggested or learned, and the
  pen key is hidden. The designs are the `shell.keyboard.purpose` and
  `shell.keyboard.private` boards in GlassineOS/ui.
- **FR-010**: Handwriting mode: a pen tap into an empty text field opens the writing
  surface directly; the pen key in the suggestion strip switches to handwriting in any
  field, and the paper's keys control switches back. A finger tap opens the keys as before. The writing surface is the input method's
  popup, which the compositor places at the field's cursor; it is a fixed height and the
  full width of the field's window. It announces itself as an ink area, so the pen draws
  directly. Where accessibility information gives the field's size, the surface aligns to
  the field instead.
- **FR-010a**: The writing surface reads as a sheet of paper laid over the app: the
  theme's paper colour, partly see-through over a light blur of what lies under it, so the
  ink keeps its contrast on any background; a thin edge, one guide line to write on, and
  three controls in a corner (Backspace, switch to keys, put the paper away); while text
  is pending, a row along the top edge with the read text and its alternatives, a
  correction control and a discard control. Edge, chips and type follow the theme's voice; the app under the paper keeps
  its own look. No other decoration. The design is the `shell.write` boards in
  GlassineOS/ui.
- **FR-010b**: Pen near: with the keys showing in a field where the paper is offered
  (not a private field, handwriting not turned off), the pen coming into range opens the
  paper, unless the pen is over the keys at that moment; there it is taken as about to tap
  a key and the keys stay. The paper doesn't return to the keys while the pen hovers or
  writes, or at all without the person's action. Telling the pen's range costs no
  processing while the pen moves (only coming into range and leaving it are seen).
- **FR-010c**: Touch while the paper is open: a finger or palm on the screen reaches
  neither the app under the paper nor anything else, moves no focus and starts no
  gesture, until it lifts; only the input method's own surfaces (the paper's controls,
  the keys) and the shell's top bar take touch. The pen is unaffected. Turning pen palm
  rejection off turns this off too.
- **FR-011**: Recognition is the handwriting recognizer (`GlassineOS/handwriting` spec 001), a separate program
  on the device that the keyboard uses through its interface (strokes and context in,
  ranked candidates out, gestures reported); the keyboard never waits on it.
- **FR-011a**: Reranking: the readings the recognizer returns for a line are put in the order
  that suits the language best, by the word predictor (FR-005), and the best of that order is the
  pending text (FR-012). It is on by default, off with the setting `rerank` (the keyboard shows the
  recognizer's own order then); it is silent, changes no ink and removes no reading: the first
  reading of the recognizer is always among the alternatives shown, and the person's tap or
  edit always wins. It never delays the pending text by more than a short fixed time: a
  predictor that is missing, slow or too old, a private field, one reading only, or an answer that
  comes late or doesn't fit gives the recognizer's order. What the person confirms is stored
  as the recognizer's contract says, with its place in the recognizer's own list; a reading the
  predictor put first and the person accepted counts as a pick like any alternative.
- **FR-012**: Pending text: a pause of a configurable length (default 0.8 s) after the
  last stroke triggers recognition; the best candidate shows in the field as pending
  text, the ink dims, and the best candidate with two alternatives shows along the
  paper's top edge (the best in the middle). Writing further, switching to keys or
  putting the paper away commits the best candidate; tapping an alternative commits that
  one. During a correction (Scenario 8a) the pending text follows the edit. A committed
  text gets a space after it, except in an email field and in a web-address field whose
  text, with the committed text, looks like an address (it has a `.`, `/`, `:` or `@`, or
  starts with a scheme such as `http` or with `www`; text the committed text replaces,
  such as the selected address, doesn't count); there a search of plain words gets its
  space like anywhere else. A text that starts with a letter or digit, committed right
  after a letter, a digit or punctuation that ends something (as in Scenario 2), gets a
  space before it too, in prose and name fields and in a web-address field's search;
  never after a space, an opening bracket or quote, a dash or a slash. A text that starts
  with `.`, `/`, `:` or `@`, committed right after the space the paper put after a search
  in a web-address field with nothing edited since, takes that space back (`example`,
  then `.com`: `example.com`).
- **FR-012a**: The paper's Backspace and discard (Scenario 7): Backspace takes the
  pending text's last character first (the ink stays; when the last one goes, the pending
  text and its ink go), during a correction the edit's, and otherwise the character
  before the cursor as the keys' Backspace; held, it repeats as the key does. An edited
  pending text commits as edited and is not a lesson. Discard, shown with pending text,
  drops the pending text and the ink it was read from without writing anything into the
  field; the paper stays open. Both work with a finger and with the pen.
- **FR-013**: Gestures per Scenario 8 are recognized from the strokes before text
  recognition and need surrounding text for deletion; without it, strike-through deletes
  by sending Backspace for the last committed word's length.
- **FR-013a**: Learning from handwriting: an explicit pick of an alternative and a
  correction (FR-012, Scenario 8a) each store the strokes with the confirmed text as a
  training sample, in the person's data directory under the same rules as FR-008 (on by
  default, local only, one setting, one erase action, none from private fields); a
  committed best candidate that the person then edits in the field within a short time
  stores the edit as the label. Labels come only from the person's confirmation, never
  from a recognizer's own output. The keyboard hands each sample to the recognizer, which
  stores it and adapts while the device is idle and charging (`GlassineOS/handwriting` spec 001, FR-009).
- **FR-014**: Cost: no processing while the keyboard is hidden; suggestions appear within
  50 ms of a key press on the reference device; recognition of a short word within 1 s.
- **FR-015**: No device names in the code; the keyboard and the programs behind FR-005
  and FR-011 are device-neutral. What differs per device (pen device, ink area support)
  comes from what the session provides.

## Contracts

| Contract | Owned / consumed | Version | Spec location |
|---|---|---|---|
| `input-method-v2`, `input-popup-surface-v2`, `virtual-keyboard-v1` | consumed (sway as the images ship it) | sway 1.10 | — |
| `text-input-v3` support in apps | consumed (GTK 3/4, Qt 6, Firefox; Chromium and Electron with their Wayland text-input switches set by the session) | — | — |
| `tablet-v2` pen events on the writing surface | consumed (sway) | — | — |
| `glassine_ink_v1` ink areas | consumed (GlassineOS/protocols, spec 003) | 1 | — |
| AT-SPI field extents (optional, FR-010) | consumed (the accessibility bus) | — | — |
| Predictor line contract (FR-005, FR-006) | owned (shell) | 2 | `docs/predictor.md` |
| Handwriting recognizer interface (FR-011, FR-013a) | consumed (`GlassineOS/handwriting`) | 1 | handwriting spec 001 |
| Count of guest writers' stores, for the settings note (FR-008) | consumed (`GlassineOS/handwriting`, `samples stats` `writers N`) | 1.3 | handwriting spec 001 FR-021 |
| Learned words store: list, remove, put back, erase; a plain text file the person may edit | owned (shell); the settings app and the keyboard use it | 1 | FR-008, FR-008a |
| Keyboard input-method mode and handwriting key | consumed (GlassineOS/wvkbd) | — | — |

## Device scope and risk

Device-neutral; handwriting needs a pen and the ink area support, and otherwise the
handwriting key is hidden.

- **Failure modes:** text committed twice or a wrong word replaced (a stale view of the
  field; FR-003 drops it on outside changes); a slow predictor or recognizer freezing the
  keyboard (FR-005, FR-011: never waited on); typed text leaking into the learned store
  from a private field (FR-007; covered by a host test per purpose and hint).
- **What it never touches:** partitions, the boot chain, the recovery, system files.
- **Escape route:** turning suggestions or handwriting off in the settings, or the
  session's plain keyboard (key events only), which stays available.

## Acceptance

Host level (`make check`): headless sway with a test app that supports text input and
reports surrounding text: suggestions for typed and surrounding context, picking one
replaces exactly the partial word, characters outside the keymap arrive, private fields
show and store nothing, purpose picks the layer, an app without text input gets plain
keys, a missing or stalled predictor leaves typing working; handwriting by replaying
recorded strokes into the writing surface: placement at the cursor, pending text,
commit, gestures, the paper's Backspace and discard, the pen coming near over the keys
and elsewhere; a stand-in recognizer for the flow.

Hardware: supervised: typing and suggestions in GTK, Firefox and Chromium; handwriting
latency and recognition of a few short sentences; a hand resting on the screen while
writing changes nothing; the learned store erased from the
settings.

## Out of scope

- The recognizer itself, its model and how it learns (`GlassineOS/handwriting` spec 001).
- Swipe typing, voice input, cloud services of any kind.
- Recognition of whole handwritten pages or notes outside a text field.

