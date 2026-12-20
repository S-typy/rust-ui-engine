# Wizard and StepProgress

`Controls::wizard` mounts a bounded workflow as retained pages with Next, Back,
Finish and Cancel actions. An application supplies `WizardModel`, whose stable
step IDs form a directed acyclic graph. Every step is reachable from the start;
only final steps have no outgoing targets. Back follows the accepted route,
including the actual branch taken.

Actions create `WizardRequest` values. Drain requests, validate application data
outside UI/model borrows, then call `complete_wizard` with `Step`, `Reject`,
`Finish` or `Cancel`. The completion must match the immutable request intent and
declared targets. A Back request cannot finish the workflow. Invalid completions
leave the current page and pending request intact; stale completions return
`WizardCompletion::Stale`. Finish and Cancel emit distinct, exactly-once results.

Requests carry owner identity, generation and application context version.
`set_wizard_context_version` invalidates old work when external validation data
changes. A new context version or an accepted retry request clears both the
previous validation message and its error marker. Edits, input in the active
page, window blur, disabling the owner and
removal also cancel pending work. Cancel may replace another pending request;
Next, Back and Finish do not overlap. Active IME composition blocks transitions,
including an editor in an owned flyout. Escape first cancels composition.

Pages are mounted once. Successful transitions preserve editor IDs, drafts,
selection and undo history; footer actions do not implicitly accept an ordinary
editor. Applications decide when their business data is committed. Validation
failure keeps the current page and its input. `reset_wizard` explicitly returns
to the start and clears the workflow result, while preserving page data. Public
tab-selection APIs cannot bypass the workflow guard.

`StepProgress` is a separate read-only indicator with Upcoming, Current,
Completed, Error and Skipped states. `set_step_progress_value` updates standalone
indicators atomically and preserves item IDs by key. It cannot change an indicator
owned by a Wizard. The current item is revealed in a horizontal viewport; items
do not expose activation actions. Current step, ordinal, state and validation
message are available through accessibility semantics.

The indicator gives each step an equal share of the available width. When the
steps would be narrower than 188 logical pixels each, the viewport shows as
many whole steps as fit, with at least one visible. A new current step, a
change in key order or a resize reveals the current step. Manual scrolling
remains possible between these updates. At heights below 64 logical pixels
only the markers are drawn. A long caption uses an ellipsis and keeps its
full accessible name.

A ring marks the current step. A check, dash and cross identify completed,
skipped and rejected steps. In a wizard, a step outside the accepted history
is skipped once it becomes unreachable from the active page. A shared
destination stays upcoming while it is still reachable. Back recomputes
these states. The ordinal follows declaration order, including skipped
steps. A cancelled wizard keeps the last page selected.

The primary action switches from Next to Finish on a final page. The status
area shows up to three lines of feedback with the complete message available
to accessibility clients and through `wizard_status`. Read-only mode blocks
navigation. Each page still owns the editability of its fields.

Keyboard: Alt+Right requests Next, Alt+Left requests Back, Ctrl+Enter requests
Finish, and Escape requests Cancel when available. Ordinary Tab navigation
remains available within the current retained page and action bar.
The action bar wraps at narrow widths, and resizing the progress viewport
reveals its current step without replacing the retained indicators.

Compiled XAML supports `Wizard` with `StartStep`, `ShowProgress`, `AllowCancel`
and `IsReadOnly`, and `WizardStep` with `Id`, `Header`, comma-separated `Next`,
`IsFinal` and exactly one content element. Named content and its bindings remain
scoped to the mounted form. Current-step selection is controlled by application
requests, not a writable selection binding. Standalone `StepProgress` uses
`CurrentStep` and `Step` metadata with `Id`, `Header` and `State`.

Bounds: 64 steps, 32 KiB workflow metadata, 128 queued events, 128-byte IDs,
128-grapheme/512-byte titles and 512-grapheme/2048-byte validation messages.
Generated captions pass the same shaping limits as other controls before
publication. Cyclic workflows, automatic persistence and application-specific
validation or I/O are outside this contract.

The `xaml-form --wizard` example contains local and remote branches, delayed
validation, explicit reset, read-only mode and a cancelled late response.
The remote branch expects `server:` followed by a nonblank name. Review
shows only the chosen folder or endpoint. The collapsible log lists the
transition, rejection and completion counts.
No network connection or filesystem change is made by the example. Its request
deadline participates in the application's wake and redraw schedule, so a guard
completion does not require another mouse or keyboard event.
