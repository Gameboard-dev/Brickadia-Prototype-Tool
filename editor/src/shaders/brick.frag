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
// underside's inlets, 5 a ramp's speckle); y and col.a carry where across the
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

// Three numbers from 0 to 1 for a grain square of the ramp's speckle,
// from its whole-number place: an integer hash (the PCG-style mix of
// Jarzynski and Olano, "Hash Functions for GPU Rendering", JCGT 2020), and
// not fract(sin()), which loses its bits for places thousands of cells
// out and draws the same speck in rows there.
vec3 speckHash(vec2 p)
{
    uvec3 v = uvec3(ivec3(int(p.x), int(p.y), 0x2f6b));
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3(v) * (1.0 / 4294967295.0);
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
    // (A corner mask's face drawn from its own corners carries in place of
    // its rim where across the face the pixel is, x below 0: from -1 to -2
    // across a parallelogram, from -3 to -4 across a triangle, where it and
    // y are the pixel's barycentric weights (see brick.vert, and bricks.rs,
    // `corners`). Its rim is worked out here as the triangles from the
    // face's middle that the other shapes are cut into have it, the
    // middle's weight in the one the pixel is in: 0 on each edge and 1 at
    // the middle, so its lines are the same.)
    bool triangle = uvs.x < -2.5;
    vec2 inFace = vec2((triangle ? -3.0 : -1.0) - uvs.x, uvs.y);
    float studded = uvs.x < -0.5 ? 0.0 : floor(uvs.x * 0.1);
    float rim = triangle ? 3.0 * min(min(inFace.x, inFace.y), 1.0 - inFace.x - inFace.y)
        : (uvs.x < -0.5 ? 1.0 - max(abs(2.0 * inFace.x - 1.0), abs(2.0 * inFace.y - 1.0)) : uvs.x - 10.0 * studded);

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
        // A ramp's slope: the game's fine speckle, a sand-blasted plastic
        // of tiny light and dark specks (the user, 2026-11-20: "tiny dots,
        // not circles, ... just a decal like fuzzy static"). A flat decal:
        // it changes the colour and not the normal, as a texture would, so
        // the slope is lit as one plane. The game's slope face has looping
        // UVs a stud across (its ramp generator), and its texture holds
        // the speckle; three grain squares a cell, fifteen a stud, fine
        // enough to read as grain from a player's height. Six were tried
        // first, and their specks were under a pixel even close up.
        const float SPECKS = 3.0;
        // Laid out from where the pixel is in the world, along the slope's
        // width and down it: stable as the camera moves, and seamless from
        // one ramp to the next, where a frame from the brick's corner would
        // shift at each brick's edge. (The face's corner is not carried on
        // the slope; nothing on it is checked against the brick's edge, as
        // a stud is.)
        vec3 across = abs(normal.z) < 0.999 ? normalize(cross(normal, vec3(0.0, 0.0, 1.0))) : vec3(1.0, 0.0, 0.0);
        vec3 down = cross(normal, across);
        vec2 at = vec2(dot(pos, across), dot(pos, down)) * SPECKS;
        vec2 grain = floor(at);
        vec3 h = speckHash(grain);
        // A speck in two grain squares of five, two fifths of a square across
        // at a place of its own inside it, so they are dots scattered and
        // not a grid; light or dark by a throw of its own, by up to an
        // eighth. Under them the squares' own faint mottle, a twentieth.
        vec2 d = fract(at) - (0.3 + 0.4 * h.xy);
        float blur = max(fwidth(at.x), fwidth(at.y));
        float dot_ = (1.0 - smoothstep(0.2 - 0.5 * blur, 0.2 + 0.5 * blur, length(d))) * step(h.z, 0.4);
        float light = speckHash(grain + vec2(17.0, 41.0)).x;
        float speck = dot_ * (light < 0.5 ? -0.16 : 0.13) + 0.05 * (h.z - 0.5);
        // Faded out as a grain square nears a pixel, so that far off the
        // specks average to the plain colour and do not shimmer into moire.
        shade = 1.0 + speck * (1.0 - smoothstep(0.3, 0.6, blur));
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
