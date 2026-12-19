# Text shaping, rasterization and editing

`rust-desktop-ui-text` provides Unicode editing and CPU preparation of text for
the GPU renderer. It has no window-system or GPU dependency. Parley 0.11.1 shapes
and wraps text using system fonts, including bidi ordering and fallback; Swash
0.2.10 rasterizes glyph outlines and supported color glyphs. The renderer uploads
these bitmaps to a GPU atlas. Text is not represented by rectangle placeholders.

On Windows, unstyled runs request Segoe UI through
`FontDescriptor::WINDOWS_UI_FAMILY`. Layout, caret positioning and GPU text
use the same paragraph default. A font on an inline span takes precedence
within that span. System fallback remains available for missing glyphs.

## Preparing glyphs

```rust
use rust_desktop_ui_core::{Color, Rect, TextRun};
use rust_desktop_ui_text::TextEngine;

let mut engine = TextEngine::new();
let run = TextRun::new(
    "Hello, Привет!",
    Rect::new(20.0, 30.0, 320.0, 60.0),
    Color::rgb(240, 240, 240),
    18.0,
);
let prepared = engine.prepare(&run, 1.5)?;
assert!(prepared.height > 0.0);
# Ok::<(), rust_desktop_ui_text::TextError>(())
```

`TextRun` bounds, clip and font size use logical pixels. `prepare` accepts the
display scale; `PreparedText` dimensions, glyph positions, clips, hit-test points
and caret/selection rectangles use global physical pixels. Glyph positions include
raster bearings. Effective clipping is the intersection of the run bounds and
explicit clip. Selection and caret geometry remain unclipped, so the host can
scroll them into view.

Fractional outline offsets use the same screen coordinates as layout.
Positive Y moves ink downward. Each physical coordinate rounds to the nearest
quarter pixel for rasterization, with ties toward increasing coordinates.
Rounding can carry into the next pixel even at negative positions. The error
is at most one eighth of a pixel per axis. The original shaped positions
continue to drive line breaking, hit testing, selection and carets.

The GPU adjusts edge coverage for small, dark outline text to keep fine
strokes visible on light surfaces. The adjustment uses linear foreground
luminance and `GlyphKey::font_size_px()`, including inline sizes and display
scale. It has full strength through 18 physical pixels and tapers to zero at
36. It leaves fully transparent and fully covered pixels unchanged. The shader
applies foreground opacity after adjusting coverage. Light ink with relative
luminance of at least 0.5 and color glyphs retain the original blend.
The adjustment leaves the cached mask available for reuse with other colors.

Each `RasterGlyph` carries an opaque `GlyphKey`, an `Arc<GlyphBitmap>`, and a tint.
Bitmaps use straight RGBA: outline masks contain white RGB and coverage alpha;
color glyphs retain their colors. Mask tint is the text color. Color-glyph tint
is white with the text opacity. Atlas implementations must apply tint once and
use blending appropriate for straight RGBA. Keys include font identity, glyph,
size, variation coordinates and quarter-pixel subposition; they are process-local
identities, not persistent font identifiers.

`TextEngine` caches up to 1,024 shaped layouts and 4,096 glyph entries with a 64 MiB
bitmap budget. Layout caching additionally limits retained key text to 8 MiB and
shaping clusters to 262,144; eviction observes all three layout budgets. These
counts bound retained data, not total allocator usage. Oversized glyph output is
rejected before the layout enters the cache. Layout keys exclude position, color and clipping, allowing scrolling
without reshaping unchanged text. Fractional motion may require another raster
subposition. `TextStats` distinguishes cache hits from layout and raster work;
`clear_caches` releases the engine's cached layouts and bitmaps. Callers retaining
prepared text also retain its shared resources.

`PreparedText::font_runs()` reports the actual system-font names, UTF-8 ranges,
line indices, direction, physical font size and shaped glyph counts, including
fallback. `line_metrics()` returns physical line bounds and baselines from that
same layout. `shaped_glyphs`, `rasterized_glyphs` and `color_glyphs` are counted
before clipping; spaces can have empty raster images. They supplement
`missing_glyphs` and are not claims of visible ink for every glyph.

