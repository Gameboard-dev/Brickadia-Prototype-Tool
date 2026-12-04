// One triangle over the whole frame (see glass_mix.frag), its corners
// (-1, -1), (3, -1) and (-1, 3) given as a vertex buffer: three-d binds
// its vertex array only with an attribute, and OpenGL's core profile
// draws nothing without one bound.

in vec2 corner;

void main()
{
    gl_Position = vec4(corner, 0.0, 1.0);
}
