# The picture generator

A Canvas (see [features.md](features.md#canvas)) can be drawn from a
picture that a text-to-image model makes from a few words, such as "a
peacock with its tail spread". The model is ERNIE-Image-Turbo, run by
[stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp)
in `brickloft-generator.exe`, a small program that ships beside the
editor. The editor talks to it over the computer's loopback address,
`127.0.0.1`, port 7879. Nothing leaves the computer except the Install
downloads, and those happen only when you press **Install**.

The editor starts the generator the first time you press **Generate**
or **Install**, and keeps it running until the editor closes. The first
picture reads the model from disk, which takes 20 to 30 s on a fast SSD.
After that the model stays in memory, and each picture takes only its
own drawing time (see [Hardware](#hardware)). The generator watches the
editor's process and stops when the editor closes, even if the editor
crashed. Started by hand, without `--editor-pid`, it stops after ten
minutes without a picture.

A Canvas can also take a picture from a PNG or JPG file dropped or
pasted on the editor. It is turned into bricks by the same method.

## Install

The editor's release includes `brickloft-generator.exe`, but not the
model or the runtime. They are too large for the release and are
downloaded once, into `%LOCALAPPDATA%\brickloft\generator`:

| Pack | What it is | Download | On disk |
|---|---|---|---|
| `cuda` | stable-diffusion.cpp's CUDA 12 build and NVIDIA's runtime DLLs | 977 MB | 1.3 GB |
| `vulkan` | stable-diffusion.cpp's Vulkan build, for other graphics cards | 31 MB | 90 MB |
| `model` | ERNIE-Image-Turbo (Q5_K_M), Ministral 3 3B (Q8_0) and the FLUX.2 VAE | 9.9 GB | 9.9 GB |

Open a Canvas's controls and press **Install**. The window lists the
packs for this computer, ticked, with their sizes and the free space on
the disk. CUDA is offered only where an NVIDIA card has at least 5.5 GB
of its own memory. The bar shows the bytes downloaded and the time left,
and **Cancel** stops the download. Files that are already there and
match are kept, so an Install that stops can be pressed again and
continues where it left off.

Every file comes from a pinned address: the runtime from
stable-diffusion.cpp's release `master-1127-79dc7ca` on GitHub, and the
weights from fixed revisions of three Hugging Face repositories (listed
in [THIRD-PARTY.md](../THIRD-PARTY.md)). The original
`baidu/ERNIE-Image-Turbo` repository holds only full-precision files, so
the quantised weights come from the GGUF publishers. Each download is
written as `.part` and renamed only when its size and SHA-256 match the
generator's built-in list (see [Security and
verification](#security-and-verification)).

## Hardware

The generator chooses its device when it starts:

1. **CUDA**, where an NVIDIA card has 5.5 GB or more of its own memory
   and the `cuda` pack is installed.
2. **Vulkan**, where any graphics card has that much memory. Pictures
   take about twice as long as on CUDA. An NVIDIA card falls back to
   Vulkan when the CUDA runtime is not installed or will not load, and
   the panel says so and offers the CUDA pack.
3. **The processor**, where no graphics card qualifies and the computer
   has 16 GB of memory or more. Pictures are at most 512 pixels across
   and take many minutes each.
4. **None**, below 16 GB of memory. The panel says so, and a Canvas
   still takes a dropped or pasted picture.

`--device` overrides the choice (see [Launch options](#launch-options)).

Measured through the generator on an RTX 4060 Ti (8 GB) with a Ryzen 7
5800X3D and 32 GB of memory, on PCIe 4.0 x8, with the card's memory
otherwise free apart from the desktop's 1 GB, from the request to the
finished picture (brickloft-notes/gen118):

| Picture | First after the generator starts | Each one after |
|---|---|---|
| 608 by 608 | 34 s | 10 s (0.8 s a step) |
| 1024 by 1024 | about 40 s | 22 to 24 s (2.1 s a step) |

The first picture is slower because the 9.3 GB of weights are read from
disk then. The very first after an Install or an update of the model's
files also hashes them, which adds about 6 s. Each picture runs 8 steps; ERNIE-Image-Turbo was distilled
to 8 and needs no guidance.

The progress bar shows the stage and the seconds left. Before the steps
begin, the estimate comes from the times this computer took for earlier
pictures in the same layout (kept in `times-DEVICE-LAYOUT.txt` in the
generator's folder). From the second step on, the measured steps take
over.

## Layouts and fallbacks

The diffusion model alone is 5.66 GB, and on an 8 GB card beside the
desktop it does not fit whole together with a step's working memory.
The generator therefore keeps the weights in the computer's memory and
lets the card keep as much of the diffusion model as fits between steps.
It moves only the rest to the card each step. It leaves 2 GiB of the
card's free memory for the working memory and the CUDA runtime. Placing
the whole diffusion model on the card was measured too: the library
then evicted its own layers and read them back from disk every step, at
10 s a step, so that layout is not used.

The layout is chosen from the memory free when the model is first set
up. It changes only when a picture fails for want of memory, or when
memory that was short becomes free again:

| Layout | Memory it holds | When | Cost |
|---|---|---|---|
| `memory` | 9.3 GB of weights | 11.4 GB or more free | none |
| `lean` | 5.8 GB: the text encoder is read from disk for each picture | 7.9 GB or more free | about 1 s a picture |
| `disk` | almost none: every weight is read from disk as it is needed | less | about 10 s a step, minutes a picture |

If a picture fails because the computer's memory ran short, the
generator draws it again at once in the next layout down rather than
failing it. If the last layout fails too, the panel says why and what to
close.

Another program can also hold much of the card's memory, such as a game,
a video, another AI program, or a second generator. The model then still
draws, but less of it stays on the card and more is moved every step.

In each of these cases the panel shows a note with the cause, what it
means for the pictures, and what to do: close the program using the
graphics card, or close programs you are not using. Before each picture
in a slower layout, the generator measures the free memory again. Once
the memory is free, the next picture runs at full speed without a
restart.

## Security and verification

- **A built-in list.** Every file the generator downloads, installs or
  loads is listed in `generator/manifest.txt` with its size and SHA-256.
  The list is compiled into the program, so it cannot be edited without
  changing the program itself.
- **Hashes checked at install.** Each download, and each file unpacked
  from a zip, must match its size and SHA-256 before it is kept.
- **The runtime checked before it loads.** Each time the generator
  starts, every DLL of the runtime is hashed in full before any is
  loaded. It also checks that the runtime's folder holds no DLL the list
  does not name, because ggml loads every `ggml-*.dll` it finds beside
  it. A file that fails is refused, never loaded, and the panel offers
  Install to fetch it again.
- **The model checked before it is read.** The weights are 9.9 GB and
  take about 4 s to hash. A file is hashed in full when it is installed,
  and again whenever its size or modification time differs from the
  generator's record of the last time it matched (`checked.txt` in the
  generator's folder, which also keeps the hash it matched). The sizes
  and times are compared before every picture, because the library may
  read the weights from disk again, which costs microseconds. A changed
  file is hashed again before the library reads it, and refused if it
  does not match.

  The record trusts the file system's modification time. A program
  that can write to `%LOCALAPPDATA%\brickloft` and set a file's time
  back could swap a weight file without its being hashed again. Such a
  program can already change anything else you run, but delete
  `checked.txt` if you want every file hashed before the next picture.
- **Safe DLL loading.** The generator limits the places Windows loads
  DLLs from to System32 and the runtime's own folder before it loads
  any. A planted `ggml.dll` or `cudart64_12.dll` in the current folder,
  beside the program or on the PATH is never loaded.
- **The loopback only, with a token.** The service listens on
  `127.0.0.1` only. It refuses a request without the token it writes to
  the editor's folder, with a `Host` other than its own port, or with
  any `Origin` header, so a web page cannot reach it. Request bodies are
  limited in size. The editor reads the answers by allowlist and shows
  its own sentences, never the service's words.

### Verifying a release

The editor and generator programs in a Brickloft release are built by
the release workflow on GitHub, which records a build provenance
attestation for each file. To check that a downloaded file was built
from this repository by that workflow, with the
[GitHub CLI](https://cli.github.com/):

```text
gh attestation verify brickloft-generator.exe --repo Gameboard-dev/brickwright
```

`SHA256SUMS` in the release lists the hash of every file, and
`certutil -hashfile brickloft-generator.exe SHA256` prints a file's
hash to compare against it. The runtime and the weights are not part of
the release, so they are checked against the list compiled into the
generator, as above.

## Launch options

```text
brickloft-generator [--device cuda|vulkan|cpu] [--port N] [--editor-pid N] [--verbose]
```

- `--device` draws on that device rather than the one chosen (see
  [Hardware](#hardware)).
- `--port` listens on another loopback port. The editor passes its own
  `--generator-port` (see [development.md](development.md)), so that a
  test's editor never reaches the generator of the editor you have open.
- `--editor-pid` is the process of the editor that started it. The
  generator stops when that process ends. Without it, the generator
  stops after ten minutes without a picture.
- `--verbose` also writes stable-diffusion.cpp's own diagnostics and
  every progress report to the log.

The log is `generator.log` in the generator's folder and is started
afresh each time the generator starts. Each failure line says what
failed and what to do.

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

The editor speaks a small protocol over HTTP, version 2, written down
at the top of [generator/src/http.rs](../generator/src/http.rs) and
spoken by [editor/src/generator.rs](../editor/src/generator.rs):
`GET /v1/health`, `POST /v1/pictures`, `GET /v1/jobs/ID`,
`POST /v1/jobs/ID/cancel`, `GET /v1/jobs/ID/picture`, `POST /v1/quit`,
and `POST` and `GET /v1/install` with `POST /v1/install/cancel`. The
health answer and each job's answer also name the layout (`memory`,
`lean` or `disk`) and what memory is short, if any (`card_busy` or
`memory_short`), for the panel's note. A picture is asked for with a
JSON body:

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
