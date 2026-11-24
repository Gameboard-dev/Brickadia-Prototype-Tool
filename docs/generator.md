# The picture generator

A Canvas (see [features.md](features.md#canvas)) can be drawn from a
picture that a text-to-image model makes from a few words, such as "a
peacock with its tail spread". The model runs in a small service on your
own computer, and the editor asks it for a picture over the computer's
loopback address, `127.0.0.1`, port 7879. Nothing leaves the computer,
and the editor never starts the service: you start it, and the editor
asks whether it is there only when you open a Canvas's controls or press
**Generate**.

The service itself is not built yet. It is planned as a Rust program in a
later round of work. Until then the panel says so, and a Canvas takes a
picture from a PNG or JPG file dropped or pasted on the editor, which is
turned into bricks by the same method. This page sets out what the
editor asks of the service, so that the service can be written against
it.

## What the picture must be

The Canvas turns the picture into bricks as it is, each microbrick of
the face taking the colour of the part of the picture it covers
([algorithm.md](algorithm.md), section 7.14, "The Canvas: a face drawn
from a picture"). It looks for nothing in the picture and cuts nothing
out, so the picture must already be what the face shows, and nothing
else. A Canvas may be plain bricks or glass, so the editor asks for a
flat picture in no particular style, and a stained-glass look has to be
asked for in the prompt's own words. (While the converter was part of
stained glass, the editor asked for a stained-glass panel with lead
lines.) The editor puts five requirements round every prompt, written
in one place in the code (`full_prompt` in
[core/src/canvas/picture.rs](../core/src/canvas/picture.rs)):

- **Flat and seen from directly in front.** A photograph of a cathedral
  window taken from below and at an angle is squeezed, and its colours
  are the light falling on it rather than the glass. The user found that
  such pictures "translate incorrectly into microbricks since the sample
  image is deformed and its colours affected wrongly by the lighting".
- **The picture fills the canvas edge to edge, in the face's shape.** A
  wall, a frame or a room round the subject would be built too, since
  nothing is cut away. The prompt names the shape: "a circle", "an arch"
  or "a rectangle".
- **Even light.** Each part then shows its own colour, and no part of
  the face is in shadow.
- **Flat areas of clear colour, with strong contrast and distinct dark
  outlines.** The cells keep a dark line as dark cells, so the outlines
  come from the picture itself, and flat areas join into large bricks.
- **The subject in the middle,** since the picture covers the face from
  its middle and a face of other proportions loses its sides.

The amount of detail asked for follows the face's size: a face under 60
microbricks across asks for "a bold simple design of a few large
shapes", one up to 140 for medium detail, and a larger one for "a
detailed design of many shapes". A small face has few cells across a
shape, and fine detail would merge in it.

The whole text sent for "a peacock with its tail spread" on a circle 100
across is:

```text
flat picture of a peacock with its tail spread, seen from directly in front, not from below or at an angle; a design of medium detail, clear shapes of several sizes; the picture fills and fits the whole canvas edge to edge in the shape of a circle, no wall, frame or background around it; the subject in the centre; even light; flat areas of clear colour with strong contrast between neighbouring shapes and distinct dark outlines
```

The test `the_prompt_asks_for_a_flat_front_view_filling_the_face_lit_evenly_with_clear_outlines`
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
| `width`, `height` | the picture's size in pixels: the face's own proportions, 6 pixels a microbrick along the longer side, from 512 to 1024, each side a multiple of 16 |
| `image`, `keep` | only when a picture is to be extended: the old picture as a PNG in base64, and the share of each side of the new picture it fills, in the middle |

The face's shape comes in twice: in the words of the prompt, and in the
width and height, which are the face's own proportions. A Canvas
reshaped so far that covering it would crop over a fifth of its picture
asks for the picture extended to the new shape, and one shrunk below
three fifths of the size its picture was made for asks for a simpler
picture. Each is asked only once the Canvas has kept its size for a
moment, so a drag of its dots does not ask at every step.

The editor reads only the parts of the service's answers it expects: the
keys named in `generator.rs`, each of its own type, with strings short
and printable and sizes held to a limit, and nothing else is read. Its own words are never shown; the editor says its
own sentence for each error code, since another program may hold the
port. The service's token is kept on this computer, never in a save.
