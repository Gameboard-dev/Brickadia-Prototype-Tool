#version 460
#extension GL_GOOGLE_include_directive : require
#include "frame.glsl"
// A brick seen through (see seen.vert): summed into the two pictures of
// weighted blended order-independent transparency, as editor/src/shaders/
// glass.frag sums it under OpenGL (see that file, and editor/src/through.rs);
// or, built with PICK, for a click's pick, where it was hit and its form,
// one more (as pick.frag).

layout(location = 0) in vec3 worldPos;
layout(location = 1) flat in vec4 colour;
layout(location = 2) flat in uint form;

#ifdef PICK
layout(location = 0) out vec4 outColor;
#else
layout(location = 0) out vec4 sum;
layout(location = 1) out vec4 weight;
// (glass.frag's: how far in cells a face's weight is half a face's at the eye)
const float HALF = 32.0;
#endif

void main()
{
#ifdef PICK
    outColor = vec4(worldPos, float(form + 1u));
#else
    float d = distance(worldPos, frame.eye.xyz) / HALF;
    float w = colour.a / (1.0 + d * d * d);
    sum = vec4(colour.rgb * w, colour.a);
    weight = vec4(w, 0.0, 0.0, 0.0);
#endif
}
