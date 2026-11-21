// A brick seen through (see through.rs): one corner of its look's unit
// shape, put where the brick is by its matrix, given as three rows as
// three-d's own instanced mesh gives them (its grid may be turned).
//
// What goes out is what three-d's colour material and a click's pass
// read (pos, col, instance_id), as its mesh.vert writes them.

uniform mat4 viewProjection;
// where the form stands, and how its grid is turned
uniform mat4 modelMatrix;
// the number of the batch's first brick among the layer's, for a click
uniform int first;

in vec3 position;
in vec4 row1;
in vec4 row2;
in vec4 row3;
// the brick's colour, linear, and how solid it is drawn
in vec4 instance_color;

out vec3 pos;
out vec4 col;
flat out int instance_id;

void main()
{
    mat4 at = transpose(mat4(row1, row2, row3, vec4(0.0, 0.0, 0.0, 1.0)));
    vec4 world = modelMatrix * at * vec4(position, 1.0);
    gl_Position = viewProjection * world;
    pos = world.xyz / world.w;
    col = instance_color;
    instance_id = first + gl_InstanceID;
}
