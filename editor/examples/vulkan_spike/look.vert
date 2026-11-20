#version 460
// The spike's bricks of every look, as the editor draws them today (see
// editor/src/shaders/brick.vert): the look's shared mesh, instanced, put
// where each brick is and stretched to its size. Each corner also says
// which side of the unit box its triangle lies in (0 to 5, in the order of
// the visible-face bits; 6 for none), and a triangle on a side whose bit is
// clear is sent outside the view, where it is dropped before it is drawn.
// This is the way branch A collapses hidden faces.

layout(location = 0) in vec3 position;
// where on its face the corner is (for a look's mesh cut from each face's
// middle, the rim as u / 2 with v at 1 / 2, which the fragment shader reads
// back as the same rim: 2 min(u, 1 - u, v, 1 - v) = rim)
layout(location = 1) in vec2 uv;
layout(location = 2) in float face;

struct Brick { vec3 at; uint colour; vec3 size; uint faces; };
layout(std430, set = 0, binding = 0) readonly buffer Bricks { Brick bricks[]; };
layout(push_constant) uniform Push { mat4 viewProjection; vec4 eye; uint first; uint count; } pc;

layout(location = 0) out vec3 worldPos;
layout(location = 1) out vec2 faceUv;
layout(location = 2) flat out vec4 colour;

vec3 linear(vec3 c)
{
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

void main()
{
    // (gl_InstanceIndex counts from the draw's first instance, which is where the batch starts)
    Brick b = bricks[gl_InstanceIndex];
    vec3 p = b.at + position * b.size;
    worldPos = p;
    faceUv = uv;
    colour = vec4(linear(unpackUnorm4x8(b.colour).rgb), 1.0);
    uint f = uint(face + 0.5);
    gl_Position = f < 6u && (b.faces & (1u << f)) == 0u ? vec4(2.0, 2.0, 2.0, 1.0) : pc.viewProjection * vec4(p, 1.0);
}
