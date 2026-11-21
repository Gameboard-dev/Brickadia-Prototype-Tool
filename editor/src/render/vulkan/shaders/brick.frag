#version 460
#extension GL_GOOGLE_include_directive : require
#include "common.glsl"
// The bricks' surface under Vulkan: editor/src/shaders/brick.frag with
// three-d's lighting written out, so that a brick is the colour here that
// it is under OpenGL. three-d builds the OpenGL shader from parts
// (three-d 0.19's `lights_shader_source`, `light_shared.frag`, the
// directional and ambient lights' `shader_source`, `ToneMapping` and
// `ColorMapping`); for the editor's lights and material they come to:
//
// - each directional light: `calculate_light` with three-d's lighting
//   model left at 0 (`BrickMaterial` sets none), which is the diffuse
//   term alone, (1 - F) albedo / pi, F Schlick's Fresnel with roughness
//   at the half vector, times the light's colour and the cosine;
// - the ambient light with no environment: its colour times the albedo;
// - ACES tone mapping (three-d's default) and linear to sRGB.
//
// Not yet here (see brickloft-notes/vulkan28/handoff.md): the sun's
// shadow map, and the stud marks and decals of brick.frag.
// https://github.com/asny/three-d/blob/0.19.0/src/renderer/light/shaders/light_shared.frag

layout(location = 0) in vec3 worldPos;
// where on its face the pixel is, 0 to 1 each way
layout(location = 1) in vec2 faceUv;
layout(location = 2) flat in vec4 colour;

layout(location = 0) out vec4 outColor;

#include "light.glsl"

// BrickMaterial's (editor/src/material.rs)
const float LINE_SHADE = 0.28;
const float LINE_WIDTH = 1.3;

void main()
{
    vec3 normal = normalize(cross(dFdx(worldPos), dFdy(worldPos)));
    if (dot(normal, frame.eye.xyz - worldPos) < 0.0) normal = -normal;
    vec3 lit = lighting(colour.rgb, worldPos, normal);
    // the faces looking down a little darker, as brick.frag has them
    lit *= mix(0.72, 1.0, normal.z * 0.5 + 0.5);
    // the edge line: 0 on the rim and 1 in the middle, as brick.frag's rim
    float rim = 2.0 * min(min(faceUv.x, 1.0 - faceUv.x), min(faceUv.y, 1.0 - faceUv.y));
    float width = fwidth(rim);
    lit *= mix(LINE_SHADE, 1.0, smoothstep(width * (LINE_WIDTH - 0.5), width * (LINE_WIDTH + 0.5), rim));
    outColor = vec4(to_srgb(aces(lit)), 1.0);
}
