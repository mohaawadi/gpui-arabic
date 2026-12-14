# Arabic / RTL fixes for GPUI

Patched copies of `gpui` (Zed's GPUI), `gpui_platform_apple` (its macOS text system) and
`gpui-base` (GPUI Kit's input), now gpui 0.3.0, gpui_platform_apple 0.3.0, gpui-base 1.0.0
(for gpui-kit 1.0.0), are the directories `gpui/`, `gpui_platform_apple/` and `gpui-base/` of this
repository; an app puts them in place of the crates.io
versions through `[patch.crates-io]` (see `../README.md`).
All are Apache-2.0 (`*/LICENSE-APACHE`). The `.patch` files here are the differences against the
published crates (`diff -ruN`), so they can be reviewed or sent upstream. After changing a patched
crate, `./patches/regenerate.sh` writes them again.

Up to gpui-kit 0.13 the first two were `gpui-pre` and `gpui-pre-apple`, GPUI Kit's snapshots of
GPUI; gpui-kit 1.0 uses the official crates, so the patches moved to them (the same changes, as
in the upstream port of the GPUI part: `gpui/` is GPUI 0.3.0 plus that port).

## gpui.patch (`src/text_system/line_layout.rs`, `line.rs`, `window.rs`, `Cargo.toml`)
Letter direction (`is_rtl_letter`, `strong_direction`) comes from the Unicode bidi classes (L, R, AL)
of the `unicode-bidi` crate, no hand-written ranges. Test: `bidi_tests` (run it in a standalone crate:
the patched crates' dev-dependencies are not resolved in this workspace). A cluster's direction is the
bidi embedding level of its first character (`bidi_levels`), not an inference from the glyph order,
so the logic no longer depends on how the platform orders glyphs (checked on macOS only). Without
the line's text the old neighbour inference remains as a fallback. Effect: the caret between two
digits inside Arabic text sat after the second digit; now between them.
- At a boundary between runs of different direction a caret index has two valid places (the end
  of one run, the start of the next). `x_in_clusters` picks the edge of the embedded run (the one
  whose direction differs from the paragraph's): before it at its start, after it at its end.
  Before, the caret after a digit or a Latin word inside Arabic text jumped to the far side of
  the word (measured on «ولدي الصغير لديه ٢ macbook air 2 و bike 2»). Still no caret affinity,
  so Left/Right across such a boundary still jump once, as in other editors.
- Caret affinity: `x_for_index_affinity(text, index, upstream)` takes the caret's side at such a
  boundary (`Some(true)`: with the character before). The guess above is used only when it is
  unknown.
- Cost: `bidi_clusters` runs the bidi analysis once per line and keeps it in a 16-entry
  per-thread cache keyed by the line's content (text, glyph indices and x, size). Lines with no
  letter at or above U+0590 return before any of it. Measured (release, synthetic layout, one
  call): 500 characters 1.3 µs on a cached line, 25 µs after the text changed, 0.6 µs for
  English-only text (upstream 0.2 µs); 2200 characters 6.6 / 130 / 2.8 µs. A field makes a few
  such calls per frame (caret, selection rows), so a keystroke costs well under 1% of a 60 Hz
  frame. Debug builds are about 10x slower: 1.4 ms after a change at 2200 characters.
- `visual_neighbor(text, index, upstream, to_right)`: the next caret stop on screen (the far edge
  of the cluster passed over), `Some(None)` at the end of the line, `None` for a line with no
  right-to-left text.
CoreText gives glyphs in visual order; inside a right-to-left run the byte index falls as x grows.
`LineLayout` assumed the opposite, so clicks, the caret and the selection were wrong in Arabic.
- `closest_index_for_x` and `x_for_index` know each cluster's direction (lines with no RTL glyph
  keep the original code path).
- New `selection_spans(start, end)`: one x span per visual stretch of a logical range.
- Combining marks (shadda, tanween, harakat, Hebrew points) belong to their letter's cluster:
  no caret position between a letter and its mark (measured: the caret after «مّ» sat 2 px
  inside the meem).
- `ShapedLine` passes its text (`x_for_index_with` etc.): each cluster's direction comes from its
  own letter when it is a strong one, so a lone Arabic letter gets its caret on the left (with
  the layout alone a single glyph has no neighbour to tell its direction).
- Wrapping: a right-to-left paragraph (`is_rtl_paragraph`: its leftmost glyph comes later in the
  text than its rightmost) is wrapped from the right edge, breaking at spaces
  (`compute_wrap_boundaries_rtl`), and `paint_line` / `paint_line_background` draw its chunks
  bottom up. Before, the left-to-right scan put the END of an Arabic text on the first line.

- `Window::draw_and_present` (window.rs): draw and show a frame now, for automated UI checks
  (macOS sends no frames to a window behind others).
- Glyph order (`into_left_to_right_order`, called in `LineLayoutCache::layout_line` on what the
  platform returns): everything above reads a line's glyphs left to right on screen, as CoreText
  gives them. cosmic-text (Linux, the browser) gives a right-to-left paragraph's glyphs right to
  left (`مرحبا`: CoreText `8@0 6@7 4@12 2@25 0@33`, cosmic-text `0@31 2@23 4@12 6@5 8@0`), so
  in the browser the caret, clicks and selection were mirrored. Such a line's runs and glyphs
  are reversed; a line is taken as right to left when its first base glyph (combining marks
  aside) lies right of the last one of another cluster. Lines with no letter at or above U+0590
  return at once.

## gpui_platform_apple.patch (1 file: `src/text_system.rs`)
CoreText's glyph y offsets grow upward, GPUI's screen y downward; the offset was copied as it
is, so a mark the font raises was drawn that much lower: tanween over an alef sat in the middle
of the alef. The y offset is negated when the glyphs are read from CoreText.

Also: in a right-to-left line CoreText hangs trailing spaces left of the origin (negative x)
while counting them in the width; GPUI lays glyphs out from x = 0, so a typed space showed as a
gap on the right of Arabic text (and the text jumped left). The line is shifted to start at 0.

## gpui-base.patch
- `text_boundary.rs`: the direction of each character for the caret (`char_strength`: Arabic
  and Hebrew letters and marks are right-to-left, Arabic-Indic digits and punctuation neutral),
  and `is_word_char` for word moves on screen. Arabic letters, marks and digits as word
  characters (double-click picks the whole word) are upstream since gpui-base 0.13
  (`is_word_character`); the unit test `arabic_tests` stays, as a check of it.
- `input/base/element.rs`, `inline_line.rs`: the selection is painted as one rectangle per visual
  span (it was one rectangle from the start's x to the end's x, wrong when start is right of end).
- `input/base/selection.rs`, `movement.rs`: Left/Right (also with word and Shift) mirror by the
  direction of the text at the caret, not only by the global layout direction. gpui-base 1.0
  mirrors them in a right-to-left layout only on a right-to-left line (`line_is_rtl_at`); the
  patch keeps that and adds the text at the caret (`cursor_in_rtl_run`).
- `layout_direction.rs`, `lib.rs`, `input/editor/display_map/text_wrapper.rs`, `input/base/element.rs`:
  in a text area each paragraph aligns by its first strong letter; a paragraph with none yet
  (a new empty line, digits, emoji) now follows the keyboard: `set_neutral_paragraph_rtl(bool, cx)`
  (global, default false). Before, it always started at the left, so a new line typed with the
  Arabic keyboard had its caret on the left. `gpui_arabic::init` sets it from the keyboard
  language (`gpui-arabic/src/lib.rs`).
- Caret affinity (`state.rs` `cursor_bidi_affinity`, `element.rs`, `text_wrapper.rs`
  `position_for_index_bidi`, `inline_line.rs`): the caret remembers its side at a direction
  boundary: after typing, with what was typed; after a click, the side clicked; after an arrow,
  the character passed over. `bounds_for_range` at the caret uses it too (input method window).
- Visual arrows (`movement.rs` `visual_target` / `move_visually`, `text_wrapper.rs` `visual_neighbor`): in a line
  with right-to-left text Left and Right move the caret one character left or right on screen.
  Before, logical moves jumped across an English word inside Arabic text and could get stuck
  (Right on «… و bike 2» went 39→40→39→…). At the end of a visual row the caret goes on to the
  next row in reading order, or stays at the end of the text. Lines with no right-to-left text,
  selections, several carets and code editors keep the logical moves. Checked by walking both
  arrows across mixed sentences through the control socket: every step moves the arrow's way.
- Visual word moves (`movement.rs` `visual_target` with `word`, `text_boundary.rs` `is_word_char`):
  Alt+Left / Alt+Right in such a line skip spaces and punctuation on screen, then pass one word,
  and stop at its far edge in the arrow's direction. Before, they were logical and used the same
  direction guess as the arrows. Lines with no right-to-left text keep the upstream word moves
  (which also stop at punctuation, unlike these).
- Selection by keyboard (`state.rs` `select_visually`, `selection.rs` `paragraph_rtl_at`):
  Shift+Left/Right and Shift+Alt+Left/Right in a paragraph with right-to-left text take in the
  next character or word in the paragraph's reading order (in an Arabic paragraph, Shift+Left).
  Not on screen like the caret: a selection is one range of the text, so moving its end on
  screen made the highlight jump inside an English word in Arabic text (sweeping right over
  «macbook» selected « air 2 …»). Checked by script: every press grows the selection by one
  character or word, from either end, in Arabic and English paragraphs. Paragraphs with no
  right-to-left text keep the upstream behaviour.

- Clicks past the right end of a line (`input/editor/display_map/text_wrapper.rs`
  `closest_index_for_x`): a single-line field took the end of the text for any click right of
  its last row, as for English. In a left-aligned Arabic field that put the caret at the far
  left of the text when clicking on its right; the line itself now decides there (GPUI's
  `closest_index_for_x`: the start of right-to-left text, the end of left-to-right text).
  Found by the real clicks (`real`, below).

- Mac keys in a browser on a Mac (`input/base/state.rs` `mac_keys_in_a_browser`, `root.rs`,
  `text/state.rs`): the key bindings are chosen at build time (`cfg(target_os = "macos")`), and
  a build for the browser gets those of Linux and Windows, on a Mac too: Option+Left/Right did
  nothing, Cmd+C/V/A/Z neither. In a browser whose `App::platform_info` is a Mac the Mac-only
  bindings are added after the others, so they win where both bind a key (Ctrl+A: start of
  line, not select all). Checked in Chrome on a Mac: Option+arrows and Option+Shift+arrows by
  word in Arabic text, Cmd+Right. Native builds are unchanged.

## Checks
`../checks` tests each fix by what a user sees, through API the published crates have too, so
`../upgrade.sh` can run it without the patches and tell which fix is upstream. It runs with
CoreText (macOS) and, with `cosmic`, with cosmic-text, the text system of Linux and the browser
(ids `cosmic:<id>`; the default on other systems, as on the Linux runner of
`../.github/workflows/platforms.yml`). With the patches all pass in both. With `real` (macOS)
it clicks in a real window through GPUI Kit's driver (gpui-kit 1.0's `driver` feature): a
sweep across two Arabic fields, aligned right and left, from right to left; after each click
it types a marker and reads the field back to see where the caret went (ids `real:<id>`). An
English field is swept first as the control. Without the glyph
order fix seven of the cosmic-text checks failed. `upgrade.sh` takes "fixed upstream" from the
CoreText run only: `mark-height` and `trailing-space-rtl` were never broken in cosmic-text. Against the
published 0.11 and 0.12 crates all ten fail, against 0.13 and 1.0 nine (`double-click-word` is
upstream); with the patches all pass. When a check passes without the patches, the part
named here can go:

| check                 | fix (patch, part)                                                        |
| --------------------- | ------------------------------------------------------------------------ |
| `caret-arabic`        | gpui: `x_for_index` knows each cluster's direction                       |
| `click-arabic`        | gpui: `closest_index_for_x` knows each cluster's direction               |
| `digits-in-arabic`    | gpui: cluster direction from bidi embedding levels; edge of the embedded run |
| `mark-with-letter`    | gpui: combining marks belong to their letter's cluster                   |
| `mark-height`         | gpui_platform_apple: the glyph y offset is negated                       |
| `trailing-space-rtl`  | gpui_platform_apple: a right-to-left line is shifted to start at x = 0   |
| `arrows-mixed`        | gpui-base: visual arrows, caret affinity (with gpui `visual_neighbor`)   |
| `word-move-arabic`    | gpui-base: visual word moves                                             |
| `double-click-word`   | upstream since gpui-base 0.13 (`is_word_character`): no patch part left  |
| `shift-select-arabic` | gpui-base: selection by keyboard in reading order                        |
| `real:click-sweep-right` | gpui: `closest_index_for_x` knows each cluster's direction            |
| `real:click-sweep-left`  | the same, and gpui-base: clicks past the right end of a line          |

No check yet (they need painting or the patches' own API): wrapping of right-to-left
paragraphs, the selection painted per visual span, a new empty line following the keyboard.
For these `upgrade.sh` only says whether the patch text is already in the published code.

## Not done
- Hit-testing inside wrapped right-to-left text (`WrappedLineLayout::index_for_position`) still
  assumes top-down chunks: clicking into a wrapped Arabic label would pick the wrong line. The
  inputs do not use it (they wrap on their own).
- Clicking a direction boundary picks the nearer of the caret's two places; not tested by script
  (the real clicks sweep Arabic text with no English inside).
- A click in a field's inner margin does not move the caret, in any text (GPUI Kit's field;
  the real clicks leave the margin out).
- Field alignment (right when the first strong letter is RTL; while there is no letter, the
  direction of the chosen keyboard): a single-line field takes it from the element style
  (`gpui_arabic::aligned_input`); a text area decides per paragraph in the library, with the
  keyboard from `set_neutral_paragraph_rtl`. Keyboard detection (`gpui-arabic/src/keyboard.rs`)
  is macOS only.
- Checked with CoreText (macOS) and cosmic-text (Linux, the browser: `../checks` with
  `cosmic`, and by hand in Chrome on the example in `../example/web`). Not with DirectWrite
  (Windows): it builds there, but no check shapes text with it yet.
