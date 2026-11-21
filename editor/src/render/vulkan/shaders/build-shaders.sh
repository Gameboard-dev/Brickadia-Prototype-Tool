#!/bin/sh
# Compile the Vulkan renderer's shaders to SPIR-V. The .spv files are
# checked in beside their sources, so building the editor needs no Vulkan
# SDK; run this after changing a shader. glslc comes with the Vulkan SDK
# (https://vulkan.lunarg.com/sdk/home), and on Windows runs from Git Bash.
# common.glsl, frame.glsl and light.glsl are included by the others, not compiled alone.
set -e
cd "$(dirname "$0")"
for shader in box.mesh look.mesh look.vert brick.frag pick.frag plain.vert plain.frag pick_plain.frag panel.vert panel.frag; do
    glslc --target-env=vulkan1.3 -O "$shader" -o "$shader.spv"
done
