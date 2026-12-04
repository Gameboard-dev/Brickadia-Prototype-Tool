// three-d's lighting for the editor's lights, written out (see brick.frag
// for how it comes from three-d's parts). Needs frame.glsl.

const float PI = 3.14159265359;
// BrickMaterial's roughness (editor/src/material.rs)
const float ROUGHNESS = 0.7;

// The sun's shadow map (see renderer.rs, `cast_shadows`): depth as the
// sun sees it, drawn the way up OpenGL draws it, so three-d's matrix and
// tests read it as they are.
layout(set = 1, binding = 3) uniform sampler2D shadowMap;

vec3 fresnel_schlick_roughness(vec3 F0, float cosTheta, float roughness)
{
    return F0 + (max(vec3(1.0 - roughness), F0) - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

// three-d's calculate_light for a material that is not metal, with
// lightingModel 0 (the bricks: the diffuse term only) or 2 (the floor's
// PhysicalMaterial: Blinn's highlight added)
vec3 directional(vec3 lightColour, vec3 L, vec3 surface, vec3 V, vec3 N, float roughness, bool blinn)
{
    float NdL = max(0.001, dot(N, L));
    vec3 H = normalize(L + V);
    float HdV = max(0.001, dot(H, V));
    vec3 F = fresnel_schlick_roughness(vec3(0.04), HdV, roughness);
    vec3 specular = vec3(0.0);
    if (blinn) {
        float NdH = max(0.001, dot(N, H));
        float k = 1.999 / (roughness * roughness);
        specular = min(1.0, 3.0 * 0.0398 * k) * pow(NdH, min(10000.0, k)) * F;
    }
    return ((1.0 - F) * surface / PI + specular) * lightColour * NdL;
}

// three-d's is_visible and calculate_shadow (light_shared.frag): four
// taps of the shadow map round the point, with a bias that grows as the
// light grazes the surface.
float is_visible(vec3 L, vec3 N, vec4 shadowCoord, vec2 offset)
{
    vec2 uv = (shadowCoord.xy + offset) / shadowCoord.w;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;
    }
    float castDistance = texture(shadowMap, uv).x;
    if (castDistance > 0.999) {
        return 1.0;
    }
    float bias = max(0.05 * (1.0 - dot(N, L)), 0.005);
    float trueDistance = (shadowCoord.z - bias) / shadowCoord.w;
    return castDistance > trueDistance ? 1.0 : 0.0;
}

float sun_shadow(vec3 L, vec3 N, vec3 at)
{
    if (frame.shadowOn.x < 0.5) {
        return 1.0;
    }
    vec4 shadowCoord = frame.shadowMatrix * vec4(at, 1.0);
    const vec2 poisson[4] = vec2[](vec2(-0.94201624, -0.39906216), vec2(0.94558609, -0.76890725), vec2(-0.094184101, -0.92938870), vec2(0.34495938, 0.29387760));
    float visibility = 0.0;
    for (int i = 0; i < 4; i++) {
        visibility += is_visible(L, N, shadowCoord, poisson[i] * 0.001);
    }
    return visibility * 0.25;
}

vec3 aces(vec3 color)
{
    color = color * (2.51 * color + 0.03) / (color * (2.43 * color + 0.59) + 0.14);
    return clamp(color, 0.0, 1.0);
}

vec3 to_srgb(vec3 color)
{
    vec3 lo = color * 12.92;
    vec3 hi = 1.055 * pow(color, vec3(1.0 / 2.4)) - 0.055;
    return mix(lo, hi, step(vec3(0.0031308), color));
}

// The light on a surface of `surface` colour (linear) facing `normal` at
// `at`: the ambient, the sun (in its shadow map's shade) and the fill.
vec3 lighting(vec3 surface, vec3 at, vec3 normal, float roughness, bool blinn)
{
    vec3 V = normalize(frame.eye.xyz - at);
    vec3 lit = frame.ambientColour.rgb * surface;
    vec3 sun = -frame.sunDirection.xyz;
    lit += directional(frame.sunColour.rgb, sun, surface, V, normal, roughness, blinn) * sun_shadow(sun, normal, at);
    lit += directional(frame.fillColour.rgb, -frame.fillDirection.xyz, surface, V, normal, roughness, blinn);
    return lit;
}
