#version 460
#extension GL_GOOGLE_include_directive : require
#include "common.glsl"
// A click's pick of a brick (see editor/src/render/vulkan/renderer.rs,
// `pick`): drawn into a target one pixel large, the nearest brick under
// the pixel leaves where it was hit and which set it is of (one more, so
// that 0 is nothing).

layout(location = 0) in vec3 worldPos;
layout(location = 1) in vec2 faceUv;
layout(location = 2) flat in vec4 colour;
layout(location = 0) out vec4 outValue;

void main()
{
    outValue = vec4(worldPos, float(pc.id + 1u));
}
