# Plan: less repetition, smaller files, quicker to learn

The user asked on 2026-11-20 whether the code could be made less repetitive
and quicker for a new agent to learn, with no loss of quality. Each new agent
starts with no knowledge of the code, and the costly part of its work is
reading: finding where a change must be made and learning the conventions
there. Searching for a name is cheap; reading the long files that hold it is
not.

## What was found

The phase 3 audit ([audit-editor.md](audit-editor.md),
[audit-core.md](audit-core.md)) dealt with repetition inside functions.
Three larger costs remain.

The files an agent most often changes are long. At commit `8b6e56b`,
[editor/src/state.rs](../../editor/src/state.rs) is 7,688 lines,
[editor/src/panel.rs](../../editor/src/panel.rs) 3,086 and
[editor/src/mcp.rs](../../editor/src/mcp.rs) 2,584. An agent changing the
Landscape's panel reads around a 3,000 line file to find a 300 line
function.

One setting is written out in many places. The Landscape's Curviness
appears in twelve files: the spec, the lawn's code and its tests, the report
fields and the report text, the panel, the state, the MCP tools text, the
help text, the tree code, features.md and mcp.md. Its name, range, default,
save word, help text and MCP description are each written by hand in a
different file, and an agent adding a setting has to find and edit all of
them.

No document maps the code. [architecture.md](architecture.md) is the
blueprint of the pillar work. An agent learns which module does what by
reading them.

## The steps

Each step leaves the editor's behaviour the same, and the tests prove it: the
save round trips, the MCP tests, the pinned lawn prints and the hidden-editor
tests all pass unchanged before and after each step.

1. Measure the repetition. For each kind of setting (a slider, a tick, a
   drop-down) on each form, count the places it is written and what each
   place holds. The result is a table in this file, and it decides how far
   step 3 goes.
2. Split the long files by form. `panel.rs` becomes `panel/` with a file
   for each form's controls, and `state.rs` and `mcp.rs` are split the same
   way where a part belongs to one form. This is moving code only, with no
   change to what it does. It is done when no other branch is open on those
   files, since it would conflict with every one of them.
3. One table for each form's settings. Each setting is written once: its
   name, type, range, default, save word, help text and MCP description. A
   `macro_rules!` macro turns the table into the panel control, the MCP
   schema entry, the save line's reading and writing, and the help entry.
   No procedural macro crate is used, so compile times do not grow. A
   setting with behaviour of its own (a fallback note, a control shown only
   in some cases) keeps a hand-written hook beside its table entry.
4. A code map (`docs/plan/code-map.md`): each module in a line or two,
   and short checklists of the files a common change touches, such as adding
   a plant, a setting or a form. Each step above updates it.

## Order

The user decided on 2026-11-21 that this work comes before the
optimisation of [rendering.md](rendering.md): the code is cleaned up and
consolidated first, "to minimize the amount of effort needed to scan and
update the codebase (eliminating repetition, etc., unless it results in
worse performance)". A change that would make anything slower, at run time
or to compile, is not made, or is made only where the cost is measured and
negligible.


Step 1 can run any time, since it changes nothing. Steps 2 and 3 wait until
the open branches (the jungle plants, the shore in plates) are merged, and
run before or beside the rendering work of [rendering.md](rendering.md),
which changes other files (`lib.rs`, `bricks.rs`, `tiles.rs` and the
shaders).
