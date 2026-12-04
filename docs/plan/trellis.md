# Blueprint: a mesh from a prompt with TRELLIS.2, and the PROMPT bar

This blueprint is the plan for phase 9: a small Python service, run in WSL2
on the player's own graphics card, that turns a prompt into a picture and the
picture into a coloured mesh, and an always-visible PROMPT bar in the editor
that asks the service for a mesh and opens it as a dropped model file is
opened. The models are now chosen for an 8 GB card, the RTX 4060 Ti this
project is tested on: Z-Image-Turbo (`Tongyi-MAI/Z-Image-Turbo`, run from a
4-bit GGUF copy) draws the picture, and TRELLIS.2 (`microsoft/TRELLIS.2-4B`)
makes the mesh, run in its low-memory mode one model at a time and at 512
voxels by default. The service replaces the Rust generator in `generate/`,
which phase 2 deletes ([removals.md](removals.md), section 2.2).

The seven sections every blueprint has are kept and adapted: the data model
is the service's HTTP API, its configuration and the editor's Rust types; the
algorithm is the life of one request. A section on the documentation and the
legal text the feature needs is added before the test plan.

Every number about memory, time, size, score or licence names its source. A
number marked "estimate" is worked out here from file sizes or parameter
counts and has not been measured; section 7 says how each is to be measured
on the 4060 Ti before the install guide states it. Facts were read from the
sources on 2026-11-17.

Contents:

1. [Research summary](#1-research-summary)
2. [Data model: the API, the service's configuration, the editor's types](#2-data-model-the-api-the-services-configuration-the-editors-types)
3. [The life of a request](#3-the-life-of-a-request)
4. [Existing modules to reuse](#4-existing-modules-to-reuse)
5. [How detail scales with size](#5-how-detail-scales-with-size)
6. [Documentation, licences and the disclaimer](#6-documentation-licences-and-the-disclaimer)
7. [Test plan](#7-test-plan)
8. [Open questions for the user](#8-open-questions-for-the-user)

## 1. Research summary

### 1.1 The card, and the choice in short

The target is the project's own test machine: an NVIDIA GeForce RTX 4060 Ti
with 8 GB (8188 MiB) of graphics memory, of which the Windows desktop already
holds about 1.7 GB, so about 6 to 6.4 GB is free for the service. It is an
Ada Lovelace card on a PCIe 4.0 x8 link, with a 160 W power limit and a
Windows driver (616.56) that reports CUDA 13.4. The computer has 32 GB of
DDR4 system memory, a 14.5 GB page file, an eight-core Ryzen 7 5800X3D, WSL2
with Ubuntu, and over 1 TB free on each drive. These figures were measured on
the machine.

The user's rule for the choice is the most capable model that runs on this
card, judged by benchmark results against memory and size. A non-commercial
licence is acceptable, because Brickloft is free and will never be sold, but
every licence is recorded, because the install guide passes them on to the
players who download the weights.

Two models are chosen.

| Step | Chosen | Why | Runner-up |
|---|---|---|---|
| Picture to mesh | TRELLIS.2-4B, low-memory mode, Draft at 512 voxels | the one coloured image-to-3D model of its generation with a measured run on an 8 GB card: a process peak of about 5.3 GB at its 1024 setting, over 36 runs with no out-of-memory error (section 1.3) | TRELLIS (the first version) in half precision: the best open mesh model on 3D Arena's human votes, but its fit in 8 GB is claimed and not measured (section 1.4) |
| Prompt to picture | Z-Image-Turbo, its transformer as a 4-bit GGUF file, its text encoder on the CPU | Apache-2.0 and not gated; the only candidate with a published run on an 8 GB card, about 7 to 14 s a picture, and above FLUX.2 [klein] 4B, the previous choice, on both arenas (section 1.8) | FLUX 3 Image Klein in 8-bit: a higher arena score and an official 8 GB claim, but gated, under a revenue-capped licence, and not measured by anyone outside its maker |

Neither choice is safe until it is measured on the 4060 Ti, and the first
task of phase 9 is that measurement (section 7.2). If TRELLIS.2 does not fit,
the cheapest working route is Hunyuan3D-2mini for the shape alone, at an
official 5 GB, with the colour taken from the picture (section 1.4); its
licence excludes players in the European Union, the United Kingdom and South
Korea, which is why it is the fallback and not the choice.

### 1.2 What TRELLIS.2 takes in and gives out

TRELLIS.2 makes a 3D object from one picture. The model card gives its input
as "Single Image" and its output as "3D Asset (Mesh with PBR Materials)"
([microsoft/TRELLIS.2-4B](https://huggingface.co/microsoft/TRELLIS.2-4B)).
There is no text-conditioned TRELLIS.2 model, so a prompt has to become a
picture first.

The pipeline is a chain of models, each loaded from the repository's
`pipeline.json`
([pipeline.json](https://huggingface.co/microsoft/TRELLIS.2-4B/blob/main/pipeline.json)):

| Part | What it does | File and size |
|---|---|---|
| `ss_flow_img_dit_1_3B_64_bf16` | the sparse structure: which voxels are filled | 2.58 GB |
| `slat_flow_img2shape_dit_1_3B_512_bf16`, `..._1024_bf16` | the shape at 512 or 1024 voxels a side | 2.58 GB each |
| `slat_flow_imgshape2tex_dit_1_3B_512_bf16`, `..._1024_bf16` | the colours and materials at 512 or 1024 | 2.58 GB each |
| `shape_dec_next_dc_f16c32_fp16`, `tex_dec_next_dc_f16c32_fp16` | decode the latents to a mesh and to material voxels | 0.95 GB each |
| `ss_dec_conv3d_16l8_fp16`, from `microsoft/TRELLIS-image-large` | decodes the sparse structure | 0.15 GB |
| `facebook/dinov3-vitl16-pretrain-lvd1689m` | reads the picture into features the flows are conditioned on | 1.21 GB |
| `briaai/RMBG-2.0`, run through the `BiRefNet` wrapper | cuts the object out of its picture | not used here (section 1.7) |

The sizes are the files' sizes on the Hub
([TRELLIS.2-4B files](https://huggingface.co/microsoft/TRELLIS.2-4B/tree/main/ckpts),
[TRELLIS-image-large](https://huggingface.co/microsoft/TRELLIS-image-large),
[DINOv3 ViT-L](https://huggingface.co/facebook/dinov3-vitl16-pretrain-lvd1689m/tree/main)).
The repository also holds two encoders (1.4 GB together) that only turn an
existing mesh into latents; generation does not load them. Each flow
transformer is "approximately 1.3B parameters" (paper, section 4,
[arXiv 2512.14692](https://arxiv.org/abs/2512.14692)). The Draft pipeline at
512 loads only the first of each pair, so it reads about 11.4 GB of files
with DINOv3 and the cut-out model, and the 1024 setting about 16.6 GB
(estimate, the sums of the sizes above).

The pipeline's `run` takes the picture, a seed, a `pipeline_type` of `512`,
`1024`, `1024_cascade` or `1536_cascade` (the default is `1024_cascade`), and
returns a `MeshWithVoxel`: triangles plus a voxel grid of base colour,
metallic, roughness and alpha
([trellis2_image_to_3d.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/pipelines/trellis2_image_to_3d.py)).
A picture whose alpha channel already marks the object skips the
pipeline's own cut-out. The mesh comes out in a box from -0.5 to 0.5.

The GLB writer in the card's example, `o_voxel.postprocess.to_glb`, unwraps
the mesh into a texture atlas with CuMesh, bakes a 4096-pixel base colour
and a metallic-roughness texture with nvdiffrast, turns the mesh Y up, and
the example saves the textures as WebP (`extension_webp=True`)
([postprocess.py](https://github.com/microsoft/TRELLIS.2/blob/main/o-voxel/o_voxel/postprocess.py)).
Section 1.6 explains why the service writes a colour per vertex instead.

### 1.3 Running TRELLIS.2 in 8 GB: the evidence

Upstream asks for far more than this card has. The README says: "The code is
currently tested only on Linux", "An NVIDIA GPU with at least 24GB of memory
is necessary", verified on A100 and H100
([README](https://github.com/microsoft/TRELLIS.2)). The pipeline's
`low_vram` mode, on by default, moves each model to the GPU just before it
runs and back to the CPU afterwards
([trellis2_image_to_3d.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/pipelines/trellis2_image_to_3d.py)),
so the largest model on the card at any moment is one 2.58 GB flow
transformer, and the peak is set by that model's activations and by the
decoders.

The evidence for 8 GB comes from one detailed third-party report. Its author
ran TRELLIS.2-4B through a ComfyUI node that loads GGUF copies of the weights
(`ComfyUI-Trellis2-GGUF`) on an RTX 2080 SUPER with 8 GB, with a Ryzen 7
5800X and 32 GB of memory, PyTorch 2.9.1 for CUDA 12.8, and the
`1024_cascade` pipeline, and sampled the memory every 250 ms through NVML
([acuanticopower.com, about August 2026](https://acuanticopower.com/en/trellis-2-8gb-3d-models-locally-rtx-2080-super/)):

| What | Measured |
|---|---|
| Graphics memory held by the process, peak | about 5.3 GB (5,264 to 5,296 MB), the same in all 36 runs |
| The whole card, desktop included, peak | 7.28 to 7.38 GB of 8.19 GB |
| Out-of-memory errors | 0 of 36 |
| System memory held by the process | 14.5 to 17.8 GB |
| Time per object | 115 to 638 s; the median of the 8-bit, high-polygon runs 183 s; UV unwrapping on the CPU alone took 0 to 364 s of it |
| Output | a GLB with UV-mapped PBR textures; none of the 36 meshes watertight |

Two details of the report matter here. The node turns each GGUF tensor back
into bfloat16 when it loads it, so its 4-bit and 8-bit runs used the same
graphics memory: the GGUF files save disk and download, and the memory saving
comes from loading one model at a time, which upstream's own `low_vram` mode
also does. That makes it likely, though not shown, that upstream's Python
pipeline peaks near the same 5.3 GB; section 7.2 measures it. The author also
had to recompile the four CUDA extensions for the 2080 SUPER's architecture,
because the prebuilt wheels lacked kernels for it, which an image built for
this card's architecture avoids (section 1.10).

On the 4060 Ti, 5.3 GB of process memory against about 6.4 GB free leaves
about 1 GB. The Draft pipeline at 512 should need less than the measured
`1024_cascade`, since its voxel grids are smaller (estimate). The `1536_cascade`
setting has no measurement on a small card and is not offered on this one.

Other reports agree in direction. trellis.cpp, an MIT port of TRELLIS.2 to
C++ on GGML with prebuilt CUDA and Vulkan programs for Windows and Linux,
states that "the 1024 cascade runs on a 16 GB card" and gives a peak of 5.6
GB of system memory for a run at 512 on an Apple M5, with no figure for an 8
GB NVIDIA card ([trellis.cpp](https://github.com/pwilkin/trellis.cpp)). A
vendor's table lists "RTX 4060 8GB | 1024³ | On | 6.8 GB | ~120s" without
saying how it was measured
([trellis2.app](https://trellis2.app/blog/trellis-2-low-vram)), so it is not
relied on.

Speed: the model card gives about 3 s at 512 and 17 s at 1024 on an H100
([card](https://huggingface.co/microsoft/TRELLIS.2-4B)). No time on a 4060 Ti
has been published. The 2080 SUPER's times include UV unwrapping and texture
baking, which this service skips (section 1.6), so they are an upper bound
for the 1024 setting on a card of that class rather than a prediction for
this one.

### 1.4 The image-to-3D candidates, ranked

The table ranks every candidate for which a memory figure was found, by the
user's rule: whether it runs in about 6.4 GB free, then how well it scores,
then whether its colour reaches the editor. "3D Arena" is the human-vote Elo
from [3D Arena's live leaderboard](https://3d-arena-3d-arena.hf.space/api/leaderboard?vote_type=render)
(shaded views, read on 2026-11-17, votes in brackets); "Crafiq" is
[Crafiq's 3D arena](https://crafiq.ai/rankings/3d). Section 1.5 says how far
to trust each.

| Rank | Model | Parameters | Peak graphics memory, and who measured it | Colour out | 3D Arena | Crafiq | Licence and download | Fits about 6.4 GB? |
|---|---|---|---|---|---|---|---|---|
| 1 | TRELLIS.2-4B, low-memory mode | 4B, five flows of 1.3B ([README](https://github.com/microsoft/TRELLIS.2)) | about 5.3 GB at `1024_cascade` on an 8 GB 2080 SUPER, third party ([report](https://acuanticopower.com/en/trellis-2-8gb-3d-models-locally-rtx-2080-super/)); "at least 24GB" officially | PBR material voxels, sampled to a colour per vertex | 1129 (1452) | 1,489 ± 98 | MIT, not gated; DINOv3 License for the feature model (section 1.7) | yes, measured on an 8 GB card of another generation |
| 2 | TRELLIS (`TRELLIS-image-large`), half precision | 1.2B ([README](https://github.com/microsoft/TRELLIS)) | "at least 16GB" officially; 12 GB on an RTX 4070, self-reported ([discussion 8](https://hf.co/spaces/microsoft/TRELLIS/discussions/8)); the `trellis-stable-projectorz` fork says it will "fit into the VRAM of 8GB GPU cards, if they support half-precision", with no measurement ([fork](https://github.com/IgorAherne/trellis-stable-projectorz)) | a UV texture baked from Gaussians with nvdiffrast | 1302 (5787) | 1,377 ± 89 | MIT, not gated; nvdiffrast is research or evaluation only | claimed, not measured |
| 3 | Hunyuan3D-2mini, shape only | 0.6B ([README](https://github.com/Tencent-Hunyuan/Hunyuan3D-2)) | "requires only 5GB VRAM" ([ComfyUI docs](https://docs.comfy.org/tutorials/3d/hunyuan3D-2)); the 1.1B shape model takes "6 GB VRAM for shape generation and 16 GB for shape and texture generation in total" ([README](https://github.com/Tencent-Hunyuan/Hunyuan3D-2)) | none; the texture model ran out of memory on an RTX 4060 8 GB ([issue 302](https://github.com/Tencent-Hunyuan/Hunyuan3D-2/issues/302)) | no entry; the 1.1B Hunyuan3D-2 has 1283 (5249) | no score | Tencent Hunyuan 3D 2.0 Community License: "DOES NOT APPLY IN THE EUROPEAN UNION, UNITED KINGDOM AND SOUTH KOREA" ([LICENSE](https://hf.co/tencent/Hunyuan3D-2/blob/main/LICENSE)) | yes, shape only |
| 4 | Stable Fast 3D | 1.0B ([card](https://hf.co/stabilityai/stable-fast-3d)) | "about 6GB VRAM for a single image input", official ([README](https://github.com/Stability-AI/stable-fast-3d)) | a UV texture | 1175 (8038) | not listed | Stability AI Community License; gated, each player accepts it on the Hub | borderline |
| 5 | TripoSR | not stated | "about 6GB VRAM for a single image input", official ([README](https://github.com/VAST-AI-Research/TripoSR)) | a colour per vertex | 1081 (11392) | 1,183 ± 99 | MIT; the Hub page still asks for contact details ([card](https://hf.co/stabilityai/TripoSR)) | borderline |
| 6 | TripoSG | 1.5B ([README](https://github.com/VAST-AI-Research/TripoSG)) | "at least 8GB VRAM", official | none | 1225 (822) on the wireframe view only | no score | MIT, not gated | no |
| 7 | SPAR3D, low-memory mode | 2B ([card](https://hf.co/stabilityai/stable-point-aware-3d)) | "10.5GB" by default, about 7 GB with `SPAR3D_LOW_VRAM=1`, official ([README](https://github.com/Stability-AI/stable-point-aware-3d)) | a UV texture | 1112 (4932) | not listed | Stability AI Community License, gated | no |

TRELLIS.2 ranks first because it is the only model in the table that is
both measured below the free memory and gives colour; its arena scores
disagree with each other, which section 1.5 takes up. TRELLIS ranks second
because it wins 3D Arena among open meshes and gives colour, but nobody has
published its memory in half precision, and its texture needs nvdiffrast,
whose licence allows only research or evaluation (section 1.7).
Hunyuan3D-2mini fits by its makers' own figure and Hunyuan3D-2 has the best
wireframe score of any open model on 3D Arena (1361), but it gives no colour
in 8 GB, has no published score of its own, and its licence would shut out
players in three territories.

Models that do not fit, by their makers' own figures:

| Model | Official memory | Source |
|---|---|---|
| Hunyuan3D 2.1 (3.3B shape, 2B paint) | "10 GB VRAM for shape generation, 21GB for texture generation and 29GB for shape and texture generation in total"; one 2080 Ti owner reports offloading "gets the shape gen down to 3g but slows down the process by 1/6" | [README](https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1), [issue 15](https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1/issues/15) |
| Hunyuan3D-Omni (3.3B) | "It takes 10 GB VRAM for generation" | [card](https://hf.co/tencent/Hunyuan3D-Omni) |
| Step1X-3D (1.3B shape, 3.5B texture) | 27 GB for shape and texture, 152 s | [README](https://github.com/stepfun-ai/Step1X-3D) |
| Direct3D-S2 | "at least 10GB of VRAM" at 512, "around 24GB" at 1024 | [README](https://github.com/DreamTechAI/Direct3D-S2) |
| SAM 3D Objects | "at least 32 Gb of VRAM"; gated | [setup](https://github.com/facebookresearch/sam-3d-objects) |
| TripoSF | "≥12GB VRAM for 1024³"; it reconstructs a given mesh and does not read pictures | [README](https://github.com/VAST-AI-Research/TripoSF) |

Hunyuan3D 2.5 and 3.x have no open weights: Tencent offers 3.0 through its
own platform and API
([Tencent, 26 November 2025](https://www.tencent.com/tencent-announces-global-launch-of-hunyuan-3d-engine-to-empower-creators-with-advanced-creation-tools/)).
Several open models newer than TRELLIS.2 publish no memory figure for a
small card, so they cannot be ranked yet:

- Pixal3D (TencentARC, May 2026, MIT) is built on TRELLIS.2, has a
  `--low_vram` flag that "reduces peak VRAM by loading models on-demand",
  and leads the open models on Crafiq at 1,518 ± 118 from 33 votes
  ([repository](https://github.com/TencentARC/Pixal3D)). On 3D Arena it
  scores 1261 (410). Being built on TRELLIS.2, it may fit as TRELLIS.2 does;
  it also needs NATTEN compiled for the card, and its Hub card is marked
  as not offered in the EU (`extra_gated_eu_disallowed`). It is the first
  upgrade to measure (question 10).
- Hi3D v1.0 (October 2026) refines a coarse mesh and was measured only on a
  96 GB card ([card](https://hf.co/hi3d-official/Hi3Dv1.0)).
- JoVox-64 (November 2026) makes 64-cell voxel grids directly from a
  picture, which is close to what bricks need, but its README does not
  mention colour and was tested on an A100
  ([card](https://hf.co/xiangjuntang/JoVox-64)).
- BrickFlow (MIT, [card](https://hf.co/kulits/BrickFlow)) and LegoACE (MIT,
  [card](https://hf.co/VAST-AI/LegoACE)) output assemblies of LEGO parts,
  not microbricks; neither publishes memory.

Native text-to-3D was also checked, since it would remove the picture step.
Roblox's Cube is shape only and asks for 16 GB, or 24 GB with
`--fast-inference` ([repository](https://github.com/Roblox/cube)).
LLaMA-Mesh writes uncoloured meshes as text from an 8B language model
([card](https://hf.co/Zhengyi/LLaMA-Mesh)). The first TRELLIS has text
models, but its own README advises against them: "It is always recommended
to use the image conditioned version of the models for better performance"
([TRELLIS README](https://github.com/microsoft/TRELLIS)). No open text-to-3D
model gives colour in 8 GB, and the picture route has an advantage of its
own: the picture can be asked for in the form image-to-3D handles best and
checked before the slow step runs.

### 1.5 Benchmarks, and how far to trust them

Two kinds of number compare these models: votes by people on pairs of
results, which outsiders run, and metrics in each model's own paper, where
the authors chose the test and their model wins it.

| Model | 3D Arena, shaded | 3D Arena, wireframe | Crafiq Elo (votes) | Hi3DEval overall |
|---|---|---|---|---|
| TRELLIS.2-4B | 1129 (1452) | 1150 (770) | 1,489 ± 98 (48) | not tested |
| TRELLIS | 1302 (5787) | 1332 (870) | 1,377 ± 89 (59) | 15.20 |
| Hunyuan3D-2 | 1283 (5249) | 1361 (870) | 1,351 ± 93 (53) | 16.20 |
| Hunyuan3D-2.1 | 1271 (2229) | 1317 (849) | 1,485 ± 98 (48) | not tested |
| Pixal3D | 1261 (410) | 1209 (297) | 1,518 ± 118 (33) | not tested |
| TripoSG | not listed | 1225 (822) | no votes | not tested |
| Stable Fast 3D | 1175 (8038) | 1061 (855) | not listed | not tested |
| SPAR3D | 1112 (4932) | 1159 (874) | not listed | 15.00 |
| TripoSR | 1081 (11392) | 977 (866) | 1,183 ± 99 (47) | 14.34 |

Sources: [3D Arena's API](https://3d-arena-3d-arena.hf.space/api/leaderboard?vote_type=render)
(the wireframe column with `vote_type=topology`), [Crafiq](https://crafiq.ai/rankings/3d),
and the Hi3DEval table in the [3DGen-Leaderboard Space](https://huggingface.co/spaces/3DTopia/3DGen-Leaderboard)
(`leaderboards/object_hi3deval.csv`, last updated April 2026), a scorer
trained to agree with human ratings.

3D Arena has the most votes, thousands per model for the older ones, and
puts TRELLIS ahead of TRELLIS.2 by 173 points. Crafiq puts TRELLIS.2 ahead by
112, but on 48 and 59 votes with error bands of about 90 to 100 points each,
so its order among the top open models is not settled. 3D Arena's own paper
found that textured results win 144.1 Elo over untextured ones
([arXiv 2506.18787](https://arxiv.org/abs/2506.18787)), so the shaded view
rewards texture as much as shape. TRELLIS.2's low 3D Arena score has no
published explanation.

The papers' own tables are self-reported. TRELLIS.2's user study, about 40
people on 100 prompts, preferred TRELLIS.2 in 66.5% of cases against 13.3%
for Hunyuan3D 2.1, 11.8% for Step1X-3D and 6.4% for TRELLIS, and its Uni3D
score (0.436) is the highest in its table
([arXiv 2512.14692](https://arxiv.org/abs/2512.14692), Table 2). In
Hunyuan3D 2.1's own table its shape model leads on Uni3D-I at 0.3213 against
TRELLIS's 0.3116 and TripoSG's 0.3129
([arXiv 2506.15442](https://arxiv.org/abs/2506.15442)). In Meta's SAM 3D
paper, TRELLIS beats Hunyuan3D 2.1 on every shape metric
([arXiv 2511.16624](https://arxiv.org/abs/2511.16624), Table 2). Each author's
model wins its own table, the Uni3D and ULIP differences are about 0.01, and
the rankings of the other models change from paper to paper, so these
numbers do not separate the candidates.

What the benchmarks show, then, is that TRELLIS, TRELLIS.2 and the
Hunyuan3D 2 family are the strongest open models and that the order among
them depends on who is voting and on what. None of the benchmarks looks at
an object as bricks would show it. The deciding test is cheap: 3D Arena
publishes every model's GLB for its 100 test pictures under MIT
([dataset](https://huggingface.co/datasets/3d-arena/3d-arena), folders
`outputs/TRELLIS`, `outputs/TRELLIS.2-4B`, `outputs/Hunyuan3D-2` and others),
so the editor can open the same objects from each model as bricks without
installing any model (section 7.2).

### 1.6 What matters for bricks, and what the editor reads

The mesh becomes microbricks 48 cells along its longest side by default and
at most about 250 in normal use (section 5). Detail finer than one cell is
lost, so what decides a model's worth here is the overall shape, flat faces
that stay flat, closed solids (the fitter fills what is inside), and one
clear colour on each surface. TRELLIS.2 at 512 voxels already has two voxels
for every cell at 250 cells, which is why Draft is its default setting
here, and why a model's lead in fine detail at 1024 or 1536 buys nothing.

How the editor takes colour, from its readers in `editor/src/import/`:

| Format | Colour read | Source |
|---|---|---|
| GLB | a colour per vertex (`COLOR_0`), a material's `baseColorFactor`, and a base-colour texture with `TEXCOORD_0` only when the picture is a PNG inside the file; a JPEG or WebP picture is read as no picture | [glb.rs](../../editor/src/import/glb.rs), `picture` |
| OBJ | a colour per vertex written as `v x y z r g b`; materials in `.mtl` files are not read | [obj.rs](../../editor/src/import/obj.rs) |
| PLY | a vertex's `red`, `green` and `blue` | [ply.rs](../../editor/src/import/ply.rs) |

So the output each candidate gives, as its own code writes it, reaches the
editor as follows. TripoSR's OBJ with vertex colours is read as is.
TRELLIS.2's example GLB saves WebP textures, which would arrive white; the
service therefore samples TRELLIS.2's colour voxels at each vertex with the
mesh class's `query_vertex_attrs`
([mesh/base.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/representations/mesh/base.py))
and writes `COLOR_0`, which the editor reads, and which also skips UV
unwrapping, the slowest part of the 2080 SUPER's runs. trellis.cpp writes
WebP by default and PNG when built with `-DTRELLIS_WEBP=OFF`
([trellis.cpp](https://github.com/pwilkin/trellis.cpp)), so a build with PNG
would be read as it is. Hunyuan3D-2mini and TripoSG give no colour, and the
form would open white. The image format of the first TRELLIS's and Stable
Fast 3D's textures was not checked (question 11).

### 1.7 Licences: what is MIT and what is not

The code and the weights of TRELLIS.2 are MIT: the repository says "This
model and code are released under the MIT License"
([TRELLIS.2 README](https://github.com/microsoft/TRELLIS.2)) and the card's
licence tag is `mit`. Three parts that the default install pulls in are not.

| Component | Licence | Used here? | Source |
|---|---|---|---|
| TRELLIS.2 code and `TRELLIS.2-4B` weights | MIT | yes | [README](https://github.com/microsoft/TRELLIS.2), [card](https://huggingface.co/microsoft/TRELLIS.2-4B) |
| `TRELLIS-image-large` (the structure decoder) | MIT | yes | [card](https://huggingface.co/microsoft/TRELLIS-image-large) |
| o-voxel (in the TRELLIS.2 repository) | MIT; bundles Eigen under `third_party/eigen` (Eigen is MPL-2.0) | yes, its compiled mesh conversion | [o-voxel setup.py](https://github.com/microsoft/TRELLIS.2/blob/main/o-voxel/setup.py) |
| CuMesh | MIT; wraps cubvh and xatlas, whose licences were not read for this blueprint | yes, to simplify the mesh | [CuMesh](https://github.com/JeffreyXiang/CuMesh) |
| FlexGEMM | MIT | yes, sparse convolution and the colour lookup | [FlexGEMM](https://github.com/JeffreyXiang/FlexGEMM) |
| utils3d | MIT | yes | [utils3d](https://github.com/EasternJournalist/utils3d) |
| DINOv3 ViT-L weights | DINOv3 License (Meta); gated on Meta's repository, not on timm's copy | yes | [licence](https://ai.meta.com/resources/models-and-libraries/dinov3-license/), [timm copy](https://huggingface.co/timm/vit_large_patch16_dinov3.lvd1689m) |
| RMBG-2.0 weights (the pipeline's default cut-out) | CC BY-NC 4.0, "for non commercial use only", gated | no: replaced by BiRefNet | [card](https://huggingface.co/briaai/RMBG-2.0) |
| BiRefNet (`ZhengPeng7/BiRefNet`) | MIT | yes, as the cut-out | [card](https://huggingface.co/ZhengPeng7/BiRefNet) |
| nvdiffrast | NVIDIA Source Code License: "only may be used or intended for use non-commercially", defined as "for research or evaluation purposes only" | no (see below) | [LICENSE.txt](https://github.com/NVlabs/nvdiffrast/blob/main/LICENSE.txt) |
| nvdiffrec (`renderutils` branch) | NVIDIA Source Code License | no: only the preview renderer uses it | [branch](https://github.com/JeffreyXiang/nvdiffrec/tree/renderutils) |
| flash-attn | BSD-3-Clause | no: xFormers is used instead (section 1.10) | [repository](https://github.com/Dao-AILab/flash-attention) |

The DINOv3 License allows use, copying and changes, binds anyone who
receives the weights to the same terms, asks redistributors to display
"Built with DINOv3", and forbids uses subject to ITAR, military or warfare
uses, nuclear applications, espionage, and "the development or use of guns
or illegal weapons" ([DINOv3 License](https://ai.meta.com/resources/models-and-libraries/dinov3-license/)).
Meta's own repository is gated: each player would need a Hugging Face account
and must accept the licence on the model's page. timm publishes the same
weights, 303.1M parameters under the same licence, without a gate
([timm/vit_large_patch16_dinov3.lvd1689m](https://huggingface.co/timm/vit_large_patch16_dinov3.lvd1689m)),
and trellis.cpp already uses that copy so that "no token" is needed
([trellis.cpp](https://github.com/pwilkin/trellis.cpp)). Brickloft does not
redistribute either copy. The install guide still summarises the licence,
because a player should know what the weights they download allow.

RMBG-2.0 matters because it is what `pipeline.json` names. Loaded as
upstream ships it, the service would fetch a non-commercial, gated model at
start-up even though a picture with alpha never calls it. The service
therefore ships its own copy of `pipeline.json` with `rembg_model` pointing
at `ZhengPeng7/BiRefNet`, the MIT model with the same architecture that the
wrapper's own default names. trellis.cpp made the same substitution for the
same reason ([trellis.cpp](https://github.com/pwilkin/trellis.cpp)). BiRefNet
was also the cut-out that the deleted generator tried on its six hardest
pictures, and it cut all six cleanly where the colour arithmetic failed on
each (`docs/generate.md`, "A model for the cut-out, tried and not wired in").

nvdiffrast matters because the generation path imports it without using it.
`trellis2/models/sc_vaes/fdg_vae.py` imports `o_voxel.convert`;
`o_voxel/__init__.py` imports all of its submodules, `postprocess` among
them; and `postprocess.py` imports `nvdiffrast.torch` on its first lines
(checked in the repository's files on `main`). Nothing else in the path from
picture to `MeshWithVoxel` touches nvdiffrast: the renderers are loaded
lazily by `trellis2/renderers/__init__.py`, and `MeshWithVoxel.simplify`
and `query_vertex_attrs` use CuMesh and FlexGEMM. So a one-line patch that
stops `o_voxel/__init__.py` importing `postprocess` removes nvdiffrast from
the service altogether, because the service writes its own GLB with a colour
per vertex and never calls `to_glb`. The patch is kept as a re-appliable
patch file with a header saying what and why, as dev-standards asks of any
change to third-party code. Without the patch, nvdiffrast must be installed
to import TRELLIS.2 at all. Its licence allows only "research or evaluation
purposes", which is narrower than the non-commercial use the user accepts:
a player building in a game is doing neither.

### 1.8 The text-to-image model

What the picture has to be is narrow: one whole object, centred, on a plain
light ground, from about eye level, lit evenly. TRELLIS's pipeline, for
example, keeps a picture's own alpha if it has one and crops a square 1.2
times the object's box before resizing it to 518 pixels
([trellis_image_to_3d.py](https://raw.githubusercontent.com/microsoft/TRELLIS/main/trellis/pipelines/trellis_image_to_3d.py)),
so a centred object with a margin survives the crop. Hunyuan3D 2's own
text-to-image step appends "white background, 3D style, best quality" (in
Chinese) to every prompt and puts "text, close-up, cropped, out of frame" in
its negative prompt
([text2image.py](https://raw.githubusercontent.com/Tencent-Hunyuan/Hunyuan3D-2/main/hy3dgen/text2image.py)).
The service's template (section 2.2) asks for the same things.

The model has to run in about 6.4 GB with TRELLIS.2 unloaded. Every
candidate's memory, licence and score:

| Model | Licence and download | Parameters: generator, text encoder | Memory evidence | Steps and time | Artificial Analysis Elo | LMArena (16 Nov 2026) | GenEval, DPG-Bench (self-reported) |
|---|---|---|---|---|---|---|---|
| Z-Image-Turbo | Apache-2.0, not gated ([card](https://hf.co/Tongyi-MAI/Z-Image-Turbo)) | 6.15B ([arXiv 2511.22699](https://arxiv.org/abs/2511.22699), Table 2); Qwen3-4B, 8.0 GB in bf16 | on an 8 GB RTX 4060 Laptop at 1024 by 1024, 8 steps: "BF16 ~14 s", "W4A8 ~7 s", "int8_convrot (official) ~6 s", in ComfyUI ([W4A8 card](https://huggingface.co/CuTIsolation/Z-Image-Turbo-W4A8)); GGUF transformer 4.98 GB at Q4_K_M, 4.12 GB at Q3_K_M ([GGUF files](https://huggingface.co/jayn7/Z-Image-Turbo-GGUF)) | 8 | 937 | 1082 ± 5 | 0.82, 84.86 ([arXiv 2511.22699](https://arxiv.org/abs/2511.22699), Tables 9 and 10) |
| FLUX 3 Image Klein | FLUX Kommunity License, free commercial use under "$5M" revenue; gated ([blog](https://bfl.ai/blog/flux-3-image-klein), [card](https://huggingface.co/black-forest-labs/flux-3-image-klein)) | 5.6B; Qwen3-VL-4B | "With the INT8 build, FLUX 3 Image Klein runs on NVIDIA GeForce RTX GPUs with as little as 8GB of VRAM" (its maker); 11.2 GB in BF16, 5.6 GB in FP8 | 16; "under 9 seconds on an RTX 4070" in 8-bit | 1041 | not listed | not published |
| Qwen-Image-2.1 and its Turbo | Qwen Research License: "FOR NON-COMMERCIAL PURPOSES ONLY", Non-Commercial defined as "for research or evaluation purposes only"; not gated ([LICENSE](https://huggingface.co/Qwen/Qwen-Image-2.1/blob/main/LICENSE)) | 7.1B; Qwen3-VL 8B ([repository](https://github.com/QwenLM/Qwen-Image-2.1)) | 4-bit GGUF with text encoder and VAE "used 9.1 GB of VRAM" in stable-diffusion.cpp; for 6 to 8 GB "GGUF Q3_K_XL or smaller", with "These rows are estimates, not tested minimums" ([Unsloth](https://unsloth.ai/docs/models/qwen-image-2.1)) | 8 for Turbo | 1047; Turbo 1025 | 1227 ± 6, preliminary | not published |
| FLUX.2 [klein] 4B | Apache-2.0, not gated ([card](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B)) | 3.9B; Qwen3-4B | "~13GB VRAM" on the card, "~8GB VRAM" in the repository ([flux2](https://github.com/black-forest-labs/flux2)); an 8-bit file of 4.07 GB ([fp8](https://huggingface.co/black-forest-labs/FLUX.2-klein-4b-fp8)) | 4 | 840 | 1030 ± 3 | not published |
| FLUX.2 [klein] 9B | FLUX Non-Commercial License, gated | 9B; Qwen3 8B | none found | not checked | 931 | 1070 ± 3 | not published |
| Qwen-Image | Apache-2.0 | 20B | "as little as 3 GiB" with Nunchaku's 4-bit model and offload ([Nunchaku](https://github.com/nunchaku-tech/nunchaku)) | not checked | 908 | 1057 ± 3 | 0.87, 88.32 |
| HiDream-I1-Full | MIT, with a Llama 3.1 text encoder under its own licence | 17B | none for a small card | not checked | not listed | not listed | 0.83, 85.89 |
| Lumina-Image 2.0 | Apache-2.0 | 2.6B | none found | not checked | not listed | not listed | 0.73, 87.20 |
| SD 3.5 Medium | Stability AI Community License, gated | 2.5B | "9.9 GB of VRAM (excluding text encoders)" ([Stability](https://stability.ai/news-updates/introducing-stable-diffusion-3-5)) | not checked | not listed | Large: 938 ± 4 | not listed |
| FLUX.1 [schnell], [dev] | schnell: Apache-2.0, gated; dev: FLUX.1 [dev] Non-Commercial License | 11.9B | 12.383 GB peak in 4-bit with offload, on an H100 ([diffusers](https://huggingface.co/blog/diffusers-quantization)) | schnell 4 | 743; 816 | not listed | dev: 0.66, 83.84 |

The two arena columns come from [Artificial Analysis](https://artificialanalysis.ai/text-to-image/arena/leaderboard-text)
and [LMArena](https://arena.ai/leaderboard/text-to-image), both read on
2026-11-17; their scales differ, so a model is compared only within a column.
The GenEval and DPG-Bench figures are all from the Z-Image paper's tables,
written by Z-Image's authors.

The recommendation is Z-Image-Turbo. It is the only candidate in the table
with a published run on an 8 GB card, where its 8 steps took 7 to 14 s; it
scores above FLUX.2 [klein] 4B, the previous choice, on both arenas (937 and
1082, against 840 and 1030); and it is Apache-2.0 with no gate, so nothing
has to be passed on and no account is needed. How it fits:

- The transformer runs from the 4-bit GGUF file (`z_image_turbo-Q4_K_M.gguf`,
  4.98 GB), which diffusers loads with `GGUFQuantizationConfig`, as the GGUF
  repository's own example shows. The official transformer is stored in
  32-bit floats, 24.6 GB of files, so the GGUF file is also a fifth of the
  download.
- The text encoder (Qwen3-4B, 8.0 GB in bf16) cannot share 6.4 GB with the
  transformer, and diffusers' model offload moves a whole component to the
  card, so it cannot help. The encoder therefore runs once per prompt on the
  CPU, in system memory, and is freed before the transformer loads. A 4B
  model reading one prompt of under a hundred tokens should take seconds on
  eight cores (estimate, measured in section 7.2).
- If Q4_K_M with its activations at 1024 by 1024 does not fit, the steps are
  Q3_K_M (4.12 GB), then 768 by 768 pictures; TRELLIS.2 reads the picture at
  about 518 pixels in any case (estimate from TRELLIS's own crop).

The runner-up is FLUX 3 Image Klein in its 8-bit build: 104 points above
Z-Image-Turbo on Artificial Analysis, and its maker states 8 GB. Against it
are a gate (each player needs an account and must accept the licence), a
licence with a revenue cap and a list of prohibited uses that would have to
be passed on, 16 steps against 8, and an 8 GB claim that nobody outside its
maker has measured; the 8-bit build is published in ComfyUI's layout
([klein comfy](https://hf.co/black-forest-labs/flux-3-image-klein-comfy)),
and no diffusers recipe for it was found.

Qwen-Image-2.1 scores highest of all (1047 and 1227) and can draw an object
on a transparent background ("This is an RGBA image with transparency.
<your description>. The image has alpha channel and the background is
transparent.", [repository](https://github.com/QwenLM/Qwen-Image-2.1)), which
would remove the cut-out step. Two things keep it out. Its smallest measured
setup used 9.1 GB of graphics memory, so 6.4 GB is unproven; and its licence
allows only "research or evaluation purposes", which, like nvdiffrast's,
is narrower than non-commercial use and does not cover players making things
in a game (question 12).

Neither the service nor the model filters what a prompt asks for. Section 6
covers what Brickloft tells players about generated content.

### 1.9 Both models on one card: order, memory and time

The two models never share the card. One job runs these stages in order, and
each stage frees what it loaded before the next begins:

| Stage | Where | Graphics memory | System memory |
|---|---|---|---|
| Encode the prompt (Qwen3-4B) | CPU | none | 8.0 GB of weights |
| Draw (Z-Image-Turbo, Q4_K_M) | GPU | 4.98 GB of weights plus activations, to be measured | the file, while it loads |
| Decode the picture (Z-Image's VAE) | GPU | 0.17 GB of weights | small |
| Cut out (BiRefNet) | GPU | 0.44 GB of weights | small |
| Shape and colour (TRELLIS.2, `low_vram`) | GPU, one model at a time | about 5.3 GB peak at `1024_cascade`, measured on a 2080 SUPER (section 1.3); Draft less (estimate) | every model it will use, about 11.4 GB at Draft and 16.6 GB at Standard (estimate from file sizes); 14.5 to 17.8 GB measured for the process at `1024_cascade` |
| Write the GLB | CPU | none | small |

The peak on the card is therefore the larger of the drawing stage and
TRELLIS.2's, about 5.3 GB as far as either is known, against about 6.4 GB
free. A game running beside the editor holds graphics memory too, so the
service checks free memory before each job (section 3.2).

System memory is the tighter limit on this machine. WSL gives its VM "50% of
total memory on Windows" unless `.wslconfig` says otherwise
([wsl-config](https://learn.microsoft.com/en-us/windows/wsl/wsl-config)),
which is 16 GB here, and TRELLIS.2's process alone was measured at up to 17.8
GB. The install guide therefore sets `memory=24GB` in `.wslconfig` on a
32 GB computer (estimate: it leaves 8 GB for Windows and the editor), and the
service never keeps the two models in system memory together: the picture
model is read from disk for each job and released before TRELLIS.2 loads,
and TRELLIS.2 is released before the next picture. Reading about 13 GB for
the picture step and 11 to 17 GB for TRELLIS.2 from the virtual disk costs
seconds per job (estimate), against minutes of generation; Linux's page cache
keeps what fits without the service asking.

The PCIe 4.0 x8 link matters less than it might. At 16 GT/s on 8 lanes with
128b/130b coding the link carries about

```math
16 \times 8 \times \tfrac{128}{130} \div 8 \approx 15.75 \ \mathrm{GB/s}
```

in each direction, so moving one 2.58 GB flow transformer to the card takes
about $`2.58 / 15.75 \approx 0.16`$ s at the link's rate (estimate; WSL
limits pinned memory, so the real figure is slower). TRELLIS.2 moves each
model once per job, a few seconds in all (estimate). Offloading layer by layer at every
step is a different matter: diffusers' own measurement on FLUX.1-dev took
6.594 s without offload, 21.682 s with model offload and 68.406 s with
sequential offload ([diffusers PR 11682](https://github.com/huggingface/diffusers/pull/11682),
card not named), which is why the picture step uses a 4-bit transformer that
fits whole instead.

Time: Z-Image-Turbo took about 7 s (4-bit) to 14 s (bf16) for one picture
on an 8 GB laptop card ([W4A8 card](https://huggingface.co/CuTIsolation/Z-Image-Turbo-W4A8)).
TRELLIS.2 at Draft has no measurement on a consumer card. The 2080 SUPER's
`1024_cascade` runs took a median of 123 s for low-polygon output and 183 s
for high, both including texture baking and UV unwrapping that this service
does not do. A whole Standard job on the 4060 Ti is therefore expected to
take a few minutes, and a Draft job less (estimate); section 7.2 replaces
both with measurements.

### 1.10 Hosting in WSL2: a container or a plain environment

Both routes run inside WSL2 on Windows, with the GPU reached through the
Windows driver. NVIDIA's guide for CUDA on WSL is explicit that the Windows
driver "is the only driver you need to install. Do not install any Linux
display driver in WSL"; inside WSL the driver appears as a stub `libcuda.so`,
`nvidia-smi` is in `/usr/lib/wsl/lib`, and Docker with the NVIDIA Container
Toolkit is supported, with only `--gpus all` for choosing devices. It also
lists limits: pinned memory "availability for applications is limited",
NVML (and so `nvidia-smi`) does not answer every query, and GPUs in TCC mode
or data-centre GPUs are not supported
([CUDA on WSL User Guide](https://docs.nvidia.com/cuda/wsl-user-guide/index.html)).

The driver allows any current PyTorch build. A CUDA 13 driver runs programs
built for CUDA 12 through backward compatibility, and minor-version
compatibility needs a driver of at least 580 for 13.x
([CUDA compatibility](https://docs.nvidia.com/deploy/cuda-compatibility/minor-version-compatibility.html));
driver 616.56 meets both. CUDA 13 removed Maxwell, Pascal and Volta and
"supports Turing and later GPU architectures", so the 4060 Ti's compute
capability 8.9 is supported by every toolkit in question
([CUDA 13.0 release notes](https://docs.nvidia.com/cuda/archive/13.0.0/cuda-toolkit-release-notes/index.html)).

The image pins PyTorch 2.9.1 for CUDA 12.8, the version the 8 GB
measurement ran with (section 1.3), and a CUDA 12.8 development image to
compile against it. The newest PyTorch, 2.15.0, released on 28 October 2026
([PyPI](https://pypi.org/project/torch/)), ships wheels for CUDA 13.2 and
13.4, and its notes say "CUDA 12.6 and CUDA 13.0 wheels are no longer
published" ([2.15.0 notes](https://newreleases.io/project/pypi/torch/release/2.15.0));
CUDA 12.8 wheels were dropped in 2.12
([2.12.0 notes](https://newreleases.io/project/pypi/torch/release/2.12.0)).
PyTorch refuses to build an extension with a compiler of another CUDA major
version than its own
([cpp_extension.py](https://github.com/pytorch/pytorch/blob/main/torch/utils/cpp_extension.py)),
so moving to the newest PyTorch means moving the whole build to CUDA 13 at
once, which nobody has reported for TRELLIS.2's extensions. What the image
compiles, and what it does not:

| Extension | Needed? | How |
|---|---|---|
| o-voxel, CuMesh, FlexGEMM | yes, TRELLIS.2's mesh code | compiled in the image with `TORCH_CUDA_ARCH_LIST` naming each architecture to support, `8.9` for this card |
| xFormers | yes, the sparse attention (`SPARSE_ATTN_BACKEND`, [sparse/config.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/modules/sparse/config.py)) | a prebuilt wheel from the PyTorch index ([xFormers](https://github.com/facebookresearch/xformers)); which xFormers release matches PyTorch 2.9.1 is checked at build time |
| flash-attn | no | FlashAttention 2 supports "Ampere, Ada, or Hopper GPUs" but has no prebuilt wheels for current PyTorch, and its build warns that machines with "less than 96GB of RAM" must limit parallel jobs ([flash-attention](https://github.com/Dao-AILab/flash-attention)) |
| nvdiffrast | no, after the o-voxel patch (section 1.7) | |
| spconv, kaolin | no; the first TRELLIS needs them, TRELLIS.2 does not | |
| diffusers with GGUF support | yes, the picture step | pure Python, with the `gguf` package |

How a port in WSL reaches Windows: in the default NAT mode, `.wslconfig`'s
`localhostForwarding` (on by default) makes "ports bound to wildcard or
localhost in the WSL 2 VM" connectable from Windows at `localhost:port`. In
mirrored mode (`networkingMode=mirrored`, Windows 11 22H2 or later) the two
share their loopback, and the setting is ignored
([wsl-config](https://learn.microsoft.com/en-us/windows/wsl/wsl-config),
[WSL networking](https://learn.microsoft.com/en-us/windows/wsl/networking)).
In mirrored mode a port bound to 0.0.0.0 can also be reached from the local
network, subject to the Hyper-V firewall, so the service must bind only the
loopback in both modes.

| | Docker Engine in WSL2 with the NVIDIA Container Toolkit | A plain environment (uv) in WSL2 |
|---|---|---|
| What the player installs | Docker Engine from Docker's apt repository ([Docker on Ubuntu](https://docs.docker.com/engine/install/ubuntu/)), the NVIDIA Container Toolkit and `nvidia-ctk runtime configure --runtime=docker` ([install guide](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html)); the guide's step of installing a Linux GPU driver is skipped, as NVIDIA's WSL guide requires | the CUDA toolkit (`sudo apt install cuda-toolkit`, never a driver package, per NVIDIA's WSL guide), build tools, and uv |
| What gets compiled | o-voxel, CuMesh and FlexGEMM, inside an image built from a pinned `nvidia/cuda` development image, for named architectures, with no GPU needed during the build | the same three, against whatever compiler, glibc and CUDA toolkit the player's distribution has; the toolkit must be CUDA 12 to match PyTorch's build |
| Which versions | fixed by the Dockerfile: Ubuntu, CUDA, gcc, Python, PyTorch, every pip package by hash | Python and pip packages fixed by a lock file; CUDA, gcc and glibc are the distribution's |
| GPU | `--gpus all` | direct |
| Port to Windows | `-p 127.0.0.1:7879:7879`; Docker's proxy listens on the VM's loopback, which WSL forwards | the service binds 127.0.0.1 in WSL, which WSL forwards |
| Disk (estimate) | 12 to 18 GB of image and build cache, plus about 30 GB of models in a named volume (the sizes in sections 1.2 and 1.8) | 6 to 8 GB for the CUDA toolkit, 8 to 10 GB of environment, plus the same models |
| Memory | the container shares the WSL VM's limit; it adds no limit of its own | the WSL VM's limit |
| Updating | rebuild the image from a new Dockerfile; the models volume stays | re-run the install script; a distribution upgrade can break the compiled parts |
| Removing | `docker rm`, `docker rmi`, `docker volume rm` | delete the folder and the CUDA toolkit |
| Failure modes | the Docker daemon not running (needs systemd in WSL); the runtime not configured; a user in the `docker` group can act as root; NVIDIA deletes old `nvidia/cuda` tags ([Docker Hub](https://hub.docker.com/r/nvidia/cuda)), so the image is pinned by digest | the class of failures in TRELLIS.2's issue #143: compiler, glibc and CUDA versions that clash |

The recommendation stays Docker Engine inside WSL2, for this card as for
others. The reports of TRELLIS.2 installs that failed all failed on versions:
issue #4 records native Windows builds failing in pillow-simd, nvdiffrast,
CuMesh, FlexGEMM, o-voxel, flash-attn and triton
([issue 4](https://github.com/microsoft/TRELLIS.2/issues/4)), and issue #143
a WSL2 build that needed gcc 13 because CUDA 12.8 refuses gcc 14, a conda
sysroot for clashing glibc headers, and a 25-minute flash-attn build
([issue 143](https://github.com/microsoft/TRELLIS.2/issues/143)). A container
pins every version the build depends on, whatever the player's WSL
distribution is, and building for named architectures avoids the problem the
2080 SUPER's owner met, where prebuilt wheels had no kernels for the card.
The cost is installing Docker Engine and the toolkit, about a dozen commands
from the vendors' own pages, and a larger disk footprint, which this
machine's free space covers many times over. The plain environment stays
documented for a player who will not install Docker, with the warning that
its compile step is where things break.

One WSL behaviour needs care whichever route is chosen. WSL stops a
distribution that has been idle (`instanceIdleTimeout`, 15 s by default) and
the VM after `vmIdleTimeout` ([wsl-config](https://learn.microsoft.com/en-us/windows/wsl/wsl-config)).
Whether a container running under a systemd-managed Docker daemon counts as
activity was not established from the documentation. The guide therefore
starts the service attached to a terminal window (`docker start -a`), which
keeps WSL running for as long as the window is open and shows the service's
log in it. Closing the window stops the service. The editor never starts
it: dev-standards forbids a program opening a terminal or running a command
of its own accord.

### 1.11 What the deleted generator learnt that still applies

`generate/` was written and measured for Stable Diffusion 1.5 and TripoSR on
the same 8 GB card, and four of its findings carry over.

- Two models of about 4 GB each did not fit an 8 GB card together and were
  run one after the other, and every step refused to start when free memory
  was below what it was measured to need, with a message saying how much was
  needed and how much was free (`docs/generate.md`, "Measurements" and the
  `not_enough_memory` error). The service does both, with numbers measured
  per quality (section 7).
- The picture decides the result. Half of SD 1.5's pictures were unusable
  (cut off, two objects, a scene), and ranking the cut-outs put a usable one
  first whenever there was one. Modern models fail far less often on a
  studio-shot prompt (estimate), so the service makes one picture, checks
  its cut-out with the same rules as `generate/src/rank.rs` (the object is
  whole, one piece, covering 5 to 75% of the picture), and makes another
  with the next seed only when the check fails.
- A picture taken from above made TripoSR build the object tipped, and
  `generate/src/level.rs` stood it level. TRELLIS.2 builds the object in its
  own canonical frame, learnt from renders of each training asset from 16
  views (paper, section 4), so it should come out upright whatever the
  picture's camera height. That is an expectation, so the test plan measures
  tilt on a set of prompts with the old levelling search as the measuring
  tool, and the levelling is ported only if the measurement shows tilt.
- Scraps of ground left floating by the network were cleared before the
  surface was drawn. TRELLIS.2's card warns of "small holes" rather than
  scraps, and none of the 36 meshes in the 2080 SUPER's runs was watertight
  (section 1.3). The editor already drops loose pieces under a quarter of a
  mesh's length when it knows the mesh was made by a network
  (`State::open_mesh`, the `loose` setting), and section 3.4 makes sure a
  generated mesh is treated as one. Whether the fitter fills a solid with
  small holes correctly is measured in section 7.2.

## 2. Data model: the API, the service's configuration, the editor's types

### 2.1 The HTTP API (proposed)

Version 1 of the protocol. Every path starts `/v1/`. Every request carries
`Authorization: Bearer <token>` and a `Host` of `127.0.0.1:7879` or
`localhost:7879`. Every JSON answer is one object of at most 16 KB.

| Method and path | Request | Answer |
|---|---|---|
| `GET /v1/health` | nothing | 200 with the service's state (below) |
| `POST /v1/jobs` | `{"prompt": "...", "seed": 7, "quality": "draft"}` | 202 `{"job": "<32 hex digits>"}`; 409 `busy`; 400 for a bad request; 503 `models_missing` or `not_enough_memory` |
| `GET /v1/jobs/<id>` | nothing | 200 with the job's state (below); 404 for an unknown job |
| `POST /v1/jobs/<id>/cancel` | empty body | 202; the job ends as `cancelled` at its next step |
| `GET /v1/jobs/<id>/result` | nothing | 200 `model/gltf-binary`, the mesh; 409 if the job has not finished |
| `GET /v1/jobs/<id>/picture` | nothing | 200 `image/png`, the picture TRELLIS.2 was given, for the editor to show beside a failure |

Health:

```json
{"service": "brickloft-trellis", "protocol": 1, "version": "0.1.0",
 "state": "idle", "job": null,
 "missing": [],
 "gpu": {"name": "NVIDIA GeForce RTX 4060 Ti", "total_mib": 8188, "free_mib": 6450},
 "qualities": ["draft", "standard"]}
```

`state` is `unloaded` (no model in memory), `loading`, `idle` (models
loaded, no job) or `busy`. `missing` lists models whose files are not in
the models folder, by the names `picture`, `cutout`, `features` and
`trellis`. `qualities` lists the qualities this card has the memory for,
from the measured table in the service's configuration.

A job:

```json
{"state": "running", "stage": "shape", "done": 5, "of": 12, "attempt": 1, "error": null}
```

`state` is `running`, `done`, `failed` or `cancelled`. `stage` is one of
`load`, `picture`, `cutout`, `structure`, `shape`, `texture`, `export`.
`done` and `of` count the stage's steps (sampler steps, or 1 for a stage
without them). `attempt` is which picture this is, 1 to 3 (section 3.2,
step 5). A failed job's `error` is `{"code": "..."}` with a code from this
list: `prompt_empty`, `prompt_too_long`, `bad_request`, `busy`,
`models_missing`, `not_enough_memory`, `no_object` (three pictures gave no
usable cut-out), `model_failed`, `too_large` (the mesh came out over the
size limit), `unauthorised`.

What the service refuses before reading a body: a missing or wrong token
(401), a `Host` not on the list (403), any request with an `Origin` header
(403: no web page has reason to call this service, which is the defence
against a page in a browser reaching a local server, as in
[mcp.rs](../../editor/src/mcp.rs) `refusal`), a body over 4 KB or without a
`Content-Length` (413 or 400), and a path or method not in the table.

A submitted job is refused for a prompt that is empty, longer than 500
characters, or holds control characters; a seed outside 0 to 4294967295; a
quality not in `qualities`; and any key not in the request's three. The
service sends every body chunked (`Transfer-Encoding: chunked`), for the
reason given in `mcp.rs` `respond`: on the computer the MCP server was
written on, a virus scanner's web shield removed `Content-Length` from local
answers and claimed a chunked body that was not chunked.

### 2.2 The service's configuration (proposed)

One TOML file, `service.toml`, read with Python's `tomllib`. A default copy is
in the image; the player's copy in the data volume overrides it.

```toml
# proposed: trellis/service.toml
[http]
port = 7879              # beside the editor's MCP port, 7878, so both are easy to find
bind = "0.0.0.0"         # inside the container only; the host side is published to 127.0.0.1
max_body_bytes = 4096
max_prompt_chars = 500
result_keep_minutes = 10

[models]
folder = "/data/models"
idle_unload_minutes = 10  # all models leave GPU and system memory after this long with no job
keep_both_in_ram = "auto" # true, false, or "auto": both only if MemAvailable holds both (section 3.3)

[picture]
repo = "Tongyi-MAI/Z-Image-Turbo"        # the text encoder, the VAE and the pipeline's configuration
revision = "<commit>"
transformer_repo = "jayn7/Z-Image-Turbo-GGUF"
transformer_file = "z_image_turbo-Q4_K_M.gguf"   # Q3_K_M if Q4_K_M does not fit (section 1.8)
revision_transformer = "<commit>"
text_encoder_device = "cpu"
size = 1024
steps = 9                # diffusers' count; "This actually results in 8 DiT forwards" (the GGUF card)
guidance = 0.0
template = "a single {prompt}, the whole object in view and centred, three-quarter view from eye level, plain light grey studio background, soft even light, no shadow on the ground, product photograph"
attempts = 3

[cutout]
repo = "ZhengPeng7/BiRefNet"
revision = "<commit>"
coverage = [0.05, 0.75]

[trellis]
repo = "microsoft/TRELLIS.2-4B"
revision = "<commit>"
attention = "xformers"

[quality.draft]
pipeline = "512"
faces = 200000
needs_mib = 0             # filled from measurement (section 7)

[quality.standard]
pipeline = "1024_cascade"
faces = 400000
needs_mib = 0

[quality.high]
pipeline = "1536_cascade"
faces = 800000
needs_mib = 0             # never measured on an 8 GB card; left at 0, the quality is not offered
```

A quality whose `needs_mib` is 0 has not been measured and is not offered.
The prompt template is text the picture model reads, not code. The face
counts are starting values to be settled by the fitting-time measurement in
section 7; the editor's own limit is 2,000,000 triangles
([mesh.rs](../../core/src/mesh.rs), `MAX_TRIANGLES`).

The data volume holds `service.toml`, `models/`, `token` (mode 0600, made on
first start), and `logs/`.

### 2.3 The editor's types (proposed)

A new desktop-only module, `editor/src/trellis.rs`, with the HTTP client in
`editor/src/trellis/client.rs` and the bar in `editor/src/panel/prompt.rs`.

```rust
// proposed: editor/src/trellis.rs

/// Where the service listens. Fixed, so that the install guide and the editor agree.
pub const PORT: u16 = 7879;
/// The protocol this editor speaks; a service with another is refused.
pub const PROTOCOL: u32 = 1;
pub const MAX_PROMPT: usize = 500;
/// The most read of one JSON answer, and of a mesh.
pub const MAX_ANSWER: usize = 16 << 10;
pub const MAX_MESH: u64 = 64 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality { Draft, Standard, High }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Load, Picture, Cutout, Structure, Shape, Texture, Export }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Model { Picture, Cutout, Features, Trellis }

/// A job's name as the service gave it: 16 bytes, read from exactly 32
/// hexadecimal digits, and written back the same way into a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JobId([u8; 16]);

pub struct Gpu { pub name: String, pub total_mib: u32, pub free_mib: u32 }

pub struct Health {
    pub version: String,
    pub busy: bool,
    pub missing: Vec<Model>,
    pub gpu: Option<Gpu>,
    pub qualities: Vec<Quality>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    PromptEmpty, PromptTooLong, BadRequest, Busy, ModelsMissing,
    NotEnoughMemory, NoObject, ModelFailed, TooLarge, Unauthorised,
    /// a code not on this list, or an answer that could not be read
    Unknown,
}

pub enum JobState {
    Running { stage: Stage, done: u32, of: u32, attempt: u32 },
    Done,
    Failed(Failure),
    Cancelled,
}

/// What the PROMPT bar knows of the service.
pub enum Link {
    /// not asked yet this session
    Unchecked,
    Checking,
    /// nothing listening on the port
    Absent,
    /// something answered but refused the token, or no token is stored
    NeedsToken,
    /// something answered that is not this service, or speaks another protocol
    Stranger,
    /// the service is there but some model files are missing
    NotReady(Vec<Model>),
    Ready(Health),
    Generating { job: JobId, stage: Stage, share: f32, attempt: u32 },
    /// the last job failed; the bar says why and offers to try again
    Failed(Failure),
}

/// The bar's own settings and state, kept in `State`.
pub struct PromptBar {
    pub text: String,
    pub seed: u32,
    pub quality: Quality,
    pub link: Link,
    /// when health was last asked, so that focusing the bar twice in a row asks once
    pub checked_at: f64,
}
```

Every answer is parsed into these types by allowlist: only the keys named
above are read, each must have its exact JSON type, strings are at most 64
characters of printable text (anything else fails the parse), numbers must
fit their Rust type, list lengths are capped (four models, three
qualities), and anything unread is ignored. Nothing in an answer is ever
used as a path, a command, a URL or a host. The install link, the start
command and every message the bar shows are written in the editor; the
service's `error` contributes only a code, mapped to the editor's own
sentence. The GPU name is the one string from the service that is shown,
as plain text in a label.

The token is per device, so it is kept in a file of its own in a per-device
folder: `%LOCALAPPDATA%\brickloft\` on Windows and `$XDG_CONFIG_HOME/brickloft/`
elsewhere, a new `places::device()`. It does not go under `Documents`, which
is often synchronised to a cloud drive (the same reasoning
`docs/generate.md` gave for the weights folder).

How this fits `core/src/spec.rs`: no new `Form`. The result is an
`Form::Imported` form, made exactly as a dropped file makes one. One
optional field is proposed for `brickloft_core::mesh::Import`, so that a
saved form remembers where its mesh came from:

```rust
// proposed addition to core/src/mesh/form.rs
pub struct Import {
    // ...the existing fields...
    /// The prompt and seed the mesh was generated from, for the player's
    /// reference; None for a mesh from a file. Not needed to open the form.
    pub made_from: Option<(String, u32)>,
}
```

`report::spec_text` writes it as `prompt = <seed> <text>` only when it is
set, and `parse_spec` reads it, so saves made before it are unchanged.
`Import`'s `PartialEq` leaves it out, as it leaves out `mesh`.

In the panel, the bar is an `egui::Panel::top("prompt")` laid out in
[panel.rs](../../editor/src/panel.rs) `show` before
`egui::Panel::left("settings")`, so it spans the window above both the
settings and the view. The toast and the best-fit progress, which are
anchored to the top of the window 12 to 16 pixels down, move down by the
bar's height, and a new `state.panel_top` joins `state.panel_right` in the
test of whether a click landed in the view. It is compiled out of the
browser build, which has no sockets.

The bar is one row: the label PROMPT, a one-line text field taking the
spare width, the seed as a number, a Quality drop-down, and a Generate
button that becomes Cancel while a job runs. While a job runs, a progress
bar with the stage's name ("Drawing the picture", "Building the shape",
"Colouring") sits under the row; in the other states the same place holds
the state's sentence, link or copyable command from section 3.1. The
drop-down lists Draft, High and Standard in that order, following the
interface phase's rule that drop-down values are alphabetised, with the
qualities the card cannot fit shown disabled.

## 3. The life of a request

### 3.1 When the editor asks whether the service is there

The editor does not look for the service when it starts, and never polls it
while nothing is happening. It asks `GET /v1/health` when the prompt field
gains focus, when Generate is pressed, and when the player presses "Check
again". An answer is reused for 30 seconds, so clicking in and out of the
field does not ask each time. A connection to a closed port on the loopback
is refused at once, so an absent service costs well under a millisecond.

The request runs on a thread of its own and hands its answer to the frame
loop through a channel, which the loop reads with `try_recv` each frame, as
`mcp::Server::serve` does; the window never waits on the network. Connect
times out after 300 ms and a read after 5 s.

| Answer | Bar shows |
|---|---|
| connection refused or timed out | Absent: "No generator is running." A link to the install guide on GitHub, and the start command in a read-only text box to copy. |
| 401 | NeedsToken: "Paste the generator's token", with a field. The token is printed in the service's window at start. |
| 200 but not `brickloft-trellis`, or another protocol | Stranger: "Something else is answering on port 7879." |
| 200, `missing` not empty | NotReady: which models are missing, and the download command to copy. |
| 200, ready | Ready: Generate is enabled, with the qualities offered. |

The link is `https://github.com/Gameboard-dev/brickloft/blob/main/docs/trellis.md`,
the repository the README already names. Following it is the player's
click; the editor fetches nothing from it.

### 3.2 One job, in the service

1. Check the request (section 2.1). If a job is running, answer 409.
2. Check free graphics memory with `torch.cuda.mem_get_info` against the
   quality's measured `needs_mib`. Too little: fail with
   `not_enough_memory` before loading anything. A game running beside the
   editor holds graphics memory too, and this is where that shows.
3. Answer 202 with a new random job id (`secrets.token_hex(16)`), and run
   the rest on the single worker thread.
4. Load what is not loaded (`load`). Models are read only from the models
   folder; a missing file fails the job with `models_missing`. If TRELLIS.2
   is in system memory and `keep_both_in_ram` does not hold, it is released
   first (section 3.3).
5. Picture (`picture`). Put the prompt into the template and encode it once
   with the text encoder on the CPU; release the encoder. Load the 4-bit
   transformer to the GPU, run it for 8 steps at 1024 by 1024 with the
   seed and a guidance of 0, decode with the VAE, and report each step from
   the pipeline's step callback, which also checks for cancellation. Move
   the transformer to system memory, about a third of a second at the PCIe
   link's rate (estimate, section 1.9), so that a retry in step 6 does not
   read it from disk again.
6. Cut-out (`cutout`). Run BiRefNet on the picture to get its alpha. Check
   the mask: no object pixel on the picture's border, one piece holding at
   least 90% of the object, coverage between 5% and 75%. If the check fails
   and attempts remain, go back to step 5 with the seed plus one and
   `attempt` plus one, reusing the encoded prompt. After the third failure,
   fail with `no_object`.
7. Release the picture model and the cut-out model from the GPU and from
   system memory, and call `torch.cuda.empty_cache`, so that TRELLIS.2 starts
   with the whole of the free memory.
8. TRELLIS.2 (`structure`, `shape`, `texture`). Call the pipeline's `run`
   with the cut-out picture, the seed and the quality's `pipeline_type`, with
   `low_vram` on, so that one model is on the card at a time.
   Because the picture has alpha, the pipeline's own cut-out is skipped. The
   sampler objects are wrapped so that each step reports progress and checks
   for cancellation; the wrapper is in the service's code, not a patch to
   TRELLIS.2.
9. Export (`export`). Simplify the mesh to the quality's face count
   (`MeshWithVoxel.simplify`, CuMesh), take `query_vertex_attrs` at the
   simplified vertices and keep the base colour, turn the mesh Y up as
   `to_glb` does, and write a GLB in memory with positions, a colour per
   vertex as bytes in sRGB (the convention the editor's reader expects, as
   `docs/generate.md` recorded for the old generator), 32-bit indices, no
   textures and no extensions. A GLB over 64 MB fails with `too_large`.
10. Keep the GLB and the picture for 10 minutes or until the next job, and
    log the stage times and each stage's peak graphics memory
    (`torch.cuda.max_memory_allocated`, reset at each stage).

Cancellation sets a flag that steps 5 and 8 check at every sampler step and
the other steps check between stages; the job then ends as `cancelled` and
frees what it held. After `idle_unload_minutes` with no job, every model
leaves the GPU and system memory, so the service does not hold up to 17 GB
of the player's memory while they play.

### 3.3 Where the two models live while a job runs

The two models never share an 8 GB card: each needs most of the free memory
for itself (section 1.9). The question is where each waits while the other
runs.

| System memory given to WSL | Where the waiting model is kept | Cost of switching per job (estimate) |
|---|---|---|
| 40 GB or more | in system memory: Z-Image-Turbo's encoder and 4-bit transformer, about 13 GB, and TRELLIS.2's models under its own `low_vram`, about 11 to 17 GB | a fraction of a second to move each model across PCIe (section 1.9), slower than bare metal because WSL limits pinned memory |
| 24 GB, the setting for a 32 GB computer | only the model in use: the other is released and read again from disk, helped by Linux's page cache | seconds per model to read 11 to 17 GB from the virtual disk |
| 16 GB, WSL's default on a 32 GB computer | not enough: TRELLIS.2's process was measured at up to 17.8 GB at `1024_cascade` (section 1.3) | the service refuses to start a Standard job and says to raise `memory` in `.wslconfig` |

The figures of 13 GB and 11 to 17 GB are the sums of the files each model
loads (sections 1.2 and 1.8). WSL gives its VM half the host's memory by
default ([wsl-config](https://learn.microsoft.com/en-us/windows/wsl/wsl-config)),
so the install guide raises it to 24 GB on a 32 GB computer.
`keep_both_in_ram = "auto"` decides from `MemAvailable` at load time, and on
this machine it will choose to release. On a card of 24 GB or more both
could stay on the card, which saves the switch; the configuration allows it
and does not default to it.

### 3.4 The job, in the editor

1. The player types in the PROMPT bar and presses Enter or Generate. The
   editor checks the prompt's length and characters itself before sending.
2. A worker thread sends the job, then asks `GET /v1/jobs/<id>` every 500 ms
   until the job ends, and sends each state to the frame loop. Polling at
   that rate costs nothing worth measuring for a job of a minute and is
   simpler than a stream of events, which a scanning proxy may hold back.
3. The bar shows one progress bar. Its value is the weighted sum below,
   which never goes backwards: a second picture attempt shows as text
   ("picture 2 of 3") and the bar holds still until the attempt passes its
   last value.
4. On `done`, the thread fetches `/result`, refusing more than 64 MB by the
   declared length and again while reading, and hands the bytes to the frame
   loop.
5. The frame loop calls a new `State::open_generated(bytes, prompt, seed)`.
   It is `open_mesh` with the file's bytes in place of its path: the bytes go
   through the same `import::read`, are kept in the imports folder under the
   name their hash gives, and become a new Imported form. Two things are set
   by the editor and not guessed from the file: up is Y, because the service
   writes glTF's own axes, and the mesh is treated as made by a network, so
   loose pieces are dropped and the form starts as `open_mesh` starts such a
   mesh. `made_from` is set to the prompt and seed. The seed in the bar then
   moves on by one, so Generate pressed again gives a different object.
6. Cancel sends `/cancel` and leaves the bar in Ready once the job says
   `cancelled`.

The progress value, with stages $`s`$ in order, the current stage $`k`$,
its step count $`n`$ and steps done $`d`$, and a weight $`w_s`$ for each
stage the job will pass through:

```math
p = \frac{\sum_{s<k} w_s + w_k \, d / n}{\sum_s w_s}
```

The weights are the editor's, not the service's, so a service cannot make
the bar jump about. The starting values come from the H100 split of 10 s of
shape and 7 s of materials at 1024 (Microsoft's published timings, as
quoted by [NexGPU](https://nexgpu.net/en/models/trellis/)) and are to be
replaced by the measured times of section 7:

| Stage | load | picture | cutout | structure | shape | texture | export |
|---|---|---|---|---|---|---|---|
| Weight (estimate) | 0.20 | 0.10 | 0.03 | 0.07 | 0.30 | 0.20 | 0.10 |

`load` counts only when the health check said the models were not loaded.

### 3.5 Claude through MCP

The recommendation is to offer one tool, `generate_mesh`, taking `prompt`,
an optional `seed` and an optional `quality`. It starts a job through the
same worker as the bar and returns at once with "started", because a tool
call has 30 seconds (`CALL_WAIT` in [mcp.rs](../../editor/src/mcp.rs)) and a
job can take minutes. `get_workspace` gains a `generation` field with the
bar's state and progress, and the finished mesh is added as a new Imported
form, which `get_workspace` then lists like any other. The tool fails with a
plain sentence when the service is absent or busy. The toast "Claude:
generate mesh" shows over the view as for every other tool, and the prompt
Claude sent is shown in the bar, so a generation the player did not type is
never unexplained. Whether Claude should have this at all is the player's
call (question 5).

### 3.6 What the service logs

One event to a line, to the container's standard output and to
`logs/service.log` (three files of 5 MB, rotated): the time, a level, and
fields. A job's start logs its id, quality, seed and the prompt's length;
the prompt itself only with `--verbose`. Each stage logs its time and peak
graphics memory. A failure logs what failed, where, the exception's type and
message, and what to do ("free graphics memory by closing other programs, or
choose a lower quality"). The token is never logged after the first start,
when it is printed once so the player can paste it.

### 3.7 Nothing leaves the machine

The service makes no network connection after it starts, by four means.

1. The models are read from the models folder, where only the download
   command puts them.
2. Before any library is imported, the service sets `HF_HUB_OFFLINE=1`
   ("no HTTP calls will be made to the Hugging Face Hub"),
   `HF_HUB_DISABLE_TELEMETRY=1` and `DO_NOT_TRACK=1`
   ([environment variables](https://huggingface.co/docs/huggingface_hub/package_reference/environment_variables)),
   and the container sets them too.
3. No Hugging Face token is given to the running service; only the download
   command gets one, for that run.
4. After the models load, a guard replaces `socket.connect` so that a
   connection to any address but the loopback raises an error. The service
   only accepts connections, so this costs it nothing, and a library that
   tried to reach out would fail loudly in the log.

BiRefNet's Hub repository carries its own Python (`birefnet.py`), loaded
with `trust_remote_code`. With the download pinned to a commit and the
service offline, the code run is the copy fetched by the download command;
the install guide names the commit, and changing it is a reviewed change to
`service.toml`.

## 4. Existing modules to reuse

| What | Where | Used for |
|---|---|---|
| `import::read`, `import::name_of`, `adopt_into`'s copy into the imports folder | [import.rs](../../editor/src/import.rs) | the generated mesh, after `adopt_into` is split so that bytes as well as a path can be adopted |
| the GLB reader and its limits (`MAX_JSON`, `MAX_PARTS`, every count checked before allocating) | [import/glb.rs](../../editor/src/import/glb.rs) | reading the service's answer as untrusted bytes |
| `State::open_mesh`, `State::drop_mesh` | [state.rs](../../editor/src/state.rs) | `open_generated` shares their tail: the new Imported form, `loose` and `smooth` for a network's mesh, the toast |
| `import::looks_reconstructed` | [import.rs](../../editor/src/import.rs) | kept for dropped files; its thresholds are re-measured on TRELLIS.2 GLBs from other tools (removals.md, 2.2) |
| `Import::named` | [mesh/form.rs](../../core/src/mesh/form.rs) | the kept name is made by the editor from the bytes; nothing the service says becomes a file name |
| the thread and channel pattern, `try_recv` in the frame loop | [mcp.rs](../../editor/src/mcp.rs) `Server::start_on`, `Server::serve` | the bar's worker |
| `is_local`, `refusal`, the chunked writing in `respond` | [mcp.rs](../../editor/src/mcp.rs) | the same checks, written in Python for the service; the chunked reading added to the client |
| the test pattern of a server on port 0 in a test | [mcp.rs](../../editor/src/mcp.rs) tests | a fake service for the client's tests |
| `ProgressBar` in an `egui::Area`, as the best-fit search shows it | [panel.rs](../../editor/src/panel.rs) `show` | the bar's progress |
| `helped`, `hint`, `help.json` | [panel.rs](../../editor/src/panel.rs), [help.json](../../editor/src/help.json) | the bar's tooltips, in the phase 4 wording |
| `places::passing` and the module's pattern | [places.rs](../../editor/src/places.rs) | `places::device()` for the token |
| `egui_wants_keyboard_input` gating the keys | [lib.rs](../../editor/src/lib.rs) | typing a prompt must not fly the camera or paste a prefab; already true for any text field |
| `report::spec_text`, `parse_spec` | [report.rs](../../core/src/report.rs) | the optional `prompt` line |

The client needs no new crate. The standard library's `TcpStream` with
read and write timeouts carries HTTP/1.1 to the loopback, and `serde_json`,
which the editor already has, reads the answers. A client crate such as
`ureq` would bring TLS and a connection pool for a loopback service that
needs neither. The client is about 200 lines: write a request, read the head
to a blank line under a size limit, then a body by `Content-Length` or by
chunks, each with a limit. Rust's `std::net` has everything this uses
(<https://doc.rust-lang.org/std/net/struct.TcpStream.html>).

The service needs no web framework either. Python's
`http.server.ThreadingHTTPServer` answers the handful of short requests, and
the single worker thread does the GPU work; the HTTP threads only read and
write the job's state under a lock. Its packages are those TRELLIS.2 and
diffusers bring, plus `gguf`, which diffusers needs to read the 4-bit
transformer file.

Proposed files:

```text
trellis/                       the service (Python), built only into its image
  Dockerfile
  service.toml
  requirements.lock            every package pinned with its hash (uv pip compile --generate-hashes)
  pipeline.json                TRELLIS.2's, with BiRefNet in place of RMBG-2.0
  patches/o-voxel-no-postprocess.patch
  brickloft_trellis/           __main__ (serve, fetch, check, licences), http, jobs, models,
                               picture, cutout, mesh, glb, guard, log
  tests/
docs/trellis.md                the install guide
editor/src/trellis.rs          types and the worker
editor/src/trellis/client.rs   HTTP over std::net
editor/src/panel/prompt.rs     the PROMPT bar
```

## 5. How detail scales with size

The Imported form opens a mesh 48 microbricks along its longest side
(`USUAL_MESH_RADIUS` is 24, [state.rs](../../editor/src/state.rs)), and no
form may span more than 1,000 cells (`MAX_SPAN`,
[spec.rs](../../core/src/spec.rs)). TRELLIS.2's quality sets how many voxels
the object is resolved into along its longest side. A brick cannot show
detail finer than one cell, so a voxel resolution well above the form's
length in cells adds nothing the bricks can show.

| Quality | Pipeline | Voxels along the object | Worth it for forms up to | GPU memory | Faces kept |
|---|---|---|---|---|---|
| Draft | `512` | 512 | about 250 cells long (two voxels a cell) | below Standard's (estimate); to be measured on the 4060 Ti | 200,000 |
| Standard | `1024_cascade` | 1024 | about 500 cells | about 5.3 GB for the process on an 8 GB 2080 SUPER, third party ([report](https://acuanticopower.com/en/trellis-2-8gb-3d-models-locally-rtx-2080-super/)); 24 GB by the README | 400,000 |
| High | `1536_cascade` | 1536 | 750 cells and more | no measurement on a small card; not offered on 8 GB | 800,000 |

Draft is therefore the default: at the usual 48 cells it already has ten
voxels for every cell, it is the cheapest in memory and about five times
faster than Standard on an H100 (3 s against 17 s), and the form can be made
up to about 250 cells long before the voxels run short. Standard and High
are offered when the card has the memory and the player wants a large
build. Colour follows the same rule: a brick takes one colour, so a colour
per vertex at 200,000 faces is many samples to each brick at any size the
Draft mesh suits.

The face counts are kept modest for the fitter's sake, not the model's. The
time to fit an Imported form grows with its triangles, and 200,000 is a
tenth of the editor's limit. Section 7 measures fitting time at 50,000,
200,000 and 800,000 faces and sets the counts from it.

## 6. Documentation, licences and the disclaimer

### 6.1 The install guide, `docs/trellis.md`

1. What it does and what it needs: an NVIDIA card with 8 GB or more and
   the free memory in the table below (the 8 GB evidence is from an RTX 20
   series card, section 1.3, so the image is built for that series and
   later), Windows 10 or 11 with WSL2, 32 GB of system memory, about 50 GB
   free on the drive WSL lives on (section 1.10), and an hour for the first
   build and download. No Hugging Face account is needed if question 4 is
   answered as recommended.
2. GPU memory table: quality, memory, and whether each figure was measured
   or estimated, from section 7's measurements. A note that the game itself
   takes graphics memory, and that the service refuses a job it cannot fit
   with a message saying how much is free.
3. WSL2: `wsl --install`, a current NVIDIA Windows driver and nothing else
   for the GPU (with NVIDIA's warning against Linux driver packages), systemd
   on in `/etc/wsl.conf`, and a `.wslconfig` with `memory=24GB` on a 32 GB
   computer, because WSL's default of half the computer's memory is less
   than TRELLIS.2 was measured to use (section 3.3).
4. Docker Engine and the NVIDIA Container Toolkit, by the vendors' own
   pages, with a check that `docker run --rm --gpus all` sees the card. A
   sentence that membership of the `docker` group is equivalent to root.
5. Build: clone Brickloft inside WSL and `docker build -t brickloft-trellis trellis`.
6. Download: the licences in plain words (section 6.3), then the one
   command that downloads, for example
   `docker run --rm -it -v brickloft-trellis:/data brickloft-trellis fetch --accept-licences`.
   It prints each model's licence first and stops without the flag, as the
   old generator's `fetch` did. Every model it fetches is ungated, so no
   token is asked for; if Meta's gated DINOv3 repository is used instead of
   timm's copy (question 4), the player accepts the licence on its Hub page
   and passes a read token for that one run, which is not stored.
7. Start: the first `docker run --name brickloft-trellis --gpus all -p 127.0.0.1:7879:7879 -v brickloft-trellis:/data brickloft-trellis serve`,
   and from then on `wsl -- docker start -a brickloft-trellis` in a terminal
   left open. Where to find the token it prints.
8. In the editor: click the PROMPT bar, paste the token once, type.
9. Problems: the service's error codes and what each means; mirrored
   networking and the Hyper-V firewall; WSL's memory and idle settings;
   the virtual disk that grows and does not shrink (`sparseVhd`).
10. The plain-environment route, for players who will not use Docker.
11. Removing it.
12. Licences and the disclaimer (6.2 and 6.3).

### 6.2 The disclaimer

Shown in the guide, once in the editor the first time Generate is pressed
(dismissed with OK and not shown again on that device), and in the bar's
tooltip:

> Generation runs entirely on your computer. The models can make pictures
> and shapes that are inaccurate, offensive, or resemble things other
> people own. You choose the prompts and you decide what to do with the
> results. Brickloft's authors do not control what is generated and accept
> no responsibility or liability for it. Brickloft is provided "as is",
> without warranty of any kind, as its MIT licence says.

The text is a draft for the user to review and is not legal advice.

### 6.3 Licence text passed on

Because the recommended picture model is Apache-2.0, no list of use
restrictions has to be passed to players for it. What the guide says about
each model, and whether the player's download at install time is allowed:

| Model | What the guide shows | Download by the player at install time |
|---|---|---|
| Z-Image-Turbo (text encoder, VAE) and its GGUF transformer | "Apache License 2.0", with links to `Tongyi-MAI/Z-Image-Turbo` and `jayn7/Z-Image-Turbo-GGUF` | yes; both are ungated, and Apache-2.0 asks only that a redistributor pass the licence on |
| TRELLIS.2-4B, TRELLIS-image-large, BiRefNet | "MIT", with links | yes; ungated |
| DINOv3 (timm's copy) | a summary of the DINOv3 License with its link: the prohibited uses listed in 1.7, that it binds whoever receives the weights, and "Built with DINOv3" | yes; timm's copy is ungated, and Brickloft does not redistribute it |

If the fallback of section 1.1 is ever used, Hunyuan3D-2mini's licence has to
be shown in full, including that it "DOES NOT APPLY IN THE EUROPEAN UNION,
UNITED KINGDOM AND SOUTH KOREA", and the service has to refuse to fetch it
for a player who says they are there; that duty is the main cost of the
fallback.

Nothing is redistributed by Brickloft: the Dockerfile fetches each
dependency at build time on the player's machine, and the player's own
command fetches the weights. The one thing Brickloft ships that comes from
third-party code is the o-voxel patch, whose header carries o-voxel's MIT
notice. The service's `licences` command prints the licence of every package
installed in the image, which section 7 uses as a check.

If a prebuilt image were ever published, Brickloft would be redistributing
PyTorch, xFormers, CUDA libraries and the compiled extensions, and the image
would have to carry their licence texts. This blueprint does not propose
publishing one (question 3).

### 6.4 What happens to `generate/licences/` and `docs/generate.md`

Both go in phase 2 with the rest of `generate/`, as
[removals.md](removals.md) section 2.2 lists. The CreativeML OpenRAIL-M texts
in `generate/licences/` were there because Stable Diffusion 1.5 obliged
passing its use restrictions on. No model in this design does, so nothing
replaces them. `docs/generate.md` is not carried over as a page; its lessons
that still apply are in section 1.11 here and go into `docs/trellis.md` where
the player needs them. The "A form from a prompt" subsection of
[future-work.md](../future-work.md) becomes a short paragraph pointing to
`docs/trellis.md`, and the README's documentation table gains a
`docs/trellis.md` row in place of `docs/generate.md`.

## 7. Test plan

Each test says what result fails it. The service's tests run inside the
image with `pytest`; those marked GPU need the card and the downloaded
models and are skipped otherwise. The editor's tests run with
`cargo test -p brickloft-editor` and need neither.

### 7.1 The service

| Test | Fails if |
|---|---|
| No token, a wrong token, a `Host` of `evil.example`, any `Origin` | any of them gets other than 401, 401, 403, 403 |
| A body of 4,097 bytes; no `Content-Length`; an unknown key; a prompt of 501 characters; a prompt with a control character; seed -1 | any is accepted |
| Every answer's framing | a body is sent without chunked encoding |
| A second job while one runs | it gets other than 409 `busy` |
| A job id of 31 or 33 digits, or with `..` in it | anything but 404 |
| Offline (GPU): the container run with `--network none`, one Draft job driven from `docker exec` | the job fails, or the log shows any connection attempt |
| The socket guard: a `socket.connect` to 1.1.1.1 after start-up | it does not raise |
| Missing files: one model file removed | health does not list that model in `missing`, or a job does not fail with `models_missing` |
| Memory check: `needs_mib` set above the card's free memory | the job starts loading instead of failing with `not_enough_memory` |
| Cancel (GPU): cancel during `shape` | the job is not `cancelled` within 5 s, or allocated graphics memory is not back within 10% of its level before the job |
| Idle unload (GPU): `idle_unload_minutes` at 1 | after 70 s `torch.cuda.memory_allocated()` is not 0, or the process's memory is not below 2 GB |
| Output contract (GPU): ten Draft jobs | a GLB has `extensionsRequired`, a texture, no `COLOR_0`, more faces than the quality's count, a vertex outside the box -0.5 to 0.5, or Z rather than Y as its tallest axis for a prompt like "a lamp post" |
| Determinism (GPU): the same prompt, seed and quality twice | the pictures differ in more than 1% of pixels by more than 2 levels, or the meshes' face counts differ by more than 1% |
| Cut-out check: synthetic pictures (an object touching the border; two separate objects; one covering 90%) | any passes the check |
| Licences: `licences` inside the image | any installed package's licence is not on an allowlist (MIT, BSD, Apache-2.0, PSF, MPL-2.0, ISC, and the named model licences), or `nvdiffrast` is installed |
| Import without nvdiffrast: `python -c "import trellis2.pipelines; import o_voxel.convert"` in the image | it raises (the patch is not doing its job) |

### 7.2 Measurements that become numbers in the guide

These come first in phase 9, on the RTX 4060 Ti with the desktop running
as it normally does, because the model choice rests on them. Each records
per stage the time and `torch.cuda.max_memory_allocated`, the card's total
use from NVML, the process's system memory, and the whole job's time cold
and warm, over five prompts. They replace every "estimate" in sections 1.3,
1.8, 1.9, 3.3, 3.4 and 5 and fill `needs_mib`. The test fails if a
quality's `needs_mib` is set below its measured peak plus 10%.

| Measurement | Settles | What changes if it fails |
|---|---|---|
| Z-Image-Turbo, Q4_K_M transformer, at 1024 by 1024 | whether the picture step fits in the free memory | Q3_K_M, then 768 by 768 |
| The text encoder on the CPU, one prompt | its time | if over 10 s, a 4-bit copy of the encoder on the card |
| TRELLIS.2 with upstream's `low_vram`, Draft and Standard | whether upstream's Python peaks near the 5.3 GB measured through ComfyUI (section 1.3) | Standard is not offered; if Draft also fails, trellis.cpp built with PNG textures takes TRELLIS.2's place behind the same API (question 1) |
| The process's system memory under `memory=24GB` | whether 24 GB is enough | a larger setting, or Draft only, on 32 GB computers |
| The whole job, Draft and Standard | the times the install guide states | nothing; the guide states what was measured |

A fixed suite of 20 prompts (objects of the kinds players build: a lamp
post, a well, a statue of a lion, a sailing boat, a teapot, and so on) at
two seeds each, run through Z-Image-Turbo, records how many pictures pass
the cut-out check at the first attempt. If FLUX 3 Image Klein's 8-bit build
is later found to run in the same memory through diffusers, the same suite
is run through it, and the choice in section 1.8 is reconsidered if
Z-Image-Turbo's pass rate is more than 15 points below.

Bricks from each model, before any model is installed: 3D Arena's published
GLBs ([dataset](https://huggingface.co/datasets/3d-arena/3d-arena), MIT) for
20 of its test pictures, from TRELLIS.2-4B, TRELLIS, Hunyuan3D-2,
Hunyuan3D-2.1 and Pixal3D, are opened in the editor at 48 and at 250 cells
long, and the user judges the bricks side by side from renders whose full
paths are given. This settles whether TRELLIS.2's low 3D Arena score
(section 1.5) shows in bricks; the order of section 1.4 changes if the user
prefers another model's bricks on most of the 20. A model whose GLB carries
a WebP or JPEG texture is compared on shape alone, since the editor reads it
as white (section 1.6).

Tilt: each of the 40 meshes from the prompt suite is measured with the
search of `generate/src/level.rs` (ported to the test, not the service).
Levelling is added to the service only if more than 2 of the 40 lean by more
than 5 degrees.

Holes: none of the 2080 SUPER's 36 meshes was watertight (section 1.3). Each
of the 40 meshes is opened as an Imported form at 48 cells; the test fails
if a form whose object is solid comes out hollow, and the editor's handling
of holes is then looked at before the service's.

Fitting time: the editor's Imported form timed on a generated mesh
simplified to 50,000, 200,000 and 800,000 faces at 48 and 250 cells long. The
face counts in `service.toml` are the largest that keep a fit under 2 s at
48 cells.

### 7.3 The editor

| Test | Fails if |
|---|---|
| The client reads a body by `Content-Length`, by chunks, and by chunks split at awkward places (a size line across two reads) | any of the three gives other bytes than were sent |
| A head over 16 KB, a JSON answer over 16 KB, a declared mesh over 64 MB, a chunked mesh that grows past 64 MB | any is read whole |
| Hostile health answers from a fake service: extra keys; `protocol` as a string; `gpu.name` of 10,000 characters or with a newline; `missing` with an unknown name; `qualities` with 50 entries | any is accepted as Ready; extra keys alone must be accepted |
| A job id with a non-hex character, or 31 digits | it is used in a request |
| A failure code not on the list | it shows anything but the editor's own "the generator failed" sentence |
| No polling: a fake service counts connections while 600 frames are run with the bar never focused | the count is above 0 |
| One check for two focuses within 30 s | the count is above 1 |
| Progress: a scripted job through all stages, with a second picture attempt | the bar's value ever decreases, or does not end at 1 |
| The result path: a fixture GLB served by the fake service | the new form's triangle count differs from opening the same file by drop, its `up` is not Y, `loose` is not the network's value, or `made_from` is not the prompt and seed |
| `made_from` in a save | a save with it does not read back equal, or a save without it no longer opens |
| The token file: written, read back, never under `Documents` | any of the three |
| MCP `generate_mesh` with no service | it takes more than 1 s or does not answer with the absent sentence |
| Browser build | `build-editor.sh` fails because the bar's code is not compiled out |

On the real machine, once: the editor on Windows reaches the service in WSL
in NAT mode and in mirrored mode, and through the virus scanner's web shield
that `mcp.rs` describes. If `127.0.0.1` fails where `localhost` works (WSL's
forwarding has listened on `[::1]` alone on some versions, a report this
blueprint did not confirm), the client tries `[::1]` second.

## 8. Open questions for the user

1. The 8 GB fit of TRELLIS.2 rests on one detailed third-party report, on
   an RTX 2080 SUPER through ComfyUI (section 1.3). Is it acceptable to
   start phase 9 with the measurements of section 7.2 and to build the rest
   only after they pass? If they fail, two routes remain: trellis.cpp (MIT,
   a C++ port with prebuilt Windows CUDA and Vulkan programs and its own
   HTTP server with `/health` and `/generate`,
   [trellis.cpp](https://github.com/pwilkin/trellis.cpp)), built with PNG
   textures so the editor reads its colour, which would replace the Python
   half and revisit the "one Python service" preference; or Hunyuan3D-2mini
   for the shape alone, with no colour and a licence that excludes three
   territories (sections 1.4 and 6.3).
2. Removing nvdiffrast takes a one-line patch to o-voxel and writes colours
   per vertex instead of a texture (1.7). Is a patch file in Brickloft
   acceptable for that? The alternative is installing nvdiffrast, unused,
   and stating in the guide that the stack includes an NVIDIA component
   licensed for research or evaluation only.
3. Build the image on each player's machine (recommended: nothing
   redistributed, about half an hour of compiling once), or publish a
   prebuilt image (minutes to install, but Brickloft then redistributes
   PyTorch, CUDA libraries and the compiled extensions under their licences,
   and needs somewhere to publish and a way to build it without paid CI)?
4. DINOv3 from timm's ungated copy (`timm/vit_large_patch16_dinov3.lvd1689m`,
   same licence; recommended, because no player then needs a Hugging Face
   account, and trellis.cpp already does it), which the service converts at
   download time to the layout TRELLIS.2 loads; or from Meta's gated
   repository, which needs an account and a token for the download?
5. Should Claude be able to start a generation through MCP (3.5)?
   Recommended yes, behind the same disclaimer and with the prompt shown in
   the bar.
6. The disclaimer's wording (6.2): keep, change, or have it reviewed?
7. The per-device folder `places::device()` (`%LOCALAPPDATA%\brickloft`) is
   new. The interface phase also needs persisted settings (the tooltip
   switch) and phase 7 a persisted set of missing brick names "in the
   editor's own folder". Should all three share this folder?
8. Port 7879, beside the MCP port: fixed (recommended), or a per-device
   setting for players whose 7879 is taken?
9. Should the bar show the picture beside a failed job (the `/picture`
   endpoint), so the player can see what the model drew? It is cheap, and
   it explains `no_object` failures that would otherwise be a bare sentence.
10. Pixal3D (MIT, May 2026) is built on TRELLIS.2, leads the open models on
    Crafiq's small arena, and has a low-memory flag, but no memory figure
    (section 1.4). Should it be measured on the 4060 Ti once TRELLIS.2
    works, as a possible upgrade behind the same API? Its Hub card is marked
    as not offered in the EU, which would have to be understood first.
11. The first TRELLIS, the runner-up, writes a texture whose image format
    was not checked, and the editor reads only PNG (section 1.6). This
    matters only if TRELLIS.2 fails and the first TRELLIS replaces it, and
    opening one of 3D Arena's `outputs/TRELLIS` GLBs in the editor settles
    it.
12. Two licences met here allow only "research or evaluation purposes":
    nvdiffrast's and Qwen-Image-2.1's. That is narrower than the
    non-commercial use the user accepts, since a player building in a game
    is doing neither. The recommendation is to use neither. Does the user
    agree, or read these licences differently?
13. Facts not found, and the measurement on this card that settles each:
    the peak graphics memory of Z-Image-Turbo's 4-bit transformer at 1024 by
    1024; TRELLIS.2's peak and time at Draft with upstream's Python; the CPU
    time of the text encoder; whether 24 GB of WSL memory is enough; which
    xFormers release matches PyTorch 2.9.1 for CUDA 12.8; and whether
    TRELLIS.2's low 3D Arena score shows in bricks. Section 7.2 lists each
    measurement and what changes if it fails.
