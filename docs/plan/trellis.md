# Blueprint: a mesh from a prompt with TRELLIS.2, and the PROMPT bar

This blueprint is the plan for phase 9: a small Python service, run in WSL2
on the player's own graphics card, that turns a prompt into a picture and the
picture into a coloured mesh, and an always-visible PROMPT bar in the editor
that asks the service for a mesh and opens it as a dropped model file is
opened. It replaces the Rust generator in `generate/`, which phase 2 deletes
([removals.md](removals.md), section 2.2).

The seven sections every blueprint has are kept and adapted: the data model
is the service's HTTP API, its configuration and the editor's Rust types; the
algorithm is the life of one request. A section on the documentation and the
legal text the feature needs is added before the test plan.

Every number about memory, time or size names its source. A number marked
"estimate" is worked out here from file sizes or parameter counts and has not
been measured; section 7 says how each is to be measured before the install
guide states it. Facts were read from the sources on 2026-11-17.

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

### 1.1 What TRELLIS.2 takes in and gives out

TRELLIS.2 makes a 3D object from one picture. The model card gives its input
as "Single Image" and its output as "3D Asset (Mesh with PBR Materials)"
([microsoft/TRELLIS.2-4B](https://huggingface.co/microsoft/TRELLIS.2-4B)).
There is no text-conditioned TRELLIS.2 model, so a prompt has to become a
picture first, as the brief already decided.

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
| `briaai/RMBG-2.0`, run through the `BiRefNet` wrapper | cuts the object out of its picture | not used here (section 1.2) |

The sizes are the files' sizes on the Hub
([TRELLIS.2-4B files](https://huggingface.co/microsoft/TRELLIS.2-4B/tree/main/ckpts),
[TRELLIS-image-large](https://huggingface.co/microsoft/TRELLIS-image-large),
[DINOv3 ViT-L](https://huggingface.co/facebook/dinov3-vitl16-pretrain-lvd1689m/tree/main)).
The repository also holds two encoders (1.4 GB together) that only turn an
existing mesh into latents; generation does not load them. Each flow
transformer is "approximately 1.3B parameters" (paper, section 4,
[arXiv 2512.14692](https://arxiv.org/abs/2512.14692)).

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
Brickloft's GLB reader decodes only PNG pictures inside a file
([glb.rs](../../editor/src/import/glb.rs), `png_picture`), so a WebP texture
would be read as no texture at all. Section 3 avoids the texture: the mesh
class already has `query_vertex_attrs`, which samples the colour voxels at
each vertex with FlexGEMM's `grid_sample_3d`
([mesh/base.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/representations/mesh/base.py)),
and a colour per vertex is what the editor's Imported form was built for.

### 1.2 Licences: what is MIT and what is not

The brief takes TRELLIS.2 to be MIT. The code and the weights are: the
repository says "This model and code are released under the MIT License"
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
| DINOv3 ViT-L weights | DINOv3 License (Meta), gated | yes | [licence](https://ai.meta.com/resources/models-and-libraries/dinov3-license/) |
| RMBG-2.0 weights (the pipeline's default cut-out) | CC BY-NC 4.0, "for non commercial use only", gated | no: replaced by BiRefNet | [card](https://huggingface.co/briaai/RMBG-2.0) |
| BiRefNet (`ZhengPeng7/BiRefNet`) | MIT | yes, as the cut-out | [card](https://huggingface.co/ZhengPeng7/BiRefNet) |
| nvdiffrast v0.4.0 | NVIDIA Source Code License (1-Way Commercial): "only may be used or intended for use non-commercially" | no (see below) | [LICENSE.txt](https://github.com/NVlabs/nvdiffrast/blob/v0.4.0/LICENSE.txt) |
| nvdiffrec (`renderutils` branch) | NVIDIA Source Code License | no: only the preview renderer uses it | [branch](https://github.com/JeffreyXiang/nvdiffrec/tree/renderutils) |
| flash-attn | BSD-3-Clause | no: xFormers is used instead (section 1.4) | |

The DINOv3 License allows use, copying and changes, binds anyone who
receives the weights to the same terms, asks redistributors to display
"Built with DINOv3", and forbids uses subject to ITAR, military or warfare
uses, nuclear applications, espionage, and "the development or use of guns
or illegal weapons" ([DINOv3 License](https://ai.meta.com/resources/models-and-libraries/dinov3-license/)).
The weights are gated: each player needs a Hugging Face account and must
accept the licence on the model's page before the download works. Brickloft
does not redistribute the weights, so the licence reaches each player
directly through that gate; the install guide still summarises it, because
a player should know what the gate asks them to agree to.

RMBG-2.0 matters because it is what `pipeline.json` names. Loaded as
upstream ships it, the service would fetch a non-commercial, gated model at
start-up even though a picture with alpha never calls it. The service
therefore ships its own copy of `pipeline.json` with `rembg_model` pointing
at `ZhengPeng7/BiRefNet`, the MIT model with the same architecture that the
wrapper's own default names. The trellis.cpp port made the same
substitution for the same reason
([trellis.cpp](https://github.com/pwilkin/trellis.cpp)). BiRefNet was also
the cut-out that the deleted generator tried on its six hardest pictures, and
it cut all six cleanly where the colour arithmetic failed on each
(`docs/generate.md`, "A model for the cut-out, tried and not wired in").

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
to import TRELLIS.2 at all, and the whole stack would carry a non-commercial
component that the "MIT" summary hides.

### 1.3 Memory, speed and systems

Upstream asks a lot. The README says: "The code is currently tested only on
Linux", "An NVIDIA GPU with at least 24GB of memory is necessary", verified
on A100 and H100, with CUDA 12.4 recommended and Python 3.8 or later; its
setup script makes a Python 3.10 environment with PyTorch 2.6.0 for CUDA 12.4
([README](https://github.com/microsoft/TRELLIS.2),
[setup.sh](https://github.com/microsoft/TRELLIS.2/blob/main/setup.sh)).

What is known about memory, from the most to the least authoritative:

| Evidence | GPU | Setting | Source |
|---|---|---|---|
| "at least 24GB" | A100, H100 | the official pipeline | [README](https://github.com/microsoft/TRELLIS.2) |
| the reference Python pipeline ran in 3 min 37 s to 5 min 20 s, cold, model loading included | RTX 5060 Ti, which the port's notes treat as a 16 GB card ("the 1024 cascade runs on a 16 GB card") | resolution 1024, 12-step flows | trellis.cpp's benchmark table ([trellis.cpp](https://github.com/pwilkin/trellis.cpp)) |
| "well under a minute" for sampling and GLB export | RTX 5090 (32 GB), WSL2 Ubuntu | the default `1024_cascade` | [issue #143](https://github.com/microsoft/TRELLIS.2/issues/143) |
| working | RTX 3090, 4090, 5090, native Windows with patches | various | [issue #4](https://github.com/microsoft/TRELLIS.2/issues/4) |
| out of memory with `low_vram` off | A100 80 GB | the example script | [issue #55](https://github.com/microsoft/TRELLIS.2/issues/55) |
| peaks "over 63GB" | not stated | the Gradio demo's defaults | [issue #24](https://github.com/microsoft/TRELLIS.2/issues/24) |

The pipeline's `low_vram` mode is on by default: each model is moved to the
GPU just before it runs and back to the CPU afterwards
([trellis2_image_to_3d.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/pipelines/trellis2_image_to_3d.py)).
The two large reported peaks were in the demo or with `low_vram` off. With it
on, the largest single model is one 2.58 GB flow transformer, so the peak is
set by activations and by decoding at the target resolution, which nobody has
published. The estimate here is that the `512` pipeline fits in 16 GB with
room to spare and resolution 1024 fits in 16 GB, as the 5060 Ti run
suggests, while 12 GB is doubtful and 8 GB will not work with these weights. That last
point matters for this project's own test machine: `docs/generate.md`
recorded an RTX 4060 Ti with 8 GB, on which the official pipeline cannot run.

Speed: the model card gives about 3 s at 512, 17 s at 1024 and 60 s at 1536
on an H100 ([card](https://huggingface.co/microsoft/TRELLIS.2-4B)). No
measured time on a consumer card at 512 was found. The estimate for an RTX
4090 is two to three times the H100 figures, that is 6 to 10 s at 512 and 35
to 50 s at 1024, plus loading.

The install is the hard part. Issue #4 records native Windows builds failing
in pillow-simd, nvdiffrast, CuMesh, FlexGEMM, o-voxel, flash-attn and triton,
and one person taking about five hours of patching to get it working.
Issue #143 records a working WSL2 build on an RTX 5090 and what it took:
gcc 13 because CUDA 12.8 refuses gcc 14, a conda sysroot because Ubuntu
25.10's glibc headers clash with CUDA's, a 25-minute flash-attn build that
needed `memory=24GB` in `.wslconfig` because WSL gives the VM half the host's
memory by default, `hf auth login` for the gated DINOv3, a one-line fix in
`image_feature_extractor.py` for transformers 5, and dropping
`extension_webp=True` for a Pillow mismatch. PyTorch 2.6 with CUDA 12.4 also
has no kernels for RTX 50-series cards (compute capability 12.0); both
working 50-series reports used PyTorch built for CUDA 12.8.

Two things in those reports shape the design. The sparse attention accepts
`xformers` as well as `flash_attn` (`SPARSE_ATTN_BACKEND`,
[sparse/config.py](https://github.com/microsoft/TRELLIS.2/blob/main/trellis2/modules/sparse/config.py)),
and xFormers ships prebuilt wheels for each PyTorch release, so choosing it
removes the 25-minute compile and its memory demand. And every failure in
#143 came from versions that the distribution happened to have, which is
the case for building in a pinned container (section 1.5).

### 1.4 TRELLIS (the first version) from text, against a picture first

The first TRELLIS has text-conditioned models, `TRELLIS-text-base`, `-large`
and `-xlarge` (342M to 2.0B parameters, MIT). Its own README advises against
them: "It is always recommended to use the image conditioned version of the
models for better performance", and "Text-conditioned models are less
creative and detailed due to data limitations"; it suggests making a picture
with a text-to-image model and then using the image model
([TRELLIS README](https://github.com/microsoft/TRELLIS)). Those are also
first-generation models, which TRELLIS.2 was built to improve on. The route
through a picture has a second advantage that the text route lacks: the
picture can be asked for in the form image-to-3D handles best (one whole
object, on a plain ground, seen from about level) and checked before the
slow step runs. So text, then a picture, then TRELLIS.2 is the better route,
and TRELLIS-text-xlarge is not used.

### 1.5 The text-to-image model

What the picture has to be is narrow: one whole object, centred, on a plain
light ground, from about eye level, lit evenly. Every current model draws
that well; the choice turns on licence, memory and download size.

| Model | Licence | Passes use restrictions on? | Parameters | Memory and files | Notes |
|---|---|---|---|---|---|
| FLUX.2 [klein] 4B | Apache-2.0 | no; the card lists out-of-scope uses but says nothing in it "should be interpreted as or deemed a restriction or modification to the license" | 3.9B, text encoder Qwen3-4B (Apache-2.0) | "~13GB VRAM" per the card; 16 GB of files (transformer 7.75 GB, text encoder 8.0 GB, VAE 0.17 GB); not gated | 4 steps; [card](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B) |
| Z-Image-Turbo | Apache-2.0 | no | 6.2B, text encoder Qwen3-4B | "fits comfortably within 16G VRAM" per the card; 33 GB of files (the transformer is stored in 32-bit floats, 24.6 GB) | 8 steps; leads open models in Alibaba's arena per its card; [card](https://huggingface.co/Tongyi-MAI/Z-Image-Turbo) |
| FLUX.1 [schnell] | Apache-2.0 | no | 11.9B, with T5-XXL | 23.8 GB of transformer weights in bf16 (estimate from its parameter count); gated | 4 steps; [card](https://huggingface.co/black-forest-labs/FLUX.1-schnell) |
| FLUX.1 [dev] | FLUX.1 [dev] Non-Commercial License | yes | 11.9B | as schnell | ruled out by licence; [card](https://huggingface.co/black-forest-labs/FLUX.1-dev) |
| FLUX.3 image [klein] | FLUX Kommunity License: commercial use only under US$5M revenue, with a list of prohibited uses | yes | 5.6B, text encoder Qwen3-VL-4B | 25 to 31 GB peak on a B200 per its card; gated | released November 2026; [card](https://huggingface.co/black-forest-labs/flux-3-image-klein) |
| SDXL base | CreativeML OpenRAIL++-M | yes, Attachment A must be passed on | 2.6B | small | [card](https://huggingface.co/stabilityai/stable-diffusion-xl-base-1.0) |
| SDXL-Turbo | Stability AI community licence (`sai-nc-community`) and its Acceptable Use Policy | yes | 2.6B | small | [card](https://huggingface.co/stabilityai/sdxl-turbo) |
| SD 3.5 Medium | Stability AI Community License: free under US$1M revenue, a copy of the agreement and "Powered by Stability AI" required of redistributors | yes | 2.5B | gated | [licence](https://stability.ai/community-license-agreement) |
| PixArt-Σ | OpenRAIL++-M | yes | 0.6B | small | [card](https://huggingface.co/PixArt-alpha/PixArt-Sigma-XL-2-1024-MS) |
| Sana 1600M | Apache-2.0 for Sana itself | yes, through its text encoder: `google/gemma-2-2b-it` is under Gemma's terms | 1.6B | small | [text encoder config](https://huggingface.co/Efficient-Large-Model/Sana_1600M_1024px_diffusers/blob/main/text_encoder/config.json) |
| HiDream-I1 | MIT for HiDream itself | yes, through `meta-llama/Meta-Llama-3.1-8B-Instruct` under the Llama 3.1 Community License | 17B | large | [card](https://huggingface.co/HiDream-ai/HiDream-I1-Full) |
| Qwen-Image | Apache-2.0 | no | 20.4B | about 41 GB in bf16 (estimate from its parameter count) | [card](https://huggingface.co/Qwen/Qwen-Image) |
| MiniMax-H3-Image | MiniMax community licence, written authorisation needed for some uses | yes | 33.1B, plus a 66.7 GB text encoder | very large | November 2026; [card](https://huggingface.co/MiniMaxAI/MiniMax-H3-Image) |

Three models need nothing passed on and fit a consumer card: FLUX.2 [klein]
4B, Z-Image-Turbo and FLUX.1 [schnell]. Schnell is three times the size of
klein and gated, which leaves two.

The recommendation is FLUX.2 [klein] 4B. It is Apache-2.0 with no gate, so it
needs no Hugging Face account; its files are half the size of Z-Image-Turbo's
(16 GB against 33 GB); it needs 4 steps against 8; and its card names the
RTX 3090 and 4070 as cards it runs on. The memory point decides it, because
the picture model has to share the machine with TRELLIS.2 (section 3.3): in
system memory, klein and TRELLIS.2 together come to about 33 GB, and
Z-Image-Turbo in klein's place to about 37 GB (its 6.2B parameters in bf16
plus the same text encoder), with twice as much to read from disk each time
it is loaded (estimates from the file sizes). The licence obliges only that a copy of Apache-2.0 accompany any
redistribution, and Brickloft redistributes nothing: the player's own
command downloads the weights. Z-Image-Turbo is the second choice, worth
trying if klein's pictures fail the cut-out checks more often (section 7
measures this on a fixed set of prompts).

The fallback for smaller cards is the same model with less of it on the
card at once: diffusers' sequential offload moves one layer at a time to the
GPU, which brings the picture step to a few gigabytes of graphics memory at
the cost of several times the time (estimate). Black Forest Labs also
publishes an 8-bit copy (`FLUX.2-klein-4b-fp8`, 4.07 GB, Apache-2.0,
[repository](https://huggingface.co/black-forest-labs/FLUX.2-klein-4b-fp8)),
but as a single file in ComfyUI's layout; whether diffusers loads it
directly was not checked. The picture step is not what limits a small card
in any case. TRELLIS.2 is, and below 16 GB there is no fallback for it in
this design (question 1).

The card asks deployers of the 4B model to consider filters for unlawful
content, and does not require them ("we encourage deployers to implement
these mitigations"). Section 6 covers what Brickloft says instead.

### 1.6 Hosting in WSL2: a container or a plain environment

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
| What the player installs | Docker Engine from Docker's apt repository ([Docker on Ubuntu](https://docs.docker.com/engine/install/ubuntu/)), the NVIDIA Container Toolkit and `nvidia-ctk runtime configure --runtime=docker` ([install guide](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html)) | the CUDA toolkit (`sudo apt install cuda-toolkit`, never a driver package, per NVIDIA's WSL guide), build tools, and uv |
| What gets compiled | o-voxel, CuMesh and FlexGEMM, inside an image built from a pinned `nvidia/cuda` development image | the same three, against whatever compiler and glibc the player's distribution has |
| Which versions | fixed by the Dockerfile: Ubuntu, CUDA, gcc, Python, PyTorch, every pip package by hash | Python and pip packages fixed by a lock file; CUDA, gcc and glibc are the distribution's |
| GPU | `--gpus all` | direct |
| Port to Windows | `-p 127.0.0.1:7879:7879`; Docker's proxy listens on the VM's loopback, which WSL forwards | the service binds 127.0.0.1 in WSL, which WSL forwards |
| Disk (estimate) | 12 to 18 GB of image and build cache, plus 33 GB of models in a named volume | 6 to 8 GB for the CUDA toolkit, 8 to 10 GB of environment, plus 33 GB of models |
| Updating | rebuild the image from a new Dockerfile; the models volume stays | re-run the install script; a distribution upgrade can break the compiled parts |
| Removing | `docker rm`, `docker rmi`, `docker volume rm` | delete the folder and the CUDA toolkit |
| Failure modes | the Docker daemon not running (needs systemd in WSL); the runtime not configured; a user in the `docker` group can act as root | the #143 class of failures: compiler, glibc and CUDA versions that clash |

The recommendation is Docker Engine inside WSL2. The evidence in 1.3 is that
TRELLIS.2's install fails on versions, and a container pins every version
the build depends on regardless of what the player's WSL distribution is or
becomes; the same Dockerfile then builds the same thing on every machine.
The container also keeps the CUDA toolkit and a large Python stack out of
the player's distribution, and removal is three commands. The cost is
installing Docker Engine and the toolkit, about a dozen commands from the
vendors' own pages, and a larger disk footprint.

The image pins Python 3.11 (the service reads its configuration with
`tomllib`, new in 3.11, and the working WSL build in #143 used 3.11), CUDA
12.8 with a PyTorch built for it, a transformers 4.x release with DINOv3 in
it (5.x moved the attribute `image_feature_extractor.py` reads, per #143 and
#4), xFormers for attention, and TRELLIS.2, CuMesh and FlexGEMM by commit.
Upstream recommends CUDA 12.4, but PyTorch for 12.4 has no kernels for the
RTX 50 series, and #4 reports PyTorch 2.7.0 for CUDA 12.8 working on a 4090
and a 5090; one image for all current cards is worth the departure, and the
test plan runs it on two generations. The plain environment
stays documented as the route for a player who will not install Docker, with
the warning that its compile step is where things break.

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

### 1.7 What the deleted generator learnt that still applies

`generate/` was written and measured for Stable Diffusion 1.5 and TripoSR,
but four of its findings carry over.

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
  scraps. The editor already drops loose pieces under a quarter of a mesh's
  length when it knows the mesh was made by a network (`State::open_mesh`,
  the `loose` setting), and section 3.4 makes sure a generated mesh is
  treated as one.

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
 "gpu": {"name": "NVIDIA GeForce RTX 4090", "total_mib": 24564, "free_mib": 22010},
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
keep_both_in_ram = "auto" # true, false, or "auto": both if MemAvailable allows

[picture]
repo = "black-forest-labs/FLUX.2-klein-4B"
revision = "<commit>"
size = 1024
steps = 4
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
needs_mib = 0
```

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
   folder; a missing file fails the job with `models_missing`.
5. Picture (`picture`). Put the prompt into the template, run klein for 4
   steps at 1024 by 1024 with the seed, and report each step from the
   pipeline's step callback, which also checks for cancellation.
6. Cut-out (`cutout`). Run BiRefNet on the picture to get its alpha. Check
   the mask: no object pixel on the picture's border, one piece holding at
   least 90% of the object, coverage between 5% and 75%. If the check fails
   and attempts remain, go back to step 5 with the seed plus one and
   `attempt` plus one. After the third failure, fail with `no_object`.
7. Free the picture model from the GPU (`torch.cuda.empty_cache`).
8. TRELLIS.2 (`structure`, `shape`, `texture`). Call the pipeline's `run`
   with the cut-out picture, the seed and the quality's `pipeline_type`.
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
leaves the GPU and system memory, so the service does not hold 30 GB of the
player's memory while they play.

### 3.3 Where the two models live while a job runs

Both models never sit on a 24 GB card at once: klein wants about 13 GB for
itself, and TRELLIS.2 wants the rest of the card for its activations. The
question is where each waits while the other runs.

| System memory given to WSL | Where the waiting model is kept | Cost of switching per job (estimate) |
|---|---|---|
| 40 GB or more | in system memory: klein with diffusers' model offload, TRELLIS.2 with its own `low_vram` | 1 to 3 s to move each model's parts across PCIe, slower than bare metal because WSL limits pinned memory |
| less | not kept: the model not in use is deleted and read again from disk | 8 to 15 s a model to read 15 to 16 GB from the virtual disk |

The estimate of 33 GB of system memory for both is the sum of the files
TRELLIS.2 loads (about 15 GB of flows and decoders, 1.2 GB of DINOv3, 0.44
GB of BiRefNet) and klein's 16 GB. WSL gives its VM half the host's memory
by default, so a 64 GB computer keeps both and a 32 GB one swaps from disk
unless `.wslconfig` raises `memory`. `keep_both_in_ram = "auto"` decides
from `MemAvailable` at load time. On a card of 32 GB or more both could stay
on the card, which saves the switch; the configuration allows it and does
not default to it.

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
diffusers bring, plus none of its own.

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
| Draft | `512` | 512 | about 250 cells long (two voxels a cell) | 16 GB expected (estimate) | 200,000 |
| Standard | `1024_cascade` | 1024 | about 500 cells | 16 GB measured on a 5060 Ti by trellis.cpp's author; 24 GB by the README | 400,000 |
| High | `1536_cascade` | 1536 | 750 cells and more | 24 GB or more (estimate) | 800,000 |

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

1. What it does and what it needs: an NVIDIA card with the memory in the
   table below (Ampere, the RTX 30 series, or later is the estimate, because
   the weights are bfloat16, which older cards do not run natively), Windows 10 or 11 with WSL2, about 60 GB
   free on the drive WSL lives on, a Hugging Face account for DINOv3, and an
   hour for the first build and download.
2. GPU memory table: quality, memory, and whether each figure was measured
   or estimated, from section 7's measurements. A note that the game itself
   takes graphics memory, and that the service refuses a job it cannot fit
   with a message saying how much is free.
3. WSL2: `wsl --install`, a current NVIDIA Windows driver and nothing else
   for the GPU (with NVIDIA's warning against Linux driver packages), systemd
   on in `/etc/wsl.conf`, and a `.wslconfig` with `memory=` raised on
   computers where both models should stay loaded (section 3.3).
4. Docker Engine and the NVIDIA Container Toolkit, by the vendors' own
   pages, with a check that `docker run --rm --gpus all` sees the card. A
   sentence that membership of the `docker` group is equivalent to root.
5. Build: clone Brickloft inside WSL and `docker build -t brickloft-trellis trellis`.
6. Download: the licences in plain words (section 6.3), accepting DINOv3's
   licence on its Hub page, a read token, then the one command that
   downloads, for example
   `docker run --rm -it -e HF_TOKEN -v brickloft-trellis:/data brickloft-trellis fetch --accept-licences`.
   It prints each model's licence first and stops without the flag, as the
   old generator's `fetch` did. The token is not stored.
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
restrictions has to be passed to players. What the guide says about each
model:

| Model | What the guide shows |
|---|---|
| FLUX.2 [klein] 4B | "Apache License 2.0", with the link; the card's out-of-scope uses as guidance, marked as guidance and not licence terms |
| TRELLIS.2-4B, TRELLIS-image-large, BiRefNet | "MIT", with links |
| DINOv3 | a summary of the DINOv3 License with its link: the prohibited uses listed in 1.2, and that accepting it on the Hub binds the player; "Built with DINOv3" |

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
that still apply are in section 1.7 here and go into `docs/trellis.md` where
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

Run on at least a 24 GB card and a 16 GB card, each quality, five prompts,
recording per stage the time and `torch.cuda.max_memory_allocated`, and the
whole job's time cold and warm. These numbers replace every "estimate" in
sections 1.3, 3.3, 3.4 and 5 and fill `needs_mib`. The test fails if a
quality's `needs_mib` is set below its measured peak plus 10%.

A fixed suite of 20 prompts (objects of the kinds players build: a lamp
post, a well, a statue of a lion, a sailing boat, a teapot, and so on) at
two seeds each, run through klein and through Z-Image-Turbo, records how many
pictures pass the cut-out check at the first attempt. The model switch in
1.5 is reconsidered if klein's pass rate is more than 15 points below
Z-Image-Turbo's.

Tilt: each of those 40 meshes is measured with the search of
`generate/src/level.rs` (ported to the test, not the service). Levelling is
added to the service only if more than 2 of the 40 lean by more than 5
degrees.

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

1. TRELLIS.2 needs 24 GB of graphics memory by its README, and 16 GB is
   expected to work for Draft and was shown to work at 1024 on one card. The
   8 GB card `docs/generate.md` was measured on cannot run it. Is a feature
   for players with 16 GB or more acceptable? If not, the one candidate
   found is trellis.cpp (MIT, a C++ port with Windows CUDA and Vulkan
   builds, quantised weights, and its own HTTP server with `/health` and
   `/generate`, [trellis.cpp](https://github.com/pwilkin/trellis.cpp)),
   which could take TRELLIS.2's place behind the same API and might fit
   smaller cards; nobody has published its memory use below 16 GB. It would
   also drop the need for WSL and Python for that half. This would revisit
   the "one Python service" preference, so it is asked rather than assumed.
2. Removing nvdiffrast takes a one-line patch to o-voxel and writes colours
   per vertex instead of a texture (1.2). Is a patch file in Brickloft
   acceptable for that? The alternative is installing nvdiffrast, unused,
   and stating in the guide that the stack includes an NVIDIA
   non-commercial component.
3. Build the image on each player's machine (recommended: nothing
   redistributed, about half an hour of compiling once), or publish a
   prebuilt image (minutes to install, but Brickloft then redistributes
   PyTorch, CUDA libraries and the compiled extensions under their licences,
   and needs somewhere to publish and a way to build it without paid CI)?
4. DINOv3 is gated, so every player needs a Hugging Face account and must
   accept Meta's licence. An ungated copy exists in timm's format
   (`timm/vit_large_patch16_dinov3.lvd1689m`, same licence), which the
   service would have to convert at download time. Is the account step
   acceptable, or is the conversion worth writing?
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