One `PreparedText` additionally limits its retained unique glyph bitmap data to
64 MiB, independently of cache eviction. Instances sharing the same bitmap Arc
count once; a new raster allocation after eviction counts separately. Exceeding
the budget returns `RasterLimit`.

## Inline display text and trimming

`Scene::styled_text` associates up to 256 ordered, nonoverlapping `TextSpan`
ranges with a text command. Each range can override size, weight and color.
`TextEngine::prepare_styled` validates complete grapheme boundaries and shapes
the ranges in one paragraph, preserving bidi ordering and joining. The GPU
renderer consumes these same ranges. Scene append, clipping and uniform scaling
retain them; transformed sizes are validated before changing the destination.

`TextEngine::fit_text` returns the exact text, ranges and metrics to paint.
`TextTrimming::CharacterEllipsis` and `WordEllipsis` fit a complete prefix with
an ellipsis; `max_lines` limits display to 1–256 lines. A box too small for the
ellipsis paints no text. Original content is retained for accessibility.

In Controls, `set_text_inlines` installs `InlineSpan` values on a TextBlock;
`set_text_display` selects trimming and line count. `measure_text_display` and
painting share the fitting path. Replacing a label through `set_label` or a
Text binding clears old inline ranges; unchanged text keeps its formatting.
Theme-relative defaults follow the theme, and disabled text uses the disabled
foreground. This is display text, not an editable rich document.

## Editing and IME composition

The window-facing single-line, multiline and popup editing APIs are described in
[plain text editors](text-editing.md), including visual navigation, scrolling and
draft acceptance.

```rust
use rust_desktop_ui_text::TextDocument;

let mut document = TextDocument::new("Привет, 👩‍💻");
document.backspace(); // removes the complete emoji grapheme
document.insert("мир");
document.select_all();
let clipboard_text = document.selected_text().to_owned();
document.set_preedit("世界", Some((0, "世界".len())))?;
assert_eq!(document.text(), clipboard_text); // preedit is not committed
document.commit("世界");
assert_eq!(document.text(), "世界");
assert!(document.undo());
# Ok::<(), rust_desktop_ui_text::EditError>(())
```

Selections and navigation positions are UTF-8 byte indices at extended-grapheme
boundaries. Invalid explicit selections return an error without changing the
document. Backspace, forward delete and left/right movement preserve combining
sequences, flags and emoji ZWJ sequences. Word movement uses Unicode word
boundaries. Home/End refer to hard lines, including CRLF and Unicode line
separators; they do not refer to wrapped visual lines.

Logical document movement and visual bidi movement are separate APIs. For visual
arrows, retain the complete `TextCaret` returned by `hit_test_caret` and pass it
to `move_caret_visual` and `caret_geometry`. Its affinity distinguishes two visual
positions at a bidi or soft-wrap junction. The simpler byte-index convenience
methods do not preserve that affinity. `selection_rects` returns individual visual
fragments for a logical byte range.

Visual navigation skips internal shaping-cluster positions inside a complete
extended grapheme. Hit testing inside such a grapheme chooses its nearest visual
edge, including Indic conjuncts and regional-indicator pairs. Grapheme boundaries
are cached with the layout. Font advances remain fractional; line block coordinates
are quantized to physical pixels by the shaper, so DPI comparisons must allow that
rounding. Raster positions use the same layout with quarter-pixel subpositions.

Preedit text replaces the original selection only for display. Its optional
cursor range uses UTF-8 boundaries within the preedit string, as supplied by the
platform. `display_text` and `display_selection` describe the temporary view;
`commit` records one replacement operation, while `cancel_preedit` leaves the
committed text intact. Undo/redo stores up to 128 full document states. New edits
after undo discard redo history. Clipboard integration is host-owned: use
`selected_text`, `cut` and `paste` to exchange strings with a platform clipboard.

## Bounded editing

`TextLimits` checks committed text with independent UTF-8 byte and extended
grapheme limits. Its default is `max_bytes: 1_048_576` and
`max_graphemes: None`. `Some(0)` permits only empty committed text.
`validate(&self, text)` checks a string without changing a document.

```rust
use rust_desktop_ui_text::{TextDocument, TextLimits};

let limits = TextLimits {
    max_graphemes: Some(1),
    ..TextLimits::default()
};
let mut document = TextDocument::new("e");
document.try_insert("\u{301}", limits)?; // still one grapheme: e + accent
assert!(document.try_insert("x", limits).is_err());
assert_eq!(document.text(), "e\u{301}");
# Ok::<(), rust_desktop_ui_text::EditError>(())
```

