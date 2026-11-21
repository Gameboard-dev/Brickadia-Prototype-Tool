// What every brick shader of the Vulkan renderer shares (see
// editor/src/render/vulkan/mod.rs): the bricks as the card keeps them, the
// frame's camera and lights, and what each draw is given.

// One brick: its box's low corner and size on its set's lattice (before
// the set's grid turns it), its colour as 8-bit sRGB, and its six
// visible-face bits (docs/plan/rendering.md, "Visible-face bits").
struct Brick { vec3 at; uint colour; vec3 size; uint faces; };
layout(std430, set = 0, binding = 0) readonly buffer Bricks { Brick bricks[]; };

#include "frame.glsl"

// A look's faces and their corners, for look.mesh (see renderer.rs, `Looks`):
// where a face's corners begin in `corners`, how many, the side of the unit
// box it lies in (6 for none), and which way it looks.
struct Face { uint firstCorner; uint count; uint side; uint pad; vec4 normal; };
layout(std430, set = 1, binding = 1) readonly buffer Faces { Face faces[]; };
layout(std430, set = 1, binding = 2) readonly buffer Corners { vec4 corners[]; };

// A draw: its set's grid (the bricks' lattice to the world), the eye on
// that lattice (and in w how near it, in cells, a brick's hidden faces are
// drawn: editor/src/given.rs, NEAR), the bricks it takes from the buffer, for look.mesh where
// its look's faces are and how many bricks a workgroup takes, and for a
// click's pick which set it is (pick.frag).
layout(push_constant) uniform Push {
    mat4 model;
    vec4 eyeLocal;
    uint first;
    uint count;
    uint lookFace;
    uint faceCount;
    uint perGroup;
    uint id;
} pc;

// Whether the box is within eyeLocal.w of the eye, where every face of it
// is drawn, hidden or not, so that from inside a solid the bricks round
// the camera are seen (editor/src/given.rs, NEAR).
bool nearEye(vec3 at, vec3 size)
{
    vec3 gap = max(max(at - pc.eyeLocal.xyz, pc.eyeLocal.xyz - (at + size)), vec3(0.0));
    return dot(gap, gap) <= pc.eyeLocal.w * pc.eyeLocal.w;
}

// sRGB to linear light, as three-d converts a colour (Srgba::to_linear_srgb)
vec3 linear(vec3 c)
{
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

// Whether any part of the box can be in view: not wholly beyond one side
// of the clip volume, tested with its eight corners.
bool inView(vec3 at, vec3 size)
{
    mat4 toClip = frame.viewProjection * pc.model;
    bvec4 out_low = bvec4(true), out_high = bvec4(true);
    for (int k = 0; k < 8; k++) {
        vec3 p = at + size * vec3(k & 1, (k >> 1) & 1, (k >> 2) & 1);
        vec4 c = toClip * vec4(p, 1.0);
        out_low = bvec4(out_low.x && c.x < -c.w, out_low.y && c.y < -c.w, out_low.z && c.z < 0.0, out_low.w && c.w <= 0.0);
        out_high = bvec4(out_high.x && c.x > c.w, out_high.y && c.y > c.w, out_high.z && c.z > c.w, false);
    }
    return !any(out_low) && !any(out_high);
}
