# Chart data and geometry

`ChartModel` contains a bounded accepted snapshot of numeric series, settings and
an optional selected item. Cartesian views include `Line`, `Scatter`, `Bar`,
`Sparkline`, `StackedBar`, `Area`, `StackedArea`, `Candlestick` and `Ohlc`. Typed `ChartFamily` observations add `Pie`, `Heatmap`, `Treemap`,
`Sunburst` and `Sankey`. Sparkline uses the same line geometry with a compact
presentation. Line, Scatter and Sparkline support independent linear, base-ten
logarithmic and UTC millisecond axes.

`ChartSeries` has a stable `u64` ID, label and points. Each point has a full signed
`i64` ID unique within its series, a finite `x` and optional finite `y`. Point order
is the line traversal order; it is not automatically sorted. NULL breaks a line
and produces no point marker or bar. Repeated x coordinates are allowed; bars
with the same x within a series overlap in input order. A point is identified by
`ChartPointKey { series, point }`, never by its vector position.

`ChartModel::replace` validates the complete candidate before publication. The
selected key survives a reorder or value update and becomes empty if the key is
removed or its y becomes NULL. Failed replacement and unknown/null selection
leave the old model and selection intact. Data replacement does not perform
provider I/O or edit any source row.

## Ranges and geometry

By default both axes use finite linear ranges with positive finite spans. Automatic empty
ranges are 0..1. Constant ranges expand symmetrically by 5% of the larger of 1 and
the absolute value. Automatic bar y includes zero; automatic bar x pads by half
the minimum distinct x interval, rounded outward, so endpoint bars fit fully.
An unrepresentable finite expansion is rejected. Explicit ranges clip the
geometry; they do not rewrite point values. A bar's zero baseline is clipped to
the explicit y range when zero lies outside it.

Range reduction and line clipping use f64, with conversion to f32 only after
normalization to the local plot. A candidate whose normalized coordinate has
absolute magnitude above 1e12 or is nonfinite is rejected as ill-conditioned.
This avoids silently collapsing extreme outliers on a tiny explicit scale.
The plot must have finite coordinates of absolute magnitude at most 1e6 and
width/height in 1..1e6 logical units. Tight layout is a presenter concern; invalid
geometry is never published as a successful model operation.

`geometry(plot)` produces `ChartMark`, `ChartLine` and `ChartBar` arrays plus
axis ticks spaced in the selected coordinate domain. NULL discontinuities are preserved when clipping.
Grouped bars have distinct positions by series order; their point markers use
the actual bar center. The same returned geometry drives drawing and hit tests.
`hit_test` first chooses the last drawn containing bar, then the nearest marker
within a finite nonnegative radius. Equal marker distances use series/input
order. Plot endpoints are inclusive for hit testing. Out-of-plot input returns
no point. Stored observations retain their original coordinates and keys.
Line and area geometry connects adjacent retained coordinates with straight segments.

## Indexed scatter

Use `ChartModel::from_scatter(series, settings)` with `ChartView::Scatter` for one
unordered XY cloud of up to 10,000,000 observations. The point ID is unique
within the series. Coincident coordinates are allowed. A NULL Y retains its
identity and contributes to the X extent only. Both axes accept Linear, Log10
and UtcMilliseconds. `replace_scatter` builds and validates the next index before
installing it. A selected key survives when its new Y exists.

The immutable spatial index orders positions by interleaved X/Y bits. It keeps
the original series in input order. Each subtree carries exact bounds and a
count. Queries skip disjoint subtrees and aggregate a subtree only when the
whole rectangle belongs to one visible bin. Ambiguous leaves use the original
coordinates. A cluster sharing one spatial code is subdivided by its coordinates
unless the observations coincide. Construction is synchronous. Build a model
before installing it on the view for large snapshots. Panning, zooming and
selection share the index. A change to the data or scale kind rebuilds it.

`ChartGeometry::scatter_count()` returns the number of visible non-null
observations for an indexed cloud, including duplicates. Other sources return
`None`. Both ends of the viewport are inclusive.