Use `try_insert(text, limits)`, `try_set_text(text, limits)` and
`try_commit(text, limits)` for checked mutations. They validate the final text,
including the selected replacement range and grapheme merges with neighboring
text. The byte cap is checked before allocating the candidate or undo snapshot.
`try_undo(limits)` and `try_redo(limits)` return `Result<bool, EditError>` and check
the restored text against the supplied limits. Rejection leaves text, selection,
composition and both history stacks unchanged. `EditError::LimitExceeded` reports
the `maximum` and `kind: TextLimit::Bytes` or `TextLimit::Graphemes`.

`try_set_preedit(text, cursor, limits)` checks the final display text against the
byte cap only. IME candidates can exceed the committed grapheme limit while being
composed; they are never truncated. `try_commit` checks both limits and retains
composition on rejection, allowing the caller to update or cancel it explicitly.

Limits are supplied per operation, not stored in `TextDocument`. The existing
constructor and methods such as `insert`, `set_text`, `commit`, `undo` and `redo`
remain available without these checks. Applications using them must enforce their
own size policy. Document limits also do not replace the shaping and renderer
budgets, including the renderer's aggregate text budget for an entire frame.

## Fonts, dependencies and current limits

Fonts are discovered from the operating system; no font files are bundled.
Linux builds require `pkg-config` and the Fontconfig development library (for
example `libfontconfig1-dev` on Debian/Ubuntu). Install appropriate fonts for the
scripts your application uses. `PreparedText::missing_glyphs` counts shaped
`.notdef` glyphs and therefore reports incomplete font coverage, not a universal
guarantee that every font color format can be rasterized. Swash's outline,
COLR outline and bitmap paths are used; unsupported font/color formats can still
produce no bitmap. Spaces and other nonpainting glyphs also produce no bitmap.
Tab and hard-break clusters retain their shaped advance, source byte positions
and caret/selection geometry without painting `.notdef` boxes. They do not count
as missing printable glyphs. Tab spacing currently follows the shaping backend's
advance; configurable tab stops are not exposed.

Runs are limited to 1 MiB of UTF-8, 65,536 prepared glyphs and a physical font size
of 1,024 pixels. Each extended grapheme is limited to 32 Unicode scalars and
128 UTF-8 bytes before shaping or font fallback. Invalid or non-finite inputs return `TextError`. The engine uses
system sans-serif selection with weight, size, alignment and wrapping; a public
font-family/custom-font API, password masking and vertical writing
are not provided. `TextDocument` is a plain UTF-8 string editor, not a large-file
rope. OS IME events, clipboard access, caret blinking and accessibility belong to
the host/control layer. Shaping tests do not replace interactive IME or GPU tests.

Run `cargo run -p rust-desktop-ui-text --example font_probe -- --strict` to inspect
Latin, Cyrillic, combining marks, Arabic, Hebrew, mixed bidi, Devanagari, Thai, CJK
and emoji at scales 1, 1.25, 1.5 and 2. The probe reports actual selected fonts,
checks missing glyphs, nonempty ink for every nonblank grapheme and caret/hit
geometry. Strict mode returns an error if any check fails; without it, failures
are reported as `UNVERIFIED`. Font availability and resulting metrics vary by
machine. Unit tests also cover complex grapheme traversal, fallback/DPI metrics,
bidi selections, clipping diagnostics and layout/cache limits.

The Windows matrix uses locally installed Arial, Nirmala UI, Leelawadee UI,
Yu Gothic UI and Segoe UI Emoji. Emoji ZWJ and skin-tone sequences produce color
glyphs. Regional-indicator flags can remain two letter glyphs with this font;
the pair remains one grapheme for editing and hit testing. This is a font
presentation choice, not a missing-glyph error. Other platform font matrices and
interactive OS IME remain separate checks.

Implementation references: [Parley](https://docs.rs/parley/0.11.1/parley/),
[Swash](https://docs.rs/swash/0.2.10/swash/), and
[Unicode segmentation](https://docs.rs/unicode-segmentation/1.13.3/unicode_segmentation/).
