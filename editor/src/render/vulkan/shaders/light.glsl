// three-d's lighting for the editor's lights, written out (see brick.frag
// for how it comes from three-d's parts). Needs frame.glsl.

const float PI = 3.14159265359;
// BrickMaterial's roughness (editor/src/material.rs)
const float ROUGHNESS = 0.7;

vec3 fresnel_schlick_roughness(vec3 F0, float cosTheta, float roughness)
{
    return F0 + (max(vec3(1.0 - roughness), F0) - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

// three-d's calculate_light with lightingModel 0: the diffuse term only
vec3 directional(vec3 lightColour, vec3 L, vec3 surface, vec3 V, vec3 N)
{
    float NdL = max(0.001, dot(N, L));
    vec3 H = normalize(L + V);
    float HdV = max(0.001, dot(H, V));
    vec3 F = fresnel_schlick_roughness(vec3(0.04), HdV, ROUGHNESS);
    return (1.0 - F) * surface / PI * lightColour * NdL;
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

// The light on a surface of `surface` colour (linear) facing `normal` at `at`: the ambient, the sun and the fill.
vec3 lighting(vec3 surface, vec3 at, vec3 normal)
{
    vec3 V = normalize(frame.eye.xyz - at);
    vec3 lit = frame.ambientColour.rgb * surface;
    lit += directional(frame.sunColour.rgb, -frame.sunDirection.xyz, surface, V, normal);
    lit += directional(frame.fillColour.rgb, -frame.fillDirection.xyz, surface, V, normal);
    return lit;
}
