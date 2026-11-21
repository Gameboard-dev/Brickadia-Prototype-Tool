// A face of a brick seen through, summed into the two pictures of
// through.rs's `Layers` (weighted blended order-independent transparency,
// McGuire and Bavoil 2013, https://jcgt.org/published/0002/02/09/): its
// colour times its alpha times a weight, its alpha (which the blend takes
// to what it lets through and multiplies in), and the weight times the
// alpha alone. See through.rs, `Glass`, for the blend.

// where the camera is, in the world
uniform vec3 eye;

in vec3 pos;
in vec4 col;

layout (location = 0) out vec4 sum;
layout (location = 1) out vec4 weight;

// How far, in cells, a face is when its weight is half a face's at the
// eye. The weight only shares the colour out among the faces of one
// pixel: a nearer face counts for a little more, as it would drawn in
// order over the rest, but panes a cell or a few apart share it nearly
// evenly, so that none is lost behind another (the user's wish). It runs
// from 1 down, so that the sums of half floats (largest 65504) hold tens of
// thousands of faces a pixel, and falls as the cube of the distance, as
// the paper's weights do, slowly enough that a face 300 cells off
// (about 1e-3) still has some 10 bits of the half float's precision.
const float HALF = 32.0;

void main()
{
    float d = distance(pos, eye) / HALF;
    float w = col.a / (1.0 + d * d * d);
    sum = vec4(col.rgb * w, col.a);
    weight = vec4(w, 0.0, 0.0, 0.0);
}
