#version 460
// The egui panel under Vulkan (see editor/src/render/vulkan/panel.rs):
// egui_glow 0.34's vertex shader, so that the panel looks the same under
// both renderers. A corner is in points from the top left, its colour
// 8-bit sRGB with alpha premultiplied, which is blended as it is, in
// gamma space, as egui_glow does.
// https://github.com/emilk/egui/blob/0.34.0/crates/egui_glow/src/shader/vertex.glsl

layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_tc;
// 0 to 1: the vertex buffer's bytes read as unsigned normalised
layout(location = 2) in vec4 a_srgba;

layout(push_constant) uniform Push { vec2 screenSize; } pc;

layout(location = 0) out vec4 v_rgba_in_gamma;
layout(location = 1) out vec2 v_tc;

void main()
{
    // (y down, as Vulkan's clip space has it, where egui_glow turns it for OpenGL's)
    gl_Position = vec4(2.0 * a_pos.x / pc.screenSize.x - 1.0, 2.0 * a_pos.y / pc.screenSize.y - 1.0, 0.0, 1.0);
    v_rgba_in_gamma = a_srgba;
    v_tc = a_tc;
}