- Through 4096 visible observations, `points` contains exact marks in input
  order and `density` is empty.
- Above 4096, `points` is empty. Each `ChartDensityCell` in `density` has clipped
  screen bounds and an exact count. Their sum equals the visible count. The
  grid uses projected axis coordinates, viewport and pixel scale. A translated
  view can contain partial edge bins. The bound is `MAX_CHART_DENSITY_CELLS`
  (161 × 97) across the entire plot.
- `mark(key)` and `hit_test` resolve original observations at either level.
  Distance is measured in rounded screen coordinates. For a tie, the first
  observation in input order wins. An empty location inside a populated bin
  can still miss a small search radius. Selecting a key leaves the cached
  geometry intact.

## Indexed line sources

Use `ChartModel::from_data_series` for `Line` or `Sparkline`. Source construction
validates up to 10,000,000 samples across 16 series. Choose one representation.

- `ChartDataSeries::uniform(id, label, first_id, start, step, values)` stores a
  single array of finite Y values. X is `start + step * i` with a finite positive
  step. Keys are `first_id + i`. Arithmetic overflow rejects the source.
- `ChartDataSeries::new(series)` accepts XY observations in nondecreasing X
  order. Equal X preserves input order. Missing Y splits the path. More than
  512 nonempty continuous runs across all series returns `ChartError::Capacity`.
  Unsorted X returns `InvalidTopology`. Use the original bounded constructor
  for a line that doubles back.

Cloning a model shares its observations. `sample(key)` returns a point by value.
The compatibility accessors `series()` and `point(key)` materialize and retain
the full XY representation of a uniform signal or ring snapshot on first use. Avoid those accessors
on the rendering and selection paths. `replace_data_series` validates the candidate
and carries over a selected key only while it has a Y value. Navigation checks the
extrema against the new monotone projections before changing either axis.

Binary searches locate the visible X interval. The adjacent observation on each
side participates in clipping, including when a segment crosses the entire view.
For static sources an index over blocks of 64 samples supplies extrema for dense intervals.
Each series gets the lesser of the physical plot width rounded up and
`floor(2048 / series_count)` columns, with a minimum of one. Up to four observations
per column on average, the series retains every visible observation. Above that
threshold, each run is bucketed by projected X. Buckets of up to four stay intact.
A boundary estimate uses the projected endpoints of the visible run. The
renderer checks the adjacent samples and searches the remaining interval
when the estimate misses, including on irregular or repeated X values.
Larger buckets retain the first, earliest minimum, earliest maximum and last
observations in input order without repeated indices. The path never bridges
a missing value. Multiple runs in a column can each contribute vertices.

`shared_geometry(plot)` returns a shared snapshot for the last plot of this view.
Changing the source, view or pixel scale invalidates reuse. Selection and marker
visibility leave it intact. `geometry(plot)` returns a separate copy. Obtain
`ChartGeometry` from the model because it retains a private source for picking.
Its `points` are the retained anchors. `mark(key)`, hit testing and keyboard traversal
use the original visible observations. Picking checks all candidates within the
horizontal radius, so coincident X values can still be expensive. Page snapshots
use page units at scale one, independently of monitor scale.

### Streaming line sources

`ChartStream::new(series_id, label, capacity)` creates a bounded FIFO for
one XY series. Capacity is 1 through 10,000,000 samples. Initialize the
model from `stream.snapshot()`. Clones of the stream share a publisher.
Producers serialize through a mutex. Publish batches with strictly increasing
point IDs and nondecreasing X, including across batch boundaries. Finite
coordinates and the 512-run limit apply to the retained history. Missing Y
breaks a run. A batch longer than capacity fails. An empty batch does nothing.

A successful nonempty `append` advances the revision once. `ChartAppend`
reports the revision, retained and evicted counts and a `request_frame` flag.
Wake the host only when this flag is true. A single UI consumer atomically
acknowledges the wake with `take_pending()` and distributes clones of the
newest snapshot. A producer racing with acknowledgement either contributes
to that snapshot or requests the next wake. `snapshot()` leaves the wake
pending. Holding older snapshots or geometries keeps their storage alive.

