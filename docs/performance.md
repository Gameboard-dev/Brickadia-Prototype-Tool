# Performance

The editor refits a form every time a dot moves, so a fit has to take a few
milliseconds for dragging to feel direct. A fit that takes half a second
turns a drag into a slideshow. The method, and the terms used here (cell,
sample, corner mask, distance function), are explained in
[algorithm.md](algorithm.md).

## Measurements

These times are for a release build running on one thread on Windows. They
are for the closest fit, at brick size 1.
`cargo run --release -p brickloft-core --example timing`, which runs
[core/examples/timing.rs](../core/examples/timing.rs), builds the same
forms. It now uses every core, so on a desktop its times are lower than
these wherever a build shares its work out (see [Threads](#threads)).

| Form | Time | Bricks | Discrepancy |
|---|---|---|---|
| Round arch, span 32, 3 thick, 4 deep | 3 ms | 32 | 5.2% |
| Round arch, span 160 | 40 ms | 135 | 4.6% |
| Circle band, radius 60 | 46 ms | 141 | 6.1% |
| Solid sphere, radius 12 | 12 ms | 217 | 4.0% |
| Solid sphere, radius 50 | 198 ms | 2,215 | 1.2% |
| Hollow sphere, radius 50, wall 2 | 264 ms | 35,191 | 9.8% |
| Hollow dome, radius 100, wall 2 | 691 ms | 71,041 | 9.5% |
| Torus, radius 40, 8 thick | 130 ms | 645 | 11.1% |
| Pine tree, 140 tall | 1.1 s (0.21 s on 16 threads) | 33,643 | 15.3% |
| Palm tree, 120 tall | 0.36 s (0.09 s) | 16,753 | 18.7% |
| Oak tree, 110 tall, 124 across | 1.1 s (0.22 s) | 40,092 | 7.1% |
| Beech tree, 140 tall | 1.2 s (0.25 s) | 48,667 | 6.8% |
| Boxwood bush, 40 tall | 0.23 s (0.05 s) | 8,513 | 4.9% |
| Hedge, 36 tall, 72 long | 0.17 s (0.07 s) | 11,189 | 3.2% |
| Hydrangea, 46 tall | 0.31 s (0.07 s) | 17,227 | 5.4% |
| Three peonies, 56 tall | 0.19 s (0.06 s) | 3,751 | 13.3% |
| Three sunflowers, 90 tall | 0.23 s (0.06 s) | 8,965 | 16.3% |
| Five tulips, 64 tall | 0.30 s (0.10 s) | 5,880 | 13.9% |
| Petunias, 20 tall | 0.11 s (0.03 s) | 5,756 | 14.7% |
| Reeds, 84 tall, 60 long | 0.24 s (0.07 s) | 8,368 | 21.6% |
| Lawn, 180 by 120, 24 touches of the brush | 14 ms (4 ms), and 4 ms (2.4 ms) for one more touch | 27,600 | 0% |
| Lawn, 128 by 88, a raised pond and a stream | 24 ms (8 ms) | 20,900 | 0% |
| Bookcase, 36 wide, 60 tall | 0.01 ms | 87 | 0% |
| Wall of bookcases, 400 wide, 240 tall | 0.3 ms | 3,877 | 0% |
| Dining table, sofa, cupboard, chandelier | under 0.01 ms each | 8 to 46 | 0% |
| Potted plant, 26 wide, 46 tall | about 30 ms (a window box of four plants takes about 0.3 s) | 200 to 600 | fitted, as a plant is |
| Maze of 6 rings, radius 120, plain walls | 0.18 s (40 ms) | 1,122 | 3.4% |
| The same with brick walls | 0.25 s (75 ms) | 25,045 | 3.4% |
| The same with hedge walls 6 thick | 2.5 s (1.0 s) | 54,903 | 8.0% |

The ordinary forms fit in tens of milliseconds and a large solid sphere in
about a fifth of a second. The two thin shells are the exceptions. A wall
of 2 at that radius is too thin for the sphere layout, so they are fitted
cell by cell, and their brick counts show what that method costs. For
comparison, a shell of radius 70 with a wall 4 thick, which the layout can
handle, takes a tenth as many bricks laid out as it did cell by cell.

The mazes are timed by the same example with `-- maze`. Their walls are
fitted in squares of ground, each square on a thread of its own
([algorithm.md](algorithm.md), section 7.11), and a hedge maze is the
slowest form after the trees.

The plants are not in the timing example, and the trees among them are
the slowest forms. Their
times come from the measurement `where_the_time_goes`
(`cargo run --release -p brickloft-core --example measure_core -- where_the_time_goes`;
see [Trees](#trees) below).

The lawns are not fitted or measured either. Their bricks are written
down from the height of their ground (see [a lawn](#a-lawn) below), and
their times come from the measurement `how_long_a_lawn_takes`
(`cargo run --release -p brickloft-core --example measure_core -- how_long_a_lawn_takes`).

The bookcases are not fitted or measured. Their bricks are written down
from their size ([algorithm.md](algorithm.md), section 7.12), which is why
a wall of them takes less time than the smallest arch. Their times come
from the measurement `how_long_a_bookcase_takes`
(`cargo run --release -p brickloft-core --example measure_core -- how_long_a_bookcase_takes`).

Most of each time is the measurement of the result, not the fitting. Laying
out a solid sphere of radius 80 takes about 7 ms, and measuring it takes
about 290 ms. That is why the editor skips the measurement while a form is
being dragged (see [the editor](#the-editor) below).

## How shapes, cells and forms are represented

Most of the speed comes from how shapes, cells and forms are represented.
Each representation turns a geometric question into a few operations on
whole numbers, each of which a processor does in one instruction.

### A shape is eight bits

A brick's shape is the set of its box's corners that it holds, one bit each,
in one 8-bit corner mask ([core/src/shapes.rs](../core/src/shapes.rs)).
Turning a shape, mirroring it, and finding the brick that fills the rest of
its box are therefore operations on bits and lookups in a table of 256
entries, with no geometry at all. For example, flipping a brick along one
axis swaps each corner bit with the bit of the corner opposite it along that
axis.

### A cell's contents are 64 bits

The cell-by-cell fitter tests each cell at $`4 \times 4 \times 4`$ points
and packs the 64 answers, inside or outside, into one 64-bit number, a
`u64`. Each candidate shape has its own such number, computed once at
start-up (`patterns` in [core/src/fit_volume.rs](../core/src/fit_volume.rs)).
How far a cell is from a candidate is the number of samples where the two
disagree:

```math
\mathrm{popcount}(\text{cell} \oplus \text{candidate})
```

Here $`\oplus`$ is the exclusive-or, which gives a 1 in every place where
the two numbers differ, and $`\mathrm{popcount}`$ counts the 1s. Both are
single instructions on a modern processor. Comparing a cell with one
candidate's samples therefore takes two instructions, where comparing them
one at a time would take 64 comparisons, and this is repeated for each of
the 30 candidates in every cell the surface crosses.

### A form is a distance function

A form is described by a distance function $`f(p)`$, which is negative
inside the form and never claims the surface is further away than it is
([core/src/sdf.rs](../core/src/sdf.rs)). That one guarantee allows whole
regions to be skipped. If $`\lvert f(c)\rvert`$ at the centre $`c`$ of a
region is larger than the distance from $`c`$ to the region's furthest
corner, the surface cannot pass through the region. The whole region is on
one side of the surface, so one evaluation stands in for the hundreds of
cells in the region.

## The savings in each part

### Skipping empty and solid space

Most of a solid's bounding box is far from its surface. A sphere 100 cells
across has about a million cells, of which only about 60,000 touch the
surface. Both the cell-by-cell fitter and the measurement therefore look at
the form in blocks of $`8 \times 8 \times 8`$ cells first.

The cell-by-cell fitter (`classify` in `fit_volume.rs`) evaluates the form
once at the centre of each block. A full block's furthest corner is
$`8 \cdot \tfrac{\sqrt{3}}{2} \approx 6.93`$ cells from its centre, so a
block whose $`\lvert f\rvert`$ is beyond that is wholly outside the form,
and skipped, or wholly inside, and filled with cubes at once:

```rust
                let centre = f(base + half);
                if centre > half.length() {
                    continue;
                }
                // ...
                if centre < -half.length() {
                    for z in 0..size[2] {
                        for y in 0..size[1] {
                            shape[index(0, y, z)..index(size[0], y, z)].fill(CUBE);
                        }
                    }
                    solid += (size[0] * size[1] * size[2]) as u64 * per_cell;
                    continue;
                }
```

`half` is half the block's size along each axis, so `half.length()` is the
6.93 cells. In a block the surface may cross, the form is evaluated at the
block's 729 cell corners, and a cell whose eight corners are all more than
0.87 of a cell (a cell's half diagonal) on the same side is settled without
taking its 64 samples:

```rust
                            if c.iter().all(|&v| v > CELL_REACH) {
                                continue;
                            }
                            if c.iter().all(|&v| v < -CELL_REACH) {
                                shape[index(x, y, z)] = CUBE;
                                solid += per_cell;
                                continue;
                            }
```

The measurement (`scan` in [core/src/report.rs](../core/src/report.rs))
does the same with a slightly wider margin. It skips a block when
$`\lvert f\rvert`$ at its centre is beyond the block's half diagonal plus a
cell's own half diagonal, and then tests each remaining cell at its centre
before taking its 64 samples. Before this, sampling every cell's centre was
four fifths of the time a large sphere took.

### Outlines

The outline fitter ([core/src/fit_planar.rs](../core/src/fit_planar.rs))
spends its time measuring candidate triangles: for every pair of candidate
corners, how much does the triangle between them get wrong?

Triangles are scored a row at a time. A triangle covers one unbroken run of
samples in each row of samples. If you know, for each row, the running
count of inside samples from the left edge (a list of **prefix sums**), the
number of inside samples in any run is one subtraction: the count at its
right end less the count at its left end. This is the inner loop of
`triangle_error_by_rows`:

```rust
    for sy in 0..ny {
        let (lo, hi) = row_span(corner, sy, nx, ny);
        let at = (p.y as usize * K + sy) * across + p.x as usize * K;
        let in_run = rows[at + hi.max(lo)] - rows[at + lo];
        let in_box = rows[at + nx] - rows[at];
        error += (hi.saturating_sub(lo) as u32 - in_run) + (in_box - in_run);
    }
```

For each row it finds the triangle's run (`lo` to `hi`), counts the inside
samples in the run and in the whole row of the box, and adds the samples
the triangle wrongly covers plus those it wrongly leaves out. The cost
depends on the triangle's height in rows, not its area. Scoring cell by
cell across each triangle's whole box was nine tenths of the time for a
large arch, and replacing it took a span of 320 from 1,250 ms to 156 ms.

What a triangle replaces is found in four lookups. The search compares each
triangle with the one-cell pieces it would replace, and those pieces' total
error over any rectangle comes from a **summed-area table**. This is the
two-dimensional version of a prefix sum: each entry holds the total of
everything above and to the left of it, so the total over any rectangle is
four entries added and subtracted. The count costs the same whatever the
triangle's size.

The search is a shortest path, not a search over all polygons. It is
dynamic programming over the candidate corners in order, keeping the way
the outline last turned as part of each step. The number of polygons grows
explosively with the number of candidates, while the shortest-path search
grows only with the number of pairs it has to try. Pairs whose midpoint is
two cells or more from the surface are rejected before any measuring, since
such a side cuts across the form or the air and cannot be the better fit.

### Distance to a curve

A curve is a polyline of many short segments, and the distance from a point
to the curve is the distance to the nearest segment. Checking every segment
for every query would be slow for a long curve. So the segments are filed
in a **bucket grid**, a coarse grid of boxes at least 4 cells on a side,
each listing the segments near it, like a filing cabinet sorted by
neighbourhood (`PolyDist` in `sdf.rs`). A query reads only the list for the
box it falls in:

```rust
        let b = c[0] + self.dims[0] * (c[1] + self.dims[1] * c[2]);
        let mut best = far;
        let mut best2 = f64::INFINITY;
        for &s in &self.items[self.start[b] as usize..self.start[b + 1] as usize] {
```

`b` is the number of the bucket the point is in, and the loop runs over
that bucket's segments only. All the lists are stored end to end in one
array, so a query's segments sit together in memory. A point more than 8
cells beyond the surface is answered as "far" without searching. The fitters only need exact distances near the surface, and this
margin is set above the block size used for skipping, so the skipping above
stays correct.

### Spheres

Scoring a sphere layout builds nothing. Each candidate number of rings is
scored from its cut positions alone, by comparing the height of the
faceted surface with the true one over a 40 by 40 grid of columns
(`mismatch` in [core/src/fit_round.rs](../core/src/fit_round.rs)). Many
candidates can therefore be tried, and only the winner is built. Axes with
the same radius keep the same cuts and are improved together. For a sphere,
the improving step tries the moves of one axis instead of three, and the
sphere stays the same along each axis.

The torus is a circle built as a round tube, so it costs what a pipe
costs: one outline fit, the chamfer, and the measurement against the tube's
distance function, which the 130 ms in the table above includes.

### Trees

A tree is the union of thousands of parts, and its time is the time to
find the distance to the nearest part at about ten million samples (see
[algorithm.md](algorithm.md), section 7.10). Four choices set it.

| Choice | Before | After |
|---|---|---|
| Parts filed in buckets 1 cell wide in place of 4 | pine 2.9 s | 1.0 s |
| An oak's leaves as a union of small balls in place of smooth noise on large ones | oak 2.2 s | 0.9 s |
| A sample's bucket found without rounding down | palm 0.47 s | 0.39 s |
| How far the empty buckets are from the tree worked out on a grid 4 times coarser | 100 ms a tree | under 5 ms |
| A surface cell's 64 samples found a cell at a time, asking only whether each is inside (`Model::cell_bits`) | oak 6x 14.6 s on one thread, 1.97 s on 16 | 7.0 s, 1.08 s |

Buckets four cells wide suit a curve, whose segments are long. A pine's
side shoots are two cells apart, and a bucket that wide listed about fifty
of them, so a sample was compared with fifty parts to find the one or two
near it. A bucket of one cell lists six.

Smooth noise added to a distance function makes it steeper, and a
distance function may never overstate (see
[skipping empty and solid space](#skipping-empty-and-solid-space)). The
noisy leaves had to be scaled to under half their value to stay honest.
The fitter then took every cell within two cells of a leaf for a cell on
the surface and sampled it 64 times, with the noise worked out at each
sample. A union of balls is an exact distance and needs none of that.

Rounding a number down is a call into the maths library on a processor
the compiler may not assume has the instruction for it. A sample's bucket
needs three, and they were a fifth of a palm's time. Inside the grid the
numbers are never negative, so dropping the fraction is the same answer.

The fitter asks of a surface cell's samples only which are inside, and
`eval` worked out each one's distance: the five or so parts filed in its
bucket, the deepest of them, and the clear space round the tree. Now a
cell's parts are gathered once from the buckets its samples are in, and a
part whose value at the cell's middle is over 0.65 (the farthest sample)
is dropped, since a part's value is never more than its distance; one
under minus 0.65 holds every sample. A sample is then inside at the first
part holding it. The answer is `eval`'s, bit for bit: checked on every
kind (`a_trees_samples_are_found_exactly_as_eval_finds_them`), by the
pinned plants, and by a print of the 6x oak and of all 722 plants of the
1000 by 800 lawn before and after. A trunk's length (`Column`) was at
first left out of the shortcut: inside a length that slopes from one
size to the next its value was a little more than the distance (0.67 at
a point 0.65 from its surface), so it was asked at every sample unless
its box missed the cell. Its `slack` now takes in how fast each of its
terms rises (`a_trunks_value_rises_no_faster_than_the_distance`), and it
is in the shortcut too (runon43): every pinned plant, planting and oak
print the same, and the same time (6x oak 5.0 s on one thread, a palm
300 tall 0.31 s), since the box test had already settled most cells.
The fitter also stopped asking each surface
cell's 8 corners again, which it had from its block's lattice and threw
away: 8 calls in every 72.

What is left is about 100 nanoseconds a sample, nine tenths of a build on
one thread (before the cell-at-a-time samples above, which halve it). The blocks of a fit are independent and the fitter divides
them among threads (see [Threads](#threads)), which takes a pine from 1.1
seconds to 0.21 on 16 logical cores with the same bricks. Growing the tree
and filing its parts, 50 milliseconds, and colouring its bricks, 20, are
still done on one thread and are now a third of that. A graphics card was considered for the samples and
not used, because it cannot promise the same bricks on every machine;
the reasons are in [algorithm.md](algorithm.md), section 7.10.

### A lawn

A patch of grass was built as a tree is: soil, water and every blade
were parts of one solid, and the fitter sampled that solid's distance
function over every cell of its box. On a lawn 180 cells by 120 with 24
touches of the brush, timers put in for the purpose measured this:

| Step | One thread | 16 threads |
|---|---|---|
| Growing the 27,800 parts | 7 ms | 7 ms |
| Filing them in buckets | 0.14 s | 0.13 s |
| 15.6 million distance samples | 3.4 s | 0.37 s |
| Colouring 63,500 bricks | 44 ms | 12 ms |
| All of it | 3.5 s | 0.53 s |

Every touch of the brush did all of it again, so each touch was half a
second and a stroke of ten was five.

A lawn's bricks are now written down from the height of its ground, with
no samples ([algorithm.md](algorithm.md), section 7.10, Grass). The same
lawn, and one 128 by 88 with a raised pond and a stream down from it:

| Lawn | One thread | 16 threads | Bricks |
|---|---|---|---|
| 180 by 120, 24 touches, fitted | 3.5 s | 0.53 s | 63,500 |
| The same, laid out | 14 ms | 4 ms | 27,600 |
| A raised pond and a stream, fitted | 2.0 s | 0.36 s | 37,700 |
| The same, laid out | 24 ms | 8 ms | 20,900 |

Of the 14 ms, about 5 are the ground: for every cell, whether the lawn
covers it and how high every touch leaves it. The other 9 are the tiles'
bricks. The lawn with a stream takes longer because the flood that finds
its raised ponds and the search for each stream's way are on one thread.
Those two rows were measured when every raised pond shared one level and
a stream was six cells wide. Each pond has its own level now and a
stream is three wide, which is the same flood and the same search.

Cliffs cost nothing that could be measured. A lawn 120 by 80 with a
table cut by a sharp edge, a pond on it, a fall over its side and a pond
below took 28 ms on one thread and 9.5 ms on sixteen, with **Cliffs** at
2 and at 0 alike (20,800 bricks). Those two figures are from a machine
busy with other builds, where the lawn of 24 touches took 24 ms on one
thread and not 14, so they are an upper bound and the comparison between
the two settings is what they show.

The slope at a landscape's edge ([algorithm.md](algorithm.md), section
7.10, The edge) costs a distance from the outline for each cell, worked
out once for an outline and kept with the ground, and a few operations
a cell to hold the height under the bank. A touch does not work the
distances out again. Measured with the slope off and on in turn, each
the least of eight builds, on a machine busy with another agent's
builds (2026-11-18):

| Lawn | From nothing, off | From nothing, on | A touch kept, off | A touch kept, on |
|---|---|---|---|---|
| 180 by 120, 24 touches, one thread | 23.7 ms | 24.8 ms | 5.8 ms | 5.6 ms |
| 600 by 480, 24 touches, one thread | 212 ms | 222 ms | 6.9 ms | 6.6 ms |
| 600 by 480, 24 touches, 16 threads | 65 ms | 69 ms | 7.5 ms | 7.7 ms |
| The fall, 120 by 80, one thread | 38 ms | 45 ms | 8.0 ms | 6.0 ms |

A build from nothing is about 5% slower, and a touch is as quick as it
was: the differences between the touch columns are smaller than the
noise between runs. The fall's lawn is not the same ground with the
slope on, since the bank lowers the table where it meets the outline,
so its water and stream differ too and the two builds are not of equal
work.

The bricks are fewer because a blade is one cell through, a column and a
sloped tip, where a fitted one was nearly two cells through with sloped
bricks round it.

A shader on the graphics card was the other candidate, for the samples.
It was not used, for the reason given under [Trees](#trees): the shading
language does not fix how its arithmetic rounds, so two cards could
build different bricks from one lawn. Laying the lawn out removed the
samples, and nothing as heavy is left for a card to do. What a build
spends now is spread over the ground's table, the joining of soil into
boxes and the blades, none of which is more than a few milliseconds.

A build from nothing grows with the lawn's area, and a touch of the
brush changes a few tiles of it. The last build of a lawn is kept, so
the next works out the heights the touch reaches and lays the tiles
whose ground changed ([algorithm.md](algorithm.md), section 7.10, What
is kept from one build to the next). The table gives one more touch, 20
in range, on a lawn that already has 24, from the measurement
`where_a_touch_on_a_lawn_goes` in
[core/examples/measure_core](../core/examples/measure_core/lawn.rs). Times are on 16
threads, with one thread in brackets.

| Lawn | Bricks | Tiles laid, of all | From nothing | With the last build kept |
|---|---|---|---|---|
| 180 by 120 | 28,000 | 9 of 24 | 6 ms (15 ms) | 2.4 ms (4 ms) |
| 300 by 240 | 86,000 | 9 of 80 | 10 to 14 ms (56 ms) | 2.5 to 3.3 ms (5 to 6 ms) |
| 600 by 480 | 335,000 | 6 of 320 | 38 ms (207 ms) | 4 to 6 ms (5 to 8 ms) |
| 600 by 480, 120 touches | 342,000 | 6 of 320 | 44 to 55 ms (303 ms) | 4 to 8 ms (9 to 13 ms) |
| 300 by 240, raised ponds on | 86,000 | 9 of 80 | 17 ms (58 ms) | 3.6 to 4.2 ms (5 to 6 ms) |
| 600 by 480, raised ponds on | 335,000 | 6 of 320 | 52 ms (218 ms) | 7 to 9 ms (9 to 11 ms) |

A touch no longer costs by the number of touches already made: its cells
start from the heights kept. Three parts of a kept touch still grow with
the lawn. Comparing the tiles took 1.3 to 2.8 ms for the 320 tiles of
the largest lawn. Putting every tile's bricks end to end in one list is
1.5 ms for its 335,000 bricks, and handing that list to the caller is a
second copy of about the same. With raised ponds the flood is made
again at each touch, 4 to 6 ms on the largest lawn. Laying the six
tiles the touch reaches is 1 to 4 ms.

The lawns were measured while other programs were building on the same
machine, so each figure is the least of three runs of five, and the
ranges are what those runs disagreed by.

### Stretched ramps

When the cell-by-cell fitter looks for longer ramps
(`stretch_ramps` in `fit_volume.rs`), each surface cell is tried only with
the one ramp that faces the way the form does there. The facing is found
from which half of the cell holds more of the form along each axis:

```rust
        let lean: [i32; 3] = [0, 1, 2].map(|k| {
            (bits & upper[k]).count_ones() as i32 - (bits & !upper[k]).count_ones() as i32
        });
        let axis = (0..3).min_by_key(|k| lean[*k].abs()).unwrap();
```

`upper[k]` marks the samples in the upper half of a cell along axis `k`, so
`lean[k]` is how many more inside samples are in the upper half than the
lower. The axis the form changes least along is the one the ramp runs
along, and the signs of the other two leans say which way it faces. Cells
are also found through a direct table instead of by searching a sorted
list. The first version tried all twelve ramps at every cell and searched a
sorted list for each lookup. It took 3.1 s for a sphere of radius 50,
against 0.15 s now.

### Alike bricks joined, and a slope's reach

Every fitted build ends by joining alike neighbouring bricks
(`fit_volume::join`, see algorithm.md, "Brick length"): for each axis,
the bricks that could join are sorted by what must match and where they
start, and each run end to end becomes one. No cell is looked at.

Only the bricks of a kind (shape, colour, place and size across the
axis) with two of them end to end are sorted. Which kinds those are is
found in one pass over the bricks with two tables of bits, a slot of a
hash each, and in most builds it is a few: a wall of bookcases has none.
What is sorted is each brick's key packed into three numbers beside its
index, compared in a contiguous list, and an axis is not joined again
when nothing has been joined since it last was. The first version sorted
every box and ramp three times, twice over, looking each brick's key up
afresh at every comparison. The bricks are the same, brick for brick and
in order (`the_same_bricks_as_the_first_version`, and every build of the
whole test suite checked against the first version once, 7,691 builds
and 61.7 million bricks). Measured on this computer (2026-11-21), the
join's own time in a build:

| Form | Bricks | First version | Now |
|---|---|---|---|
| Wall of bookcases, 400 wide, 240 tall | 3,819 | 1.42 ms | 0.13 ms |
| Bookcases 800 wide, 800 tall | 25,459 | 11.1 ms | 1.0 ms |
| Oak, six times the usual size | 317,332 | 178 ms | 30 ms |
| Solid sphere, radius 80 | 2,785 | 0.24 ms | 0.04 ms |
| Pillar, Corinthian | 1,044 | 0.29 ms | 0.04 ms |
| Hollow pyramid of odd size | 558 | 0.85 ms | 0.38 ms |

The first version made a wall of bookcases, which is written down and
not fitted, take 1.4 ms where it took 0.16 ms before the join, and failed
its timing test. It takes 0.27 ms now: the join is a pass over the
bricks, and a bookcase is laid in little more than one.

A pyramid that is four slopes from base to top is four hip bricks, each
holding half a million cells of a pyramid 240 across (the slope's reach,
below, lets it be). Measuring the fit asked each of those cells' 64
samples whether it was in its brick, and the build took 0.58 s where it
had taken 0.30 s in 29 bricks. Now a cell wholly inside or wholly outside
its brick's flat faces is settled by two sums over its corners
(`shapes::box_within`), the samples' own answer exactly
(`the_samples_of_a_box_are_as_box_within_says`, and every measurement of
the core tests checked against the samples once): 0.17 s.

How far one sloped piece of an outline may reach went from 80
microbricks to the game's 4,000 at the same time. The outline search
(`fit_planar`, `Search::cheapest`) stops looking back along a stretch
once a side would reach past it, so a longer reach looks further back
on long gentle stretches. The forms that changed shape for it were
quick before and after: the gentle spline of `core/tests/reach.rs` took
0.08 s and takes 0.14 s, and the others it measures are within a
hundredth of a second of what they were. The slowest form the tests
time that it reaches is the same fly agaric, whose cap is turned
outlines: at a reach of 80 it took 4.0 to 4.2 s, at 4,000 4.5 to 4.8 s
before the join came in, the same bricks.

Ramps that run on are joined too since 2026-11-21 (docs/algorithm.md,
"Brick length"): a second pass after the runs, then the runs again over
only the kinds of bricks it changed. Fewer bricks, the same solid: the
sphere r30 shell 1,637 to 1,517, r80 shell 8,553 to 8,241, the dome
1,304 to 1,248, the 54 pinned plants 113,604 to 112,851, the oak six
times its size 317,332 to 315,949. The join's own processor time
(`par::meter`), the runs alone and with ramps that run on, on the
bricks each build gives it, beside the build's whole processor time on
all its threads (`ramps_that_run_on_add_little_to_a_builds_time` in
`fit_volume/join.rs`, which prints them; this computer, 2026-11-21, two
runs while other work ran, the least and the most):

| Form | Bricks given | Runs alone | With run-on | Join time, runs | With run-on | Build |
|---|---|---|---|---|---|---|
| Sphere r30 filled | 937 | 937 | 921 | 0.009 to 0.014 ms | 0.051 to 0.095 ms | 63 to 89 ms |
| Sphere r30 shell | 1,637 | 1,637 | 1,517 | 0.011 to 0.021 ms | 0.09 to 0.19 ms | 125 to 133 ms |
| Sphere r80 filled | 2,785 | 2,785 | 2,745 | 0.024 to 0.039 ms | 0.16 to 0.32 ms | 594 ms |
| Sphere r80 shell | 8,553 | 8,553 | 8,241 | 0.033 to 0.080 ms | 0.57 to 0.87 ms | 906 to 922 ms |
| Dome | 1,304 | 1,304 | 1,248 | 0.007 to 0.012 ms | 0.06 to 0.11 ms | 145 to 164 ms |
| Arch, span 240 | 166 | 166 | 160 | 0.004 to 0.006 ms | 0.021 to 0.037 ms | 91 to 121 ms |
| Turned bell | 1,778 | 1,778 | 1,754 | 0.015 to 0.028 ms | 0.08 to 0.14 ms | 375 to 422 ms |
| Spline band | 97 | 97 | 93 | 0.002 to 0.004 ms | 0.014 to 0.024 ms | 18 ms |
| Maze | 1,361 | 1,361 | 1,347 | 0.023 to 0.033 ms | 0.46 to 0.50 ms | 328 to 359 ms |
| Pillar, Corinthian | 1,046 | 1,044 | 1,036 | 0.035 to 0.036 ms | 0.17 to 0.18 ms | 219 to 289 ms |
| Oak, six times the usual size | 322,989 | 317,332 | 315,949 | 19 to 25 ms | 57 to 73 ms | 6.5 to 6.6 s |

Ramps that run on make the join three to twenty times as long, and add
under a hundredth of a build's processor time to every form here: 38 to
48 ms of the oak's 6.5 s, under a millisecond to the rest. The test holds it under a
tenth. A form measured as laid out also has the ramps the join made
measured again (`report::rejoined`), a few hundred cells, within the
build's time above.

### Measuring

Only totals are kept when building. A report keeps 16 bytes for each cell,
to show where the bricks and the form disagree, but building needs only two
numbers: the form's volume and the discrepancy. Dropping the record also
lifted the limit on how large a form can be measured. That limit had been
sending spheres over radius 78 to the cell-by-cell fitter for want of a
measurement (51,000 bricks, now 3,400).

Samples are shared between layouts. A revolve is built two ways and the
closer one is kept (see [algorithm.md](algorithm.md#76-profiles-spun-about-an-axis)).
What the form holds of each surface cell is the same for both, so the second
measurement reuses the first's samples (`measure_with` in `report.rs`). That
took one revolve from 311 ms to 192 ms.

## Threads

A build shares its independent work out over the processor's cores, and
it builds the same bricks in the same order on any number of them. Before
this, a build ran on one thread however many cores the desktop had.

### What it saves

The table gives each form's build time in milliseconds on a desktop with 8
cores and 16 hardware threads (an AMD Ryzen 7 5800X3D, on Windows). "Let
go" is a measured build and "dragged" an unmeasured one (see
[the editor](#the-editor)). "Before" is the code as it was with everything
on one thread, and the other two columns are the code as it is, held to one
thread and given all sixteen. Each figure is the least of 27 builds or
more, because the desktop was doing other work throughout, which took
between two fifths and nine tenths of its processor time. An idle desktop
would give lower times on sixteen threads than these. That other work is
also why the first two columns of a row sometimes differ: on one thread the
code does what it did before, except that measuring does a little less.
`cargo run --release -p brickloft-core --example timing -- threads` prints
the one-thread and all-thread columns.

| Form | Bricks | Let go, before | Let go, 1 thread | Let go, 16 threads | Dragged, before | Dragged, 1 thread | Dragged, 16 threads |
|---|---|---|---|---|---|---|---|
| Solid sphere, radius 40 | 1,873 | 104 | 103 | 17 | 2.9 | 2.9 | 2.0 |
| Solid sphere, radius 80 | 3,067 | 567 | 585 | 74 | 5.8 | 5.9 | 4.8 |
| Hollow sphere, radius 50, wall 2 | 35,191 | 266 | 328 | 59 | 282 | 283 | 55 |
| Hollow sphere, radius 80, wall 4 | 8,553 | 921 | 880 | 108 | 34 | 34 | 9.4 |
| Revolve (a bell, radius 50) | 14,310 | 733 | 747 | 140 | 125 | 119 | 38 |
| Ring as a pipe, radius 60 | 737 | 188 | 184 | 45 | 26 | 25 | 16 |
| Torus, radius 40, 8 thick | 645 | 117 | 117 | 30 | 17 | 16 | 8.3 |
| Spline band, 320 long, 20 wide | 243 | 61 | 64 | 36 | 66 | 67 | 38 |
| Round arch, span 320 | 200 | 145 | 143 | 136 | 145 | 149 | 132 |
| Stepping stones on that band | 1,457 | 160 | 167 | 26 | 145 | 158 | 28 |
| Stepping stones on a disc, radius 70 | 2,216 | 276 | 299 | 54 | 272 | 280 | 57 |
| Medallions on that disc | 18,434 | 55 | 46 | 25 | 48 | 49 | 27 |
| Rug on that disc | 10,226 | 52 | 53 | 28 | 57 | 58 | 36 |
| Planks on that disc | 674 | 45 | 43 | 23 | 44 | 45 | 25 |
| Bricks on that disc | 1,083 | 50 | 50 | 28 | 55 | 50 | 27 |
| Bevelled bricks on that disc | 4,897 | 54 | 58 | 29 | 61 | 52 | 29 |
| Cobblestone on that disc | 5,143 | 99 | 108 | 31 | 98 | 104 | 39 |
| Cobblestone on the band | 3,229 | 142 | 135 | 55 | 144 | 132 | 44 |
| Rug on that disc with a rounded rim, 8 thick | 10,681 | 1,854 | 1,809 | 465 | 62 | 63 | 39 |
| Cube, 120 by 84 by 48 | 4 | 7.8 | 5.8 | 4.6 | 7.8 | 5.8 | 4.7 |
| Cobblestone on that cube, its sides too | 9,402 | 101 | 117 | 49 | 121 | 130 | 46 |
| Bevelled bricks on that cube | 4,495 | 32 | 34 | 31 | 32 | 36 | 29 |

The rows from the stepping stones down were timed again after the cube and
the two patterns of bricks and cobblestone were added, as the least of 27
builds, on a desktop busier than before. Their figures are comparable with
one another and less so with the rows above them.

Measured builds gain the most, because the measurement was most of their
time and every layer of it is independent. A let-go sphere of radius 80
went from over half a second to under a tenth. Stepping stones gain as
much, because nearly all their time is the fitting of each stone by
itself. Dragged forms that were already quick gain little: a solid sphere
is laid out in a few milliseconds either way. A patterned floor gains a
half, and no more, because most of what is left is the search for the
disc's outline. Cobblestone gains the most of the patterns, since each of
its tiles looks through the stones near it, and bricks the least, a brick
being found by arithmetic.

Two rows hardly change. Bevelled bricks on a cube spend over half of
their time finding the cube's sides and the cells of each (see
[what stays on one thread](#what-stays-on-one-thread)). A long arch spends nine tenths of its time in the
search for its outline, which stays on one thread (see
[what stays on one thread](#what-stays-on-one-thread)). (Two more rows,
a ring lifted out of its plane by an added point as a tube and as a band,
were taken out with added points on every form but grass.)

### What is shared out

Each of these is work whose items do not depend on one another.

| Work | Shared out by | Where |
|---|---|---|
| Measuring a build against its form | layers of cells | `scan` in [core/src/report.rs](../core/src/report.rs) |
| Choosing each cell's brick, cell by cell | rows of blocks | `classify` in [core/src/fit_volume.rs](../core/src/fit_volume.rs) |
| Finding longer ramps | surface cells | `stretch_ramps` in `fit_volume.rs` |
| Sampling an outline's solid | lattice points, then the cells the surface crosses | `fit_planar_towards` in [core/src/fit_planar.rs](../core/src/fit_planar.rs) |
| The circles of a turned form | circles | `fit_lathe` in [core/src/fit_lathe.rs](../core/src/fit_lathe.rs) |
| Scoring a sphere's layouts | choices of cuts | `fit_round_on` in [core/src/fit_round.rs](../core/src/fit_round.rs) |
| Stepping stones | stones | `lay_stones` in [core/src/pattern.rs](../core/src/pattern.rs) |
| The tiles of bricks, cobblestone, rugs and medallions | tiles | `drawn` in `pattern.rs` |
| The bevelled tops of bricks | cells | `lay_tiles` in `pattern.rs` |
| The walls of a maze | squares of ground, 96 cells each way | `fitted` in [core/src/maze/walls.rs](../core/src/maze/walls.rs) |
| The courses of a patterned maze's walls | pieces of the fit | `patterned` in `maze/walls.rs` |

Two of these needed their work put in a different order first. A turned
form used to fit each circle when a ring first asked for it, part way
through building the rings. The circles a form needs follow from its
section alone, so they are now listed before any ring is built and fitted
together. Stepping stones were fitted and laid one at a time, because a
stone that would touch one already laid is fitted again a little smaller.
The first fit of a stone depends on no other stone, so all the first fits
are made together, and the stones are then checked, refitted where needed
and laid one at a time in their old order.

Measuring also lost two pieces of work that only showed once the layers
ran side by side. A table of which brick holds each cell was filled on one
thread before any layer was looked at, and each thread now fills its own
layers' part of it. What the form holds of each surface cell was put into
a map for a second measurement to reuse, and it is now kept only when a
second measurement will follow, which is for a turned form. Together they
were a third of a large sphere's measuring time on sixteen threads.

A join of forms (see [algorithm.md](algorithm.md), "Forms joined on
purpose") shares out the test of each block of cells for the zone and the
sampling of each cell in it, and the measuring of each stretched brick
tried along the seam. Two spheres of radius 20 joined take 10.9 ms on one
thread and 9.6 ms on sixteen, on a machine that was busy with other
builds: the zone is a few thousand cells, about 3 ms of sampling, and
growing it to whole bricks, evening it out and running the fitter's passes
over it stay on one thread. Evening out goes by the bricks as they stand,
one colour of a chessboard of cells at a time, and could be shared among
threads within a colour. It has not been: it and the stretched bricks
together are 1 to 4 ms of a join.

### How the order is kept

All sharing out goes through one function, `map_ranges` in
[core/src/par.rs](../core/src/par.rs). It cuts the items into ranges, has
each thread take the next range not yet taken, and puts every result back
in its range's place, so the order in which threads finish never reaches a
result. Three rules for its callers make the bricks independent of where
the ranges fall:

- The work for one item does not read the work for another.
- Totals across ranges are whole numbers (counts of samples), which add up
  the same in any grouping. A sum of fractions does not, so those are
  added by the caller, item by item, in order.
- Work that depends on what came before stays on one thread, after the
  part that does not. A stone is laid only after every stone before it.

A build is given its number of threads where it starts (`build_with` in
[core/src/spec.rs](../core/src/spec.rs)), and that number is handed down to
each fitter. Tests use this to build thirty forms on one thread and on two,
three and seven, and require the same bricks, colours and figures to the
last bit. The forms in the table above and others, 71 in all with every
pattern on a disc, a band, a rounded disc and a solid and a hollow cube,
were also built by the code with everything on one thread, measured and
unmeasured, and all 142 builds were identical.

### When threads are not started

Starting a thread and waiting for it costs 50 to 100 microseconds on this
desktop, three quarters of a millisecond for sixteen. Work is therefore
shared out only where each thread gets about half a millisecond of it, and
with less than twice that it is done in place. Each caller states how many
of its items make half a millisecond, from a measurement of one item:

| Work | One item costs | Items for each thread |
|---|---|---|
| Measuring | 130 to 180 ns a cell of a solid sphere | 8,000 cells |
| Choosing each cell's brick | 200 ns a cell of a thin shell | 8,000 cells |
| Finding longer ramps | 1.2 µs a surface cell | 400 cells |
| Sampling an outline, lattice points | 40 to 210 ns | 4,000 points |
| Sampling an outline, crossed cells | 16 samples of 340 to 1,250 ns | 64 cells |
| Circles of a turned form | 1.6 µs times the radius squared | radii whose squares come to 300 |
| Scoring a sphere's layouts | 25 to 40 µs | 16 scorings |
| Stepping stones | 1.0 to 1.4 ms for a stone 10 across, by area | 1 stone from 6 across, 4 of the smallest |
| Tiles of cobblestone | 3 to 5 µs | 128 tiles |
| Tiles of bricks | 0.3 µs | 1,600 tiles |
| Tiles of a rug or medallions | 0.4 µs | 1,280 tiles |
| Bevelled tops of bricks | 0.2 to 0.4 µs a cell | 1,600 cells |

The two cell counts are set above half a millisecond's worth because a
form with less surface for its size than a sphere costs less a cell.

The threads are the standard library's
[scoped threads](https://doc.rust-lang.org/std/thread/fn.scope.html),
started for one call and joined before it returns. A pool kept alive
between builds would save the starting, at most three quarters of a
millisecond for each piece of work shared out, on builds that take tens of
milliseconds. It would also be state that outlives a build. The `rayon`
crate provides such a pool and was not added, because the fitting crate
depends on one small crate and compiles in seconds, and the part of rayon
needed here is about a hundred lines.

The browser page has no threads (see
[web-page.md](web-page.md#no-threads)). There `map_ranges` does the work in
place, and a build is the same bricks as on a desktop.

### What stays on one thread

| Work | Time | Why it stays |
|---|---|---|
| The search for an outline (`Search::solve` in `fit_planar.rs`) | 137 ms of a 320-wide arch's 150 | Its stretches are solved in rounds, each round seeing what the last took, and all of them share a table of the triangles already measured. Two mirror-image stretches could be solved at once, for at most half the time. |
| Scattering the points of stepping stones | 3 to 5 ms | Each point is kept or dropped by the points kept before it. |
| Checking, refitting and laying stones | 1.3 ms for 200 stones, and about 1 ms more for each stone fitted again | Each stone is checked against every stone laid before it. |
| Taking longer ramps, and joining cubes into boxes | 9 ms and 4 ms of a thin hollow sphere's 55 | Both take the largest piece first and go by what is already taken. |
| The boards of planks | 0.03 ms | Each board starts where the last one ended. |
| Finding the flat faces and the sides a pattern is laid on (`pattern_flat_faces` and `pattern_side_faces` in `spec.rs`) | 20 to 30 ms for a cube 120 by 84 by 48, less the tiles | The faces are found from the finished bricks and laid one after another onto one list of them. The tiles drawn on each face are shared out, which took cobblestone on that cube from 120 ms to under 50. |

## Meshes

A mesh made by another program is built by the Imported form
([algorithm.md, section 7.13](algorithm.md#713-meshes-made-by-other-programs)).
The first two tables are the times of the trial that chose how. They
were taken with a program since removed (the example `mesh_trial`, at
commit `bb95b58`) on a
Ryzen 7 5800X3D (16 threads) while other builds were using every core,
so each is an upper bound and the speed-ups are lower than a quiet
machine would give.

The route that asks a distance function everywhere (guided) against the
route that reads the triangles (scanned), which lay the same bricks but
for a few pieces:

| Mesh | Size | Guided, 1 thread | Guided, 16 | Scanned, 1 thread | Scanned, 16 |
|---|---|---|---|---|---|
| Box turned 20 degrees | 96 | 4,989 ms | 737 ms | 297 ms | 118 ms |
| Gem | 77 | 941 ms | 138 ms | 212 ms | 51 ms |
| House | 56 | 3,912 ms | 728 ms | 161 ms | 53 ms |
| Sphere, 9,024 triangles | 96 | 164,675 ms | 14,694 ms | 2,555 ms | 584 ms |
| Torus | 128 | 107,442 ms | 19,154 ms | 3,825 ms | 1,077 ms |
| Lumpy ball | 96 | 82,827 ms | 8,793 ms | 3,377 ms | 1,157 ms |

A mesh of 499,848 triangles fitted 200 microbricks across is 44,161
bricks. Its hierarchy is built in 1.1 seconds on one thread, once for a
file. Each part of the fit after that:

| Part | 1 thread | 16 threads | Shared out |
|---|---|---|---|
| Triangles laid into cells | 292 ms | 510 ms | yes, then sorted on one |
| Samples of the surface's cells | 5,373 ms | 1,306 ms | yes |
| Runs of cells inside | 706 ms | 1,073 ms | yes |
| Stretched pieces found | 8,857 ms | 2,281 ms | yes |
| Stretched pieces laid | 1,629 ms | 3,091 ms | no |
| Boxes joined | 48 ms | 81 ms | no |
| All | 16.9 s | 8.4 s | |

The parts that came out slower on 16 threads than on one were measured
while the machine was full, and are not evidence that threads cost
anything there. The laying of the stretched pieces is the largest part
on one thread whatever the machine is doing: it sorts every piece found
and takes them in order, each by what is already taken.

The process's peak memory for that fit was 132 to 139 MB. The mesh and
its hierarchy are 46 MB of it, shared by every thread and never copied.
The rest is the list of which triangles are in which cell, the pieces
found, and six bytes for each of the 8.6 million cells in the box, which
is the only part that grows with the volume: one for the piece in the
cell, four for the place of its samples in the list of sampled cells,
and one for whether a stretched piece has taken it.

The Imported form as it is built into the editor, measured with
`cargo run --release -p brickloft-editor --example mesh_measure`, each
row in a process of its own so that the most memory it held could be
read from the system. The processor was at 60 to 100% from other builds
throughout, so the times are upper bounds, and the short fits, which
lost their turn on the processor more than once, show times on 16
threads above their times on one. Processor use is the time on one
thread over 16 times the time on 16: the share of all the threads' time
that went into the fit.

| Mesh | Triangles | Size | Fitter | Bricks | 1 thread | 16 threads | Processor use | Peak memory |
|---|---|---|---|---|---|---|---|---|
| House | 32 | 56 | Blocks | 21 | 58 ms | 524 ms | | 7 MB |
| | | | Smoothed | 10 | 327 ms | 555 ms | | 11 MB |
| Sphere | 9,024 | 96 | Blocks | 3,431 | 1,062 ms | 302 ms | 22% | 18 MB |
| | | | Smoothed | 7,642 | 3,780 ms | 2,085 ms | 11% | 34 MB |
| Torus | 9,216 | 128 | Blocks | 2,848 | 564 ms | 91 ms | 39% | 15 MB |
| | | | Smoothed | 10,287 | 2,143 ms | 492 ms | 27% | 30 MB |
| Lumpy ball | 16,128 | 96 | Blocks | 3,677 | 803 ms | 109 ms | 46% | 17 MB |
| | | | Smoothed | 10,388 | 1,957 ms | 476 ms | 26% | 24 MB |
| Figure | 124,136 | 100 | Blocks | 1,355 | 652 ms | 144 ms | 28% | 41 MB |
| | | | Smoothed | 4,462 | 2,510 ms | 579 ms | 27% | 41 MB |
| | | | Smoothed, 12 colours | 5,249 | 1,282 ms | 255 ms | 31% | 41 MB |
| | | 200 | Smoothed, 12 colours | 19,361 | 4,802 ms | 979 ms | 31% | 61 MB |
| Lumpy ball | 499,848 | 200 | Smoothed | 44,161 | 9,311 ms | 2,315 ms | 25% | 140 MB |

The two rows of the figure at 100 with and without colours were run
minutes apart and differ by more in what else the machine was doing
than in the work: colouring was 1% of the fit where its parts were
timed. A quarter to a third of the threads' time is used. The rest is
the laying of the stretched pieces, which is on one thread (696 ms of
the last row's 2,315), and threads waiting for their turn on a
processor that other work held.

The Regions fitter (algorithm.md, section 7.13) took the mesh of
499,848 triangles 200 across in 12.3 seconds on one thread and 2.8 on
16, where Smoothed took 11.4 and 2.3 in the same run. Finding the regions
was 0.5 seconds of it on one thread and 0.4 on 16, and counting what is
wrong against the mesh again 0.1. The peak memory was 148 MB against
Smoothed's 152, read by polling the process every fifth of a second.

A mesh with holes takes longer: its runs of empty cells are tried at
five places each, and the skin over each hole is worked out at every
corner of its cells. The ball with two wide holes, 96 across, went from
2.0 to 7.7 seconds on one thread (1.6 on 16) when its holes began to be
closed properly. Real meshes from a reconstruction network have a few
hundred open edges and small holes, and five of them fitted 60 long took
0.9 to 4.0 seconds on one thread and 0.2 to 1.5 on 16, with 20 to 45 MB
at their peak, the processor being at 90 to 100% from other work.

Opening the figure's file, which is 2.4 MB, reading it, indexing its
124,136 triangles, fitting it 80 long and drawing it took 0.76 seconds
from the request to the answer, through the editor's MCP connection.
The mesh and its index are kept in hand afterwards, so a change of size
or of brick size fits it again without reading the file.

## The editor

A dragged form is not measured. While the mouse button is down, forms that
are laid out whole are built without the measurement, and measured once
when the button is let go. This is the start of `refresh` in
[editor/src/state.rs](../editor/src/state.rs), where `busy` is true while
something is being dragged:

```rust
        let owed = self.built.unmeasured && !self.busy;
        if self.built_from.as_ref() == Some(&spec) && !owed {
            return false;
        }
        let start = now_ms();
        match brickloft_core::spec::build_as(&spec, !self.busy) {
```

The second argument of `build_as` says whether to measure. `owed` notes
that the last build was not measured, so one more build is due once the
drag ends. The difference is large for the laid-out forms:

| Form | While dragging | When let go |
|---|---|---|
| Flat arch, span 320 | 156 ms | 156 ms |
| Arch as a pipe, span 320 | 33 ms | 127 ms |
| Ring as a pipe, radius 80 | 41 ms | 175 ms |
| Solid sphere, radius 80 | 7 ms | 295 ms |
| Revolve (a bell, radius 29) | 23 ms | 192 ms |

The flat arch gains nothing because its fitter measures as it goes; the
sphere's drag is forty times quicker. These times are on one thread. On
sixteen the let-go times are a quarter to an eighth of these (see
[Threads](#threads)), so the pause when the button is let go is shorter.
Measuring is still several times the cost of laying a form out, so a
dragged form is still not measured.

A frame with nothing new costs nothing, because `refresh` rebuilds the form
only when its settings differ from those of the last build
(`self.built_from`). Moving or turning does not refit either, because a
form's place, its grid's angle and its quarter turns are kept apart from
its shape, so dragging a form or a ring moves bricks that already exist.

The best-fit search is spread over frames. It builds the form once for each
value it tries, a few dozen builds in all, which for a large form would
freeze the window for seconds. So `search_for` in `state.rs` runs it for
about 8 ms of each frame and then hands control back, with a progress bar:

```rust
        let start = now_ms();
        while self.search_step() && now_ms() - start < budget_ms {}
```

Each `search_step` is one build. The view keeps moving between slices, and
a change made by hand part way through ends the search, since what it has
measured no longer applies.

Drawing is instanced. Telling the graphics card to draw something, a
**draw call**, has a fixed cost, and in a browser that cost limits a scene
long before the number of triangles does. So there is one mesh for each of
the 125 poses of the nine shapes, and each is drawn once with a list of
positions and sizes, one per brick in that pose
([editor/src/lib.rs](../editor/src/lib.rs)). A build takes at most one draw
call per pose it uses, however many bricks it has. The form being edited
is drawn the same way by an object of its own, described under
[a touch of the brush on a lawn](#a-touch-of-the-brush-on-a-lawn) below.

Shadows are redrawn only when the bricks change, not every frame, because
turning the camera does not move a shadow. Edge lines cost no extra
geometry. They are drawn by the bricks' own shader from a number stored at
each corner of a face that says how near the face's edge it is
([editor/src/mesh.rs](../editor/src/mesh.rs),
[editor/src/material.rs](../editor/src/material.rs)).

Undo keeps settings, not bricks. A step in the history is each form's
settings, colours and place, a few hundred bytes, and the bricks are
rebuilt from them. 200 steps are kept.

### A change of colour alone

The user, 2026-11-23: "When the edit is a colour change only it should
not require refitting the bricks or rerunning the algorithm, only
recolouring the existing bricks." A change of the Paint always was a
recolour. The settings below were in the spec, and each built the form
again:

- **Period** and **Colours** of stained glass change which colour each
  piece takes and not where any piece is. A build keeps, with its
  bricks, what each brick's colour follows (`Built::tints`, see
  `core/src/glass/hue.rs`), and `State::recolour`
  ([editor/src/state/build.rs](../editor/src/state/build.rs)) gives the
  bricks in hand their new colour numbers (`Built::recoloured`) where
  the form differs from what they were built from in those alone. It
  runs before a build in `rebuild` and `refresh_behind`, when another
  form is chosen, and in undo, redo and MCP's whole-workspace restore,
  which find bricks of the form in other colours among those they keep.
  A Cathedral is still built again: its glass under the lead's own layer
  lies part to part, and a period that gives two neighbouring parts one
  colour joins them into fewer bricks.
- **Transparency** (0 to 10, the game's steps of glass) is the alpha
  every pane is coloured in, given where a brick is coloured
  (`painting::glazed`), and no brick or colour number depends on it.
- A landscape's **Climate** (on a lawn without plants: one with plants
  Randomize set is planted again), **Frozen pond** and **Passable**, and
  a plant's **leaves walked through**, are never read by the core. The
  game's file reads them from the form when it is written, and the view
  reads the pond's water from it.

So `as_fitted`, the key every cache of a form's bricks is kept under,
leaves out Transparency and those landscape and plant settings, and a
change of one finds the bricks in hand already right. The join of
forms is kept as well: its key leaves out the colours of a glass whose
build kept its hues, and holds that build's hues (`Fitting`), since a
build of the same window afresh is the same bricks in another order. A
joined window's drawing and its cut bricks are coloured again by its
glass (`DrawnBy`).

Measured by `cargo run --release -p brickloft-editor --example measure_editor -- timing_a_colour_change`
(the change, the refresh and the bricks coloured, on the window's
thread; before, the change built the form again):

| Form | Change | Before | After |
|---|---|---|---|
| Arched window 200 by 330, Geometric, 2,875 bricks | Period | 636 ms | 0.2 ms |
| | Colours | 620 ms | 0.1 ms |
| Arched window 200 by 330, Floral, 18,165 bricks | Period | 785 ms | 1.5 ms |
| | Colours | 748 ms | 1.6 ms |
| Arched window 200 by 330, Cathedral, 35,976 bricks | Period | 1,313 ms | 1,202 ms (built again, see above) |
| | Colours | 1,177 ms | 988 ms (built again) |
| | Transparency | (new) | 1.5 ms |
| Round window 400 across, Floral, 26,512 bricks | Period | 701 ms | 1.3 ms |
| | Colours | 799 ms | 1.2 ms |
| Dome 240 across, Geometric, 40,402 bricks | Period | 492 ms | 1.1 ms |
| | Colours | 519 ms | 0.9 ms |
| Greenhouse 200 by 300, Striped, 26,159 bricks | Period | 3,024 ms | 0.9 ms |
| | Colours | 2,268 ms | 1.1 ms |
| Landscape 1000 by 800, 423,566 bricks | Climate | 37.7 ms | 8.2 ms |
| | Frozen pond | 35.4 ms | 8.0 ms |

Transparency takes 0.1 to 1.5 ms on each window, as a colour of the
Paint does (0.1 to 2.1 ms). On the landscape a colour of the Paint took
23.7 ms in the run before and 7.3 ms in the run after, so the computer
was busier for the first: what the table shows there is that Climate
and Frozen pond now cost what a colour of the Paint costs, the
colouring of its 424,000 bricks, where they cost that and a build of
the lawn from its kept tiles besides.

### A touch of the brush on a lawn

A touch of the brush on a large lawn took about 0.7 s to show, and froze
single frames for up to 0.39 s on the way. The table follows one touch
through a frame, on the lawn 180 cells by 120 with 24 touches, before
and after the lawn was laid out and the form being edited was given a
shorter way to the graphics card. The times are from timers put in the
frame loop for the purpose and taken out again, with the same touches
made from a script (see below).

| Step of the frame | Before | After |
|---|---|---|
| Building the lawn | 500 to 650 ms, on another thread | 5 to 9 ms, in the frame |
| Every brick with its colour (`State::painted`) | 0.7 to 0.9 ms | 0.5 to 0.6 ms |
| The water's and the ghosts' sets | 10 to 20 ms | 0.1 ms |
| The bricks given to the card | 22 to 29 ms | 0.8 ms to find what changed, 1.0 to 1.5 to fill the buffers |
| The shadow map | 3 to 8 ms | 1.6 to 2.0 ms |
| The frame after | 45 to 55 ms | 16.7 ms, as any frame |
| From the touch to its bricks on screen | about 700 ms | 7 to 10 ms: the frame the touch is made in |

A stroke of ten touches, one every third frame, held 60 frames a second
throughout. Before, it drew three or four of its ten states, each half a
second late.

The form being edited goes to the card as a corner, a size and a colour
for each brick, and a vertex shader puts the brick's shape there
([editor/src/bricks.rs](../editor/src/bricks.rs),
[shaders/brick.vert](../editor/src/shaders/brick.vert)). The instanced
mesh the view used takes a matrix for each instance. Setting its
instances copied them, turned each instance's box by its matrix to find
the box round them all, split each matrix into three attributes and
converted each colour with a power function: 11 to 17 ms for the 27,600
bricks of the laid-out lawn. Filling three buffers with ten numbers a
brick takes 1.0 to 1.5 ms. The other forms are still drawn through the
instanced mesh, because each may stand on a grid turned its own way,
which is a matrix an instance, and they change only when one of them is
edited.

The water has two sets, as the solid bricks have, and a set is made
again only when its bricks change. One set was made again at every
change of the scene, by going through every brick of the workspace once
for each of the 125 shapes. That was 10 to 20 ms a touch, and as much
for every step of dragging any form that stood beside a lawn.

The bricks and their colours are asked for only when a set is to be
made again. A form that is only moved asks for none.

A form of many bricks is divided into tiles of ground, each with buffers
of its own, and only the tiles a change reaches are filled again
([editor/src/tiles.rs](../editor/src/tiles.rs)). A lawn is built in tiles
so that a touch changes few of them. A form has one tile for every
16,000 bricks, so the lawn above is one tile and is filled whole. A lawn
300 by 240, of 86,000 bricks, is four tiles, and a touch on it costs:

| Step | Lawn of 27,600 bricks | Lawn of 86,000 bricks |
|---|---|---|
| Building | 5 to 9 ms | 16 to 22 ms |
| Bricks with their colours | 0.5 ms | 1.4 to 2.8 ms |
| Finding the tiles that changed | 0.8 ms | 2.0 to 3.9 ms |
| Filling them | 1.0 to 1.5 ms | 1.3 to 5.1 ms |
| The shadow map | 1.6 to 2.0 ms | 1.6 to 1.9 ms |

The larger lawn's touch was 25 to 35 ms, so a stroke on it drew every
other frame. That was with every touch building the lawn from nothing.
With the last build kept ([a lawn](#a-lawn)), the first three steps
were measured again without a window, by the measurement
`timing_a_touch_on_lawns_of_three_sizes` in
[editor/examples/measure_editor](../editor/examples/measure_editor/lawn.rs), which makes a touch and
takes it back in turn. Its building includes what the editor does with
a build besides asking for it.

| Step | 28,000 bricks | 86,000 bricks | 335,000 bricks |
|---|---|---|---|
| Building, from nothing | 4.4 ms | 11.3 ms | 36 ms |
| Building, the last build kept | 2.4 ms | 3.5 ms | 8.8 ms |
| Bricks with their colours | 0.35 ms | 1.0 ms | 4.0 ms |
| Finding the tiles that changed | 0.5 ms | 1.5 ms | 8.0 ms |
| Those three, before and after | 5.3 and 3.3 ms | 14 and 6 ms | 48 and 21 ms |

The lawn of 86,000 bricks is back within a frame for these three steps.
On the lawn of 335,000 the build is now the smaller part: colouring
every brick and comparing every brick with the one drawn before take 12
ms between them, and both go through the whole lawn at every touch.
Filling the buffers and the shadow map were not measured again, since
neither changed.

Shadows are redrawn when the bricks change and at most thirty times a
second while something is being dragged. Each redrawing draws every
brick once more, and during a drag the bricks change at every frame.

### A deep dig on a lawn with a sloped edge

After the pond that spills at the edge came in (fixes11, 2026-11-20), a
touch of the brush that dug deep on the step 0 lawn took 2 to 8 s to
build on a lawn 600 by 480 and 22 to 36 s on one 1000 by 800. Before,
the same touches took 0.02 to 0.3 s and 0.17 to 1.1 s.

**Where the time went.** Dug below the lawn's water anywhere, the
lawn's foot goes down, and the whole sloped edge stands below the
water's level. All of that water is open to the edge, so all of it
drains, and from then on every build goes through `spill` in
[core/src/grass.rs](../core/src/grass.rs). A raise far from the edge
goes through it too. `spill` keeps each cell it changes, so that the
next build can put the cell back, and it kept them in a list. Before
adding a cell it searched the list for it, one entry at a time. Clearing
the old beach round the whole bank and marking the bank as draining
changed 117,000 cells on the 600 by 480 lawn. The searches then took
about 2.4 s, which was nearly all of a build. The commit that brought
in the beach clearing, 034ae9e, made the list that long. Its parent,
0d456bc, built a touch in 0.1 to 0.5 s.

**The fix.** Each cell changed is marked in a table of one flag per
cell, and a cell already marked is not added again. The list keeps the
same cells in the same order. Each basin's cells carry its number, so
asking whether a cell is in the basin no longer searches the basin's
list. Also, the flood under `spill` now stops once every drained cell
has its spill height and the next cell is higher than all of them.
Every cell it has not reached is higher too, so it is given an endless
height, which gives the same answer to every comparison made on it.
With the machine busy, this halved what was left of `spill`. The
bricks are the same: the pinned lawn prints, the edge-spill tests and
the plated tests pass unchanged.

The touches are the first of step 0's brush strokes, in turn a hill and
a dig 24 to 48 deep, each built from what was kept of the build before
(`build_with`, as the editor builds). The times are in seconds, release,
16 threads. The beb2401 times for the larger lawn were taken with the
machine partly busy.

| Lawn | Touch | 0b9a5b5 | beb2401 | Now |
|---|---|---|---|---|
| 600 by 480 | a dig that lowers the foot (all tiles laid) | 0.09 to 0.30 | 4.5 to 8.3 | 0.11 to 0.31 |
| 600 by 480 | any other touch, after the first dig | 0.020 to 0.026 | 2.9 to 6.5 | 0.048 to 0.059 |
| 1000 by 800 | a dig that lowers the foot | 0.25 to 1.14 | 25 to 36 | 0.29 to 0.87 |
| 1000 by 800 | any other touch, after the first dig | 0.17 to 0.25 | 22 to 32 | 0.23 to 0.24 |

A dig that goes deeper than any before it lowers the foot of the whole
lawn. Every tile's bricks then change, and every tile is laid again.
That was so at 0b9a5b5 too: the same dig added the same 211,000 bricks.
Any other touch lays only the tiles it reaches: 9 or 10 of the 600 by
480 lawn's 672. The lawn 1000 by 800 was too large for its tiles to be
kept (`grass::kept::MOST_BYTES`), so every touch on it laid them all;
since [the large lawn](#the-large-lawn) it keeps them too. A non-deepening touch on the smaller lawn is still about
0.03 s slower than at 0b9a5b5. That time is `spill`'s flood over the
drained bank, some 100,000 cells at every build.

The test `a_deep_touch_on_a_large_lawn_is_quick` builds such a dig from
what was kept, the faster of two. It asks under 0.5 s for a dig as deep
as the deepest and under 1.5 s for a deeper one. It took 2.19 s at
beb2401 and takes 0.05 and 0.29 s now.
`a_touch_far_from_the_edge_and_the_water_changes_only_the_tiles_it_reaches`
checks the tiles on the same lawn.

### Frames a second

With the lawn in view and nothing changing, the window draws at the
display's 60 frames a second before and after. With the wait for the
display switched off (a setting of the timers' build, not of the
editor), the same views measured:

| View | Before | After |
|---|---|---|
| Still, the whole lawn in view | 181 a second (5.5 ms a frame) | 273 (3.7 ms) |
| Flying over it, five legs of two seconds | 156 (6.4 ms) | 195 to 231 (4.3 to 5.1 ms) |

Part of the gain is the lawn's own: it is 27,600 bricks where it was
63,500. The panel takes 1.1 to 1.6 ms of every frame, and the drawing
calls for everything else 0.9 ms. A frame's drawing was 1.2 ms of the
processor's time with the lawn as 13 instanced meshes, since each mesh
is drawn as an object of its own and sets the lights again. As one
object it is 0.9 ms.

The blades are tens of thousands of thin boxes, which overlap on screen
many times over. The card draws them with the depth test on and writes a
pixel's colour only for the nearest so far. At these sizes the card
finishes a frame in under 2 ms, so nothing was done about the overlap.

Choosing a brush tool builds nothing and gives the card nothing: the
frames in which each of the three tools was chosen took 16.6 to 18.1 ms,
as the frames beside them did, before these changes and after. A tool's
settings are the brush's own and change no touch already made. The
freezes reported on choosing a tool were not reproduced as such. What
did freeze frames, before, was any build under way on another thread: it
took all sixteen of the processor's threads for half a second, and
frames in that half second took up to 0.39 s wherever the window's own
thread happened to be. A tool chosen within half a second of a touch
fell among those frames.

These figures were taken on a desktop with a Ryzen 7 5800X3D and an RTX
4060 Ti while other programs were using both, so the times of single
steps are the lower ends of what was seen, and the worst frames in a run
were often another program's doing. The mouse was stood in for by a
script in the frame loop that called what the mouse calls: `add_pull`
for an Alt + click, the same push onto the form's added points that a
stroke makes for each step, and the button held down or let go.

## Step 0: where a frame's time goes

Step 0 of the plan for drawing many bricks
([plan/rendering.md](plan/rendering.md)) measures where each frame's time
goes in the scenes the user found slow on 2026-11-20, before anything is
changed. The figures were taken on 2026-11-20 on the user's machine (RTX
4060 Ti, Ryzen 7 5800X3D) in a release build, hidden, drawing at 1920 by
1080 pixels.

### How it was measured

The editor times its own frames when the environment variable
`BRICKLOFT_FRAME_TIMES` names a file
([editor/src/timing.rs](../editor/src/timing.rs)). It writes one line a
frame with:

- the processor's time in each stage of the frame loop, as laps that add
  up to the whole frame: the panel and input, (1) the build, (2) built
  bricks made drawn ones (`State::painted`, the other forms' instances,
  `Tiles::take`), (3) filling the card's buffers, (4) issuing the scene and
  issuing the panel, (6) the shadow map when it is redrawn, and the rest;
- (5) the card's own time for the shadow map, the scene and the panel,
  from OpenGL timer queries (`GL_TIME_ELAPSED`);
- the bricks and triangles drawn and the draw calls, the builds and joins
  that came from other threads, and the time from a change of the edited
  form to its bricks being drawn.

With the variable unset, timing costs a test of an `Option` at each stage
and three additions a draw call. It is an environment variable and not a
cargo feature so that the user's own build measures on their machine, and
each branch of the plan is measured by the same switch.

A script drove a hidden editor (`--claude --hidden --port 0 --size
1920x1080`) over MCP through the phases of each scene: **still** (5 s,
the whole form in view), **fly** (eight one-second legs round it at the
distance it is seen whole from), **skim** (a Landscape only: four
two-second legs low over it), **close** (a tree, from inside its crown)
and **brush** (a Landscape only: 20 strokes 0.4 s apart, each an Alt +
click and a drag of three frames, through the editor's own mouse handling,
the `pointer` tool). Not `add_pull_point`, which builds the lawn once
more in the frame it is called in to check the touch, which the player's
click does not.

A **frame** here is the larger of the processor's time and the card's
for it, since the two work at once: the frame is late when either is over
16.7 ms. A hidden editor waits on the system's timer between frames, which
on Windows wakes 15.6 ms or 31 ms later, so the time between frames says
nothing and is not used. Each stage is given in ms with its share of the
processor's frame; the card's stages are in ms.

Three things had to be put right before the figures meant anything:

- A timer query is ended when the driver reaches the end command. A
  hidden editor never swaps buffers, which is what sends a window's
  commands, so the panel's query ran on through the wait for the next
  frame and was timed at 16 to 30 ms. Timing now flushes after each query.
- At 60 frames a second a card with little to do runs at a lower clock. The
  card's times are given as the card runs at 60 frames a second (paced);
  `BRICKLOFT_FRAME_TIMES_UNPACED` draws flat out, to see what it can do.
  The two differ by under a millisecond in these scenes (14.2 ms flat out
  and 14.9 ms paced for the large Blades lawn).
- Every frame of a Landscape too large to keep whole (over 192 MB kept,
  `brickloft_core::grass::kept`) laid the lawn out again to ask how far it
  had grown: 100 to 130 ms a frame, still or not, for the lawn 1000 by
  800 in Blades and 57 ms for the one in Plates. That was a defect and is
  fixed (`State::note_reach`, once a build; the test
  `a_frame_with_nothing_new_lays_no_large_lawn_out_again`). The figures
  below are after the fix.

### The scenes at a glance

| Scene | Bricks | Triangles drawn | Still: median / 1% | Flying: median / 1% | Brushing: median / 1% | Touch to screen: median / most | Bottleneck |
|---|---|---|---|---|---|---|---|
| Oak, 6 times its size | 383,915 | 8.0 M | 6.5 / 9.6 | 6.9 / 12.4 | | | the card |
| Pine, 6 times its size | 120,773 | 2.3 M | 5.5 / 14.7 | 5.8 / 7.3 | | | the card |
| Blades, 1000 by 800 | 1,573,189 | 34.0 M | 14.9 / 15.3 | 14.9 / 16.6 | 21.4 / 523 | 1,097 / 3,525 | the card; brushing, the processor (colouring, the build) |
| Blades, 600 by 480 | 576,478 | 12.5 M | 6.3 / 8.6 | 6.3 / 7.8 | 8.0 / 143 | 138 / 566 | the card; brushing, the processor (colouring) |
| Plates, 1000 by 800 | 2,267 | 0.05 M | 1.2 / 2.7 | 1.2 / 5.2 | 5.1 / 163 | 570 / 3,756 | the build |
| Plates, 600 by 480 | 1,103 | 0.03 M | 1.1 / 2.8 | 1.2 / 2.9 | 3.1 / 55 | 58 / 367 | the build |
| Smooth union, sphere r 150 in oak 3x | 162,090 | 3.3 M | 6.2 / 17.9 | 3.7 / 18.8 | | join 2.9 to 3.8 s | the join (core), then colouring it |
| Smooth union, sphere r 60 in oak 3x | 154,208 | 3.2 M | 5.9 / 16.7 | 5.9 / 11.5 | | join 29 to 32 ms | the card |
| Lawn 300 by 240 (comparison) | 150,510 | 3.3 M | 2.2 / 3.4 | 3.9 / 7.7 | 6.1 / 65 | 50 / 196 | the card; brushing, the processor |
| Oak 6x on Blades 1000 by 800 | 1,957,238 | 42.0 M | 19.1 / 20.2 | 19.1 / 21.4 | | | the card |

Frames in ms, paced at 60 a second; the slowest 1% is the 99th
percentile. Still and flying, every scene but the last two lawns' and the
two together is well inside a frame; the card does nearly all the work,
and the processor spends 1.2 to 2.5 ms, most of it laying out the panel.

### Each scene, stage by stage

Each table's columns are the phases; each stage's time is a mean over the
phase's frames, with its share of the processor's frame.

#### An oak six times its usual size, 660 tall, 372 across

| | still | fly | close |
|---|---|---|---|
| Frame, median (ms) | 6.5 | 6.9 | 6.7 |
| Frame, slowest 1% (ms) | 9.6 | 12.4 | 9.4 |
| Card, median / 1% | 6.5 / 9.6 | 6.9 / 11.6 | 6.7 / 9.4 |
| Panel and input | 0.69 (38%) | 0.69 (41%) | 0.75 (46%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 4. Issuing the scene | 0.55 (30%) | 0.49 (29%) | 0.42 (25%) |
| 4. Issuing the panel | 0.35 (19%) | 0.29 (17%) | 0.31 (19%) |
| Other | 0.23 (13%) | 0.22 (13%) | 0.15 (9%) |
| 5. Card: scene | 6.77 | 6.93 | 6.74 |
| 5. Card: panel | 0.01 | 0.01 | 0.01 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 |
| Bricks drawn | 383,915 | 383,915 | 366,781 |
| Triangles drawn | 8.0 M | 8.0 M | 7.6 M |
| Draw calls | 321 | 321 | 262 |

**Bottleneck:** The card: drawing the scene, 6.8 ms of a 6.5 to 6.9 ms frame. The processor is idle for most of the frame. The frame the finished build is put on screen takes 80 ms: colouring 25, sorting into tiles 16, filling the buffers 32.

#### A pine six times its usual size, 840 tall, 216 across

| | still | fly | close |
|---|---|---|---|
| Frame, median (ms) | 5.5 | 5.8 | 6.2 |
| Frame, slowest 1% (ms) | 14.7 | 7.3 | 49.3 |
| Card, median / 1% | 5.5 / 9.5 | 5.8 / 6.9 | 6.2 / 28.9 |
| Panel and input | 0.95 (31%) | 0.75 (54%) | 1.40 (17%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.01 (0%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 4. Issuing the scene | 0.29 (9%) | 0.25 (18%) | 0.25 (3%) |
| 4. Issuing the panel | 0.54 (18%) | 0.32 (23%) | 0.49 (6%) |
| Other | 1.27 (42%) | 0.07 (5%) | 5.88 (73%) |
| 5. Card: scene | 5.66 | 5.71 | 7.13 |
| 5. Card: panel | 0.06 | 0.06 | 0.40 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 |
| Bricks drawn | 120,773 | 120,773 | 120,773 |
| Triangles drawn | 2.3 M | 2.3 M | 2.3 M |
| Draw calls | 116 | 116 | 116 |

**Bottleneck:** The card, 5.7 ms. Close up, one frame took 90 ms in Other, on the first frame after the camera jumped; it was not seen again.

#### A Landscape in Blades, 1000 by 800 cells

| | still | fly | skim | brush |
|---|---|---|---|---|
| Frame, median (ms) | 14.9 | 14.9 | 8.7 | 21.4 |
| Frame, slowest 1% (ms) | 15.3 | 16.6 | 14.9 | 522.6 |
| Card, median / 1% | 14.9 / 15.2 | 14.9 / 16.6 | 8.7 / 14.9 | 21.3 / 49.1 |
| Panel and input | 0.77 (51%) | 0.84 (57%) | 0.94 (61%) | 3.25 (6%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 20.08 (36%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 27.22 (49%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.71 (1%) |
| 4. Issuing the scene | 0.29 (19%) | 0.27 (18%) | 0.21 (13%) | 0.59 (1%) |
| 4. Issuing the panel | 0.27 (18%) | 0.26 (18%) | 0.32 (21%) | 0.75 (1%) |
| Other | 0.18 (12%) | 0.09 (6%) | 0.07 (5%) | 2.98 (5%) |
| 5. Card: scene | 14.84 | 14.97 | 9.07 | 21.32 |
| 5. Card: panel | 0.03 | 0.03 | 0.03 | 0.38 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 | 1.30 |
| Bricks drawn | 1,573,189 | 1,573,189 | 873,088 | 2,240,955 |
| Triangles drawn | 34.0 M | 34.0 M | 18.9 M | 48.5 M |
| Draw calls | 140 | 140 | 70 | 193 |
| Touch to screen, median / most (ms) |  |  |  | 1097 / 3525 |

**Bottleneck:** Still and flying: the card, 14.9 ms of a 16.7 ms frame for 34 million triangles. Brushing: the processor. A touch's frames take 400 to 500 ms: building and the lawn's edge in the frame 150 to 200 ms, colouring every brick 160 to 240 ms, sorting into tiles 42 ms. A touch takes 1.1 s to show, and up to 3.5 s.

#### A Landscape in Blades, 600 by 480 cells

| | still | fly | skim | brush |
|---|---|---|---|---|
| Frame, median (ms) | 6.3 | 6.3 | 4.1 | 8.0 |
| Frame, slowest 1% (ms) | 8.6 | 7.8 | 16.3 | 143.2 |
| Card, median / 1% | 6.3 / 7.9 | 6.3 / 7.6 | 4.0 / 16.3 | 8.0 / 16.3 |
| Panel and input | 0.83 (54%) | 0.73 (52%) | 0.90 (55%) | 1.21 (8%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 3.22 (22%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 8.01 (54%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.35 (2%) |
| 4. Issuing the scene | 0.34 (22%) | 0.33 (24%) | 0.21 (13%) | 0.69 (5%) |
| 4. Issuing the panel | 0.24 (16%) | 0.25 (18%) | 0.30 (18%) | 0.34 (2%) |
| Other | 0.12 (8%) | 0.09 (7%) | 0.22 (14%) | 0.84 (6%) |
| 5. Card: scene | 6.36 | 6.19 | 4.17 | 8.05 |
| 5. Card: panel | 0.03 | 0.03 | 0.06 | 0.03 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 | 0.74 |
| Bricks drawn | 576,478 | 576,478 | 279,496 | 834,926 |
| Triangles drawn | 12.5 M | 12.5 M | 6.0 M | 18.1 M |
| Draw calls | 180 | 180 | 80 | 237 |
| Touch to screen, median / most (ms) |  |  |  | 138 / 566 |

**Bottleneck:** Still and flying: the card, 6.3 ms. Brushing: the processor, of which colouring every brick (built to drawn) is more than half and the build a fifth.

#### A Landscape in Plates, 1000 by 800 cells

| | still | fly | skim | brush |
|---|---|---|---|---|
| Frame, median (ms) | 1.2 | 1.2 | 2.5 | 5.1 |
| Frame, slowest 1% (ms) | 2.7 | 5.2 | 8.2 | 163.3 |
| Card, median / 1% | 0.9 / 2.6 | 0.9 / 2.7 | 2.4 / 4.5 | 4.8 / 15.3 |
| Panel and input | 0.82 (65%) | 0.78 (64%) | 1.15 (60%) | 1.63 (9%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.01 (0%) | 12.76 (71%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.33 (2%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.27 (2%) |
| 4. Issuing the scene | 0.06 (5%) | 0.05 (4%) | 0.07 (3%) | 0.38 (2%) |
| 4. Issuing the panel | 0.27 (22%) | 0.25 (20%) | 0.39 (21%) | 0.72 (4%) |
| Other | 0.09 (8%) | 0.13 (11%) | 0.29 (15%) | 1.83 (10%) |
| 5. Card: scene | 0.87 | 0.91 | 2.21 | 4.45 |
| 5. Card: panel | 0.11 | 0.12 | 0.13 | 0.49 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 | 0.28 |
| Bricks drawn | 2,267 | 2,267 | 2,267 | 40,125 |
| Triangles drawn | 0.1 M | 0.1 M | 0.1 M | 0.9 M |
| Draw calls | 2 | 2 | 2 | 50 |
| Touch to screen, median / most (ms) |  |  |  | 570 / 3756 |

**Bottleneck:** Drawing costs nothing here: a flat lawn of plates is 2,267 large bricks. Brushing: the build, 100 to 300 ms a touch on its own thread and 12.8 ms a frame on average on the window's. A touch takes 570 ms to show, and up to 3.8 s.

#### A Landscape in Plates, 600 by 480 cells

| | still | fly | skim | brush |
|---|---|---|---|---|
| Frame, median (ms) | 1.1 | 1.2 | 1.4 | 3.1 |
| Frame, slowest 1% (ms) | 2.8 | 2.9 | 4.2 | 55.3 |
| Card, median / 1% | 1.1 / 2.8 | 0.2 / 1.5 | 1.1 / 2.8 | 2.4 / 6.2 |
| Panel and input | 0.75 (64%) | 0.80 (68%) | 0.87 (66%) | 1.03 (18%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 3.21 (57%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.14 (3%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.18 (3%) |
| 4. Issuing the scene | 0.06 (5%) | 0.06 (5%) | 0.05 (4%) | 0.28 (5%) |
| 4. Issuing the panel | 0.26 (23%) | 0.26 (22%) | 0.30 (23%) | 0.33 (6%) |
| Other | 0.10 (8%) | 0.05 (5%) | 0.10 (7%) | 0.40 (7%) |
| 5. Card: scene | 1.05 | 0.48 | 1.16 | 2.02 |
| 5. Card: panel | 0.14 | 0.09 | 0.08 | 0.15 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 | 0.15 |
| Bricks drawn | 1,103 | 1,103 | 1,103 | 19,204 |
| Triangles drawn | 0.0 M | 0.0 M | 0.0 M | 0.5 M |
| Draw calls | 2 | 2 | 2 | 48 |
| Touch to screen, median / most (ms) |  |  |  | 58 / 367 |

**Bottleneck:** Brushing: the build, 3.2 ms a frame on average and 25 to 150 ms a touch on its own thread.

#### A Smooth union: a solid sphere of radius 150 in the crown of an oak three times its usual size

| | join | still | fly | move |
|---|---|---|---|---|
| Frame, median (ms) | 6.0 | 6.2 | 3.7 | 5.8 |
| Frame, slowest 1% (ms) | 16.6 | 17.9 | 18.8 | 40.7 |
| Card, median / 1% | 5.9 / 14.2 | 6.2 / 7.6 | 3.3 / 5.1 | 5.6 / 10.8 |
| Panel and input | 22.13 (77%) | 0.77 (19%) | 0.80 (18%) | 4.07 (31%) |
| 1. Build (core) | 0.71 (2%) | 0.69 (17%) | 0.72 (16%) | 0.71 (5%) |
| 2. Built to drawn | 2.59 (9%) | 0.00 (0%) | 0.00 (0%) | 3.73 (29%) |
| 3. Filling buffers | 0.58 (2%) | 0.00 (0%) | 0.00 (0%) | 0.72 (6%) |
| 4. Issuing the scene | 0.38 (1%) | 0.37 (9%) | 0.35 (8%) | 0.44 (3%) |
| 4. Issuing the panel | 0.30 (1%) | 0.31 (8%) | 0.32 (7%) | 0.40 (3%) |
| Other | 2.19 (8%) | 1.82 (46%) | 2.21 (50%) | 2.87 (22%) |
| 5. Card: scene | 6.39 | 5.11 | 3.13 | 5.73 |
| 5. Card: panel | 0.07 | 0.04 | 0.03 | 0.08 |
| 6. Card: shadow map | 0.14 | 0.00 | 0.00 | 0.09 |
| Bricks drawn | 162,090 | 181,481 | 181,481 | 162,090 |
| Triangles drawn | 3.3 M | 3.8 M | 3.8 M | 3.3 M |
| Draw calls | 58 | 58 | 58 | 58 |

**Bottleneck:** The join, in the core: 2.9 and 3.8 s on another thread, the forms drawn apart meanwhile. The frame the join arrives in then takes 0.7 to 0.85 s on the window's thread, nearly all of it colouring the join's bricks (`State::painted`, 577 and 686 ms). Drawing the joined forms is 5 to 6 ms of the card.

#### A Smooth union: a solid sphere of radius 60 in the crown of the same oak

| | join | still | fly | move |
|---|---|---|---|---|
| Frame, median (ms) | 5.7 | 5.9 | 5.9 | 5.9 |
| Frame, slowest 1% (ms) | 8.4 | 16.7 | 11.5 | 12.3 |
| Card, median / 1% | 5.7 / 8.4 | 5.9 / 6.6 | 5.9 / 6.3 | 5.9 / 6.0 |
| Panel and input | 3.60 (63%) | 0.67 (26%) | 0.69 (22%) | 2.83 (35%) |
| 1. Build (core) | 0.51 (9%) | 0.50 (19%) | 0.64 (21%) | 0.63 (8%) |
| 2. Built to drawn | 0.54 (9%) | 0.00 (0%) | 0.00 (0%) | 1.78 (22%) |
| 3. Filling buffers | 0.37 (7%) | 0.00 (0%) | 0.00 (0%) | 1.21 (15%) |
| 4. Issuing the scene | 0.34 (6%) | 0.33 (13%) | 0.33 (11%) | 0.33 (4%) |
| 4. Issuing the panel | 0.30 (5%) | 0.25 (10%) | 0.26 (8%) | 0.37 (5%) |
| Other | 0.07 (1%) | 0.82 (32%) | 1.16 (38%) | 0.98 (12%) |
| 5. Card: scene | 5.93 | 5.89 | 5.91 | 5.86 |
| 5. Card: panel | 0.06 | 0.05 | 0.05 | 0.05 |
| 6. Card: shadow map | 0.08 | 0.00 | 0.00 | 0.15 |
| Bricks drawn | 154,208 | 154,208 | 154,208 | 154,034 |
| Triangles drawn | 3.2 M | 3.2 M | 3.2 M | 3.2 M |
| Draw calls | 58 | 58 | 58 | 58 |

**Bottleneck:** The card, 5.9 ms. The join took 29 and 32 ms and was waited for in the frame.

#### For comparison: the lawn 300 by 240 measured under a touch of the brush on a lawn

| | still | fly | skim | brush |
|---|---|---|---|---|
| Frame, median (ms) | 2.2 | 3.9 | 3.4 | 6.1 |
| Frame, slowest 1% (ms) | 3.4 | 7.7 | 9.3 | 65.2 |
| Card, median / 1% | 2.2 / 3.3 | 3.8 / 6.1 | 3.3 / 9.3 | 6.1 / 11.0 |
| Panel and input | 0.85 (67%) | 0.83 (62%) | 0.91 (64%) | 1.12 (18%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 1.54 (25%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 2.26 (36%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.37 (6%) |
| 4. Issuing the scene | 0.09 (7%) | 0.09 (7%) | 0.07 (5%) | 0.17 (3%) |
| 4. Issuing the panel | 0.27 (21%) | 0.29 (22%) | 0.30 (21%) | 0.33 (5%) |
| Other | 0.05 (4%) | 0.13 (10%) | 0.13 (9%) | 0.35 (6%) |
| 5. Card: scene | 2.33 | 3.72 | 3.66 | 6.01 |
| 5. Card: panel | 0.05 | 0.08 | 0.10 | 0.11 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.00 | 0.48 |
| Bricks drawn | 150,510 | 150,510 | 112,681 | 222,178 |
| Triangles drawn | 3.3 M | 3.3 M | 2.4 M | 4.8 M |
| Draw calls | 20 | 20 | 15 | 33 |
| Touch to screen, median / most (ms) |  |  |  | 50 / 196 |

**Bottleneck:** Still and flying: the card, 2.2 to 3.9 ms. Brushing: the processor, colouring and the build. It is 150,510 bricks and not 86,000, since a Landscape now grows a slope round its points.

#### Several side by side: the oak six times its size standing on the Blades Landscape 1000 by 800

| | still | fly | skim | still 2 | fly 2 |
|---|---|---|---|---|---|
| Frame, median (ms) | 13.3 | 13.3 | 8.7 | 19.1 | 19.1 |
| Frame, slowest 1% (ms) | 14.2 | 13.8 | 20.6 | 20.2 | 21.4 |
| Card, median / 1% | 13.3 / 14.1 | 13.3 / 13.8 | 8.7 / 20.6 | 19.1 / 20.2 | 19.1 / 21.4 |
| Panel and input | 0.73 (49%) | 0.75 (56%) | 7.10 (79%) | 0.54 (38%) | 0.55 (39%) |
| 1. Build (core) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 2. Built to drawn | 0.00 (0%) | 0.00 (0%) | 0.40 (4%) | 0.00 (0%) | 0.00 (0%) |
| 3. Filling buffers | 0.00 (0%) | 0.00 (0%) | 0.68 (8%) | 0.00 (0%) | 0.00 (0%) |
| 4. Issuing the scene | 0.28 (19%) | 0.27 (20%) | 0.27 (3%) | 0.56 (40%) | 0.52 (37%) |
| 4. Issuing the panel | 0.27 (18%) | 0.26 (20%) | 0.41 (5%) | 0.25 (18%) | 0.28 (20%) |
| Other | 0.20 (14%) | 0.05 (4%) | 0.10 (1%) | 0.06 (4%) | 0.06 (4%) |
| 5. Card: scene | 13.49 | 13.28 | 10.38 | 19.20 | 19.31 |
| 5. Card: panel | 0.03 | 0.03 | 0.03 | 0.01 | 0.01 |
| 6. Card: shadow map | 0.00 | 0.00 | 0.18 | 0.00 | 0.00 |
| Bricks drawn | 1,573,189 | 1,573,189 | 953,193 | 1,957,238 | 1,957,238 |
| Triangles drawn | 34.0 M | 34.0 M | 20.6 M | 42.0 M | 42.0 M |
| Draw calls | 140 | 140 | 75 | 326 | 326 |

**Bottleneck:** The card: 19.1 ms for 42 million triangles, under 60 frames a second. Still and fly are the lawn alone; still 2 and fly 2 are both forms. Adding the oak took one frame of 4.8 s: the MCP call building it (3.9 s), and the lawn, no longer the form being edited, given to the card through three-d's instanced mesh (393 ms) and coloured again (121 ms).

### What the card is limited by

The same scenes flat out, at 1920 by 1080 and at 3840 by 2160 (four
times the pixels), card's median time for the scene, in ms:

| Scene | Triangles | 1920 by 1080 | 3840 by 2160 |
|---|---|---|---|
| Lawn 300 by 240, still | 3.3 M | 2.05 | 2.26 |
| Oak 6 times its size, still | 8.0 M | 4.2 | 4.4 |
| Blades 1000 by 800, still | 34.0 M | 14.2 | 14.9 |

Four times the pixels costs the card 5 to 10% more. The card is limited
by the triangles it is given, about 2.4 million a millisecond, and not by
the pixels it fills, so the overlapping blades cost little for their
overlap and the window's multisampling (4 samples; the hidden canvas has
none) will change these figures little. A brick is drawn as 21.6
triangles on average, non-indexed (`draw_arrays_instanced`, three
vertices a triangle), and every face of every brick is drawn.

### The frame a large change lands in

What a change costs grows with the form, and it all falls in one frame:

| Change | Frame | Of it |
|---|---|---|
| The oak 6 times its size put on screen | 80 ms | colouring 25, tiles 16, buffers 32, the card's shadow map 5 |
| The Blades lawn 1000 by 800 put on screen | 931 ms | the build stage 292 (the lawn laid out again for its edge, among it), colouring 270, tiles 82, buffers 269, card 154 |
| A stroke on it, each frame of it | 400 to 500 ms | the build stage 150 to 200 (the same), colouring 160 to 240, tiles 42 |
| The big Smooth union's join arriving | 690 to 850 ms | colouring the join 577 to 686, the other forms' instances 76 to 115 |
| The oak added beside the Blades lawn | 4.8 s | the MCP call building the oak 3.9 s, the lawn made an other form: three-d's instanced mesh 393 ms, colouring 121 ms, its shadow 114 ms of the card |

The lawn's edge is asked of a lawn too large to keep whole once a build
now, but that once still lays the lawn out again on the window's thread,
100 ms or more for every touch of the large lawn.

### Other things found

- Bricks seen through, water and glass, are drawn by three-d's
  `InstancedMesh`, which sorts every instance by its distance from the
  camera and gives the card all of them again whenever the camera moves.
  In a first run whose colours made a lawn's 150,118 bricks see-through,
  issuing the scene took 17.7 ms of the processor at every frame of
  flying, and 0.08 ms still.
- Issuing the drawing costs the processor 0.1 to 0.6 ms a frame in every
  scene, with 2 to 326 draw calls. Laying out the panel costs more, 0.7 to
  1 ms a frame.
- The form being edited is already drawn only in the tiles the camera can
  see (`Bricks::draw`): skimming low over the large lawn drew 873,000 of
  its 1.57 million bricks.
- The 1% of the still and flying frames of the trees and unions, 10 to
  18 ms where the median is 6, are single frames of the processor's, in
  Other or the panel, and not the card.

## Large forms, and the chunked volume

Step 0 left three slow things in the core: the Smooth union of a large
sphere in an oak three times its size (2.9 to 3.8 s in the editor), large
trees (0.55 to 2.0 s), and every touch on a lawn too large to keep (0.23
to 0.87 s). This section is where their time went, measured before
anything was changed, what was changed, and the chunked volume that came
of it.

### Where the time went

Timers were put round each stage for the purpose and taken out again. The
forms are the step 0 scenes, built as the editor builds them
([core/examples/large.rs](../core/examples/large.rs), `cargo run --release
-p brickloft-core --example large -- join`). The machine was running two
other agents' builds throughout, at 100% load, so every time is two to
four times what an idle desktop gives; the shares are what count.

**The Smooth union of a sphere of radius 150 in the oak three times its
size** took 10.8 s on 16 threads and 12.7 s on one. Of that:

| Stage | 16 threads | 1 thread |
|---|---|---|
| Fitting the join afresh (`refit`: the zone, its samples, the fit) | 0 | 0 |
| Giving up room (`give_up_room`) | 13,063 ms | 16,788 ms |
| The rest (boxes, order, copying the pieces) | about 60 ms | about 140 ms |

None of it is sampling a distance function. A tree's bricks carry the
colour of the part they are of, so a tree is joined by cutting alone, as a
pattern is (`clusters` in [core/src/blend.rs](../core/src/blend.rs)): no
zone is fitted. The sphere is built at brick size 3, as 2,440 bricks, most
of them large blocks; the oak at size 2, as 151,794. The sphere is the
joined form, so it gives up the room it shares with the oak. Each of its
blocks that an oak brick reaches is gone through cell by cell over the part
the oak reaches, and each cell was compared with every oak brick that
reaches the block, which is thousands of them for a block in the crown.
The sphere is 14 million cells. The result is 3,253,451 pieces, nearly all
of them single cubes left for the editor to join by colour.

The sphere of radius 60 took 52 to 58 ms, 37 to 45 of them giving up room.

**Large trees.** The oak three times its size (brick size 2, 151,794
bricks) and six times (brick size 3, 384,049 bricks), measured:

| Stage | 3x, 16 threads | 3x, 1 thread | 6x, 16 threads | 6x, 1 thread |
|---|---|---|---|---|
| Growing the tree and filing its parts (the solid) | 80 | 81 | 138 | 129 |
| Choosing each cell's brick (`classify`): sampling | 544 | 3,257 | 1,304 | 9,504 |
| Dropping spikes | 4 | 4 | 10 | 13 |
| Stretching ramps | 38 | 141 | 304 | 2,786 |
| Merging | 13 | 12 | 31 | 32 |
| Colouring | 56 | 221 | 156 | 883 |
| Whole build | 739 | 3,719 | 1,947 | 13,352 |

The surface cells sampled were 575,807 and 1,426,394: 64 samples each, at
about 100 ns a sample. Sampling is 70 to 88% of a tree's time, and nearly
all of it is at cells the surface passes through. The blocks of 8 cells
already skip the empty and solid space round a tree with one sample each.

**The lawn 1000 by 800** (the step 0 lawn with its first two strokes, a
dig that drains the sloped edge and a hill), kept whole for the purpose,
past `kept::MOST_BYTES`:

| What is kept | MB |
|---|---|
| The ground, with the touches it was made from | 83 |
| Each tile's piece of ground, with a margin round it | 152 |
| The tiles' bricks | 52 |
| The last lawn built, all its bricks again | 52 |
| The water | 0 |
| All of it, 1,596 tiles | 341 |

A hill touched far from the edge took 1.21 s laid from nothing, which is
what the editor does now since nothing is kept, and 117 ms from what was
kept, laying 8 tiles. Keeping pays tenfold. The tiles' pieces of ground
are the largest part: each tile keeps the ground of its cells and of a
margin round them, and the margins overlap.

### What the profile says for chunks

- The join's time is the cutting of one set of bricks by another, not
  sampling. What it lacked is a table of which cells the other form's
  bricks take: with one, each cell is one look-up.
- A tree's time is its samples at the surface. Chunks save nothing on a
  build from nothing: the 8-cell blocks already skip the empty and solid
  space, and every setting of a tree (seed, size, kind) grows a new tree,
  so there is no part of the old one to keep.
- The lawn is already in chunks: its tiles are 32 cells square, kept in a
  hash map and laid again only where the ground they were laid from
  changed. What it needs is to keep them in less memory.

### The join: a table of the cells taken

`give_up_room` in [core/src/blend.rs](../core/src/blend.rs) now marks the
cells the other forms' bricks take in a table of one flag a cell, over the
part of the block they reach, brick by brick, and then looks each cell up
once. The cells are gone through in the same order and the same ones are
kept, so the pieces are the same, in the same order: their print is
`20c93bbc6f2487ab` before and after (`cargo run --release -p
brickloft-core --example large -- join`).

| Join | Before, 16 threads / 1 | After, 16 threads / 1 |
|---|---|---|
| Sphere of radius 150 in the oak 3x | 10.8 to 15.0 s / 11.8 to 12.7 s | 184 ms / 197 ms |
| Sphere of radius 60 in the oak 3x | 58 to 75 ms / 52 to 64 ms | 12 ms / 12 ms |

Both on the busy machine. The test
`a_large_sphere_in_a_large_tree_is_joined_quickly` builds the first and
asks the faster of two joins to be under 1.5 s; with the old loop it took
10.5 s. What is left is mostly making the 3,253,451 pieces, nearly all
single cubes: the editor joins them by colour, which step 0 found to be
577 to 686 ms of the frame the join lands in. Joining them into blocks in
the core would change what the core returns, and is left for the editor's
round on colouring.

A chunked table (the volume below) was the other way to hold the flags.
It was not used here: the cells looked at are the part of one block the
other bricks reach, already a box, filled once and read once in order, and
a flat array of it is the least work there is.

### The chunked volume

[core/src/volume.rs](../core/src/volume.rs) holds a solid sampled into
chunks of 16 cells a side, in a hash map: a chunk wholly outside is not
kept, one wholly inside is one value, and one the surface crosses keeps
each cell's brick and the samples of its crossed cells. A chunk is
classified by the cell-by-cell fitter's own `classify` over the chunk's
box, which is two of its blocks of 8 each way and lined up with them, so
it sees the same blocks and asks the solid at the same places. The chunks
are classified side by side on threads, and `Volume::fit` runs the passes
that join cells into bricks over all of them at once, so no brick is cut
at a chunk's face and the bricks are `fit_volume`'s, brick for brick
(`a_volume_fits_as_the_cell_by_cell_fitter_does`, on a sphere, a thin
shell, a torus and rolling ground, on one, three and all threads).
`Volume::resample` samples again only the chunks that meet a box, as a
stroke does (`Stroke::reach`).

Measured with `cargo run --release -p brickloft-core --example large --
volume`, on the busy machine, 16 threads:

| Scene | Sampled whole | A stroke | Joining the cells into bricks | `fit_volume` from nothing |
|---|---|---|---|---|
| Rolling ground 384 by 384 by 64, a bore 6 across through it | 62 ms | 16 chunks, 4.3 ms | 194 ms | 297 ms |
| The oak 6x, at its brick size 3 | 1,117 ms | | | 1,856 ms |

A stroke samples in a fifteenth of the time of the whole ground. What is
left of a stroke is joining the cells into bricks, over the whole box: on
ground, where the samples are cheap, that is two thirds of a fit. For
the caves the passes will have to run over the chunks a stroke reached
and a margin of them, as the lawn lays only its touched tiles; a ramp or
block may run 80 cells, so the margin is not one chunk, and that is the
next step. The test `a_stroke_on_a_large_ground_is_sampled_quickly` asks
a stroke's sampling to be under an eighth of the whole's.

Where the volume is not used, and why:

- **The join.** Its time was cutting one set of bricks by another, and a
  flat table of the block being cut is less work than a chunked one (see
  above).
- **A tree.** A tree is built whole at every change of a setting, and
  sampling in chunks is the same samples as in blocks: 1,117 ms in chunks
  against 1,304 ms for the fitter's `classify` in the profile, the same
  within the machine's noise. The passes then cost what they cost.
- **The lawn.** It is laid column by column, by rule, and never sampled;
  its tiles of 32 cells are already its chunks (see below).

### The large lawn

A lawn is already kept in chunks: tiles of 32 cells square in a hash map,
each laid again only when the ground it was laid from has changed
([core/src/grass/kept.rs](../core/src/grass/kept.rs)). What kept the lawn
1000 by 800 from being kept was memory, and most of it was the tiles'
pieces of ground: each kept the ground of its own cells and of a margin
round them, and the margins overlap.

Two changes:

- **A piece of ground for each tile's own cells.** The ground of the last
  build is kept a tile at a time, and a tile's ground, margin and all, is
  compared with the pieces of it and its neighbours. A build cuts new
  pieces for the tiles it lays; a tile it does not lay was found the same
  over its margin, which holds its own cells, so its piece is still right.
  The pieces were 152 MB and are 53.
- **Kept a part at a time, not all or nothing.** A lawn over
  `kept::MOST_BYTES` gives up the last lawn built whole first (its bricks
  are the tiles' again), then its tiles, then everything, where it gave up
  all of them at once (`Lawn::trimmed`). And the limit is 256 MB, from
  192: the lawn above is 190 MB without the last lawn whole and 243 with
  it, and one with more water or reeds would not have fitted under 192.

The bricks are the same: the pinned lawn prints, the plated tests and the
tests that build a lawn touch by touch and compare it with the lawn built
whole pass unchanged. The touches, built as the editor builds them
(`cargo run --release -p brickloft-core --example large -- lawn`), each
from the build before, on the busy machine:

| Touch on the lawn 1000 by 800 | Before | After |
|---|---|---|
| A hill far from the edge, and back | 635 to 1,617 ms | 128 to 160 ms |
| A dig as deep as the deepest, and back | 1,274 to 1,460 ms | 149 to 163 ms |
| What is kept | nothing (341 MB, over 192) | 243 MB |

`the_largest_lawn_keeps_its_tiles_and_a_touch_lays_only_its_own` checks
that the lawn is kept, that a touch lays at most 9 of its 1,596 tiles,
and that it is under a third of the whole lawn's time.

A dig deeper than any before still lowers the foot of the whole lawn and
lays every tile, as it always has. The editor then gives every brick its
colour again (step 0: 160 to 240 ms for this lawn), which is the editor's.

### Branch A, step 1: only the work a change asks for

Measured on 2026-11-20 as step 0 was (release, hidden, 1920 by 1080,
`BRICKLOFT_FRAME_TIMES`), with the step 0 scripts. What changed:

- The form being edited is kept by tile as it was built, before it is
  coloured (`tiles::Parts`), and only the tiles whose built bricks
  changed are coloured (`state::Painter`, `State::own_painter`); all of
  them where the paint changed. A brick's colour goes by the brick, its
  shade and the paint alone, so a tile coloured alone is coloured as it
  would be with the whole (the test
  `colouring_a_tile_at_a_time_is_colouring_the_whole`).
- The tiles are compared as the bricks come, and a tile is copied only
  from its first brick that differs: taking the lawn of 130,000 bricks
  (the measurement `how_long_taking_a_lawn_is`) went from 2.0 ms to 0.8.
- A form that grows keeps its tiles' side up to twice the most tiles, so
  a touch that grows a lawn past a tile's edge no longer makes every tile
  new.
- The coloured tiles are given to the card 6 ms' worth a frame
  (`OWN_FILL_MS`), not all in one frame.
- `State::painted` colours only the forms whose set is made again, and
  puts each brick straight into a list sized for them all, with no list
  of its own for each brick.
- How far a lawn grew and where its edge is are asked of the ground the
  build kept (`brickloft_core::grass::Model::kept_ground`), and the lawn
  is no longer laid out again for them.
- What a join leaves of the bricks it cut is coloured and joined up on
  the join's own thread (`loose_joined`), not in the frame the join
  arrives in. (A form of more than 256 colours had its 257th colour
  drawn in its first; fixed on the way.)

| Scene | Before: brushing median / 1% | After | Before: touch to screen median | After | Before: the large change's frame | After |
|---|---|---|---|---|---|---|
| Blades, 600 by 480 | 8.0 / 143 | 7.9 / 29 | 138 | 67 | | |
| Blades, 1000 by 800 | 21.4 / 523 | 19.0 / 22 | 1,097 | 491 | 400 to 500 ms a touch | 60 to 180 ms where a build changes most tiles |
| Smooth union, sphere r 150 in oak 3x | | | | | 690 to 850 ms, the join arriving | 85 to 105 ms |

Still and flying are unchanged, as they should be: step 1 changes no
drawing.

What is left, and why:

- **The lawn's build itself got slower** after step 0, in the core: on
  2026-11-20, after the water13 merge, a touch that digs a large lawn
  deep is a build of 2 to 5 s for the Blades lawn 600 by 480 and 18 to 21
  s for the one 1000 by 800 (step 0: 0.14 to 0.66 s), and such a touch
  changes the bricks of most tiles (26 to 36 of 36 to 44 tiles), so the
  touch to screen's "most" is the build's. It is not in this branch.
- A build that changes most tiles of the lawn 1000 by 800 still costs one
  frame 60 to 180 ms: sorting it into tiles 27 to 47 ms, colouring 19 to
  31, taking the build 11, and up to 108 in Other, not yet found.
- The union's join arriving costs 85 to 105 ms: colouring the joined
  pieces 24 to 34 ms, and the other forms' sets through three-d's
  `InstancedMesh`, 13 to 18 ms making them and 37 to 47 filling them,
  which step 5 of the plan removes.

### Branch A, fewer triangles: indexed shapes, cubes of 24 corners, face bits

Measured on 2026-11-20 as step 0 was (release, hidden, 1920 by 1080,
`BRICKLOFT_FRAME_TIMES`, paced), with step 0's scripts, from
`brickloft-notes/opt-gl23/`. Other agents built and ran editors on the
same machine during the runs, so single figures can be off: the first
"before" run of the Blades lawn 1000 by 800 gave the card 34.7 ms, and
the same exe run again 14.9, as step 0 found. The "before" below is the
second run where there are two. Three changes, measured one at a time:

- **Indexed** (`bricks::indexed`): each shape of the edited form drawn by
  index, each corner once. A cube was 72 corners, one for each corner of
  its 24 triangles, and is 30.
- **Face bits** (`faces.rs`): six bits a brick for the faces no opaque
  neighbour covers wholly, worked out per tile against its tile and the
  tiles beside it. The vertex shader collapses the others, and a brick
  with none showing is left out. Format in
  [plan/rendering.md](plan/rendering.md#visible-face-bits-shared-by-both-branches).
- **Cubes of 24 corners** (`bricks::quads`): a cube's face is two
  triangles of its four corners, not four triangles from its middle, and
  `brick.frag` works out the face's rim from where across it the pixel
  is. The card's vertex work goes by corners, not triangles (the Vulkan
  branch's spike found the same, plan/rendering.md, "What the spike
  found"). This build also draws every other form through `bricks.rs`
  (step 4, below), which changes only the scenes of more than one form.

| Scene | Before: still / flying | Indexed | Indexed + face bits | Cubes of 24 corners, bits off | Before: brushing / touch | Indexed | + face bits | Cubes of 24 |
|---|---|---|---|---|---|---|---|---|
| Oak, 6 times its size | 5.9 / 6.6 (card 5.9) | 5.7 / 5.1 | 8.1 / 7.3 | 7.3 / 8.2 | | | | |
| Pine, 6 times its size | 7.7 / 3.2 | 2.4 / 3.0 | 2.6 / 1.9 | 2.6 / 2.4 | | | | |
| Blades, 1000 by 800 | 14.9 / 15.0 | 11.1 / 11.1 | 8.4 / 8.4 | **7.0 / 7.1** | 21.6 / 132 ms 1%, touch 1,175 median | 15.3 / 144, 493 | 13.8 / 428 | 10.7 / 89, 2,693 |
| Blades, 600 by 480 | 6.6 / 6.6 | 5.1 / 5.1 | 5.8 / 6.1 | 4.7 / 5.0 | 21.1 / 114, 306 | 7.1 / 42, 230 | 11.5 / 247, 464 | 6.2 / 37, 191 |
| Smooth union, sphere r 150 in oak 3x | 4.4 / 4.6 | 3.7 / 3.1 | 5.0 / 4.8 | 3.7 / 4.1 | | | | |
| Lawn 300 by 240 | 4.4 / 4.4 | | | 1.6 / 1.6 | 7.1 / 67, 84 | | | 5.6 / 49, 45 |
| Oak 6x on Blades 1000 by 800 | 20.2 / 20.1 | | | **9.2 / 9.9** | | | | |

Frames are the median of max(processor, card) in ms; brushing is median
/ slowest 1%, then the touch to screen's median in ms. The large lawn's
touch to screen is the core's build, 2 to 5 s for a deep dig (see
"Branch A, step 1"), and varies run to run with what else ran.

What it says:

- **Indexing saves most**: the large lawn's card from 14.9 ms to 11.1,
  the oak on the lawn from 20 to 9 with the cubes of 24 corners. The
  lawn is 7.0 ms now, the oak on it 9.2: both inside a frame with room.
- **The face bits hide 52% of the lawn's faces and 45% of the oak's,
  and leave out 6 to 8% of bricks** (the measurement `how_long_the_bits_take` in editor/examples/measure_editor),
  and took the large lawn's card from 11.1 ms to 8.4. But the vertex
  shader still works every corner of a collapsed face, so the gain is
  what the bricks left out save, and the oak gained nothing. They cost
  the processor at each change: some 3 ms a tile of 16,000 bricks to
  index and 4 to 10 to work out, on the window's thread with the
  machine shared, and as much again for the tiles beside it, and brushing's
  slowest 1% went from 143 ms to 428 on the large lawn. So they are off
  (`BRICKLOFT_FACE_BITS=1` turns them on) until they are worked out on
  another thread. The Vulkan branch's mesh shaders read the same bits,
  and there they pay: a face that is hidden is never emitted.
- **The pictures are the same** to within 0.1 to 0.5% of their pixels
  by more than 8 levels of 255 (the cubes' edge lines round a little
  differently), and to within 0.01 to 0.09% with the face bits on:
  `brickloft-notes/opt-gl23/{before,faces,after}-SCENE-VIEW.png`.

### Branch A, step 4: every form through the fast path

The other forms' solid bricks are drawn as the edited form's are: a
`bricks::Bricks` for each form, its grid's turn and its place one matrix,
its bricks kept by tile (`tiles::Tiles`) so that a change gives the card
only the tiles it changed, and studs drawn by the shader. They were
three-d's `InstancedMesh`, one for each shape holding every form's bricks
with a matrix each. A click on one says its form by its set (`Owner`).

| Scene | Before | After |
|---|---|---|
| Oak 6x on Blades 1000 by 800, still / flying (lawn another form) | 20.2 / 20.1 | 9.2 / 9.9 |
| Union r 150, the frame the join arrives: filling the other forms | 37 to 47 ms (step 1) | 23 ms |

Not done: the bricks seen through (water, glass, a form taken away) are
still three-d's `InstancedMesh`, which sorts every instance again at
every move of the camera (17.7 ms a frame for 150,000).

### Branch A, face bits off the window's thread

Measured on 2026-11-21 as step 0 was (release, hidden, 1920 by 1080,
`BRICKLOFT_FRAME_TIMES`, paced), with step 0's scripts, from
`brickloft-notes/gl30/`. Other agents ran editors on the same machine and
card throughout: with none of these runs going, the card was 24 to 41%
busy. So the card's figures move by 2 to 3 times between runs of the same
build (the Blades lawn 600 by 480, still: 26.1, 3.9 and 6.6 ms before);
where a scene was run more than once, each run is given. "Before" is
652006d, where the bits were off.

The visible-face bits (`faces.rs`) were worked out on the window's thread
as each tile was given to the card, which took brushing's slowest 1% of
frames from 143 ms to 428 on the large lawn, and so were off. Now
`shown.rs` works them out on a thread of its own and hands each tile back
with them, and they are on (`BRICKLOFT_FACE_BITS=0` turns them off):

- The frame loop hands every set's changed tiles to the thread, and gives
  the card what comes back, a few milliseconds' worth a frame, a group at
  a time (`Renderer::set_tile_shown`).
- A tile comes back with the new bits of the tiles beside it, in one
  group. Given first with every face and its bits after, a neighbour whose
  face it no longer covers would show a hole through it until they came.
- The thread takes every change that has come since it last looked, keeps
  only the last of each tile, and works out the tiles beside them once
  (first version: one change at a time, every neighbour again for each).
- A brick that is what it was (the same box and the same sides filled)
  keeps its bits unless a brick that changed, in its tile or another,
  touches it, found by the squares of ground 16 cells a side that changed
  bricks touch. A touch of the brush lays every tile it reaches out again
  but changes a small part of each. Each changed tile's covering faces are
  still indexed again whole, 7 ms or so a tile of the small lawn.
- Pictures for Claude wait until every tile handed over is back.

| Scene | Bricks drawn | Triangles drawn | Still: median / 1% | Flying: median / 1% | Brushing: median / 1% | Touch to screen: median / most |
|---|---|---|---|---|---|---|
| Oak, 6 times its size | 383,915 → 285,694 | 5.9 → 4.7 M | 4.9 / 9.9, 7.0 / 11.3, 5.4 / 8.5 → 4.4 / 9.4, 5.6 / 8.0, 5.3 / 7.4 | 5.1 / 10.1 → 7.2 / 9.6, 5.3 / 7.4 | | |
| Pine, 6 times its size | 120,773 → 111,675 | 2.0 → 1.9 M | 6.3 / 9.8 → 2.9 / 7.7 | 6.5 / 8.2 → 2.9 / 11.0 | | |
| Blades, 1000 by 800 | 1,573,189 → 1,476,928 | 22.6 → 21.5 M | 7.0 / 15.0, 8.1 / 29.5 → 6.7 / 7.3, 12.1 / 13.6 | 7.0 / 11.2, 8.1 / 10.1 → 6.5 / 12.2, 11.7 / 27.9 | 10.7 / 75.9, 16.4 / 74.8 → 13.3 / 84.8, 15.8 / 88.7 | 557 / 2,574, 525 / 2,648 → 264 / 10,986 |
| Blades, 600 by 480 | 576,478 → 541,328 | 8.3 → 7.9 M | 4.6 / 12.6, 6.6 / 9.4 → 3.7 / 5.6, 8.0 / 9.7, 6.5 / 15.7 | 3.7 / 9.7, 7.0 / 30.7 → 3.7 / 7.6, 8.2 / 9.6 | 6.1 / 144.7, 8.0 / 36.9, 6.7 / 35.5 → 8.0 / 29.8, 5.4 / 34.9, 8.1 / 59.6 | 181 / 3,754, 198 / 471 → 221 / 1,807, 241 / 1,812 |
| Plates, 600 by 480 | 1,103 | 0.03 M | 1.5 / 6.0 → 1.1 / 2.6 | 1.6 / 5.9 → 1.2 / 1.9 | 2.4 / 13.5 → 2.4 / 8.8 | 309 / 482 → 306 / 389 |
| Smooth union, sphere r 150 in oak 3x | 181,481 → 145,540 | 2.7 → 2.3 M | 3.3 / 4.8 → 3.3 / 6.6 | 3.3 / 8.1 → 3.3 / 6.8 | | |
| Lawn 300 by 240 | 150,510 → 141,420 | 2.2 → 2.1 M | 1.8 / 8.9 → 1.9 / 3.4 | 1.8 / 7.1 → 1.8 / 3.3 | 2.4 / 51.8 → 2.4 / 57.0 | 47 / 245 → 325 / 1,028 |
| Oak 6x on Blades 1000 by 800 | 1,573,189 → 1,476,928 (the lawn) | 22.6 → 21.5 M | 7.1 / 16.5 → 10.3 / 11.1, 7.0 / 11.0 | 7.1 / 7.1 → 6.5 / 10.9 | | |

Frames in ms, the larger of the processor's and the card's, paced at 60
a second; the slowest 1% is the 99th percentile. Several figures in a cell
are several runs.

What it says:

- **Brushing no longer slows down.** Its slowest 1% is what it was with
  the bits off (36 to 60 ms on the lawn 600 by 480 where it was 36 to
  145; 85 to 89 on the large lawn where it was 75), and not the 428 ms of
  the bits on the window's thread.
- **The bits leave out 6 to 26% of the bricks** (the oak 26%, the lawns
  6%) and 4 to 20% of the triangles. What the card gains is lost in the
  other agents' load, except for the oak (card 4.2 to 5.9 ms before, 3.4
  to 3.7 after).
- **A touch takes longer to show**: on the lawn 300 by 240, 325 ms
  median where it was 47. Part is the measure: with the bits off each
  frame of a stroke's drag gave its bricks at once and was timed alone,
  and now a touch is timed until the thread has nothing left, which is
  after the drag's last build. Part is real: each pass of the thread
  over a touch of that lawn takes some 40 ms, nearly all indexing the
  changed tiles' covering faces again, and a drag gives it two or three.
  An index kept up to date and not made again would take most of that
  away (not done).

### Branch A, every corner mask drawn from its own corners

The cube was drawn from its faces' own corners, 24, where its faces cut
into triangles from their middles were 30 (`bricks::quads`). Every other
shape was still cut from its faces' middles, and the ramps, wedges and
corners are 41% of the large lawn's bricks and 61% of the oak's. Now
every corner mask is drawn from its faces' corners (`bricks::corners`): a
ramp or a wedge is 18 corners where it was 23. Every face of a corner
mask has its corners at corners of the unit box, and a plane holds at most
four of those, which make a rectangle: so a face is a triangle or a
parallelogram. Each corner carries where across its face it is, and
`brick.frag` works the rim out as the triangles from the middle had it:
for a parallelogram the larger of |2u - 1| and |2v - 1| taken from 1, for
a triangle 3 times the least of its barycentric weights. The test
`every_corner_mask_is_drawn_from_its_corners` checks that each mask is
drawn so, over the same surface, each triangle facing as before.

| Scene | Triangles drawn | Card, still | Still: median / 1% | Flying: median / 1% | Brushing: median / 1% |
|---|---|---|---|---|---|
| Oak, 6 times its size | 4.7 → 2.5 M | 3.7, 3.4 → 3.6, 3.2 | 5.6 / 8.0, 5.3 / 7.4 → 5.1 / 13.4, 4.7 / 8.7 | 5.3 / 7.4, 7.6 / 16.0 → 4.9 / 8.0, 4.9 / 9.3 | |
| Pine, 6 times its size | 1.9 → 0.9 M | 0.9 → 0.7 | 2.9 / 7.7 → 2.7 / 3.5 | 2.9 / 11.0 → 2.9 / 31.9 | |
| Blades, 1000 by 800 | 21.5 → 15.2 M | 10.4, 12.1 → 19.0 | 10.4 / 22.1, 12.1 / 13.6 → 19.0 / 24.7 | 12.1 / 20.5, 11.7 / 27.9 → 18.8 / 24.3 | 20.7 / 437, 15.8 / 88.7 → 28.8 / 170.9 |
| Blades, 600 by 480 | 7.9 → 5.6 M | 8.0, 6.5 → 4.1, 6.9 | 8.0 / 9.7, 6.5 / 15.7 → 5.1 / 37.6, 7.2 / 9.5 | 8.2 / 9.6, 7.4 / 13.0 → 3.7 / 10.3, 6.8 / 12.2 | 5.4 / 34.9, 8.1 / 59.6 → 5.3 / 32.5, 6.7 / 32.5 |
| Smooth union, sphere r 150 in oak 3x | 2.3 → 1.3 M | 1.4 → 1.2 | 3.3 / 6.6 → 3.8 / 9.7 | 3.3 / 6.8 → 3.3 / 5.6 | |
| Lawn 300 by 240 | 2.1 → 1.5 M | 1.1 → 0.7 | 1.9 / 3.4 → 1.6 / 2.5 | 1.8 / 3.3 → 1.6 / 4.5 | 2.4 / 57.0 → 2.2 / 47.8 |

"Before" is the face bits off the window's thread, above. The triangles
fall by 30 to 53%; the corners the card shades, which is what it is
limited by, by some 20% for each ramp, wedge or corner. Where the card
was not shared the gain shows (the small lawn's card 1.1 to 0.7 ms, the
pine's 0.9 to 0.7); on the scenes the other agents' load fell on, it is
within what that load moves.

The large lawn's run with the corners came while the card was busiest
(its card 19 ms still, where the same build drew 15.2 million triangles
and the build before, with 21.5 million, took 10 to 12): that figure is
the load, and wants running again on a quiet machine.

### Branch A, see-through bricks by tile

The bricks seen through (water, glass, a form taken away, the bricks
picked) were three-d's `InstancedMesh`, one for each look in each layer,
which sorts every instance by its distance from the camera at every move
of it and gives the card all of them again. Now each layer is one object
(`through.rs`, `shaders/through.vert`): its bricks kept in squares of
ground, four along its longer side, a batch for each look in each; given
to the card when they change; and each frame the squares the camera can
see are drawn far to near. Within a square the bricks are drawn as they
were given, which is right where they are all one colour and alpha (a
colour laid over itself comes to the same whichever is first): water is,
and a lawn coloured see-through mostly is. A square of more than one is
sorted again when the camera has turned more than 0.15 radians round it
or come a quarter nearer or further, 20,000 bricks a frame at most. A
click on one still says its form: each brick is numbered across its layer.

Measured with the lawn 300 by 240 coloured see-through (150,000 bricks,
the scene of "Other things found" above), in one colour and in a blend of
two, each build run twice in turn:

| Scene | Still: median / 1% | Flying: median / 1% | Skimming: median / 1% |
|---|---|---|---|
| Lawn 300 by 240 in one see-through colour | 1.8 / 10.5, 1.7 / 2.5 → 2.7 / 6.4, 2.1 / 3.2 | 20.3 / 28.4, 20.0 / 28.5 → 2.5 / 6.6, 2.1 / 3.4 | 20.3 / 29.5, 20.4 / 31.9 → 2.2 / 6.2, 1.6 / 2.8 |
| The same in a blend of two | 1.9 / 2.0, 2.2 / 2.5 → 2.2 / 3.4, 2.4 / 3.3 | 27.1 / 39.4, 27.3 / 37.4 → 3.1 / 6.5, 3.4 / 6.8 | 27.7 / 43.2, 27.7 / 38.3 → 3.0 / 5.2, 3.7 / 7.1 |

Flying and skimming are eight to ten times faster: the frame no longer
waits on the processor sorting. Still is half a millisecond slower: a
draw call for each look in each square (a first cut in cubes of space,
eight along each axis, took 4.8 ms still). The pictures in one colour are
the same to the pixel; in a blend of two, 15 to 36% of the pixels differ
by more than 8 levels (`brickloft-notes/gl30/{corners,through2}-glass86-*.png`):
150,000 see-through bricks are many layers deep, and the order the two
colours are laid in is now by square and look, where it was by look and
brick.

### Branch A, glass in any order

The bricks seen through are summed in any order and laid over the rest
(weighted blended order-independent transparency; `through.rs`, Vulkan's
`record_glass`), in place of drawing them far to near by layer, tile and
look. Three panes of different colours stacked over the floor, the middle
one the form being edited, 960 by 720 (brickloft-notes/faces31, `mid.py`,
`glass.py`): the share of each pane's own colour in the pixel through all
three, bottom, middle and top, was 0.19, 1.00 and 0.43 on both renderers
(the edited pane laid last), and is 0.39, 0.51 and 0.71 whichever pane is
edited. A pane alone gives the same pixel as before, exactly.

Cost, the lawn 300 by 240 coloured see-through in one colour (`glass86`)
and a blend of two (`glassmix86`), median / slowest 1% in ms, one run
each (two for the after runs), 1920 by 1080:

| | Card still | Still | Flying | Skim |
|---|---|---|---|---|
| OpenGL before, one colour | 6.2 | 6.2 / 11.0 | 7.8 / 9.3 | 4.3 / 8.4 |
| OpenGL after, one colour | 0.8, 5.9 | 3.2 / 11.7, 17.3 / 44.2 | 5.0 / 11.1, 16.1 / 35.1 | 7.3 / 16.5, 11.0 / 21.7 |
| OpenGL before, two colours | 6.9 | 6.9 / 8.9 | 7.5 / 12.2 | 5.8 / 11.6 |
| OpenGL after, two colours | 9.6, 5.3 | 18.6 / 47.1, 7.5 / 21.1 | 9.5 / 52.4, 7.6 / 19.9 | 24.8 / 65.7, 8.5 / 24.1 |
| Vulkan before, one colour | 1.7 | 13.1 / 21.7 | 13.9 / 20.4 | 14.8 / 23.9 |
| Vulkan after, one colour | 5.7 | 9.5 / 14.6 | 9.0 / 24.2 | 9.9 / 16.8 |
| Vulkan before, two colours | 5.5 | 19.9 / 27.6 | 22.1 / 38.3 | 28.3 / 41.3 |
| Vulkan after, two colours | 2.1, 7.1 | 15.0 / 60.6, 24.5 / 57.5 | 18.5 / 77.3, 15.9 / 39.4 | 18.9 / 94.4, 13.5 / 26.6 |

These settle nothing: two runs of one editor on one scene differ up to
five times (OpenGL one colour, still 3.2 against 17.3), with only the
desktop's programs on the card (4% busy idle). The work per frame is the
same for one colour and for two now (no sort), so the two rows of each
run should match, and do not.

Measured again on 2026-11-22 with the machine to itself, two rounds
interleaved (brickloft-notes/measure44 `g1-*`, `g2-*`; load before each
run 5 to 25%), the same frame as max(processor, card), median / 1%:

| | Card still | Still | Flying | Skim |
|---|---|---|---|---|
| OpenGL, daa5645, one colour | 6.2, 6.3 | 6.2 / 13.2, 6.3 / 9.0 | 7.6 / 12.2, 3.6 / 11.3 | 3.5 / 12.9, 4.4 / 10.0 |
| OpenGL, 268b3ef, one colour | 6.7, 2.1 | 6.7 / 14.3, 3.1 / 6.9 | 7.0 / 12.6, 6.2 / 11.0 | 2.5 / 4.9, 4.8 / 10.3 |
| Vulkan, daa5645, one colour | 5.9, 6.4 | 5.9 / 8.4, 6.4 / 10.6 | 7.0 / 11.0, 7.2 / 9.7 | 6.5 / 12.0, 6.2 / 10.7 |
| Vulkan, 268b3ef, one colour | 4.2, 4.5 | 4.2 / 9.4, 4.5 / 10.0 | 6.4 / 11.5, 4.7 / 14.0 | 6.1 / 13.0, 4.6 / 10.2 |
| OpenGL, daa5645, two colours | 5.0, 4.9 | 5.0 / 9.8, 4.9 / 10.5 | 3.7 / 14.1, 7.3 / 10.9 | 3.4 / 16.8, 5.9 / 10.9 |
| OpenGL, 268b3ef, two colours | 6.5, 1.2 | 6.5 / 10.4, 2.8 / 6.9 | 3.8 / 10.3, 6.1 / 15.2 | 7.1 / 10.1, 5.6 / 11.3 |
| Vulkan, daa5645, two colours | 5.4, 5.2 | 5.4 / 9.8, 5.2 / 11.1 | 6.8 / 11.2, 7.0 / 12.1 | 2.5 / 9.8, 3.4 / 7.7 |
| Vulkan, 268b3ef, two colours | 5.4, 5.6 | 5.4 / 9.0, 5.6 / 10.8 | 7.2 / 10.6, 6.7 / 14.4 | 7.4 / 10.7, 7.5 / 10.8 |

Quiet, every median is 1 to 8 ms and every slowest 1% under 17 ms, on both
renderers, one colour or two: the glass lawn is well inside a frame. One
colour and two cost the same, as they should. The spread left (OpenGL's
card still 6.7 and 2.1 in two runs of one editor) is on the card, with the
processor quiet; its clocks, which drop when it is lightly loaded, were not
recorded. Peak
memory 160 to 177 MB. The faces glass of one colour hides (`faces::seen_bits`)
were worked out on the window's thread at each change of a layer; since
finish42 they are worked out on `shown`'s thread, and the card keeps the
layer it has until they come (see [The layers seen through off the
window's thread](#the-layers-seen-through-off-the-windows-thread-finish42)).

### Touch to screen with the bits on

A touch of the brush on the lawn 300 by 240 took 325 ms from the touch to
its bricks on the screen once the bits were worked out on a thread of
their own, where it took 47 with the bits off: a changed tile was not
given to the card until its bits came. Now (841da1a):

- **Shown first.** A changed tile is given to the card in the frame its
  bricks are made, every face drawn (`editor/src/given.rs`). The faces of
  the tiles beside it that touch the box its bricks had are drawn too until
  its bits come, so a face a brick gone used to hide shows no hole. When
  the bits come the tile is given again with them, and the neighbours'
  extra faces are taken away. An answer for a tile asked for again since
  (a drag builds the lawn at every frame) is left for the next.
- **Index changed in place.** The thread changes each changed tile's
  covering faces for the bricks that came and went (`faces::Index::update`,
  one merge a sorted list) in place of indexing the tile again whole, which
  was most of a pass's 40 ms.
- **Vulkan reads the same bits** (`set_tile_shown`); its copy of every
  tile's bricks and its own bits on the window's thread are gone.

Measured on 2026-11-21 (release, hidden, 1920 by 1080, paced, `scenes.py
lawn86`, brickloft-notes/faces31 `t1-*`), before = 87bb9ff:

| Renderer | Processor load before the run | Brushing: median / 1% (ms) | Touch to screen: median / most (ms) |
|---|---|---|---|
| OpenGL before | 63% (2 compiles) | 8.0 / 114.4 | 354 / 3,399 |
| OpenGL after | 100% | 10.7 / 279.8 | 489 / 1,317 |
| Vulkan before (it drew every face) | 100% (4 compiles) | 6.4 / 57.1 | 331 / 1,046 |
| Vulkan after, bits on | 29% (quiet) | 5.4 / 75.2 | 98 / 327 |

**Variance.** Two runs of one editor differed up to five times before. The
cause is the other agents' work: before each run `quiet.py` waits up to
4 minutes for no `rustc` or `link` and a total load under 30%, and in the
runs above it found that only once; the load was 63 to 100% with two to
four compiles going. Runs under that load are not comparable with each
other, so the OpenGL rows above settle nothing: its slowest frames
(170 ms in `sets`, 207 in `fill_rest`) are the window's thread starved.
The one quiet run, Vulkan after, shows the touch in 98 ms median, from
331. The interleaved second round (`t2-*`) and step 5's table (`r2-*`)
were left running (`table-r2.sh`), each run with its load in `load.log`.

### Branch A, both renderers with the bits on and off

Measured on 2026-11-21 (release, hidden, 1920 by 1080, paced at 60 a
second, `scenes.py`) with the editor of 841da1a, the visible-face bits on
and with `BRICKLOFT_FACE_BITS=0` (brickloft-notes/faces31, `r2-*`,
`table5.py`). Before each run `quiet.py` waited up to 4 minutes for no
`rustc` or `link` and a total load under 30%; a run it did not find so is
marked **not quiet**, and its figures are the other agents' work as much as
the editor's. Card still is the card's median in ms; the frames are the
larger of the processor's and the card's, median / slowest 1%; touch to
screen is median / most.

| Scene | Run | Load before | Bricks drawn | Card still | Still | Flying | Brushing | Touch to screen |
|---|---|---|---|---|---|---|---|---|
| Oak, 6 times its size | OpenGL, bits on | 28% | 285,694 | 8.0 | 8.0 / 21.2 | 8.0 / 12.3 |  |  |
|  | OpenGL, bits off | 13% | 383,915 | 8.2 | 8.2 / 14.1 | 8.9 / 14.4 |  |  |
|  | Vulkan, bits on | 18% | 285,694 | 7.0 | 7.0 / 8.7 | 7.3 / 8.9 |  |  |
|  | Vulkan, bits off | 15% | 383,915 | 7.5 | 7.5 / 10.5 | 7.2 / 12.1 |  |  |
| Pine, 6 times its size | OpenGL, bits on | 13% | 111,675 | 5.4 | 5.4 / 8.2 | 4.7 / 11.3 |  |  |
|  | OpenGL, bits off | 15% | 120,773 | 5.9 | 5.9 / 7.2 | 5.9 / 12.6 |  |  |
|  | Vulkan, bits on | 8% | 111,675 | 3.7 | 3.7 / 4.9 | 3.6 / 4.9 |  |  |
|  | Vulkan, bits off | 16% | 120,773 | 3.9 | 3.9 / 6.5 | 5.4 / 6.7 |  |  |
| Blades, 1000 by 800 | OpenGL, bits on | 26% | 1,476,928 | 6.2 | 6.2 / 6.5 | 6.3 / 7.1 | 11.6 / 99.0 | 569 / 2,949 |
|  | OpenGL, bits off | 51% **not quiet** | 1,573,189 | 6.3 | 6.3 / 9.0 | 6.3 / 8.2 | 10.0 / 81.9 | 547 / 2,917 |
|  | Vulkan, bits on | 17% | 1,476,928 | 7.8 | 7.8 / 9.4 | 7.7 / 9.5 | 10.2 / 309.8 | 416 / 13,177 |
|  | Vulkan, bits off | 18% | 1,573,189 | 2.5 | 2.5 / 7.0 | 7.8 / 10.0 | 5.0 / 79.2 | 597 / 2,411 |
| Blades, 600 by 480 | OpenGL, bits on | 26% | 541,328 | 8.4 | 8.4 / 10.0 | 8.0 / 10.7 | 8.5 / 113.3 | 316 / 1,038 |
|  | OpenGL, bits off | 25% | 576,478 | 8.3 | 8.4 / 10.9 | 8.3 / 11.8 | 8.4 / 89.0 | 346 / 1,044 |
|  | Vulkan, bits on | 79% **not quiet** | 541,328 | 7.1 | 7.1 / 10.5 | 7.1 / 10.9 | 3.9 / 37.0 | 232 / 552 |
|  | Vulkan, bits off | 14% **not quiet** | 576,478 | 7.2 | 7.2 / 10.7 | 7.1 / 11.3 | 5.9 / 38.7 | 229 / 748 |
| Plates, 600 by 480 | OpenGL, bits on | 11% | 1,103 | 1.6 | 1.6 / 5.1 | 1.7 / 5.6 | 2.8 / 15.1 | 328 / 482 |
|  | OpenGL, bits off | 20% | 1,103 | 1.6 | 1.6 / 17.0 | 1.7 / 7.9 | 2.7 / 13.7 | 305 / 464 |
|  | Vulkan, bits on | 22% | 1,103 | 1.2 | 1.4 / 4.2 | 1.7 / 4.9 | 2.5 / 65.6 | 536 / 7,084 |
|  | Vulkan, bits off | 24% **not quiet** | 1,103 | 1.2 | 1.6 / 4.1 | 1.6 / 4.7 | 2.4 / 78.2 | 1000 / 3,843 |
| Smooth union, sphere r 150 in oak 3x | OpenGL, bits on | 18% | 145,540 | 7.0 | 7.0 / 11.8 | 7.5 / 16.7 |  |  |
|  | OpenGL, bits off | 21% | 181,481 | 4.8 | 5.1 / 10.0 | 7.1 / 10.4 |  |  |
|  | Vulkan, bits on | 17% | 145,540 | 3.2 | 3.2 / 7.5 | 5.4 / 9.2 |  |  |
|  | Vulkan, bits off | 100% **not quiet** | 181,481 | 7.1 | 7.2 / 11.4 | 7.0 / 10.5 |  |  |
| Lawn 300 by 240 | OpenGL, bits on | 18% | 141,420 | 6.2 | 6.2 / 10.9 | 6.9 / 13.6 | 6.9 / 102.0 | 150 / 563 |
|  | OpenGL, bits off | 100% **not quiet** | 150,510 | 7.3 | 7.9 / 21.8 | 10.1 / 37.3 | 8.7 / 158.4 | 296 / 1,217 |
|  | Vulkan, bits on | 24% **not quiet** | 141,420 | 3.4 | 3.4 / 7.2 | 3.7 / 7.5 | 5.4 / 58.2 | 91 / 290 |
|  | Vulkan, bits off | 20% **not quiet** | 150,510 | 4.4 | 4.4 / 8.5 | 4.9 / 9.0 | 6.4 / 106.9 | 314 / 1,188 |
| Oak 6x on Blades 1000 by 800 | OpenGL, bits on | 100% **not quiet** | 1,476,928 | 6.4 | 6.4 / 10.2 | 8.7 / 21.4 |  |  |
|  | OpenGL, bits off | 19% | 1,573,189 | 6.7 | 6.8 / 17.8 | 6.4 / 13.4 |  |  |
|  | Vulkan, bits on | 24% | 1,476,928 | 7.5 | 7.5 / 9.0 | 4.7 / 9.2 |  |  |
|  | Vulkan, bits off | 23% | 1,573,189 | 6.1 | 6.1 / 9.6 | 8.0 / 9.8 |  |  |
| Lawn 300 by 240, see-through, one colour | OpenGL, bits on | 74% **not quiet** | 0 | 6.3 | 6.3 / 11.3 | 6.4 / 11.8 |  |  |
|  | OpenGL, bits off | 12% | 0 | 5.5 | 5.5 / 10.1 | 6.8 / 10.7 |  |  |
|  | Vulkan, bits on | 27% | 0 | 1.6 | 8.5 / 11.5 | 9.3 / 15.0 |  |  |
|  | Vulkan, bits off | 23% | 0 | 1.6 | 6.7 / 11.0 | 13.1 / 34.9 |  |  |
| The same, a blend of two | OpenGL, bits on | 7% | 0 | 6.6 | 6.7 / 10.4 | 7.1 / 11.1 |  |  |
|  | OpenGL, bits off | 12% | 0 | 6.5 | 6.5 / 9.8 | 7.6 / 10.9 |  |  |
|  | Vulkan, bits on | 16% | 0 | 5.1 | 11.3 / 16.0 | 11.5 / 18.3 |  |  |
|  | Vulkan, bits off | 100% **not quiet** | 0 | 9.9 | 30.0 / 72.6 | 57.6 / 120.6 |  |  |

What it says:

- **The bits leave out** 26% of the oak's bricks, 8% of the pine's, 6% of
  the lawns' and 20% of the smooth union's. On Vulkan, where both runs were
  quiet, the card's still time falls by 3 to 7% (oak 7.5 to 7.0, pine 3.9
  to 3.7); on the small lawn by 23% (4.4 to 3.4). OpenGL's card times are
  8 ms on the oak where the same build drew it in 3.6 in "every corner mask
  drawn from its own corners" above: other agents' editors drew on the same
  card, so OpenGL's card column says little.
- **Vulkan drew the glass lawn on the processor.** Card 1.6 ms, frame 8.5
  (one colour) and 11.3 (two): copying the 150,000 bricks seen through into
  the frame's buffer, every frame, took 7.3 ms. They are summed in any order
  now, so nothing about them changes as the camera moves; they are written
  into a frame's buffer only when they change (a257af0). Run again quiet
  (`r3-vulkan-on`): the processor's part of a still frame 0.06 ms where it
  was 7.3; the frame 5.7 / 10.5 in one colour and 5.7 / 8.9 in two, the
  card's time.
- **The large lawn's 13-second touch on Vulkan** (bits on) was load: its
  builds took 631 ms where they take 193 to 223, so each touch came before
  the last was built and the brushing ran together as two touches. Run
  again quiet (`r3-*`): touches of 191 to 2,683 ms, median 499, with the
  bits on and 203 to 2,711, median 944, with them off; builds 192 and 223.
- **The brick store grows only with the bricks.** Vulkan's line for a third
  or fourth block of 32 MB came on the large lawn and on the oak over it,
  with the bits on and off alike, with 44 to 95 MB of bricks drawn. Four
  blocks for 62 MB is the runs let go and held two frames, and gaps first
  fit leaves; no other scene took a third block.

### Touch to screen, quiet

The touch is timed from the frame the edited form's bricks are first out
of date to the frame its last build is given to the card (`timing`). A
stroke of `scenes.py`'s brush is a press, three moves and a release, a
frame each, so one touch is one to four builds of the lawn, each waited
for. The 47 ms before the bits went to their own thread was timed a frame
of the drag at a time: one build and its giving. `split.py` parts each
touch into the builds of its drag and the time from the frame that takes
the last build to the frame that shows it. The lawn 300 by 240, runs
`r3-*` (a257af0, quiet unless marked):

| Renderer | Load before | Touch: median / most | Builds a touch | Build median | After the last build: median / 90% |
|---|---|---|---|---|---|
| OpenGL, bits on | 23% | 114 / 450 | 1 | 31 | 58 / 77 |
| OpenGL, bits off | 19% | 62 / 497 | 1 | 25 | 43 / 82 |
| Vulkan, bits on | 16% | 101 / 282 | 2 | 24 | 41 / 52 |
| Vulkan, bits off | 96% **not quiet** | 348 / 456 | 2 | 93 | 93 / 128 |

The earlier rounds' quiet runs agree: Vulkan with the bits on 98 to 111 ms
a touch and 45 after its last build (`t1`, `t2`); OpenGL 150 and 258 a
touch, 57 and 77 after its last build (`r2`, `t2`).

- **Vulkan meets the 47 ms**: 41 ms from its last build to the screen. The
  rest of its 101 is the drag's builds, waited for one after another (two a
  touch, 24 ms each), which the bits do not touch.
- **OpenGL is 15 ms slower to show a build with the bits on** (58 against
  43). A changed tile is given twice, with every face and then with its
  bits, and so are the tiles beside it, with their faces towards it and
  then without; on OpenGL each giving fills a tile's three instance buffers
  again whole (giving the edited form's tiles, 18 ms a touch against 7
  with the bits off), where Vulkan writes into a store the card reads in
  place (23 ms a touch, given within the frame's budget). What it would
  take to close: giving a tile's bits by themselves, in a buffer of their
  own, so that the second giving is a byte a brick and not 28. Done since
  (faces31, round 4): OpenGL's bits are a buffer of their own, `brick_bits`,
  and a tile given again with the same bricks is given only its bits; a
  brick whose bits came to none is drawn not at all until `Bricks::tidy`
  gives the tile again whole when nothing waits (docs/plan/rendering.md,
  "Visible-face bits"). Measured below (measure44).
- **OpenGL's touch median with the bits on, 114 against 62 off**, is more
  than the 15 ms: the window waits longer for its builds (58 ms a touch in
  the build stage, 30 with the bits off), and a click's pick on OpenGL
  reads a pixel back and waits for the card, up to 45 ms in one frame.
  Neither is the face-bit path. Two quiet runs are not enough to say more.

Measured again on 2026-11-22 with the machine to itself (no other agent;
load before each run 4 to 27%, during 6 to 27% median), three rounds
interleaved, `scenes.py lawn86` driven by brickloft-notes/measure44
`run.py`, `split.py` as above. Before = faces31's merge (8874fe7, the bits
given with the bricks); bits = daa5645 (OpenGL's bits in a buffer of their
own); now = 268b3ef.

| Editor, renderer | Touch median, three runs | After the last build: median (90%), three runs | Brushing 1% | Peak memory |
|---|---|---|---|---|
| before, OpenGL | 73, 85, 103 | 42 (53), 42 (52), 42 (52) | 54 to 72 | 275 MB |
| bits, OpenGL | 76, 67, 72 | 44 (60), 42 (51), 42 (55) | 52 to 64 | 270 MB |
| bits, Vulkan | 71, 53, 81 | 39 (49), 37 (51), 41 (56) | 50 to 56 | 228 MB |
| now, OpenGL | 74, 69, 73 | 39 (48), 39 (46), 43 (52) | 50 to 65 | 266 to 333 MB |
| now, Vulkan | 68, 80, 72 | 35 (48), 40 (45), 38 (47) | 48 to 55 | 223 to 270 MB |

Quiet, OpenGL shows a build 42 ms after it is made with the bits given
alone or with the bricks: the 58 of the table above was the load, not the
giving, and the buffer of bits saves nothing measurable here. Vulkan is 3
to 5 ms quicker. A touch is one or two builds of 22 to 26 ms and that
giving, 53 to 103 ms in all; no brushing frame over 100 ms in 13 of 15
runs, one in the others. Peak memory is the working set.

## Progress

Work that takes more than a quarter of a second shows a progress bar
(see [features.md](features.md#progress-bars)). This section says which
work that is, how each bar learns how far its work has got, and what
measuring it costs. The times were taken on 2026-11-18 in a release build
on a Windows desktop with 16 logical cores, at times while another
agent's builds ran on the same machine, so each is good to a fifth or so.

### Which work is slow

| Work | Large example | Time | Has a bar |
|---|---|---|---|
| Building a tree | an oak 3 times its usual size (151,794 bricks) | 0.55 to 0.8 s | yes |
| | an oak 6 times its usual size (384,049 bricks) | 1.6 to 2.0 s | yes |
| Building a mesh | 197,228 triangles, fitted 48 long | 0.5 s | yes |
| | the same, fitted 150 long | 2.0 s | yes |
| Opening a mesh file | the same mesh, a 10 MB OBJ: reading 3 ms, parsing 52 ms, indexing 216 ms | 0.27 s | yes, moving |
| Joining forms | a solid sphere of radius 150 in the crown of an oak 3 times its size | 3.9 to 8 s | yes |
| | two solid spheres of radius 150, half overlapping | 0.2 to 0.4 s | yes |
| Randomize | a lawn 600 by 480: the press | 0.22 s | no |
| | its 9 plants, built behind the window | 1.1 s | yes |
| Writing a report | the oak 3 times its size, built and measured again | 0.9 s | yes |
| Copying to the clipboard | the oak 3 times its size: bricks 11 ms, prefab 20 ms, file 47 ms | 80 ms | yes, moving |
| Saving | the same | 50 ms | no |
| Pasting a prefab of forms | the oak 3 times its size, built as it is set down | 0.7 s (1.6 s before) | no |
| Pasting a prefab from the game | 200,000 placed bricks: reading 161 ms, pasting 21 ms | 0.18 s | no |
| Stopping a GIF recording | the two pictures at most still queued | a few hundredths of a second | no |

Sizes of up to 25,000 microbricks do not make a build open-ended. The
fitters are held to a count of cells, `Spec::most_cells`, 32 million
unless the editor's **Most cells in one form** is set otherwise (see
[core/src/spec.rs](../core/src/spec.rs), `USUAL_MOST_CELLS`), and a form
larger than that at its finest brick size is built in larger bricks or
refused. The slowest builds are therefore the forms near that limit, as
the oak 6 times its size is. The limit is carried on each form's spec and
not kept in a `static`, so two builds at once, or two tests, may each have
their own. Past the usual limit, the memory for so many cells, 3 bytes a
cell, is asked of the system and given straight back before the build
begins (`spec::check_size`), so a limit set past what the computer has is
refused at once as out of memory and does not stop the program part of the
way through.

The measuring of a build is held to the same limit, 4 bytes a cell. The
report's analysis (16 bytes a cell and more, 4 million cells) and its
survey of faces (4 bytes a cell, 16 million) keep limits of their own:
only a report asks for them, and a form too large for them is still built.

### An oak 400 tall

The user reported on 2026-11-19 that the bar stuck, and then the window
stopped answering, with the oak's **Height** set to 350 to 400 (spread 62,
the usual). Built on its own, the oak takes about a second and moves its
bar all the way. Three seeds at each height, release:

| Height | Time | Bricks | Memory at most | Longest the bar stood still |
|---|---|---|---|---|
| 350 | 1.0 to 1.4 s | 186,653 to 224,722 | 73 to 80 MB | 0.35 s, in the fitting |
| 400 | 1.2 to 1.4 s | 226,912 to 249,004 | 86 to 89 MB | 0.34 s, in the fitting |

Growing the tree (the bar's first 5%) took 0.2 to 0.37 s of it. Cancel
stopped it in under a second at each point tried, a tenth, half and
four fifths of the way (the test now named `a_tall_oak_builds_with_its_bar_moving_and_stops_when_asked`
in [core/src/progress.rs](../core/src/progress.rs), which holds the build to
processor time and the stop to how far the bar went after it, since
2026-11-21).

The window stood still because of the editor's own work at each frame.
The user's editor was a debug build,
whose own code is not optimised (only the fitting crate and the
dependencies are; see `[profile.dev]` in `Cargo.toml`). Dragging the
**Height** slider from 110 to 400 in a hidden debug editor, frame by
frame:

| | Before | After |
|---|---|---|
| A frame with nothing changing, 250,000 bricks on screen | 180 ms | 16 ms, as the display paces it |
| The panel's count of bricks by shape, each time the panel is laid out | 80 ms, twice in some frames | once a build |
| The frame a finished build is put on screen | 0.5 to 1.25 s | 0.1 to 1.1 s |
| The whole drag, 110 to 400 and let go | 16.2 s | 8.7 s |
| The editor's memory at most | | 267 MB |

The panel counted the bricks by shape at every frame, ten times over the
bricks, once for each shape (`State::brick_tally` counts them once a
build now). With a progress bar on screen the window draws at every
frame, so at five frames a second the bar stood still between them and
the Cancel button was slow to answer. A release build drew every frame
in time before and after, and puts a finished oak on screen in 50 ms or
so.

What is left in a debug build is the frame that puts each finished build
on screen: colouring every brick, sorting them into the tiles the card
draws, the shadows, some 0.1 s for each 25,000 bricks. It happens once a
build, and while a slider is dragged a build finishes every second or
so. Compiling the editor's own code at `opt-level = 1` in debug builds
would take it to release's times, and takes an edit's rebuild of the
editor from about 7 s to 21 s, so it has not been done.

A pasted prefab of forms took 1.6 seconds because each form was built
twice: once as it was set down, to find where it stands, and again at the
next frame. It is built once now (`State::add_form_at`). The one build
that is left still holds the window, since the first pasted form must be
built to be set down beside what is already there.

### How a bar measures a build

Most of a large build's time is in loops shared out over threads by
[core/src/par.rs](../core/src/par.rs), and that is where it is measured.
A loop is cut into four pieces a thread, so 64 pieces on 16 threads, and
each piece a thread finishes moves the bar one step. Before taking a
piece, each thread looks whether the build has been cancelled. Both are
an atomic counter and an atomic flag read once a piece, which is half a
millisecond of work or more, so nothing is added inside a loop over cells.

A build has stages, and each has its share of the bar, set from the
stages' times in large builds ([core/src/progress.rs](../core/src/progress.rs),
`part`). The shares are kept beside the code they divide:

| Work | Stages, with their shares | Timed on |
|---|---|---|
| Any build | making the solid 5%, the rest fitting, texturing and measuring | an oak 6 times its size: 76 of 1,800 ms to grow and file its parts |
| A form laid out whole and measured (a sphere, a pyramid, a pipe) | laying out to 45%, measuring the rest | a solid sphere of radius 150, where measuring is most of the time |
| The cell-by-cell fitter | the cells' samples 60%, stretched ramps 32% (finding them 85% of that, taking them 15%), merging into boxes 8% | the oak 6 times its size and a hollow sphere of radius 100 |
| A tree | fitting 88%, colouring 12% | the oak 6 times its size |
| A mesh | the scan 60% (its samples most of that, and the runs inside most of the rest), stretched pieces 20%, the rest a few percent each | the 197,228-triangle mesh fitted 150 long: samples 746 ms, runs inside 514 ms, stretched pieces 400 ms found and 293 ms laid |
| A join | the joins fitted afresh half, the room given up half | the sphere in the oak's crown, where giving up room took nearly all of it |

Loops that run on one thread move the bar themselves, every sixty-fourth
of the way: merging cells into boxes (a layer a step), taking stretched
ramps and laying a mesh's stretched pieces, and giving up room in a join.
That last goes by cells, not bricks, because a block cut where another
form reaches into it is gone through cell by cell, and counted by bricks
the bar stood still through the large ones.

A form is built at brick size 1, and at a larger size only when size 1
is refused as too large (see [algorithm.md](algorithm.md#9-closest-fit)).
A size refused as too large is refused by `check_size` before its
fitting begins, so the bar is filled by the one size the form is built
at. Until 2026-11-21 a brick budget chose the size, and several sizes
were built, coarsest first, each given a share of the bar in proportion
to the cells it looked at; that search and its shares went with the
budget.

A stage moves the bar to its start as it begins, and does not move it to
its end as it ends: the next stage, or the end of the build, does. A
stage that turned out to have nothing to do (asking whether a form is
glazed, for one that is not) filled its whole share in a moment, and the
bar then stood still through the rest of the build. The bar never goes
back, so a loop that starts again from nothing within a stage cannot
take it back either.

How evenly the bar moves, as `cargo run --release -p brickloft-core
--example progress` prints it: the bar's amount when a quarter, a half and
three quarters of each build's time had gone.

| Build | Time | A quarter | A half | Three quarters |
|---|---|---|---|---|
| Oak, 6 times its size | 1.9 s | 22% | 30% | 55% |
| Solid sphere, radius 150 | 0.37 s | 54% | 72% | 79% |
| Hedge maze, 6 rings, radius 160 | 0.76 s | 15% | 27% | 54% |
| Hollow sphere, radius 100 | 0.39 s | 22% | 31% | 36% |

The bar runs behind the time in the oak and the maze, because the pieces
of the cells' samples are not of equal work: those with the crown or the
hedge in them take longer, and the stretched ramps after them are mostly
on one thread. The hollow sphere is the worst. It is a sphere that could
not be laid out, so its fitting runs inside the share a sphere's laying
out has, and its bar jumps from 36% to the end.

### What it costs

`cargo run --release -p brickloft-core --example progress -- cost` builds
each form five times with a bar and five times without:

| Build | Without a bar | With one |
|---|---|---|
| Oak | 147 ms | 138 ms |
| Oak, 3 times its size | 554 ms | 555 ms |
| Oak, 6 times its size | 1,573 ms | 1,564 ms |
| Pine, 3 times its size | 366 ms | 357 ms |
| Beech, 6 times its size | 1,261 ms | 1,263 ms |
| Solid sphere, radius 150 | 235 ms | 244 ms |
| Hollow sphere, radius 100 | 354 ms | 352 ms |
| Hedge maze | 511 ms | 488 ms |

Each time is the least of five, on a machine that was quiet for this run.
The differences either way are within what one run differs from the
next. A build with a bar makes the same bricks as one without, which the
test `a_build_reports_without_changing_a_brick` checks on nine kinds of
form, on one thread and on three.

### Work that is not a build

A mesh file is read and indexed on another thread, and a report and a
copy to the clipboard are written on one, each with a bar. Reading a
file and writing a prefab are not cut into pieces, so their bars show a
moving block in place of an amount.

A join of forms is put together on another thread too. The forms'
bricks are copied for it, a few milliseconds for the largest, and only
where forms are joined at all. Until it is done the forms are drawn each
with its own bricks.

The window waits for each of these, and for a build of a form that has
been quick to build, for a twentieth of a second (`State::patience_ms`).
An answer within that time is taken in the same frame, as it was when the
work was done in the frame loop. Starting the thread costs 50 to 100
microseconds (see [Threads](#threads)), which is nothing beside a frame.

## The fillet shared out by the angle

The Smooth union's fillet is now scaled by the angle at which the two
surfaces meet, so that two faces in one plane get none (see
[algorithm.md](algorithm.md), "The joined solid", and
[core/src/blend/crease.rs](../core/src/blend/crease.rs)). At each corner of a cell the
surface crosses, where some fillet may reach, each form is asked four
more times for which way it rises, and the two forms of each crease three
times more. The cells' samples work the share out between the corners,
as they do the forms' own distances. Nothing changes where no fillet is
weighed: a sharp join (blend 0), and a join by cutting alone.

Measured with `an_ordinary_join_is_put_together_in_a_few_milliseconds`
(the least of seven joins, six runs of the test, the old and new code taken
in turn), on a machine busy with two other agents' builds. In ms, one
thread / 16:

| Join | Blend | Before | After |
|---|---|---|---|
| A sphere of 20 in a cube of 17 | 0 | 5.0 / 5.3 | 5.6 / 5.4 |
| | 2 | 6.9 / 5.9 | 9.9 / 8.3 |
| | 6 | 14.2 / 10.8 | 19.9 / 13.0 |
| Two spheres of 20 | 0 | 11.8 / 9.5 | 12.7 / 9.6 |
| | 2 | 13.3 / 10.2 | 17.8 / 12.1 |
| | 6 | 18.9 / 13.7 | 25.8 / 15.9 |

A third to a half more on one thread where there is a fillet, and a
fifth on 16. The step 0 joins (`cargo run --release -p brickloft-core
--example large -- join` and `join60`) are a sphere in an oak, and a tree
is joined by cutting alone, so nothing there is weighed: 194 / 217 ms
before and 198 / 214 after for the sphere of 150, 18 / 15 and 13 / 12 for
the sphere of 60 (16 threads / 1), and their prints are the same,
`20c93bbc6f2487ab` and `e9e3c43347b14cbe`.

Taking the share at each sample instead of between the corners would ask
for a dozen distances at each of 64 samples a cell. Taking one share for a
whole cell would let two cells that share a corner disagree about it.

## Compile times

| Step | Time |
|---|---|
| `core`, with its tests | 11 s |
| the editor's dependencies, first time | about 50 s |
| `core`, after an edit | 3 to 5 s |

In a development build, the dependencies and the `core` crate are compiled
with optimisation, and the editor crate is compiled without it, with only
line-number debug information ([Cargo.toml](../Cargo.toml), `[profile.dev]`).
The dependencies are compiled once and cached, so an edit to the editor
rebuilds only the editor, quickly, while the fitters still run at nearly
full speed in tests. The window, the rendering and the panel come from one
crate, `three-d`, with only the features in use switched on.

## Randomize on a large lawn

Measured on 2026-11-21 (16 threads, 32 GB, an RTX 4060 Ti, Vulkan,
release), a Mediterranean lawn 1000 by 800 with every slider at 100,
seed 1, made a landscape over MCP (`randomize_lawn`, which builds every
plant before it answers; the panel's Randomize builds them one at a time
behind the window). The lawn's own bricks are 1.39 million.

| | Plants | Plant bricks | Randomize and build | Memory grown | Card's memory grown | Frame, processor / card |
|---|---|---|---|---|---|---|
| Before (one set of bounds for any lawn) | 20: 15 cypresses, 3 date palms, 2 agaves | 232,199 | 6 s | 367 MB | 19 MB | 5.9 / 8.4 ms |
| The lawn's share alone (no ceiling) | 957: 269 trees, 284 bushes, 403 flowers | 4.1 million | 158 s | 1,281 MB | 159 MB | 23 / 15 ms |
| After, at this computer's ceiling of 4 million reckoned bricks | 788: 219 trees, 239 bushes, 330 flowers | 3.4 million | 87 s | 1,145 MB | 171 MB | 21 / 12 ms |

So a plant brick takes about 230 bytes of the editor's memory once the
lawn's own growth (the 367 MB of the first row) is taken off, and about 41
of the card's; `memory.rs` reckons 400 and 64. Building is the cost: about
27,000 bricks a second, since most plants are small and each is a build
of its own, which is why the ceiling is 4 million at the most
(`memory::HARD_MOST`). While the plants are built over MCP the frame loop
waits (one frame of 158 s); the panel's Randomize builds them behind the
window instead (since then, both build them behind the window, many at once: see
[the plants built many at once](#the-plants-built-many-at-once)). `get_workspace` with 958 forms took 11 s, a cost of the
workspace's size and not of planting.

That 11 s was a plant set down without bricks built again to say why it
had none, which `get_workspace` no longer does for a plant still
building. With 1001 forms it now takes about 0.1 s
(`get_workspace_with_a_thousand_forms_answers_quickly`, which holds it
under a second): copying the forms 0.3 ms, writing each one's settings
14 ms, building the answer, 1.4 MB of JSON, 60 ms, and writing it out
10 ms. A frame asks whether the workspace changed (`record`, and `jobs`
while plants are built), and it copied every form's settings to compare
them: 0.56 ms a frame at 1001 forms. It now compares them where they
are (`State::is_as`), 0.09 ms.

### The landscape rework (2026-11-23)

A Randomized landscape 1000 by 800, composed from seed 1 and built from
nothing (`a_randomized_landscape_1000_by_800_is_built_in_its_time`, the
processor time of every thread, least of two): 13.57 s before the wider
rivers, larger ponds and hills (138 touches), 12.94 s after them (40
touches), and 11.63 s after the falls were made as wide as their water
and the Foliage Brush added (land68; 40 touches). The outflow as wide as
a stream costs nothing measurable: a few hundred cells a basin.

### The plants built many at once

Measured on 2026-11-21 on the same desktop (16 threads, release), by
`timing_the_plants_of_a_large_landscape`, then an ignored test and now a
measurement in `editor/examples/measure_editor` (`BRICKLOFT_LAWN`,
`BRICKLOFT_CEILING`, `BRICKLOFT_ALONE`): a Mediterranean lawn 1000 by 800
(this test's outline, not quite the MCP one above), every slider at 100,
seed 1, the plants built by calling `build_owed` every 4 ms as frames
would.

| | Plants | Plant bricks | One at a time, every core each (before) | Many at once (after) | Alone on one thread, summed |
|---|---|---|---|---|---|
| Held to 1 million bricks | 206 | 834,430 | 10.1 s | 2.8 to 3.7 s | 32 to 36 s |
| Held to 4 million | 722 | 3,330,657 | about 87 s (the table above, 788 plants) | 16.5 s (10.9 to 12.3 s on a quieter machine) | 157 s |
| Held to 4 million, a surface cell's samples found a cell at a time | 722 | 3,330,657, the same bricks | | 3.9 s | |

Before, each plant was built in turn with every core (`build_owed`, one
at a time). A plant is small, most of a landscape's are a few thousand
bricks, and a small build shares little out: its blocks of cells are
few, and what is shared waits for its slowest piece. Its sixteen threads
made it about 3 times quicker than one. Now each plant is built on a
thread of its own, a thread a core, below the window's priority
(`state/owed.rs`), the largest first so that the cores are not left idle
at the end; a plant's own build shares its work out only once fewer
plants are left than cores. That is 5 times quicker on the large lawn and
nearer 10 than 16 times the summed one-thread time, since the 16 threads
are 8 cores of two threads each. A plant is the same bricks on any
number of threads (see [threads](#threads)), and
`plants_built_many_at_once_are_each_what_building_it_alone_gives` checks
each against it built alone, on every core and on one.

Calling `build_owed` took at most 1 to 13 ms and 0.2 ms at the slowest 1%
of calls: it takes what has arrived and starts nothing heavy. What a frame
does with the plants that arrived is measured below.

#### The frames while the plants arrive

Measured on 2026-11-21 in the hidden editor (release, 16 threads, the
machine shared with other work), by `fill_frames.py` in the plants34
notes: a Mediterranean lawn 1000 by 800 added over MCP, `randomize_lawn`
with seed 1 and foliage 100, 771 forms and 4.76 million bricks in the
end. Each frame's length from `BRICKLOFT_FRAME_TIMES`, from the
Randomize to the frame the last join came in (the finished picture). The
Randomize's own frame, 3 to 4.8 s, is left out: it is the lawn composed
and built again, before any plant.

| | Frames over 100 ms | Time in them | Slowest | Slowest 1% | Median | Finished picture |
|---|---|---|---|---|---|---|
| Every plant's pieces filed in one pass a form (before d72a15a) | most | | 18 s | | 3.8 s | 36 s |
| One pass for all (d72a15a), two runs | 7 and 22 | 4.1 and 14.7 s | 0.69 and 1.36 s | 0.65 and 1.2 s | 21 ms | 11.7 and 24.1 s |
| In waves, a join a form apiece (151739f), two runs between those | 7 and 6 | 2.1 and 1.7 s | 0.55 and 0.65 s | 0.26 and 0.19 s | 20 ms | 11.2 and 12.7 s |

Each plant is joined to the lawn, so a plant arriving changed the join
of the lawn and every plant. The join was begun again on its thread,
stopping the one under way, and while it was put together every form was
drawn apart: each arrival was all 4.7 million bricks coloured, sorted
into the forms' sets and compared with the card's, and again when the
join came, 0.4 to 1.4 s a frame. Now:

- plants built while a join is under way are held, and given their
  bricks when it comes, at most once a second (`WAVE_MS`), the last at
  once (`State::build_owed`);
- a join is kept a form apiece with a print of each form's pieces
  (`painting::Part`), and the view colours and gives the card again only
  the forms whose print, or whose description, colour or place, changed
  (`State::prints`, `drawn_from`);
- while a join is put together, the forms that have only gained bricks
  since the last are drawn apart on it (`State::stand_in`), and it is not
  waited for;
- a join's thread shares the other forms' bricks (`Item::built` is an
  `Arc`) where it copied 3.4 million of them.

What is left is a frame of 150 to 650 ms for each wave, six or seven in a
fill. The lawn is the form being edited, and a wave cuts it where the
plants stand, so its 1.4 million bricks are coloured (50 to 100 ms),
sorted (30 to 80 ms), compared tile by tile (30 to 45 ms) and the changed
tiles given to the card (50 to 90 ms) in one frame, with the new plants'
tiles (55 to 155 ms). Under 100 ms needs that work done on the join's
thread, or the lawn's tiles changed only where a wave cuts it
([Still slow](#still-slow)).

Where a plant's one-thread time goes, by the stage its bar is in
(`BRICKLOFT_ALONE`, 206 plants, 35.2 s): fitting 30.7 s (87%), colouring
2.1 s, shaping 2.0 s, texturing 0.4 s. Fitting is mostly choosing each
surface cell's brick from 64 samples of the plant's solid
(`fit_volume::classify`), which is now found a cell at a time (see
[trees](#trees)): the same 722 plants, the same bricks to the last (a
print of every brick and colour, before and after), in 3.9 s where they
took 10.9 to 12.3 s, run one after the other on the same machine.

MCP's `randomize_lawn` now answers as soon as the plants are set down,
as the panel's does, and the plants build behind the window
([mcp.md](mcp.md#long-work)).

#### Each form's share of a join drawn on the join's thread (waves39)

The join's thread now colours each form's share, sorts the solid bricks
from those seen through and sorts the solid ones into tiles
(`state/drawing.rs`); a form whose share is the same pieces coloured the
same way as in the last join keeps its drawing. The window's thread
compares each tile with the one it holds and hands over the changed ones
without copying them (`tiles::Tiles::adopt`; a tile is one shared list
from `Tiles` to `shown`'s thread to the renderer). A drawing is used only
while the form is coloured as it was made (`DrawnBy`: paint, box, water,
picked or not); otherwise the window colours the form as before.

Measured with `fill.py` (brickloft-notes/waves39), the 1000 by 800
Mediterranean at 100% flora, 769 plants, 4.7 million bricks; the machine
shared with other agents (load median 100% for the first run, 81% for
the second). `thread_ms` is the window thread's own processor time in
the frame (`QueryThreadCycleTime`, a new last column of
`BRICKLOFT_FRAME_TIMES`), which another program's load does not lengthen:

| | before (70e7cf6) | after |
|---|---|---|
| a frame a join came in (processor time) | 126 to 279 ms | 65 to 142 ms |
| frames over 100 ms of processor time, call to finished picture | 13 | 4 |
| Randomize's own frame | 3,666 ms | 3,248 ms (unchanged: not yet moved) |

What is left in a join's frame (from probes, removed): the lawn's water
built into seen bricks and their bits again though it did not change
(20 to 40 ms), the edited lawn's bricks copied for each new join
(`State::built` is not shared; 25 to 85 ms in the frame a wave begins a
join), and the plants arriving drawn apart, coloured on the window's
thread (20 to 50 ms). Every frame also spends about 12 ms in
`settle_joins`, which makes the list of 771 forms once for each form.

#### The rest of a wave's frame off the window's thread (waves40)

Each of those, done:

- `settle_joins` makes the list of forms once and writes each settled
  place into it (`blend::settled` reads only the places), and `settled`
  makes a form's box, a pass over its bricks, only for forms that could
  line up (a blend, no pattern, the same grid): about 12 ms a frame with
  771 forms, before;
- `State::built` is an `Arc`, so a join's thread is given the edited
  lawn's 1.4 million bricks and not a copy;
- a drawing's bricks seen through are shared with the form's last
  drawing where they are the same (`Drawing::seen`), and the view does not
  lay the edited form's water again while its drawing gives the same list
  by the same water (`own_seen_laid` in `lib.rs`);
- the bricks of the form being edited and of the others are found by one
  `partition_point` in the list, which is in form order, and not by a pass
  over every brick for each set;
- a plant built behind the window is coloured and sorted into tiles on
  the thread that built it, as it is drawn apart while the join of its
  wave is put together (`Part::drawn_apart`, `State::apart`, used by
  `stand_in`); the parts are let go once a join that covers them has
  come.

Measured with `fill.py` (brickloft-notes/waves40), the same fill, both
runs on the same afternoon (load median 65% and 76%); the same 4,699,964
bricks in the end:

| | before (15e6721) | after |
|---|---|---|
| window thread's processor time a frame, median | 22.9 ms | 8.6 ms |
| slowest 1% | 116 ms | 35 ms |
| frames over 100 ms of processor time, Randomize's own among them | 7 | 1 |
| Randomize's own frame | 3,304 ms | 3,140 ms (not yet moved) |
| finished picture after the call | 19.8 s | 17.0 s |

#### Randomize off the window's thread (waves40)

Randomize's own frame was the lawn composed (`land::compose`), built
again and planted (`land::planted`) on the window's thread: 3.1 to 3.7 s
of its processor time on the 1000 by 800 lawn. That work is now one pure
function of the lawn's settings (`state/randomize.rs`, `compose`), which
the panel's press and MCP's `randomize_lawn` run on a thread of their own
with a bar; the window draws the old lawn meanwhile and puts the
landscape in place when it is done, if the lawn has not changed since
(`poll_randomize`, `finish_randomize`). The lawn is built with its new
foliage and number, which change none of its bricks, so the next frame
does not build it again for them, as it did. The landscape is the one a
Randomize here and now makes (`randomize_behind_the_window_is_what_randomize_here_makes`).
The window's share of a press on the test lawn is 0.2 to 0.4 ms of
processor time, counted on every thread it uses
(`randomize_makes_a_lawn_a_landscape_in_one_step_with_plants_built_behind_the_window`).

It read 18 to 87 ms when the editor's other tests ran beside it, nearly
all of it in the frame that put the landscape in place (meter52). That
frame asked how far the lawn reached (`State::note_reach`) of the store
of kept lawns, `grass::kept`, which holds four lawns for the whole
program and lends a lawn out while a thread builds on it. The other
tests' lawns had pushed the composed lawn out, so the window laid it out
again, 50 to 100 ms of processor time over every core. How far a lawn
reached is now asked on the thread that built it, by Randomize's
`compose` and by a build behind the window (`build::reach_of`), and the
window takes the answer with the bricks.

Measured with `fill.py` (brickloft-notes/waves40, run r2, load median
47%): the call's frame 25 ms of the window thread's processor time, where
it was 3,140 ms (run f1, the same day). The frame that puts the landscape
in place is still 793 ms (632 of them in the build stage, which is where
`poll_randomize` runs), and the frame that answers the call 125 ms: what
in `finish_randomize` costs that on a lawn of 1.4 million bricks is not
yet found ([Still slow](#still-slow)). Median frame 7.6 ms, finished
picture 15.4 to 16.4 s after the call, the same 4,699,964 bricks.

#### The landscape put in place (finish42)

Probed with timers in `finish_randomize` and the frame loop, the 632 ms
was `join_where_touching`: the workspace's first form stood inside the
new lawn's box, so `Standing` listed all 4.8 million cells of the lawn in
a hash set to look its cells up. `joins::overlap` looks only in the box
the two forms share, testing each brick's box before its cells: the same
answer (test `forms_overlap_within_their_shared_box_as_their_cells_do`,
against `Standing`), 1.3 s on the clock down to a few milliseconds. The
rest of that frame was moved into `compose`, on Randomize's own thread:
the lawn's box (`put_bounded`, 8 ms), the lawn coloured and sorted into
tiles as `stand_in` draws it while its plants' join is put together
(`Part::drawn_apart`, kept in `apart`; 80 ms of colouring and tiling, test
`a_randomized_lawn_is_drawn_on_the_thread_that_composed_it`), and the
plants made forms and marked (`landscape::sown`, 30 ms). The layers seen
through went to `shown`'s thread (below). The frame that answers MCP made
the workspace's 771 forms one after another (60 to 70 ms) and wrote the
answer out (35 ms): each form is now told on every core
(`tools::workspace`), and the socket's thread writes the answer
(`Answer::Json`), which also makes each `get_workspace` cheaper.

`fill.py` (brickloft-notes/finish42), window thread's processor time:

| | base (5f92176) | finish42 |
|---|---|---|
| frame that puts the landscape in place | 795 ms (build stage 638) | 30 ms (build 5.5) |
| frame that answers the call | 119 ms | 67 ms |
| slowest frame, call to finished picture | 795 ms | 67 ms |
| frames over 100 ms | 2 | 0 |
| median frame | 7.9 ms | 7.5 ms |
| finished picture after the call | 15.4 s | 14.2 s |

Load median 44% and 53%; the same 4,699,964 bricks. That frame still
lasts about 85 ms on the clock: `prints` waits `SLOW_BUILD_MS` for the
plants' join, which on this lawn takes seconds (waiting, not work).

#### The layers seen through off the window's thread (finish42)

The faces glass of one colour hides (`faces::seen_bits`) were worked out
on the window's thread for the whole of a water or glass layer at each
change of it: 41 ms of the frame a landscape came in (its water, in the
"sets" stage). The frame loop now hands each layer to `shown`
(`Shown::seen`), whose thread works its bits out with the tiles' and hands
back the last layer asked for (`Shown::take_seen`); the card keeps the
layer it has until then, so no face shows between panes of one glass
while they are worked out, at the cost of the layer coming a frame or two
after the solid bricks. "sets" in that frame: 41 ms to 2.9. Tests:
`a_layer_seen_through_comes_with_its_bits` (shown), and
`two_bricks_of_one_glass_show_as_one_block` (hidden, OpenGL and Vulkan).

A Canvas's Transparency moved from 0 left its picture unseen for 1.5 to
1.9 s (fix115; a circle of radius 60 with a picture of many colours, in
a hidden editor): the solid tiles let the picture go in that frame, and
the layer it went to waited for its bits. Those were slow because
`seen_bits` makes an index a colour, and each index shared its 48 sorts
among threads started for it: a picture of 3,000 colours, 14,400 bricks,
took 2.9 s, where sorted in place below `faces::SHARED_FACES` faces it
takes 18 ms. And a recolour that moves bricks between the solid tiles and
a layer (`state::same_bricks`) now gives the layer at once, every face
drawn, and again with its bits (`Shown::seen`), so in no frame is a brick
in neither or in both. Tests: `a_transparency_changed_is_drawn_whole_in_the_next_frame`
(state) and `a_layer_of_many_colours_is_worked_out_in_a_frame_or_two` (faces).

#### Measured quiet (measure44)

The same fill, 2026-11-22, the machine to itself, the renderer the card
chooses (Vulkan), brickloft-notes/measure44 `run.py ... fill 1000 800`.
Frames from the call to the last join (the finished picture):

| | daa5645 (faces31's bits) | 268b3ef |
|---|---|---|
| frames over 100 ms | 10 | 0 |
| slowest | 2,867 ms (the Randomize's own frame) | 83 ms |
| slowest 1% | 181 ms | 35 ms |
| median | 21.4 ms | 16.2 ms (paced at 60) |
| window thread: median / 1% / slowest | not timed then | 7.5 / 32 / 64 ms |
| finished picture after the call | 12.7 s | 11.6 s |
| peak memory: working set / private | 2.3 / 2.8 GB | 2.2 / 2.7 GB |

769 plants and 4.7 million bricks in each. On OpenGL the same lawn
finished as soon (14.8 s) but draws at 178 ms a frame still and 244
flying ([Where it stands](#where-it-stands-2026-11-22)).

#### OpenGL's draw calls (gldraw45)

measure44 found OpenGL drawing the planted landscape at 165 to 320 ms a
frame: each plant a form, each form a set of its own, each set drawn a call
a shape a tile through three-d, which sets every attribute again for each
call (docs/plan/rendering.md, "OpenGL's draw calls"). Now the other forms
are one set, every brick of a shape in one buffer, and a call draws a run
of tiles. 2026-11-22, release, hidden, 1920 by 1080, OpenGL, the machine to
itself (quiet.py before each run: load 5 to 24%), brickloft-notes/gldraw45
`run.py LABEL EXE gl fill W H` and `calls.py`; before is 4c69c7a, after
the staging commit. Frame interval median / slowest 1%, work = max(processor,
card):

| | 2000 by 400 before | after | 1000 by 800 before | after |
|---|---|---|---|---|
| still: interval | 193 / 291 ms | **19.6 / 47.6** | 213 / 330 ms | **20.6 / 49.1** |
| still: work, card | 199, 190 ms | 19.7, 19.7 | 213, 212 ms | 20.6, 20.6 |
| flying: interval | 260 / 382 ms | **18.9 / 23.8** | 293 / 424 ms | **19.3 / 21.3** |
| draw calls still / flying (median) | 7,165 / 9,850 | 174 / 268 | 7,553 / 10,364 | 186 / 303 |
| frames over 100 ms, whole run | 120 of 421 | 2 of 1,392 | 125 of 412 | 2 of 1,362 |
| window thread: median / 1% / slowest | 8.2 / 66 / 197 | 6.4 / 19 / 182 | 8.7 / 62 / 205 | 6.7 / 18 / 173 |
| window thread flying (median) | 42.5 ms | 6.8 ms | 45.9 ms | 7.2 ms |
| bricks on the card at the end | 3.7 of 4.1 million | all | 3.7 of 4.1 million | all |
| peak memory: working set / private | 2.7 / 3.6 GB | 2.4 / 3.3 GB | 2.6 / 3.4 GB | 2.3 / 3.2 GB |

(Of the two slow frames, one is the landscape's own build by `add_form`,
before the Randomize; the other, 136 and 178 ms, came while the plants
arrived, 8 and 18 ms of it the window thread's own time: traced in
[OpenGL's slow frames while plants arrive](#opengls-slow-frames-while-plants-arrive-glfollow47).)
Before, the card had not been given every plant when the run ended; in
the pictures' runs it took 227 s, after 22 (Vulkan 10). Pictures from four
cameras (brickloft-notes/gldraw45 `pic45.py`, `cmp45.py`): before and after
the same but for the panel's port number and 0 to 12 pixels of the view
(depth ties between forms that overlap, drawn in another order); OpenGL
against Vulkan 1.7 to 4.2% of pixels over 32 levels apart (measure44's lawn:
5.9%).

What is left is the card's work on corners, about 19 ms: at a quarter of
the pixels (960 by 540) the frame is as long, and reading each brick's form
from the table costs nothing measurable (19.0 ms either way). Vulkan drawing
every brick from its look's mesh, as OpenGL does (`BRICKLOFT_VULKAN_MESH=0`),
takes 30.6 ms; its 6.9 comes from mesh shaders, which emit only the faces
shown. Half the corners of this scene's bricks are on faces shown (50% of
the landscape's, 55% of the plants'), so meshes of only the shown faces
would at most halve OpenGL's 19 ms, for a call for each set of faces shown
(1,524 sets, 99% of the bricks in 585).

The lawn 300 by 240 under the brush, OpenGL, two runs each (faces31
`split.py`): from the last build to the screen 42.8 and 42.9 ms before,
40.0 and 40.1 after; a touch 80 to 86 before, 67 to 72 after; giving a
touch's tiles to the card 4.3 to 4.8 ms a frame before, 5.2 to 5.3 after
(written straight into the shared buffers it was 7.1 to 7.8, the slowest
tenth 15: the driver waited on the card; now each write is staged and
copied on the card, and a tile that outgrows its range is given an eighth
to spare). Its pictures, touched and built whole, are the same to the
pixel in the view as before gldraw45, and OpenGL against Vulkan 5.894% as
measure44 found.

#### OpenGL's slow frames while plants arrive (glfollow47)

The same landscape, 2,000 by 400 at 100% flora, OpenGL, traced with
probes since taken out (brickloft-notes/glfollow47). As each group of
plants arrives the shadows are cast again, about 250 times in the
arrival. The frame after a cast waited in its scene stage, the window
thread idle, inside the driver's making of the frame's framebuffer
(`canvas.target()`): three-d makes a new shadow map (2048 by 2048
depths) at each cast and lets the last go while the card may still draw
with it. A `glFinish` after the cast moved the whole wait there (21 ms,
the shadow pass's own work). The shadow map is now made once and drawn
again at each cast (`render/sun.rs`, three-d's light otherwise word for
word).

| arrival phase, frames that cast | before (base, unprobed) | after (two runs) |
|---|---|---|
| scene stage after a cast, median / p90 | 16.0 / 37.7 ms | 2.2 / 9.9, 1.3 / 2.6 ms |
| of those over 30 ms | 48 of 243 | 3 of 257, 4 of 256 |
| frames over 100 ms in the arrival | 4 | 1, 2 |
| interval 1% | 67.6 ms | 71.3, 59.3 ms |

One wait a run is left, 250 to 310 ms, in the same place (making a
framebuffer) but not after the casts, sometimes with the window thread's
own time (up to 460 ms in the probed runs): the driver's work, its cause
found by glstall50 ([OpenGL's stall while plants arrive](#opengls-stall-while-plants-arrive-glstall50)). Keeping the shadow map's framebuffer as well changed nothing
measurable. The frames that wait come while the other forms' bricks grow
by 50,000 to 70,000 a frame, with 2,000 to 4,000 staging writes a frame,
each `bufferData` a new allocation for the driver; but most frames with
as many writes do not wait. Load during the runs: median 26 to 54% (another
agent at work; another editor ran in one run). Pictures from the four
cameras before and after: the same but for the panel's port number (26
pixels).

#### OpenGL's stall while plants arrive (glstall50)

glfollow47's last slow frame, found with the driver's own report: the
debug output (`KHR_debug`, `glDebugMessageCallback`, every type and
severity, synchronous and not; probes since taken out,
brickloft-notes/glstall50 `dbg.py`) during the arrival, against each
frame's fences. Each wait came with a pair of these, the instance buffer
and the bits buffer of one shape, the wait between the two messages:

    Buffer performance warning: Buffer object 151 (bound to
    GL_VERTEX_ATTRIB_ARRAY_BUFFER_BINDING_ARB (4), (5), (6), and (8), usage
    hint is GL_DYNAMIC_DRAW) is being copied/moved from VIDEO memory to
    HOST memory.

A shape's buffers are made again each time they grow (426 times in a
run); made `DYNAMIC_DRAW`, a hint that the program writes them, the
driver moved most new ones to the computer's memory once they were drawn
from (294 pairs a run) and said "the GPU is the primary producer and
consumer ... try GL_STREAM_COPY_ARB, GL_STATIC_COPY_ARB, or
GL_DYNAMIC_COPY_ARB". A move waits for the card to finish everything
given it, and a hidden editor, which never swaps, was eleven frames ahead
of the card in most frames (a fence at each frame's end, counted at the
next): most moves took a few ms, the worst 75, 223 and 367 ms. The wait
fell on the first call that needed the driver's own thread, which was
making the frame's framebuffer, hence glfollow47's finding.

Now the buffers are made `DYNAMIC_COPY` (`bricks::buffer`): the moves
never come (0 warnings a run where there were 657). As backstops,
whatever the cause: the OpenGL renderer gives the card at most two frames
it has not finished (`render::gl::AHEAD`, a fence at the end of each
frame), so a wait for the card is two frames at most, as on Vulkan; and
the frame loop gives the card at most 6 MiB of bricks a frame past the
first group (`OWN_FILL_BYTES`, beside `OWN_FILL_MS`), since a driver on a
thread of its own uploads after the window's clock has stopped (up to
170,000 bricks went in a frame's 6 ms). A staging ring in place of a
`bufferData` a write (2,000 to 4,000 a frame) was not needed: with the
moves gone, no frame of the arrival waits on the driver.

2026-11-22, release, hidden, 1920 by 1080, `run.py LABEL EXE gl fill
2000 400`, base 2eab003 and after alternating, three runs each, the
arrival from the Randomize to the first look round (`summary.py`). The
machine was not to itself: quiet.py waited each time (load 9 to 26% when
it let a run start), then load median 35 to 77% during the runs (another
agent compiling in one base and one after run; another editor running in 1 of
10 samples of one base run and 7 of 12 of one after run); the window
thread's own time is the figure load does not lengthen.

| arrival, 3 runs each | base | after |
|---|---|---|
| interval median / 1% | 20.2 to 20.7 / 58.7 to 74.3 ms | 20.3 to 20.7 / 49.4 to 50.7 ms |
| slowest frame | 337, 449, 258 ms | 86, 87, 110 ms |
| frames over 100 ms waiting in the scene stage | 3, 4, 3 | 0, 0, 0 |
| window thread median / 1% / slowest | 5.2 to 5.8 / 26 to 30 / 72 to 326 ms | 5.0 to 5.6 / 25 to 28 / 68 to 77 ms |
| card median | 20.0 to 20.1 ms | 20.0 to 20.2 ms |
| plants built (`filled_s`) | 12.8 to 15.1 s | 13.7 to 14.1 s |

The one frame over 100 ms left (110 ms in one after run, 147 in one base
run, 62 to 94 ms of the window thread's own time in every run) is not
OpenGL's: it is MCP answering the `randomize_lawn` call once the lawn is
made (`tools::randomized_told`: `build_owed` and the workspace as JSON,
818 forms), which the panel's Randomize does not do; it passes 100 ms
only under load. Every brick on the card after the jobs ended (`pic45.py`,
sampled every 2 s): 22 s base, 24 after, Vulkan 10. Pictures from the
four cameras (`cmp45.py`): base and after the same but for the panel's
port number (74 pixels), OpenGL against Vulkan 1.7 to 4.1% of pixels over
32 levels apart (measure44's 5.9%). The lawn 300 by 240 under the
brush (`lawn86`, two runs each, faces31 `split.py`): from the last build
to the screen 40.2 and 48.5 ms base, 38.3 and 45.2 after.

## Resting in the background

The user asked on 2026-11-24 whether the graphics card keeps drawing
while the editor is in the background. It did: the window drew every
frame at the screen's rate whether it had the focus or not. **Rest in
the background** (features.md, `editor/src/rest.rs`) stops that. While
the window is not the one in use, a frame does everything but draw. It
casts no shadows, draws no scene, paints no panel and shows nothing.
The frames come fifteen a second by the clock instead of at the
screen's rate.

Measured on 2026-11-24 at idle90, release, Vulkan, on an RTX 4060 Ti
(driver 616.56). The editor ran in a visible window of 1280 by 800 on a
free port. It held a filled sphere of radius 60 (1,585 bricks), and
each run lasted 15 seconds once the sphere was built. The card's figure
is the sum of the process's `\GPU Engine(pid_N_*)\Utilization Percentage`
counters, averaged over one-second samples. The processor's figure is
the process's processor time over the wall time, in percent of one
core. "Rested" is the change in `get_workspace`'s `frames_rested` per
second.

| Window | Setting | Card % (mean, max) | Processor % of a core | Frames rested a second |
|---|---|---|---|---|
| in front | off | 11.5, 12.5 | 12.8 | 0 |
| in front | on | 11.4, 12.3 | 15.0 | 0 |
| behind another window, not focused | off | 10.9, 12.0 | 9.5 | 0 |
| behind another window, not focused | on | 0, 0 | 2.1 | 14.8 |
| minimised | off | 2.7, 4.0 | 8.4 | 0 |
| minimised | on | 0, 0 | 2.0 | 14.8 |

With the setting off, a window that has lost the focus costs the card
what one in front does. Even minimised it still draws, at about a
quarter of the card's time, and the processor's cost barely falls.
With the setting on, the card does nothing in the background. The
processor drops to about a sixth: what remains is fifteen wakes a
second to answer MCP, take in builds and lay the panel out (egui's
layout runs, its painting does not). In front, the setting changes
nothing: the two rows for a window in front differ by run-to-run noise.
The scene was small, so the card's share would be larger with a large
landscape, and so would the saving.

## Where it stands (2026-11-22)

268b3ef, release, hidden, 1920 by 1080, paced at 60 a second, the machine
to itself (load before each run 3 to 27%), brickloft-notes/measure44
`run.py` (logs in its run folders). "Work" is a frame's max(processor,
card), median / slowest 1%; "over 100 ms" counts frames that lasted that
long on the clock; the window thread's figure is its own processor time
(`thread_ms`); memory is the peak working set / peak private bytes.

| Scene | Renderer | Bricks | Build | Still: work | Flying: work | Over 100 ms | Window thread: median / 1% / slowest | Memory |
|---|---|---|---|---|---|---|---|---|
| Oak 6 times its size, 660 tall | OpenGL | 370,176 | 1.14 s | 6.0 / 9.4 | 6.2 / 11.5 | 0 | 1.6 / 7.2 / 60 | 214 / 501 MB |
| | Vulkan | | 1.29 s | 5.3 / 6.6 | 5.3 / 10.1 | 0 | 1.1 / 1.8 / 31 | 175 / 301 MB |
| Pine 10 times its size, 1400 tall | OpenGL | 180,299 | 0.82 s | 5.1 / 10.6 | 5.5 / 9.3 | 0 | 2.8 / 3.9 / 45 | 140 / 282 MB |
| | Vulkan | | 0.86 s | 3.8 / 6.1 | 4.4 / 7.5 | 0 | 1.2 / 2.1 / 17 | 117 / 227 MB |
| Smooth union, sphere r 150 in an oak 3 times its size | OpenGL | 156,984 | join 0.79 s, moved 0.63 s | 5.8 / 12.2 | 5.8 / 8.4 | 2 (MCP) | 3.1 / 5.4 / 1,676 (MCP) | 513 / 742 MB |
| | Vulkan | | join 0.70 s, moved 0.60 s | 5.0 / 8.0 | 4.9 / 6.7 | 2 (MCP) | 1.1 / 3.3 / 1,695 (MCP) | 486 / 692 MB |
| Landscape 2000 by 400, Mediterranean, Randomize at 100% flora | OpenGL | 4,714,240 | answered 1.8 s, finished 11.8 s | **165 / 246** (gldraw45: 19.7 / 47) | **241 / 320** (gldraw45: 18.7 / 20) | **115 of 411** (gldraw45: 2 of 1,392) | 8.1 / 60 / 181 | 2.6 / 3.5 GB |
| | Vulkan | | answered 1.9 s, finished 11.9 s | 6.9 / 22.6 | 6.9 / 9.3 | 2 | 5.0 / 26 / 178 | 2.2 / 2.8 GB |
| Lawn 300 by 240 under the brush | OpenGL | 246,674 | touch 69 to 74 ms | 4.7 to 7.2 / 6.4 to 11.1 | 5.5 to 7.7 / 10.4 to 12.0 | 0 to 1 | 1.5 / 15 / 170 | 266 to 333 MB |
| | Vulkan | | touch 68 to 80 ms | 1.6 to 3.4 / 4.1 to 6.5 | 3.6 to 3.7 / 6.5 to 8.1 | 0 to 1 | 1.3 / 19 / 23 (brushing) | 223 to 270 MB |
| Lawn 300 by 240 in glass, one colour or two | both | 150,510 | | 1 to 7 / under 15 | 4 to 7 / under 16 | 0 | 2.3 / 3.2 | 160 to 177 MB |

- **The trees and the union are no longer slow to look at**: every still
  and flying frame is 4 to 6 ms of work on either renderer, none over
  100 ms. Their builds are behind the window: about a second for the trees,
  0.7 to 0.8 s for the union's join. The union's two long frames are MCP's
  `add_form` and `update_form` building before they answer (the tools'
  `wait`, true unless told otherwise; [mcp.md](mcp.md#long-work)), not
  the panel's way.
- **The large landscape is slow on OpenGL only, and it is the drawing.**
  Built and planted in 12 s on both, it then draws in 7 ms on Vulkan and
  165 to 320 ms on OpenGL, 4 to 6 frames a second. OpenGL's frame grows
  with its draw calls, about 20 µs of the card's time each (1,653 calls
  59 ms, 13,630 calls 316 ms), where Vulkan draws 21,201 in 7 ms; the
  window thread's own processor time is 35 to 55 ms of it, so the rest is
  waiting on the driver and the card. Each plant is a form and each form
  a draw a shape a tile, twice with the shadows. OpenGL had still not given
  the card all the plants 18 s after they were built (2.4 of 2.9 million),
  its slow frames giving it fewer tiles each. Same on the 1000 by 800 lawn
  (178 / 244 ms). gldraw45 draws it in 19 to 21 ms: [OpenGL's draw
  calls](#opengls-draw-calls-gldraw45).
- **Memory**: the large landscape peaks at 2.2 GB on Vulkan and 2.6 GB on
  OpenGL (working set), 2.8 and 3.5 GB private; everything else under
  0.75 GB.
- **The touch on a lawn**: 53 to 103 ms from touch to screen, of which 35
  to 44 after its last build, on both renderers
  ([Touch to screen, quiet](#touch-to-screen-quiet)).
- **No brick hidden by a touch** (brickloft-notes/measure44 `pic.py`,
  `cmp.py`): the lawn 300 by 240 touched eight times with the brush, then
  pictured on each renderer at once and 4 s on, and the same lawn built
  whole in a fresh editor from its settings. Both renderers made the same
  217,495 bricks from the same pulls. Touched against built whole, each
  renderer's pictures are the same to the pixel but for 32 (OpenGL) and
  117 (Vulkan) grey pixels on the panel's background, its text; and OpenGL
  against Vulkan differ by the same 5.9% of pixels whether touched or built
  whole (they shade differently), so no brick is left hidden or shown
  wrongly on either.
- **The named measurements run.** `measure_core where_the_time_goes`: a
  plant's build is 85 to 95% fitting, nearly all of it the field's samples
  (an oak at its usual size: 0.67 s of fitting on one thread, 0.26 s a
  whole build on sixteen). `where_a_touch_on_a_lawn_goes`: a touch with the
  last build kept, 5.5 ms on the lawn 300 by 240 and 8.2 on 600 by 480 (16
  threads). `measure_editor timing_a_touch_on_lawns_of_three_sizes`: the
  600 by 480 lawn's touch, 12.7 ms built, 5.0 coloured, 3.1 finding the
  changed tiles. `timing_the_plants_of_a_large_landscape`: 722 plants,
  3.25 million bricks behind the window in 4.3 s, `build_owed` at most
  18.5 ms a frame. Logs in brickloft-notes/measure44 (`core-*.log`,
  `editor-*.log`).

## Still slow

A large landscape with its plants draws at about 50 frames a second on
OpenGL (19 to 21 ms a frame), against 60 on Vulkan, which needs 7 ms
([OpenGL's draw calls](#opengls-draw-calls-gldraw45)). The calls are down
to a few hundred; what is left is the card's work on the corners of faces
not shown, which Vulkan's mesh shaders leave out. While a planted
landscape's plants arrive, no frame waits on the driver any more
([OpenGL's stall while plants arrive](#opengls-stall-while-plants-arrive-glstall50));
the slowest left is MCP's answer to `randomize_lawn`, 62 to 94 ms of the
window thread.

Thin hollow spheres that fall back to the cell-by-cell fitter take about a
quarter of a second at radius 50 on one thread, and 55 ms on sixteen. They
still need tens of thousands of bricks.

A tree takes up to a second at its usual size on one thread, which is
what the browser has, and four times as long at twice the size, since its
time grows with its surface.

A lawn's first build grows with its area: 38 ms on sixteen threads for
one 600 cells by 480, and 207 ms on one. A touch after that is built
from what was kept of the build before, 4 to 6 ms on that lawn
([a lawn](#a-lawn)). What still grows with the lawn at every touch is in
the editor: every brick is given its colour again and compared with the
brick drawn before, 12 ms on a lawn of 335,000 bricks, so a touch on it
is about 21 ms before the graphics card is given anything
([a touch of the brush on a lawn](#a-touch-of-the-brush-on-a-lawn),
[future-work.md](future-work.md), More plants).

A very large revolve during a best-fit search is slow to respond. Each of
its builds is longer than a frame, so the view holds still for one build at
a time. The search's bar moves on between builds, and its Cancel stops it
there.

Pasting a prefab of large forms holds the window for one build of each
form, with no bar (see [Which work is slow](#which-work-is-slow)).

A long flat arch or band is as slow as it was, because the search for its
outline runs on one thread (see
[what stays on one thread](#what-stays-on-one-thread)). The browser page
has no threads at all (see [web-page.md](web-page.md#no-threads)), so every
build there takes its one-thread time.
