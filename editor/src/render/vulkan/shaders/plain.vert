#version 460
#extension GL_GOOGLE_include_directive : require
#include "frame.glsl"
// The shapes drawn beside the bricks under Vulkan (see
// editor/src/render/vulkan/renderer.rs, `Shapes`): the floor, the dots,
// the rings and the arrows, each a mesh put in place by its matrix.

// A draw: the shape's matrix, its colour (8-bit sRGB as 0 to 1), its number for a click's pick, and whether it is lit
layout(push_constant) uniform Push { mat4 model; vec4 colour; uint id; uint lit; } pc;

layout(location = 0) in vec3 position;
layout(location = 0) out vec3 worldPos;

void main()
{
    vec4 world = pc.model * vec4(position, 1.0);
    worldPos = world.xyz;
    gl_Position = frame.viewProjection * world;
}