The ring uses a 32-way tree of 256-sample leaves with extrema cached for
subgroups of 32 samples. An append updates affected leaves,
ancestor extrema and the retained run list. Queries merge both sides of the
wrap in chronological order. Point IDs survive eviction of earlier samples.
Use `stream_capacity()` and `stream_revision()` on the snapshot for diagnostics.

`ChartModel::update_stream` and `Controls::update_chart_stream` preserve
the view and drop a selection when its key expires. Reapplying the same
revision returns `Ok(false)`. A stale revision or a different stream, even
with the same numeric series ID, fails. An incompatible axis projection
leaves the view unchanged. The publisher still holds its accepted data.
Handle the error before retrying or applying a newer snapshot.

Automatic X spans the retained history by default. `follow_latest(count)`
chooses the last 1 through capacity samples, including gaps. An explicit X
range suspends following while the ring advances. The viewport can become
empty. Resetting X to automatic resumes the chosen window. Automatic Y
continues to use the entire retained history. An explicit Y remains fixed.

### Logarithmic axes

Set `ChartSettings.x_scale` and/or `y_scale` to `ChartScale::Log10` for Line,
Scatter or Sparkline. Both default to `Linear`. Bar, StackedBar, Area,
StackedArea and non-Cartesian families reject logarithmic settings: their zero
baselines or categorical regions do not define a positive logarithmic domain.

Every X and non-NULL Y on a logarithmic axis must be finite and strictly positive,
including observations outside an explicit viewport. NULL still breaks a line.
Public ranges, values and selected keys remain raw; only geometry uses log10.
Empty automatic log ranges are 1..10. A singleton gets half a decade of padding
on each side, bounded by the smallest positive f64 and f64::MAX. Multiple
observations retain exact raw extrema. Ranges with indistinguishable transformed
bounds or overflowing inverse transforms are rejected atomically.

`x_ticks()` and `y_ticks()` return raw values: up to five major powers of ten
where possible, otherwise up to five values spaced in logarithmic coordinates.
For six to nine consecutive decades, intermediate powers are thinned while
retaining endpoint decades to keep labels apart at the minimum full chart size.
Duplicate rounded ticks are removed. `ChartRange::ticks()` remains a linear
range utility. Drawing, hit testing, grid lines and exported pages share the
same coordinate transform. Axis captions append `log10`; source titles are unchanged.

### Accumulation and filled areas

`StackedBar` aligns equal numeric X values across series; their input order sets
stack order. Positive and negative observations accumulate independently from
zero. NULL or absent categories add no span. Duplicate X in one series is an
error, including +0/-0. The automatic Y range includes cumulative endpoints.
Finite overflow and a nonzero addition rounded entirely away are rejected before
publication. The original Y remains unchanged; `describe` adds the cumulative
interval. Explicit ranges clip each interval, including spans entirely above or
below zero. Bars share category width, and the containing visible span is selected.

`Area` requires strictly increasing X in each series, including NULL positions.
It fills each adjacent non-NULL pair to zero and keeps the line and point markers.
Zero crossings split the fill into two simple polygons. Explicit ranges clip the
polygons before conversion to f32; visible fill can remain when both observations
are offscreen. Independent series overlap in series order. Fills are painted
first, then lines and markers. NULL breaks both the line and the area.

`StackedArea` uses identical, strictly increasing X coordinates in every series,
including NULL positions. Positive and negative values accumulate separately in
series order. Its automatic Y range includes known cumulative endpoints. Missing
values break their band and every band above it; lower bands remain available.
An upper observation whose baseline is unknown keeps its raw value and key,
but has no cumulative marker or interval. Its description explicitly reports
that accumulation is unavailable. Unknown baselines are never replaced by zero.

