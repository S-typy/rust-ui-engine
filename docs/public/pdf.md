# PDF documents and viewing

`ui_controls::pdf::PdfDocument` opens PDF bytes, exposes page scenes, extracted
text, diagnostics, bookmarks, text fields and notes, and saves the original
object graph with supported edits. It uses `lopdf` for PDF structure and stream
decoding. Page interpretation and retained presentation are implemented by this
library; rendering uses the normal Scene/GPU pipeline.

The supported profile includes unrotated pages, axis-aligned transforms,
RGB/gray rectangles, compound polygon fills, cubic paths and straight strokes,
rectangular clips, basic text
operators, RGB/gray 8-bit images (raw/Flate/JPEG), soft alpha masks, direct-page
bookmarks, flat writable text widgets and text annotations. Search returns
page/item indices, UTF-8 byte ranges and item bounds. Unicode field edits
regenerate an appearance; adding/removing a note and saving retains unrelated
original objects.

Invisible text mode (`Tr 3`) participates in extraction without adding painted
Scene text. `ActualText` replaces the marked content once; horizontal text
scaling contributes to extraction bounds. Visible scaled text still uses
system fallback metrics and reports that limitation. This supports the
exporter's line-level Unicode layer without painting duplicate glyphs.

Compound fills preserve nonzero/even-odd winding, implicit closure and nested
holes. Cubic `c`, `v` and `y` operators are flattened after transformation with
a 0.125 logical-pixel chord-distance bound, at most 16 subdivision levels and
256 points per current path. Excess complexity returns an error. The path is
independent of the saved graphics state; clipping changes after painting.
Uniform rectangular inset rings use the normal border primitive, allowing
dense worksheet borders without spending the general-path frame budget.
General filled paths still share the renderer's 512-path frame limit, including
the main page and thumbnails composed in that frame.
Normal-blend constant stroke/fill opacity is preserved across color changes,
saved/restored by `q`/`Q`, and applied to images as well as vector ink. Images
honor `Interpolate`. GPU compositing uses the normal linear-light UI pipeline;
colors can differ from readers compositing directly in DeviceRGB.

Form XObjects support an axis-aligned `Matrix`, `BBox` clipping, nested calls
and local resource dictionaries, including repeated names in different forms.
Absent form resources inherit the caller's dictionary. Used resources are
renamed internally before interpretation without changing the original object
graph. Named marked-content properties support Unicode `ActualText`.
Cycles, malformed scopes and excessive expansion fail before returning pages.
Limits are 16 form levels, 4,096 invocations and used resources, 50,000 expanded
operations, and 32 MiB decoded page data including repeated forms and images.
Each individual content stream remains bounded to 4 MiB.

The reader is bounded to 16 MiB input, 20,000 objects, 512 pages, 4 MiB per decoded
content stream, 50,000 expanded page operators and 128 MiB total decoded content.
Page-tree cycles/shared nodes, invalid dimensions, encrypted input, unsupported
transforms and exhausted budgets return errors. The cancellation callback is
polled between bounded operations, not during every underlying parser call.
Post-load object checks and per-stream limits are not process isolation.
Applications accepting hostile documents should isolate parsing in a worker
process with OS resource limits.

Rendering is deliberately limited. Embedded-font metrics are approximated
using system fallback, with a diagnostic. Unsupported painting operators
generate diagnostics. Page rotation and
non-default UserUnit are rejected. A CropBox differing from MediaBox is
diagnosed; the media area is displayed. Color-management, nonrectangular clips,
transparency groups, non-Normal blend modes, graphics-state soft masks,
signatures, encryption, JavaScript and hierarchical
AcroForm editing are not implemented. Original unsupported objects may survive
save without becoming visible or editable. Loading is not a guarantee of
pixel-identical rendering of an arbitrary PDF.

Stroke caps/joins currently use round geometry; other requested styles,
hairlines and nonuniform stroke scaling produce diagnostics. Transparent
strokes above 16 segments and combined transparent fill/stroke return an error
instead of introducing extra alpha blends. Forms invoked while a path remains
unfinished are outside the current profile.

## Viewing and finding text

`PageViewer::pdf` mounts the shared [page toolbar](printing-and-reports.md)
with a query editor and note entry. Bookmark navigation and field commands
are visible only when the document contains the corresponding items.
`PageViewer::set_text_visible` controls the read-only text pane. The control
initially shows it for PDFs. The example starts with it collapsed. Text is
listed in extraction order, with a line break between fragments. The preview
is capped at 1 MiB. Search still uses the entire extracted text.

Use Ctrl+F inside the viewer to select the query. A host can also call
`focus_search` to route a window shortcut. Enter and Shift+Enter in the query
move to the next and previous matches with wraparound. F3 and Shift+F3 work
from other viewer controls. The first backward search starts at the last
match. Escape clears the query. A changed query invalidates the highlights.
The viewer scrolls to the current text fragment. Several matches within a
fragment share a highlight because the document exposes fragment bounds.
The status line distinguishes no results from an inactive search.

`begin_load` and `complete_load` discard outdated load tokens. Unapplied
field or note drafts and active composition in the search or page number
editor block replacement. A successful load clears the previous query.

Wheel down scrolls the viewport down; Shift redirects vertical wheel movement
to horizontal scrolling. Ctrl+wheel up zooms in. Both wheel and toolbar zoom
start from the current fitted scale, with a 1–400% manual range. Zero deltas
and horizontal-only Ctrl+wheel leave the viewport unchanged.
Escape in the field/note editor calls `cancel_field_draft`, restoring its last
applied text even after blur accepted a generic editor draft. An active IME
composition must finish or be cancelled first. The accessible field name is
updated on initial load, field navigation and document replacement.
Adding a nonblank note restores the current field value, or clears the
note entry if the document has no fields. The viewer shows a marker and
the number of notes on the current page. Markers can overlap near the
bottom of a page. Use Save to persist changes to the PDF.

Run `cargo run --locked -p xaml-form -- --pdf`. Open/Save and explicit printer
commands run in the host. The example never opens a file or submits a print
job merely by starting. Earlier Windows DX12/Vulkan checks covered page keys, search,
bookmarks, flat text fields, notes and explicit file dialogs. Saved Unicode
field values and notes were reopened by an independent PDF parser. Windows
Narrator reading was verified for the separate extracted-text and field editors.
Moving the window between 120/144 DPI monitors preserves the current page,
field draft, Unicode selection and editor identity on DX12/Vulkan. Physical
UIA text rectangles remain within the field; Escape, Apply and field navigation
were checked after the move. Native CJK composition remains unverified.
Canvas text hit-selection, link actions, additional form types, a rich PDF
document text provider and other OS reader checks remain outstanding. The
viewer is a Rust-mounted control, not a compiled `<PdfViewer>` element.

The `document_output_codec` example provides explicit-path `sample`, `inspect`
and `edit` operations without opening windows or printing. PDF export is
described in [printing and reports](printing-and-reports.md).
