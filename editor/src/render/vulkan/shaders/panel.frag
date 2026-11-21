#version 460
// The egui panel's surface: egui_glow 0.34's fragment shader, with its
// dithering, which the OpenGL renderer has on (see panel.vert).
// https://github.com/emilk/egui/blob/0.34.0/crates/egui_glow/src/shader/fragment.glsl

layout(set = 0, binding = 0) uniform sampler2D u_sampler;

layout(location = 0) in vec4 v_rgba_in_gamma;
layout(location = 1) in vec2 v_tc;

layout(location = 0) out vec4 f_color;

// Jimenez 2014, "Next Generation Post-Processing in Call of Duty", as egui_glow has it
float interleaved_gradient_noise(vec2 n)
{
    float f = 0.06711056 * n.x + 0.00583715 * n.y;
    return fract(52.9829189 * fract(f));
}

vec3 dither_interleaved(vec3 rgb, float levels)
{
    float noise = interleaved_gradient_noise(gl_FragCoord.xy);
    noise = (noise - 0.5) * 0.95;
    return rgb + noise / (levels - 1.0);
}

void main()
{
    // (the colours multiplied in gamma space, the only way text looks right, says egui_glow)
    vec4 frag_color_gamma = v_rgba_in_gamma * texture(u_sampler, v_tc);
    frag_color_gamma.rgb = dither_interleaved(frag_color_gamma.rgb, 256.0);
    f_color = frag_color_gamma;
}
