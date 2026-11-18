// The bricks' surface: lit plastic with a dark line along every face edge.
// Appended to three-d's lighting, tone-mapping and colour-mapping sources
// (see material.rs), which supply calculate_lighting, tone_mapping and
// color_mapping.

uniform vec3 cameraPosition;
uniform float lineShade;
uniform float lineWidth;
uniform float roughness;

in vec3 pos;
// the brick's colour: one per brick, already linear
in vec4 col;
// x is 0 on the rim of the face and 1 at its middle (see mesh.rs); y and
// col.a carry a round brick's stud mark (see brick.vert and lib.rs)
in vec2 uvs;

layout (location = 0) out vec4 outColor;

// How far a point `edge` from a stud's middle (as the larger of its two
// distances) is past a square of half-width `w`: 0 inside, 1 outside, and
// between over the `blur` of one pixel, so that the square's edge is
// smooth and does not stair-step.
float outside(float edge, float w, float blur)
{
    return smoothstep(w - 0.5 * blur, w + 0.5 * blur, edge);
}

void main()
{
    // The face's own normal, from how the position changes across the pixel.
    // Every face is flat, so this is exact, and unlike a normal stored on the
    // vertices it stays right when a brick is stretched unevenly.
    vec3 normal = normalize(cross(dFdx(pos), dFdy(pos)));
    if (dot(normal, cameraPosition - pos) < 0.0) normal = -normal;

    // The game's stud mark on a round brick's end (the user asked for it,
    // 2026-11-18): drawn here, as a pattern and not a picture, once for
    // every stud across the end. Every other face has none and is lit as
    // it always was.
    // (The derivatives inside the branch below are sound: a mark is the
    // same all over a triangle, and the four pixels a derivative is taken
    // across are all of one triangle, so they all take the branch or none.)
    float mark = uvs.y < 9.5 ? 0.0 : (uvs.y < 19.5 ? 1.0 : 2.0);
    vec3 shading = normal;
    float shade = 1.0;
    if (mark > 0.0) {
        // where across the end, in studs, and where within this stud's square, from its middle (-0.5 to 0.5)
        vec2 at = vec2(uvs.y - 10.0 * mark, col.a * 2.0);
        vec2 d = fract(at) - 0.5;
        // How many studs a pixel spans. The mark fades out as a stud
        // shrinks from four pixels across to two, where its 40% square
        // would be under a pixel and would shimmer as the view moves; the
        // pixels of an end so far away average to its plain colour. Taken
        // from `at` and not `d`, which jumps where one stud meets the next.
        float blur = max(fwidth(at.x), fwidth(at.y));
        float strength = 1.0 - smoothstep(0.25, 0.5, blur);
        // The directions the end's two axes run in the world, from how the
        // position and the mark change across the pixel, so that a mark is
        // lit right however the brick is turned. (The tangent frame from
        // screen derivatives: Schueler, "Normal mapping without precomputed
        // tangents", ShaderX5, 2006.)
        vec3 dpx = dFdx(pos), dpy = dFdy(pos);
        vec2 dax = dFdx(at), day = dFdy(at);
        vec3 across = dpx * day.y - dpy * dax.y;
        vec3 along = dpy * dax.x - dpx * day.x;
        // (each scaled by the determinant's sign, which is negative where
        // the end is seen mirrored on screen, and zero where it is seen
        // edge-on: there a direction has no length, and is left at zero
        // and not normalised, which would make it NaN)
        float turned = sign(dax.x * day.y - dax.y * day.x);
        across *= turned;
        along *= turned;
        float acrossLength = length(across), alongLength = length(along);
        vec3 alongU = acrossLength > 0.0 ? across / acrossLength : vec3(0.0);
        vec3 alongV = alongLength > 0.0 ? along / alongLength : vec3(0.0);
        // The side of the square the pixel is towards, +u, -u, +v or -v,
        // blended across a pixel where two sides meet on a diagonal.
        float towardsU = smoothstep(-0.5 * blur, 0.5 * blur, abs(d.x) - abs(d.y));
        vec3 side = mix(alongV * sign(d.y), alongU * sign(d.x), towardsU);
        float edge = max(abs(d.x), abs(d.y));
        if (mark < 1.5) {
            // the top: a raised square, its flat top 40% of the stud
            // across, its four sides sloping down to the square's edge
            shading = normalize(normal + 0.7 * strength * outside(edge, 0.2, blur) * side);
        } else {
            // the underside: flat, with a dark square inlet 40% across in
            // the middle, edged by a thin bevel sloping in
            shade = mix(1.0, 0.22, strength * (1.0 - outside(edge, 0.2, blur)));
            shading = normalize(normal - 0.9 * strength * outside(edge, 0.2, blur) * (1.0 - outside(edge, 0.235, blur)) * side);
        }
    }

    vec3 lit = calculate_lighting(cameraPosition, col.rgb, pos, shading, 0.0, roughness, 1.0) * shade;
    // a little darker underneath, as under an open sky
    lit *= mix(0.72, 1.0, normal.z * 0.5 + 0.5);

    // a line where the pixel is within lineWidth pixels of the face's rim
    float width = fwidth(uvs.x);
    float face = smoothstep(width * (lineWidth - 0.5), width * (lineWidth + 0.5), uvs.x);
    lit *= mix(lineShade, 1.0, face);

    outColor = vec4(color_mapping(tone_mapping(lit)), 1.0);
}
