// The bricks seen through laid over the rest (through.rs, `Layers`): the
// weighted mean of the colours summed into `sums` (layer 0: colour times
// weight, and in alpha how much of what is behind comes through; layer 1:
// the weights), over what is behind by how much does not come through.
//
// With `behindGiven` the solid bricks are read from `behind` (a window's,
// resolved from its samples) and the pixel is written whole; without,
// the target has them already, and the mean is blended over them by the
// alpha written.

uniform sampler2DArray sums;
uniform sampler2D behind;
uniform int behindGiven;

layout (location = 0) out vec4 outColor;

void main()
{
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 sum = texelFetch(sums, ivec3(at, 0), 0);
    float weights = texelFetch(sums, ivec3(at, 1), 0).r;
    float through = sum.a;
    // (a pixel no brick seen through covers keeps what is behind)
    vec3 mean = weights > 0.0 ? sum.rgb / weights : vec3(0.0);
    if (behindGiven == 1) {
        outColor = vec4(mean * (1.0 - through) + texelFetch(behind, at, 0).rgb * through, 1.0);
    } else {
        if (through >= 1.0) {
            discard;
        }
        outColor = vec4(mean, 1.0 - through);
    }
}
