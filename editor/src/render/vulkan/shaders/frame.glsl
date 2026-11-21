// The frame's camera and lights, the same for every draw of the Vulkan
// renderer (see editor/src/render/vulkan/renderer.rs, `FrameData`), in the
// descriptor set each frame in flight has of its own (set 1; set 0 is a
// block of bricks).
layout(std140, set = 1, binding = 0) uniform Frame {
    mat4 viewProjection;
    vec4 eye;
    // the lights as three-d's: each direction the light travels (xyz) and colour times intensity (rgb)
    vec4 sunDirection;
    vec4 sunColour;
    vec4 fillDirection;
    vec4 fillColour;
    vec4 ambientColour;
    // the sun's shadow map: three-d's shadowMVP (its bias matrix times
    // the light's camera, OpenGL's), and in x whether there is one
    mat4 shadowMatrix;
    vec4 shadowOn;
} frame;
