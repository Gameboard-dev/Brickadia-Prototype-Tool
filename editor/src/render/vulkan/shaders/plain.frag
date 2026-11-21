#version 460
#extension GL_GOOGLE_include_directive : require
#include "frame.glsl"
#include "light.glsl"
// The shapes' surface (see plain.vert): the dots, rings and arrows in
// their colour as it is, as three-d's ColorMaterial draws them, and the
// floor lit as three-d's PhysicalMaterial lights it under OpenGL: its
// roughness 0.95, with Blinn's highlight (CpuMaterial's lighting model),
// and in the sun's shadow (light.glsl).

// A draw: the shape's matrix, its colour (8-bit sRGB as 0 to 1), its number for a click's pick, and whether it is lit
layout(push_constant) uniform Push { mat4 model; vec4 colour; uint id; uint lit; } pc;

layout(location = 0) in vec3 worldPos;
layout(location = 0) out vec4 outColor;

void main()
{
    if (pc.lit == 0u) {
        outColor = vec4(pc.colour.rgb, 1.0);
        return;
    }
    vec3 normal = normalize(cross(dFdx(worldPos), dFdy(worldPos)));
    if (dot(normal, frame.eye.xyz - worldPos) < 0.0) normal = -normal;
    vec3 surface = mix(pc.colour.rgb / 12.92, pow((pc.colour.rgb + 0.055) / 1.055, vec3(2.4)), step(0.04045, pc.colour.rgb));
    outColor = vec4(to_srgb(aces(lighting(surface, worldPos, normal, 0.95, true))), 1.0);
}
