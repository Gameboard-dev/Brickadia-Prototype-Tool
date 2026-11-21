#version 460
// One triangle over the whole frame (see glass_mix.frag): its corners at
// (-1, -1), (3, -1) and (-1, 3), from the vertex's number alone.

void main()
{
    vec2 p = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
