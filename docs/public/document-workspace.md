# Document workspace

`document_workspace::DocumentWorkspace` coordinates document identity, dirty
revisions, activation and close decisions over the existing `DockLayout`. The
application owns each document's controls, data and storage operations. Docking
owns placement and native window transfer; the document service does not recreate
or serialize document content.

## Identity and opening

`DocumentId` is the existing stable `DockPaneId`. Construct the service from a
validated layout. `register` adds a new clean, closed identity through
`DockLayout::register_closed_pane`; duplicate identities, invalid metadata and the
64-pane catalog limit reject the whole operation. The application constructs the
content first and publishes its arena only after registration succeeds. `open`
restores a closed identity at a supplied `DockPlacement`, or activates it when
already open. `activate` updates the docking selection and service active key.

`mark_changed` advances a checked contents revision and invalidates pending close
consent. `mark_saved` acknowledges only the exact revision actually written. There
is no implicit file write, autosave, dirty-state inference or content disposal.
Hosts should call `mark_changed` for all application changes, including editor
drafts when they form part of the document. A refused transition does not reset
an editor session.

## Coordinated close

`begin_close` accepts one document, a docking group, a native window or all open
documents. Nonclosable members reject the batch before prompting. Clean members
need no prompt. A dirty member yields an immutable `DocumentRequest` of kind
`Decide`. The application presents its own prompt and calls `decide` with `Save`,
`Discard` or `Cancel`. Save yields another request of kind `Save`; after real I/O,
the application calls `complete_save` with success or a bounded error string.

Requests carry private workspace, batch and sequence identities plus the exact
contents revision. Wrong-stage, foreign, duplicate, stale and changed-layout
responses are rejected without changing the current batch or placement.
`cancel_close` explicitly abandons a pending batch, including after an external
layout change. Revisions and request counters fail before integer overflow.

No document closes until every member has consented and every requested save has
succeeded. The final close operations run against a candidate `DockLayout` and
publish together. Cancellation or save failure leaves the entire batch open.
Successful earlier saves remain real saves if a later prompt is cancelled: the
service does not claim to undo external I/O. `Discard` permits closing; it does
not destroy the application's retained contents. `Closed` returns both the closed
identities and those explicitly discarded, allowing the host to decide whether
to retain, dispose or reload their data.

## Presentations and MDI

`DocumentPresentation` selects `Tabbed`, `Mdi` or `Windowed` at the application
integration boundary. A host stages candidate placement, validates current IME
and pointer capture, and only then publishes the presentation. The service's
`set_presentation` records that successful transition; it does not create windows.
Windowed mode uses the existing owned native windows and their 16-window limit.

`DockMdiLayout` provides client-area child frames for open pane identities. It
retains each frame's logical rectangle across close/reopen and viewport changes,
maintains stacking order, supports minimize, maximize, restore, cascade and tile, and
checks revision overflow. Rectangles remain within a bounded 32768-unit logical
coordinate domain. Tiling rejects a viewport that cannot satisfy every document's
minimum content size; ordinary viewport shrink clips displayed rectangles without
destroying their remembered sizes. A replacement pane catalog with the same keys
but incompatible minimum sizes is rejected before layout or gesture mutation;
update valid stored bounds explicitly before accepting larger minima.

Use `minimize` to hide a frame while keeping its rectangle and open identity.
`active` returns the front visible document or `None` if all are minimized.
`activate` restores a minimized frame. Switching documents while maximized keeps
the workspace maximized. `synchronize` removes minimized state for panes that
leave the workspace. Both arrangements skip minimized panes. In a cascade,
headers are spaced one caption height plus four logical units apart when space
permits. `tile_with_gap` distributes the width across each row independently,
including a partial last row. It rejects invalid gaps and insufficient space
without changing the previous layout. `tile` uses zero gap.

`DockMdiView` supplies retained title, close, maximize and float controls. Dragging
a title or the lower-right resize handle previews the new rectangle; pointer-up
publishes it. Escape, capture loss, native blur or stale layout revision cancels
the gesture. Stable title widget IDs survive reordering. Required chrome parent
relationships are checked before updates. A host composes document scenes using
`DockMdiGeometry::visible_content`, which subtracts front frames, and routes input
using frontmost frame geometry. A foreground header therefore blocks the content
of a child behind it. Actual content arenas remain application-owned.

Call `set_document_strip_visible(true)` to add a minimize button and a bottom
strip of document tabs in catalog order. Use `workspace_bounds` to measure the
remaining client area before arranging frames. The strip reserves 38 logical
units when the available height is at least 80. At smaller heights the host
can still activate hidden documents by ID. Narrow layouts show a subset of tabs
and a next-document button. `document_tab` and `minimize_widget` expose retained
widget IDs after an update. Hidden widgets may have no visible bounds.
When `paints_frame_surface` is true, compose the content over the frame fill
without painting a second opaque background across the border.

## Example and validation

Run `xaml-form --documents`. The compiled `DocumentWindow.xaml` uses the existing
Ribbon and DockWorkspace syntax. The example keeps three `Form` instances across
all three presentations, exposes explicit save/close/reopen commands, and uses
native Yes/No/Cancel dialogs. The selected presentation stays highlighted.
A bullet marks unsaved changes in the displayed title. The original pane
title remains unchanged. Editors keep drafts on blur. The example saves in
memory and simulates delayed completion during close. Use the test command to
simulate a failed save. Closing the application discards the in-memory store.

Choose **MDI** to see a cascade in the measured area below the ribbon.
The tile command tries an eight-unit gap first and retries without gaps if
space is tight. Click a strip tab to bring that document forward. A dash
marks a minimized document. Ctrl+Tab and Ctrl+Shift+Tab cycle through open
documents in the current window in catalog order, including minimized
documents and tabs hidden by other documents. The shortcuts wait for the end
of composition or dragging and are unavailable during a pending close.

Run the headless rendering check with
`cargo test -p xaml-form --bin xaml-form render_mdi_visual_states -- --ignored`.
It renders light and dark scenes at 100%, 125%, 150%, 175% and 200%.
Set `UI_VISUAL_FRAME_DIR` to save the PNGs in its `mdi` subdirectory.

Model and host regressions cover foreign/stale close requests, revision and
identity exhaustion, all-or-none batch close, cancellation after earlier saves,
save failure, dynamic registration, native-window close routing, retained widget
identity/draft/selection, IME refusal, MDI clipping/resize/order and drag cancellation.
Native Windows input, rendering and screen-reader evidence is recorded separately;
model tests alone do not establish those results. Linux/macOS runtime, physical
mixed-DPI monitor transfer and persistence of MDI rectangles are not claimed here.

## Repeated native-window transitions

The Windows Vulkan renderer prefers `Mailbox` presentation when advertised by
the surface. Repeated concurrent surfaces on the checked NVIDIA driver previously
increased the process handle count with the default presentation mode; device
sharing and waiting for retired GPU work did not remove that increase.

The revised policy was checked on Windows with an RTX 3090 (driver 32.0.16.1692):
30 `Tabbed` / `Mdi` / `Windowed` cycles for each combination of Vulkan/DX12 and
Light/Dark. Document identities, drafts and accepted values survived; floating
HWNDs were destroyed. After warmup, Vulkan handles went from 581 to 570, DX12
from 633 to 624; neither retained the previous per-cycle growth. Controlled
single/multiple-window GPU recreation also preserved retained text and images.

These bounded checks cover this adapter and driver. Surfaces without `Mailbox`
use their first advertised presentation mode; that fallback and other drivers
require their own resource measurements. These results do not claim universal
absence of resource leaks.
