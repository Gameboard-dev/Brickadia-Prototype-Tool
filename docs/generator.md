# The picture generator

A stained-glass window whose Subject is **Generated (from prompt)** is
drawn from a picture that a text-to-image model makes from a few words,
such as "a peacock with its tail spread". The model runs in a small
service on your own computer, and the editor asks it for a picture over
the computer's loopback address, `127.0.0.1`, port 7879. Nothing leaves
the computer, and the editor never starts the service: you start it, and
the editor asks whether it is there only when you open the Generated
subject or press **Generate**.

The service itself is not built yet. It is planned as a Rust program in a
later round of work. Until then the panel says so, and a window takes a
picture from a PNG or JPG file dropped or pasted on it (Subject **From
image**), which is turned into glass by the same method. This page sets
out what the editor asks of the service, so that the service can be
written against it.

## What the picture must be

The converter turns each pixel of the picture into glass as it is
([algorithm.md](algorithm.md), section 7.14, "A window drawn from a
picture"). It looks for nothing in the picture and cuts nothing out, so
the picture must already be the window's glass, and nothing else. Five
things follow, and the editor puts them round every prompt, in one place
in the code (`full_prompt` in
[core/src/glass/pictorial.rs](../core/src/glass/pictorial.rs)):

- **Flat and seen from directly in front.** A photograph of a cathedral
  window taken from below and at an angle is squeezed, and its colours
  are the light falling on it rather than the glass. The user found that
  such pictures "translate incorrectly into microbricks since the sample
  image is deformed and its colours affected wrongly by the lighting".
- **The glass fills the canvas edge to edge, in the window's shape.** A
  wall, a frame or a room round the glass would be built as glass, since
  nothing is cut away. The prompt names the shape: "a round window", "an
  arched window" or "a rectangular window".
- **Even, bright light from behind.** Each piece then shows its own
  colour, and no part of the window is in shadow.
- **Clear contrast between pieces, with distinct dark lead lines.** The
  cells keep a dark line as dark cells, so the lead comes from the
  picture itself.
- **The subject in the middle,** since the picture covers the window from
  its middle and a window of other proportions loses its sides.

The amount of detail asked for follows the window's size: a window under
60 microbricks across asks for "a bold simple design of a few large pieces
of glass", one up to 140 for medium detail, and a larger one for "a
detailed design of many pieces of glass". A small window has few cells
across a shape, and fine detail would merge in it.

The whole text sent for "a peacock with its tail spread" on a round window
100 across is:

```text
flat stained glass panel of a peacock with its tail spread, seen from directly in front, not from below or at an angle; a design of medium detail, clear shapes in pieces of glass of several sizes; the glass fills and fits the whole canvas edge to edge in the shape of a round window, no wall, frame or background around it; the subject in the centre; even, bright light from behind; clear colour contrast between neighbouring pieces, with distinct dark lead lines between them
```

The test `the_prompt_asks_for_a_flat_front_view_filling_the_window_lit_evenly_with_clear_lead`
checks that every one of these parts is in the text.

## The request

The editor speaks a small protocol over HTTP, written down in
[plan/trellis.md](plan/trellis.md), section 2.1, and kept in
[editor/src/generator.rs](../editor/src/generator.rs):
`GET /v1/health`, `POST /v1/pictures`, `GET /v1/jobs/ID`,
`POST /v1/jobs/ID/cancel` and `GET /v1/jobs/ID/picture`. A picture is
asked for with a JSON body:

| Key | What it is |
|---|---|
| `prompt` | the full text above: your words inside the guidance |
| `seed` | the panel's Seed, so the same seed gives the same picture again |
| `width`, `height` | the picture's size in pixels: the window's own proportions, 6 pixels a microbrick along the longer side, from 512 to 1024, each side a multiple of 16 |
| `image`, `keep` | only when a picture is to be extended: the old picture as a PNG in base64, and the share of each side of the new picture it fills, in the middle |

The window's shape comes in twice: in the words of the prompt, and in the
width and height, which are the window's own proportions. A window
reshaped so far that covering it would crop over a fifth of its picture
asks for the picture extended to the new shape, and one shrunk below
three fifths of the size its picture was made for asks for a simpler
picture. Each is asked only once the window has kept its size for a
moment, so a drag of its dots does not ask at every step.

The service's answers are read by an allowlist: only the keys named in
`generator.rs`, each of its type, with strings short and printable and
sizes held to a limit. Its own words are never shown; the editor says its
own sentence for each error code, since another program may hold the
port. The service's token is kept on this computer, never in a save.