Between observations, signed sums follow the interpolated source values.
Every zero crossing in a lower series splits the upper geometry, so a changing
baseline has the correct bend. A band changing sign switches between the
negative and positive envelopes without connecting the empty space between them.
Subdivision vertices create no new point identities. The same contour hit test,
original-endpoint selection, keyboard navigation and view transforms apply.
There is a budget of 8192 strips before viewport clipping, in addition to the
series/point limits. Exceeding it returns `Capacity` before model replacement;
it does not increase the renderer's per-frame path limit.

`ChartGeometry.areas` exposes the same clipped contours used for painting and
hit testing. Marker proximity takes precedence; a click inside a fill chooses
the nearer original endpoint by X (ties choose the first). That endpoint can lie
outside the viewport. A selected offscreen endpoint still has a semantic value,
but no marker is fabricated at the clip boundary. Keyboard navigation continues
to use visible observation markers. Fill contours are grouped into bounded paths
without changing their geometry or the shared renderer's path limits.

## View transforms

`set_view_ranges(x, y)` sets each explicit range or uses `None` to restore the
range derived from the observations. `zoom_at(factor, anchor)` scales both spans:
values above one zoom in, and the normalized anchor `(0, 0)` is the lower-left,
`(1, 1)` the upper-right axis-space corner. `pan(x, y)` shifts each range by that
fraction of its current domain span; positive offsets move toward larger coordinates.
On logarithmic axes these operations work in log10 space before converting the
result back to raw bounds. A zero offset leaves that axis's raw bounds exact.

Transforms validate a complete candidate before publication. Factors must be
finite and positive, anchors finite and within `[0, 1]`, and offsets finite.
Collapsed, overflowing or ill-conditioned ranges are rejected by the common
range/geometry validation. Finite very wide ranges are allowed. An unchanged
candidate returns `false`; a unit zoom or zero pan does not pin automatic axes.
Source observations and selected keys remain unchanged, including selections
outside the new view. Non-Cartesian families return `InvalidView`.

## Snapshot adapter and limits

`ChartSeries::from_table` reads an existing `DataTable` using explicit x/y field
names. It accepts Integer and Real fields and preserves row keys unchanged.
NULL is allowed only for y. Integer values outside ±2^53 are refused rather than
rounded; Decimal, dates, time, text and binary fields need an application-owned
explicit conversion. The helper does not parse display text or issue a query.

- `ChartModel::new` and `replace` accept up to 16 series and 4096 points in total.
- Unique series IDs and point IDs within each series.
- Series labels and axis titles at most 256 UTF-8 bytes, without control characters.
- At most five ticks per axis; duplicate floating-point ticks are removed.
- Invalid input produces a small typed `ChartError` without copying large payloads.

The drawing presenter must preflight final composed labels through the text
engine before replacing its retained control. Model validation does not claim
font availability or successful native rendering. Data/geometry unit results,
retained input checks and native visual acceptance are separate evidence.

## Partitions, cells, hierarchies and flows

Use `ChartModel::from_family(data, settings)` and `replace_family` for these
views. X/Y titles, non-default axis scale settings and explicit Cartesian ranges are rejected. `series()` is
empty and `point()` returns `None`; observations remain available through
`family()`. The legacy `x_range()` and `y_range()` unit intervals describe no
data axis for these views. Their geometry contains no numeric axis ticks.

| Family | Observations and limits |
| --- | --- |
| Pie | Up to 16 `ChartSlice` values with stable signed IDs, labels and finite nonnegative weights. Zero slices have no region. |
| Heatmap | Up to 64 named rows and 64 named columns, with up to 4096 uniquely positioned `HeatmapCell` observations. Negative values are valid; `None` produces an empty cell. |
| Treemap / Sunburst | Up to 128 `ChartHierarchyNode` values, eight levels, 16 roots and 16 children per branch. Leaves supply nonnegative weights; branches use `None` and sum their children. Missing parents and cycles are errors. |
| Sankey | Up to 64 `ChartFlowNode` and 128 positive `ChartFlowLink` values, arranged in an acyclic graph of at most eight ranks. Missing endpoints, self links and cycles are errors. |

