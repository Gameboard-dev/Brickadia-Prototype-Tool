#version 460
// A click's pick of a dot, a ring or an arrow (see pick.frag and plain.vert):
// where it was hit and its number, one more.

layout(push_constant) uniform Push { mat4 model; vec4 colour; uint id; uint lit; } pc;
layout(location = 0) in vec3 worldPos;
layout(location = 0) out vec4 outValue;

void main()
{
    outValue = vec4(worldPos, float(pc.id + 1u));
}
