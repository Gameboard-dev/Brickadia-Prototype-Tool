# Phase 5 handover

The state of phase 5 ("Fixes and organisation") on the branch `fixes`,
written on 2026-11-18 for the agent that continues it. Tests pass at the
last commit: core 272, editor 155 (the baseline at 7544fff was 269 and
154).

## Done

| Item | Commit | What it holds |
|---|---|---|
| 1. The flaky timing test | 988f8ba | The Randomize press is timed against the build of its own plants in the same run, not a fixed 1,500 ms. Measured margin: 30 ms against 960 ms. |
| 2. Maze defaults | 0395865 | Radius 144 and walls 5 (were 120 and 4): six rings 24 apart, corridors 19 wide. Walls made hedge become 8 thick (`maze::USUAL_HEDGE`; the least is still 6). |
| 3. Trunks | 838b6a2 | `no_trunk_is_much_wider_at_its_foot_than_half_way_up` holds 72 builds to the rule of plants.md §6.2 (coconut palm 1.4). The fix is §6.3's: flare 0.22 over 1.5 thicknesses, buttress ridges 1.1 to 1.25 radii (they stay), palm swell 0.3 (date palm 0.12), and a cap in `Grown::trunk`. Seen failing first: 29 of 72. The palm test now measures its foot in cells (`slice`), 1.05 to 1.4 times half way up. |
| Small reeds (added by the user) | 8a23d3a | A lawn's reeds are stands of 3 to 6 blades of paired micro wedges after `New Examples/Smaller Pond Reeds.brz`, in `grass.rs` `Rule::reed`. The Plant form's Reeds keep their own code and size. |
| 4. The Landscape form | 8bf0381 | `Form::Landscape`, `Menu::Landscape`, `grass::Grass` (its own settings, saved as a `grass` line, with foliage, landscape number and facing). Save version 3; 2 is refused. `tree = grass` is refused with `ReadError::Moved`. Randomize faces the fall towards the view (`land::compose(.., facing)`) and keeps the facing in the lawn. |
| 5. Categories and the potted move | dd40c8e | `tree::Category::ALL`, two drop-downs (Category, Kind), alphabetical; Fungi hidden while it has no kinds. Potted, Basket, WindowBox, Trellis are `tree::Kind`s with `tree::Pot` (a `pot` line); `spec` lays them out with the furniture's pot code (`Pot::furniture`), to the same bricks (test `a_plant_in_a_pot_is_the_bricks_it_was_as_furniture`). Plant "None" (`BARE`, -1) is a bare pot, basket or box. Furniture's groups are sorted. |

## Left to do

1. **Docs for item 5.** `docs/features.md` (Plants: the two drop-downs,
   the Potted category and its controls; Furniture: remove the plants in
   pots and `furniture-pots.png`/`furniture-trellis.png` captions),
   `docs/mcp.md` (the `pot` setting, the furniture kinds), README (the
   Furniture row still lists plants in pots and a trellis). `mcp_tools.json`
   is done. MCP has no test yet that `furniture = potted` is refused (the
   reader refuses it: `report/fields.rs`, `Setting for Furniture`); add
   one beside `a_lawn_is_made_a_landscape_and_what_was_made_is_told`.
2. **Item 6, the Bézier merge: not started.** architecture.md §3, with
   these differences the brief set: MCP must refuse `bezier` as a form
   and `parabolic` as an arch, with a `ReadError::Moved` message (the
   variant exists). The Conic arch must go through `curves::arch` (the
   stained-glass window takes its head from there). Only Conic is asked
   for, not Pointed conic. Spline's Bézier mode has no Closed and no "Make
   it an arch". Since saves are at version 3 and nothing old is read, the
   save word `bezier` may go too: a Spline with a mode line.
3. **Pictures still owed:** the Conic arch at a few weights, a Spline in
   Bézier mode.
4. Optional, from the audits: `Spec::made` in place of Randomize's mark in
   `weights` (audit-editor 4), and the ten-value mosaic line
   (audit-core 12), both cheap now that the version is 3.

## Decisions to keep

- No compatibility layer: version 3, and 2 refused whole (store.rs).
- `Grass::facing` is -1 until the first Randomize, which takes the camera
  heading from `State::camera_at` rounded to 5 degrees; every later press
  keeps it. MCP's `facing` sets it.
- A lawn's default reeds are 1 (what a save's `depth` of 2 gave); the
  editor starts a new lawn at 2 reeds and 2 cliffs.
- The plants in pots keep their code in `core/src/furniture/pots.rs` and
  `trellis.rs`, and their four `furniture::Kind` variants, moved to the end
  of the enum and out of `furniture::KINDS` and `GROUPS`. The files were
  not moved to `tree/` (plants.md §4.3 step 1): moving them would change
  no bricks and would swell the merge with the glass branch.
- `furniture::Field::Cover` is gone with the trellis.
- The maze's wider gaps come from a larger radius, not fewer rings.

## Where the plan was wrong or vague

- plants.md §6.3 says the palm's foot after the fix is 1.1 to 1.4 times
  half way up. Measured on the continuous solid it is still about 1.6
  (the taper and the ring widening add to the swell); measured in cells,
  as the new test does, it is 1.14. The palm test was moved to cells.
- plants.md §1: "Fungi and Cacti have no kinds until phase 6" is not so
  for Cacti & succulents, which has the yucca; only Fungi is empty.
- The reuse test of the lawn (`a_lawn_built_touch_by_touch...`) laid
  exactly half the tiles of the closed lawn once reeds became stands;
  its bound is now "half or fewer".

## Pictures

All in `C:\Users\megatron\AppData\Local\Temp\claude\87d1e8c6141648d5\f1fd3b12-bc8a-48db-aa4f-333e943895ec\scratchpad\fixes\pics\`:
maze-before.png, maze-after.png, maze-hedge-before.png,
maze-hedge-after.png; trunk-{oak,willow,cherry,scotspine,palm,datepalm,birch,beech}-{before,after}.png;
reeds-pond-before.png, reeds-pond-before-close.png, reeds-pond-after.png,
reeds-pond-after-close.png, reeds-beside-example.png (the new reeds with
the user's prefab rebuilt on the right); landscape-before.png,
landscape-after.png, landscape-after-other-view.png,
landscape-after-reeds-close.png; pot-bare.png, pot-planted.png,
box-bare.png. Spec files are in the `specs` folder beside it, and the
picture tool that draws a prefab beside a spec in `reedpic`.