All labels are single-line and at most 256 UTF-8 bytes. Sums must remain finite.
Every candidate is validated before replacement. Selection survives reordered or
changed data within the same family while its key remains selectable; switching
data families clears it. Treemap and Sunburst share hierarchy identities.
`ChartPointKey.series` is namespace 0 for these items and namespace 1 for Sankey
links. `describe(key)` returns a slice value and percentage, row/column/value,
hierarchy path and sum, or flow endpoints/weight and node incoming/outgoing totals.

Treemap uses recursive proportional rectangles, splitting along the longer
dimension. Branch headers and insets reserve visible space; leaf areas therefore
represent proportions within their parent's content area. Sunburst uses weighted
angular spans and equal radial depth bands. Flow ranks follow the longest path
from a source; stable input order controls vertical order. Node height is the
larger of incoming and outgoing weight, so an imbalance leaves unused capacity.
Cycles, automated crossing minimization and interactive node positioning are not
part of this flow layout. Unconnected zero-weight nodes have no region.

`ChartGeometry.regions` contains the exact rectangles or bounded polygons used by
painting and hit testing. Curves are sampled into at most 256 edges per polygon.
The last painted containing region wins; outside a region, marker proximity does
not select empty space. `points` contains keyboard anchors, not fabricated X/Y
observations. Subpixel regions may collapse at the final f32 conversion; zero and
missing partitions are omitted. The shared renderer's per-frame path budget also
applies when composing multiple diagrams.

## Candlestick and OHLC

`ChartModel::from_candles` accepts a single `ChartCandleSeries` and settings with
`ChartView::Candlestick` or `ChartView::Ohlc`, UTC milliseconds on X and linear or
logarithmic prices on Y. Supply up to `MAX_CHART_SAMPLES` observations in strictly
increasing timestamp order. All four prices must be finite. Low and high must
enclose both open and close. Logarithmic prices require positive lows throughout
the series. Volume is an unsigned 64-bit quantity and can be zero.

The series owns immutable samples. Construction validates them and builds a
hierarchy of summaries synchronously. Clones share both. `aggregate(start..end)`
returns the first open, highest high, lowest low, last close, total volume as
`u128`, count and first/last timestamps. It combines complete blocks in order and
reads at most two partial blocks of 32 records. Empty and invalid ranges return
`None`. Use `replace_candles` to change data or switch views atomically.

The automatic time range adds half of each edge interval where the calendar
permits. The price range follows the visible highs and lows during horizontal
zoom and pan. If the time window is empty the full price range provides the axis.
An explicit Y range enables two-axis navigation. Volume has a separate zero-based
scale with the largest visible bucket as its maximum.

`ChartGeometry::candle_plot()` exposes the panels, interval in milliseconds,
visible count and clipped glyphs used for rendering and hit testing. The interval
targets eight layout units per glyph and limits output to `MAX_CHART_COLUMNS`.
Fixed intervals align to integer multiples of the step from the Unix epoch,
including before 1970. Each bucket includes its left boundary and excludes its
right boundary. Both ends of the viewport are inclusive. Only visible samples
contribute to partially visible buckets. Empty intervals stay blank. No exchange
session calendar or interpolation is applied.

Each glyph is centered between its first and last sample times. The pointer
selects the nearest original timestamp inside the hit glyph, preferring the
earlier observation on ties. The time is the point ID. Selection survives a
replacement with the same series ID and timestamp. `candle(key)` returns the
original OHLC and volume. `sample(key)` and `mark(key)` use the original close.
`series()` and `point(key)` materialize an XY snapshot of all closes on demand.
For large histories use `candle_series().unwrap().get(index)` or `candle(key)`.

## Technical indicators

`ChartModel::set_indicators(Some(ChartIndicators::default()))` enables five
close-based calculations on a Candlestick or OHLC model. New models start with
indicators off. A field set to `None` skips that calculation and its visual
elements. Pass `None` to the setter to disable all studies. An empty set, a
period outside 1 through `MAX_CHART_SAMPLES`, a nonpositive or nonfinite band
multiplier, and a fast period at least as long as the slow period are invalid.
Failed configuration leaves the previous model intact.

