#version 460
// A brick seen through (see seen.vert): its colour, blended over what is
// behind it by its alpha; or, built with PICK, for a click's pick, where
// it was hit and its form, one more (as pick.frag).

layout(location = 0) in vec3 worldPos;
layout(location = 1) flat in vec4 colour;
layout(location = 2) flat in uint form;
layout(location = 0) out vec4 outColor;

void main()
{
#ifdef PICK
    outColor = vec4(worldPos, float(form + 1u));
#else
    outColor = colour;
#endif
}
