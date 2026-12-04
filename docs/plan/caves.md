# Plan: caves, tunnels and bridges in the Landscape

The user asked on 2026-11-20 for the Landscape to work in three dimensions:
"stretch up a mound and bore a tunnel through it, leaving a bridge of
terrain". Today the ground is a height for each cell, solid from there down
to the foot ([core/src/grass.rs](../../core/src/grass.rs), `Ground`), so
nothing can have empty space under it.

## The design

The landscape becomes a distance function: the height surface, plus a list
of strokes in three dimensions, each adding a shape to the ground or cutting
one out of it. The first kind of stroke is a bore. Its two ends sit on the
ground, it has a radius, and its section is round or an arch with a flat
floor. A bore through a raised mound leaves the ground above it, which is
the bridge. Later strokes (overhangs, arches, free sculpting) use the same
list and need no other change.

The distance function is sampled into a sparse chunked volume: chunks of 16
or 32 cells a side in a hash map, where a chunk that is wholly solid or
wholly empty is one value. This is the idea of VDB (Museth, 2013). A large
stretched landscape of 1000 by 1000 cells and 200 tall is 200 million cells,
200 MB stored densely; stored this way it is about 12,000 surface chunks of
4 KB each, around 50 MB. A sparse voxel DAG compresses further, but is slow
to edit, so it is kept in mind for drawing distant chunks
([rendering.md](rendering.md)), not for the ground being edited.

The core's fitters already build bricks from a distance function and skip
empty and solid space ([performance.md](../performance.md)). A stroke
rebuilds only the chunks it reaches, on several threads, as a brush touch
rebuilds only its tiles today.

The volume is built ([core/src/volume.rs](../../core/src/volume.rs),
[performance.md](../performance.md#the-chunked-volume)): `Volume` samples
a distance function into chunks of 16 cells on threads, `resample` samples
again only the chunks a stroke reaches (`Stroke::reach`), `fit` gives the
bricks the cell-by-cell fitter would, and `tops` the cells that face up,
a tunnel's floor among them. `ground` makes a height surface a distance
and `stroked` adds and cuts strokes, round bores for now. A bore through
ground 384 by 384 samples 16 chunks in 4 ms; what is left is joining the
cells into bricks, which runs over the whole box (194 ms there) and is to
be held to the chunks a stroke reached and a margin of them before the
caves are built on it. Whether a DAG pays is in
[rendering.md](rendering.md#a-dag-or-hashdag-not-now-2026-11-20): not now.

Water, plants, the edge and the Plates style read upward-facing surfaces
from the volume instead of one top for each column. A tunnel's floor is
then a surface of its own, and a cave mouth can take moss or ferns later.

## The Bore tool

A new tool in the Landscape's brush: click the entry on the ground, click
the exit, and the bore is cut. A slider sets its radius, and a drop-down its
section. The default height is 32 cells, since the player is 25 cells tall.
Each bore is one step to undo, is stored in the save like a brush touch,
and has a dot at each end that can be dragged afterwards. Bore walls are
rock and the floor is soil.

## Choices still open for the user

1. Water in tunnels. A bore whose floor is under a pond's level could flood
   and carry a river through. Proposed: tunnels are dry at first.
2. Tunnels under the Plates style. Proposed: a bore snaps to whole studs
   across and whole plates up, its roof stepped in plates with ramps on the
   curve, and a radius of at least two studs, so there is no patch of
   microbricks among the plates.

## Order

This starts after the round on the shore in plates and the edge river
(branch `water13`) is merged, since both change the Landscape's ground code.
It is independent of the rendering work, whose occlusion culling matters
most in caves: from inside a tunnel almost all the landscape is hidden.
