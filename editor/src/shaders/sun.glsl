// The sun's light on a surface, with its shadow (render/sun.rs): three-d's
// directional light's, word for word (three-d 0.19,
// src/renderer/light/directional_light.rs), its `calculate_light` and
// `calculate_shadow` being three-d's shared lighting. `{i}` stands for the
// light's number among the lights of a draw, written in before it is
// compiled.

uniform sampler2D shadowMap{i};
uniform mat4 shadowMVP{i};

uniform vec3 color{i};
uniform vec3 direction{i};

vec3 calculate_lighting{i}(vec3 surface_color, vec3 position, vec3 normal, vec3 view_direction, float metallic, float roughness, float occlusion)
{
    return calculate_light(color{i}, -direction{i}, surface_color, view_direction, normal, metallic, roughness)
        * calculate_shadow(-direction{i}, normal, shadowMap{i}, shadowMVP{i}, position);
}
