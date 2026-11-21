#version 460
#extension GL_GOOGLE_include_directive : require
#include "frame.glsl"
// The bricks seen through under Vulkan (water and ice, glass, the ghosts
// of forms taken away; see editor/src/render/vulkan/renderer.rs,
// `set_seen`): drawn as OpenGL draws them with three-d's instanced mesh
// and ColorMaterial, each brick its look's mesh put in place by a whole
// matrix (a seen brick may be turned any way), in its colour as given,
// unlit, with how solid it is as alpha.

// One brick seen through: its unit box's matrix (to the world, or to the
// edited form's grid for its own layers), its colour as 8-bit sRGB with
// alpha, and its form, for a click
struct Seen { mat4 at; uint colour; uint form; uint pad0; uint pad1; };
layout(std430, set = 1, binding = 4) readonly buffer Seens { Seen seens[]; };

// the edited form's grid for its own layers, else no turn
layout(push_constant) uniform Push { mat4 model; } pc;

// the look's mesh, as look.vert reads it (only the corner is wanted here)
layout(location = 0) in vec3 position;

layout(location = 0) out vec3 worldPos;
layout(location = 1) flat out vec4 colour;
layout(location = 2) flat out uint form;

void main()
{
    // (gl_InstanceIndex counts from the draw's first instance: the look's place in the frame's order, far to near)
    Seen s = seens[gl_InstanceIndex];
    vec4 world = pc.model * s.at * vec4(position, 1.0);
    worldPos = world.xyz;
    // (three-d takes the colour to linear light and ColorMaterial back to sRGB: the colour as it is)
    colour = unpackUnorm4x8(s.colour);
    form = s.form;
    gl_Position = frame.viewProjection * world;
}
