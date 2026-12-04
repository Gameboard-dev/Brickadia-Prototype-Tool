#version 460
// The spike's surface: lit plastic with a dark line along every face's
// edge, as editor/src/shaders/brick.frag draws it, with plainer light (a
// sun, a fill and an ambient light, no shadows or stud marks). The card
// is limited by triangles, not pixels (step 0), so this is enough to time.

layout(location = 0) in vec3 worldPos;
// where on its face the pixel is, 0 to 1 each way
layout(location = 1) in vec2 faceUv;
layout(location = 2) flat in vec4 colour;

layout(push_constant) uniform Push { mat4 viewProjection; vec4 eye; uint first; uint count; } pc;

layout(location = 0) out vec4 outColor;

const float LINE_SHADE = 0.28;
const float LINE_WIDTH = 1.3;

void main()
{
    vec3 normal = normalize(cross(dFdx(worldPos), dFdy(worldPos)));
    if (dot(normal, pc.eye.xyz - worldPos) < 0.0) normal = -normal;
    // the editor's lights: the sun, the fill from the other side, the ambient
    vec3 sun = normalize(vec3(0.45, -0.6, 1.0)), fill = normalize(vec3(-0.7, 0.5, 0.35));
    vec3 light = 0.32 * vec3(1.0) + 2.6 * vec3(1.0, 0.94, 0.88) * max(dot(normal, sun), 0.0) / 3.14159 + 0.55 * vec3(0.6, 0.68, 1.0) * max(dot(normal, fill), 0.0) / 3.14159;
    vec3 lit = colour.rgb * light * mix(0.72, 1.0, normal.z * 0.5 + 0.5);
    // the edge line: 0 on the rim and 1 in the middle, as the editor's rim
    float rim = 2.0 * min(min(faceUv.x, 1.0 - faceUv.x), min(faceUv.y, 1.0 - faceUv.y));
    float width = fwidth(rim);
    lit *= mix(LINE_SHADE, 1.0, smoothstep(width * (LINE_WIDTH - 0.5), width * (LINE_WIDTH + 0.5), rim));
    outColor = vec4(pow(lit, vec3(1.0 / 2.2)), 1.0);
}
