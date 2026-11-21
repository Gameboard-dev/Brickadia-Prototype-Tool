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
//   at the half vector, times the light's colour and the cosine; the
//   sun's in the shade of its shadow map (light.glsl);
// - the ambient light with no environment: its colour times the albedo;
// - ACES tone mapping (three-d's default) and linear to sRGB.
// https://github.com/asny/three-d/blob/0.19.0/src/renderer/light/shaders/light_shared.frag
//
// Built twice (build-shaders.sh): as it is, for the mesh shaders, whose
// looks (the whole box and the other corner masks) carry no marks; and
// with MARKS, for look.vert, which draws the looks that may (the studded
// bricks' tops and undersides, a ramp's speckled slope, a round brick's
// ends), so that the mesh shaders' bricks pay nothing for the marks.

layout(location = 0) in vec3 worldPos;
// where on its face the pixel is, 0 to 1 each way
layout(location = 1) in vec2 faceUv;
layout(location = 2) flat in vec4 colour;
#ifdef MARKS
// the face's mark (0 none, 1 a stud's top, 2 an underside's inlet, 3 a
// ramp's speckle), and where across the face the pixel is, in studs
// (see look.vert)
layout(location = 3) flat in uint mark;
layout(location = 4) in vec2 markAt;
#endif

layout(location = 0) out vec4 outColor;

#include "light.glsl"

// BrickMaterial's (editor/src/material.rs)
const float LINE_SHADE = 0.28;
const float LINE_WIDTH = 1.3;

#ifdef MARKS
// The marks are editor/src/shaders/brick.frag's, as they are there; see
// it for why each is as it is.
float outside(float edge, float w, float blur)
{
    return smoothstep(w - 0.5 * blur, w + 0.5 * blur, edge);
}

vec3 speckHash(vec2 p)
{
    uvec3 v = uvec3(ivec3(int(p.x), int(p.y), 0x2f6b));
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3(v) * (1.0 / 4294967295.0);
}
#endif

void main()
{
    vec3 normal = normalize(cross(dFdx(worldPos), dFdy(worldPos)));
    if (dot(normal, frame.eye.xyz - worldPos) < 0.0) normal = -normal;
    vec3 shading = normal;
    float shade = 1.0;
#ifdef MARKS
    if (mark == 3u) {
        // a ramp's slope: fine specks laid out from where the pixel is in the world
        const float SPECKS = 3.0;
        vec3 across = abs(normal.z) < 0.999 ? normalize(cross(normal, vec3(0.0, 0.0, 1.0))) : vec3(1.0, 0.0, 0.0);
        vec3 down = cross(normal, across);
        vec2 at = vec2(dot(worldPos, across), dot(worldPos, down)) * SPECKS;
        vec2 grain = floor(at);
        vec3 h = speckHash(grain);
        vec2 d = fract(at) - (0.3 + 0.4 * h.xy);
        float blur = max(fwidth(at.x), fwidth(at.y));
        float dot_ = (1.0 - smoothstep(0.2 - 0.5 * blur, 0.2 + 0.5 * blur, length(d))) * step(h.z, 0.4);
        float light = speckHash(grain + vec2(17.0, 41.0)).x;
        float speck = dot_ * (light < 0.5 ? -0.16 : 0.13) + 0.05 * (h.z - 0.5);
        shade = 1.0 + speck * (1.0 - smoothstep(0.3, 0.6, blur));
    } else if (mark > 0u) {
        // a stud's mark for every stud across the face
        vec2 at = markAt;
        vec2 d = fract(at) - 0.5;
        float blur = max(fwidth(at.x), fwidth(at.y));
        float strength = 1.0 - smoothstep(0.25, 0.5, blur);
        vec3 dpx = dFdx(worldPos), dpy = dFdy(worldPos);
        vec2 dax = dFdx(at), day = dFdy(at);
        vec3 across = dpx * day.y - dpy * dax.y;
        vec3 along = dpy * dax.x - dpx * day.x;
        float turned = sign(dax.x * day.y - dax.y * day.x);
        across *= turned;
        along *= turned;
        float acrossLength = length(across), alongLength = length(along);
        vec3 alongU = acrossLength > 0.0 ? across / acrossLength : vec3(0.0);
        vec3 alongV = alongLength > 0.0 ? along / alongLength : vec3(0.0);
        float towardsU = smoothstep(-0.5 * blur, 0.5 * blur, abs(d.x) - abs(d.y));
        vec3 side = mix(alongV * sign(d.y), alongU * sign(d.x), towardsU);
        float edge = max(abs(d.x), abs(d.y));
        if (mark == 1u) {
            shading = normalize(normal + 0.7 * strength * outside(edge, 0.2, blur) * side);
        } else {
            shade = mix(1.0, 0.22, strength * (1.0 - outside(edge, 0.2, blur)));
            shading = normalize(normal - 0.9 * strength * outside(edge, 0.2, blur) * (1.0 - outside(edge, 0.235, blur)) * side);
        }
    }
#endif
    vec3 lit = lighting(colour.rgb, worldPos, shading, ROUGHNESS, false) * shade;
    // the faces looking down a little darker, as brick.frag has them
    lit *= mix(0.72, 1.0, normal.z * 0.5 + 0.5);
    // the edge line: 0 on the rim and 1 in the middle, as brick.frag's rim
    float rim = 2.0 * min(min(faceUv.x, 1.0 - faceUv.x), min(faceUv.y, 1.0 - faceUv.y));
    float width = fwidth(rim);
    lit *= mix(LINE_SHADE, 1.0, smoothstep(width * (LINE_WIDTH - 0.5), width * (LINE_WIDTH + 0.5), rim));
    outColor = vec4(to_srgb(aces(lit)), 1.0);
}
