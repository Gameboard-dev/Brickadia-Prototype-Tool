#version 460
#extension GL_GOOGLE_include_directive : require
#include "common.glsl"
// The bricks of every look drawn from the look's mesh, as the OpenGL
// renderer draws them (see editor/src/shaders/brick.vert): the look's shared mesh, instanced, put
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
// the stud mark of its face, as editor/src/shaders/brick.vert reads it
// (`mesh::ShapeMesh::decal`): for a round brick's end which (0 none, 1
// top, 2 underside) and where across it in studs; for a studded brick
// 30 + k its top, 40 + k its underside or 50 a ramp's slope (k the axis it
// looks along), and where across the box the corner is along the axes after k
layout(location = 3) in vec3 decal;


layout(location = 0) out vec3 worldPos;
layout(location = 1) out vec2 faceUv;
layout(location = 2) flat out vec4 colour;
// the mark brick.frag draws (MARKS), and where across the face in studs
layout(location = 3) flat out uint mark;
layout(location = 4) out vec2 markAt;


void main()
{
    // (gl_InstanceIndex counts from the draw's first instance, which is where the batch starts)
    Brick b = bricks[gl_InstanceIndex];
    vec4 world = pc.model * vec4(b.at + position * b.size, 1.0);
    worldPos = world.xyz;
    faceUv = uv;
    colour = vec4(linear(unpackUnorm4x8(b.colour).rgb), 1.0);
    if (decal.x > 25.0) {
        // a studded brick's face: its place across the box times the box's studs along each axis (a stud is 5 on the lattice)
        float kind = floor(decal.x * 0.1);
        int k = int(decal.x - 10.0 * kind + 0.5);
        vec3 studs = b.size / 5.0;
        mark = uint(kind) - 2u;
        markAt = vec2(decal.y * studs[(k + 1) % 3], decal.z * studs[(k + 2) % 3]);
    } else {
        mark = uint(decal.x + 0.5);
        markAt = decal.yz;
    }
    uint f = uint(face + 0.5);
    gl_Position = f < 6u && (b.faces & (1u << f)) == 0u && !nearEye(b.at, b.size) ? vec4(2.0, 2.0, 2.0, 1.0) : frame.viewProjection * world;
}
