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
// x is 0 on the rim of the face and 1 at its middle (see mesh.rs), plus
// ten times the mark of a studded brick's face (3 its top's studs, 4 its
// underside's inlets, 5 a ramp's dots); y and col.a carry where across the
// face a pixel is, in studs: for a studded brick, y and col.a times 255;
// for a round brick's end, which has no mark in x, y is its mark times
// ten plus the first place and col.a half the second (see brick.vert,
// mesh.rs `ShapeMesh::packed` and lib.rs)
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

    // A studded brick's mark, and how near the rim of its face the pixel
    // is (the mark rides in x's tens, which the rim, 0 to 1, never reaches).
    float studded = floor(uvs.x * 0.1);
    float rim = uvs.x - 10.0 * studded;

    // The game's stud mark on a round brick's end (the user asked for it,
    // 2026-11-18), and on a studded brick's top and underside, a stud's
    // mark for every stud across it (2026-11-20): drawn here, as a pattern
    // and not a picture, once for every stud across the face. Every other
    // face has none and is lit as it always was.
    // (The derivatives inside the branch below are sound: a mark is the
    // same all over a triangle, and the four pixels a derivative is taken
    // across are all of one triangle, so they all take the branch or none.)
    float mark = studded > 2.5 && studded < 4.5 ? studded - 2.0 : (studded > 0.5 || uvs.y < 9.5 ? 0.0 : (uvs.y < 19.5 ? 1.0 : 2.0));
    vec3 shading = normal;
    float shade = 1.0;
    if (studded > 4.5) {
        // A ramp's slope, dotted as the game's is: small round bumps,
        // two to a stud each way. The dots are laid out from where the
        // pixel is in the world, along the slope's width and down it, and
        // not from the brick's corner, which the slope's face does not
        // carry: a dot's place on a slope is not something an eye checks
        // against the brick's edge, as a stud's is.
        vec3 across = abs(normal.z) < 0.999 ? normalize(cross(normal, vec3(0.0, 0.0, 1.0))) : vec3(1.0, 0.0, 0.0);
        vec3 down = cross(normal, across);
        vec2 at = vec2(dot(pos, across), dot(pos, down)) / 2.5;
        vec2 d = fract(at) - 0.5;
        float blur = max(fwidth(at.x), fwidth(at.y));
        // (faded out as a dot nears a pixel, as the studs are)
        float strength = 1.0 - smoothstep(0.25, 0.5, blur);
        float r = length(d);
        float bump = 1.0 - smoothstep(0.22 - 0.5 * blur, 0.22 + 0.5 * blur, r);
        // a raised dome: tilted out from its middle, most at its edge
        shading = normalize(normal + 0.9 * strength * bump * (d.x * across + d.y * down) / 0.22);
    } else if (mark > 0.0) {
        // where across the end, in studs, and where within this stud's square, from its middle (-0.5 to 0.5)
        vec2 at = studded > 0.5 ? vec2(uvs.y, col.a * 255.0) : vec2(uvs.y - 10.0 * mark, col.a * 2.0);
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
    float width = fwidth(rim);
    float face = smoothstep(width * (lineWidth - 0.5), width * (lineWidth + 0.5), rim);
    lit *= mix(lineShade, 1.0, face);

    outColor = vec4(color_mapping(tone_mapping(lit)), 1.0);
}
