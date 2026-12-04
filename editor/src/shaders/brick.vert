// A brick: one corner of the unit shape, put where the brick is and
// stretched to its size, on its form's lattice, then where the form stands
// (see bricks.rs).
//
// A brick is a box on the lattice, so where it is and how large are six
// numbers, given once a brick, and the corner's place is one multiply and
// one add. three-d's own instanced mesh takes a whole matrix for each
// instance (twelve numbers in three attributes) and multiplies by it, which
// is what a turned or sheared instance needs and a brick does not.
//
// The names of what goes out (pos, uvs, col, instance_id) are the ones
// three-d's fragment shaders read: the shadow pass reads pos, and a click
// on the view reads pos and instance_id, which here is the brick's form.
//
// Each attribute where bricks.rs puts it (`layout`), so that one vertex
// array a shape serves the programs of every pass.

uniform mat4 viewProjection;
// The table of forms: for form f, eight texels from texel (f % 128) * 8 of
// row f / 128: where the form stands and how its grid is turned (a
// matrix, its four columns), then the camera on the form's lattice (xyz)
// and how near it in cells a brick's hidden faces are drawn (w; see
// given.rs, NEAR). A texture, not uniforms: the other forms are drawn
// together, hundreds of them in one call (bricks.rs, Bricks::prepare).
uniform highp sampler2D forms;

// a corner of the shape, each coordinate from 0 to 1 across its box
layout(location = 0) in vec3 position;
// how near the rim of its face the corner is: 0 on it, 1 at the middle; or
// for a corner of a face drawn from its own corners alone, whose rim
// brick.frag works out from where across the face it is (in decal.y, z),
// -1 for a parallelogram and -2 for a triangle (see bricks.rs, `corners`)
layout(location = 1) in float rim;
// the stud mark of its face: which (0 none, 1 top, 2 underside) and where
// across the end, in studs; or for a studded brick (30 + k its top, 40 + k
// its underside, k the axis its top faces along, 50 a ramp's slope) where
// across the box the corner is along the axes after k (see mesh.rs,
// ShapeMesh::decal)
layout(location = 2) in vec3 decal;
// which side of the unit box the corner's face lies in, numbered as the
// visible-face bits are (0 the low end of x, 1 its high end, then y, then
// z), or 6 for a face in none (a slope, a curve)
layout(location = 3) in float side;
// the brick: its lowest corner, its size, and its colour (linear); and
// which of its box's six sides can be seen, a bit each (see faces.rs, and
// docs/plan/rendering.md, "Visible-face bits"), with bit 7 set for a brick
// drawn not at all (bricks.rs, GONE), in a buffer of their own so that new
// bits are given alone; and its form, its row in the table of forms
layout(location = 4) in vec3 brick_at;
layout(location = 5) in vec3 brick_size;
layout(location = 6) in vec3 brick_colour;
layout(location = 7) in uint brick_bits;
layout(location = 8) in uint brick_form;

out vec3 pos;
out vec2 uvs;
out vec4 col;
flat out int instance_id;

void main()
{
    int form = int(brick_form);
    ivec2 row = ivec2(form % 128 * 8, form / 128);
    mat4 modelMatrix = mat4(texelFetch(forms, row, 0), texelFetch(forms, row + ivec2(1, 0), 0), texelFetch(forms, row + ivec2(2, 0), 0), texelFetch(forms, row + ivec2(3, 0), 0));
    vec4 nearEye = texelFetch(forms, row + ivec2(4, 0), 0);
    vec4 world = modelMatrix * vec4(brick_at + position * brick_size, 1.0);
    gl_Position = viewProjection * world;
    // A face another brick covers: every corner of it put at one point
    // outside the view, so its triangles have no area and are thrown away
    // before a pixel is drawn. Each face has corners of its own (see
    // bricks.rs, `indexed`), so a corner of a hidden face is never one of
    // a face that shows. (Leaving a brick's hidden faces out of what is
    // drawn instead would need a mesh for each set of faces, 64 a shape.)
    // Within eye.w of the camera every face is drawn, so that from inside
    // a solid the bricks round the camera are seen (see given.rs, NEAR).
    int s = int(side + 0.5);
    vec3 gap = max(max(brick_at - nearEye.xyz, nearEye.xyz - (brick_at + brick_size)), vec3(0.0));
    bool near = dot(gap, gap) <= nearEye.w * nearEye.w;
    if ((brick_bits & 128u) != 0u || (s < 6 && !near && ((brick_bits >> uint(s)) & 1u) == 0u)) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    }
    pos = world.xyz / world.w;
    // (the mark carried as the other forms' meshes carry it, so that one
    // fragment shader reads both: which, times 10, plus how far along the
    // end's first axis in uvs.y, and how far along its second over
    // MARKED_ACROSS, 2, in col.a; see mesh.rs, ShapeMesh::packed. The
    // colour's own alpha is not wanted: these bricks are all solid, and
    // the material draws every pixel opaque.)
    uvs = vec2(rim, decal.x * 10.0 + decal.y);
    col = vec4(brick_colour.rgb, decal.z * 0.5);
    // A studded brick's face: its mark in the rim's tens, and where across
    // the face the corner is in studs, the box's share times the box's
    // size in studs along each axis of the face (see brick.frag). The
    // other forms' bricks carry the same, made from their matrices (see
    // lib.rs), since three-d's shader for them knows nothing of studs.
    if (decal.x > 25.0) {
        float mark = floor(decal.x * 0.1);
        int k = int(decal.x - 10.0 * mark + 0.5);
        vec3 studs = brick_size / 5.0;
        uvs = vec2(rim + 10.0 * mark, decal.y * studs[(k + 1) % 3]);
        col = vec4(brick_colour.rgb, decal.z * studs[(k + 2) % 3] / 255.0);
    }
    // A face drawn from its own corners (see bricks.rs, `corners`): its
    // rim below 0, and where across the face the corner is in place of a
    // stud mark, which brick.frag makes the rim of. A parallelogram's first
    // place goes out from -1 down to -2, a triangle's from -3 down to -4.
    if (rim < -0.5) {
        uvs = vec2((rim < -1.5 ? -3.0 : -1.0) - decal.y, decal.z);
        col = vec4(brick_colour.rgb, 0.0);
    }
    instance_id = form;
}
