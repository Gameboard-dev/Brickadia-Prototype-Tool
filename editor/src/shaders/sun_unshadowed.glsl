// The sun's light on a surface before its first shadows are cast
// (render/sun.rs): as sun.glsl without the shadow, three-d's directional
// light's word for word. `{i}` stands for the light's number among the
// lights of a draw.

uniform vec3 color{i};
uniform vec3 direction{i};

vec3 calculate_lighting{i}(vec3 surface_color, vec3 position, vec3 normal, vec3 view_direction, float metallic, float roughness, float occlusion)
{
    return calculate_light(color{i}, -direction{i}, surface_color, view_direction, normal, metallic, roughness);
}