| Field | Default | Value at observation t |
| --- | --- | --- |
| `sma` | 20 | Arithmetic mean of the last n closes |
| `ema` | 20 | Mean of the first n closes, then exponential smoothing with weight 2 / (n + 1) |
| `bollinger` | (20, 2.0) | Mean and mean ± multiplier times the population standard deviation of n closes |
| `rsi` | 14 | Average gains and losses over n changes followed by Wilder smoothing with weight 1 / n, scaled to 0–100 |
| `macd` | (12, 26, 9) | Fast EMA minus slow EMA, its signal EMA and their difference as a histogram |

Each output remains absent during warm-up. RSI requires n + 1 closes.
Equal average gain and loss produce 50. Gains alone produce 100 and losses
alone produce 0. MACD starts with the first available slow EMA. Its signal and
histogram require an additional signal period minus one observations.

`indicators_at(key)` uses the series ID and original UTC timestamp. The
calculation includes history before the visible range. Missing time intervals
add no synthetic inputs. `ChartCandleGlyph::indicators` reports the last raw
close in its bucket, including the actual timestamp. Zoom changes bucket
membership. It preserves the calculation at a given raw key.

The price panel fits visible overlays unless its Y range is fixed. Log price
plots omit nonpositive overlay values. `ChartCandlePlot::rsi` uses 0–100.
`macd` uses a symmetric range around zero based on displayed values. Both
panels share the candle X axis, selection, zoom, pan and cursor.
`ChartCursor::oscillator` identifies the axis and its value in Crosshair mode.
`ChartCursor::indicators` carries the bucket readout in Rollover mode.

Enabling or changing the configuration builds a synchronous index over all
closes. Every 128 sealed observations a checkpoint stores the smoothing state
and price overlay bounds. Corrections replay the open suffix. Appends extend
the index across newly sealed blocks. Automatic price fitting visits visible
block summaries and their partial edges. One raw lookup replays at most 128
closes after locating the key. Switching candle styles on the same snapshot
shares the index. Replacing the history rebuilds it with the current settings.

## Indicator colors and panel layout

`ChartModel::set_indicator_colors` accepts a `ChartIndicatorColors` value.
Its optional sRGB overrides cover SMA, EMA, all three Bollinger lines, RSI,
MACD and the signal line. A missing override follows the current theme.
`resolved(theme)` returns the six effective colors in that order. High
contrast uses the theme foreground. The histogram retains its positive and
negative colors. Color edits reuse both the calculation index and geometry.

`ChartPanelLayout::new([price, volume, rsi, macd])` takes four finite shares
summing to one within 0.00001. Their respective minimums are 0.20, 0.08,
0.10 and 0.10. The defaults are 0.47, 0.11, 0.20 and 0.22. After reserving
space for dividers the plot distributes the remaining height proportionally
among visible panels. Hidden panels retain their shares.

```rust
use rust_desktop_ui_controls::{ChartIndicatorColors, ChartPanelLayout, Srgba8};

model.set_panel_layout(ChartPanelLayout::new([0.40, 0.15, 0.20, 0.25])?)?;
model.set_indicator_colors(ChartIndicatorColors {
    ema: Some(Srgba8::rgb(204, 76, 22)),
    ..Default::default()
})?;
```

`ChartCandlePlot::dividers` exposes the hit rectangles in top-to-bottom order.
Call `layout_after(dy)` on the pressed divider with total displacement in
logical pixels. This adjusts only its two neighbors. A primary drag previews
the layout and releasing commits it. Escape, focus or capture loss restores
the original shares. Selection, timestamps and arriving data are independent
of these edits. Ctrl + drag still pans the chart. The interactive handles are
omitted in print, which retains the panel proportions and line colors.

## Live candles

