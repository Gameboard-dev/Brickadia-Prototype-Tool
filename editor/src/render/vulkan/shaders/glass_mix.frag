#version 460
// The bricks seen through laid over the rest, as editor/src/shaders/
// glass_mix.frag does under OpenGL: the weighted mean of the colours
// summed (picture 0: colour times weight, and in alpha how much of what is
// behind comes through; picture 1: the weights), blended over what is
// behind by how much does not come through.

layout(set = 0, binding = 0, rgba16f) uniform readonly image2D sums;
layout(set = 0, binding = 1, rgba16f) uniform readonly image2D weights;

layout(location = 0) out vec4 outColor;

void main()
{
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 sum = imageLoad(sums, at);
    float weight = imageLoad(weights, at).r;
    float through = sum.a;
    // (a pixel no brick seen through covers keeps what is behind: alpha 0. Not
    // `discard`, which glslc makes a demote to a helper invocation, a feature
    // the device is not asked for)
    outColor = vec4(weight > 0.0 ? sum.rgb / weight : vec3(0.0), 1.0 - through);
}
