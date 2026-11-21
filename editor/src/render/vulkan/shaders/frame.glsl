// The frame's camera and lights, the same for every draw of the Vulkan
// renderer (see editor/src/render/vulkan/renderer.rs, `FrameData`).
// The frame's camera and lights, the same for every draw.
layout(std140, set = 0, binding = 3) uniform Frame {
    mat4 viewProjection;
    vec4 eye;
    // the lights as three-d's: each direction the light travels (xyz) and colour times intensity (rgb)
    vec4 sunDirection;
    vec4 sunColour;
    vec4 fillDirection;
    vec4 fillColour;
    vec4 ambientColour;
} frame;