Create a `ChartCandleStream` from validated history. Use its `snapshot()` as the
initial series in `ChartModel::from_candles`. Each `publish(&[ChartCandle])`
applies an ordered batch atomically. An equal time replaces the complete last
record including volume. A newer time appends a record and seals its predecessor.
An older timestamp, malformed record or growth beyond `MAX_CHART_SAMPLES`
rejects the whole batch. At capacity the last record can still be corrected.
There is no automatic eviction.

Clones of the publisher share one pending notification. Schedule a UI frame
when `ChartAppend::request_frame` is true. On that frame call `take_pending()`
once and pass clones of the result to all observers. `snapshot()` does not
acknowledge the notification. `ChartModel::update_candle_stream` and
`Controls::update_chart_candles` accept newer snapshots of the same stream,
ignore a repeated revision and reject older or unrelated snapshots. Selection
and manual ranges survive. Automatic price limits follow the visible data.
A log price axis still requires strictly positive prices.

Snapshots share the initial history and completed pages. A correction updates
the last block and its ancestors. `get`, `len` and `aggregate` read this index
directly. `bars()` materializes a contiguous array on first access to each
updated snapshot. Keep this compatibility operation outside the frame loop.

## Cursor readout

Set `ChartCursorSettings` on a mounted Cartesian chart with
`Controls::set_chart_cursor`. The default mode is `Off`.
`Crosshair` inverts the current scales under the pointer. The volume panel
has its own readout. `Rollover` uses the nearest available X and reports one
visible observation per series at that X. Indexed lines inspect neighboring
source timestamps, including points omitted by screen reduction. Missing
values are never interpolated. Indexed scatter uses a two-dimensional hit
within ten layout units. Financial plots report the complete displayed bucket
with its time span, count, OHLC and total volume.

`Controls::chart_cursor` resolves against the current frame even when the
pointer is stationary. Charts in the same `Controls` with the same nonempty
`group` project the source X through their own axes when in range. Use the
same units across the group. Numeric and UTC axes stay separate. Linked views
draw only the vertical guide. Set `tooltip` to false to hide the floating
panel on the source. Hover leaves focus, selection and print output unchanged.
Pointer exit, capture loss and window deactivation clear the readout.

## UTC calendar axes

`ChartScale::UtcMilliseconds` maps Unix milliseconds linearly on either axis of
Line, Scatter or Sparkline. Observations are whole milliseconds in Gregorian
years 0001 through 9999; their `f64` integers are exact in this range. NULL Y
continues to break a line. Bar, Area, stacked and non-Cartesian views reject
this scale. It can be combined with Linear or Log10 on the other axis.

Viewport bounds may be fractional milliseconds, but the span must be at least
one millisecond and remain inside the supported calendar. Invalid zoom/pan or
live data replacement leaves the old model and selection intact. One value gets
an automatic range of up to one second on either side, clipped at the calendar
bounds. An empty axis uses the first UTC day of 1970.

At most five visible ticks are aligned to fixed millisecond/second/minute/hour/
day intervals, then Gregorian month or year intervals for wider ranges. Calendar
intervals use real month lengths and leap years. Very narrow ranges can contain
only one tick. `x_ticks`/`y_ticks` retain numeric coordinates;
`x_tick_label`/`y_tick_label` provide compact date or clock labels. Precision follows the actual tick interval
so half-second and half-day ticks remain distinct. Axis titles
supply UTC and the visible dates. `ChartScale::format_value`, selected-point
summaries and accessible range descriptions use a full UTC timestamp through
milliseconds. Fractional viewport boundaries are displayed at their containing
millisecond; the numeric range itself is unchanged.

The timezone is explicit UTC. Local-zone conversion, daylight-saving rules,
non-Gregorian calendars, leap seconds and sub-millisecond observations are not
part of this scale. Applications convert date/time fields explicitly before
creating observations; the numeric table adapter does not infer a timezone.
`ScheduleInstant::from_utc` and `utc` provide bounded whole-second conversion
with the existing `DateValue` and `TimeValue` types.
