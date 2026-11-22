//! The solid bricks as the OpenGL renderer gives them to the graphics
//! card: for each brick its corner, its size, its colour and its form, and
//! nothing worked out for it here.
//!
//! The view drew every brick through three-d's `InstancedMesh`, one mesh
//! for each brick shape. That mesh is made for instances placed any way at
//! all: each has a whole matrix, and when the instances are set it copies
//! them, turns each instance's box by its matrix to find the box round them
//! all, splits every matrix into three attributes and converts every
//! colour with a power function. Measured on a lawn of 28,000 bricks that
//! was 11 to 17 ms each time the lawn changed, which was every touch of the
//! brush; and each mesh is drawn as an object of its own, which sets every
//! light's uniforms again, about 45 microseconds a mesh a frame (144 meshes
//! took 6.4 to 7.8 ms a frame to draw where 13 took 1.2).
//!
//! A brick is a box on the lattice: a corner, a size and a colour, ten
//! numbers, which the vertex shader (shaders/brick.vert) makes a place of
//! with one multiply and one add, then moves to where its form stands.
//! Measured on the same lawn: 1.0 to 1.5 ms to give the card every brick
//! again, after 0.8 to find that they had changed, and a frame is drawn in
//! 0.9 ms of the processor's time (see docs/performance.md).
//!
//! One [`Bricks`] holds the form being edited, another every other form
//! (`render::gl`). In each, every brick of a shape is in one buffer,
//! whatever its tile and its form, each tile a range of it, and each brick
//! carries its form's number, by which brick.vert reads where the form
//! stands from a table of forms (a texture: [`Bricks::prepare`]). A set a
//! form, each tile of it drawn a call a shape through three-d, made a
//! planted landscape 2,000 by 400 (740 plants, 4.7 million bricks) 7,165
//! calls a frame still and 9,850 flying, at 165 to 320 ms a frame, its
//! plants still not all given the card 18 s after they were built
//! (docs/performance.md, "OpenGL's draw calls"). Two things made a call
//! dear: three-d sets every attribute of the program again for each call,
//! switching the program off and on round each, and each set is an object
//! of its own, its program and lights set up again. Here each shape has a
//! vertex array made once, the attributes at fixed places in every pass's
//! program, and a draw is the shape's tiles in the view joined into runs of
//! its buffer, a call a run: 174 calls still and 268 flying on that
//! landscape, 19 to 20 ms a frame, every plant on the card as it is built.
//!
//! Each shape is drawn by index, each corner once, and each brick carries
//! which of its faces can be seen (see `faces`): the vertex shader leaves
//! out the faces another brick covers, and a brick with none to show is
//! not given to the card. Step 0 found the card limited by the triangles
//! it is given (docs/performance.md, "Step 0"), and most of a lawn's or a
//! tree's faces are where one brick of it meets the next.
//!
//! The bits are in a buffer of their own, a byte a brick, apart from the
//! corner, size and colour. A tile changed is given at once with every
//! face and then again when its bits come, and its neighbours twice with
//! it (see `given`): that second giving, of the same bricks, refilled all
//! three of the other buffers, 15 ms of the 58 from a touch's last build
//! to the screen on the lawn 300 by 240 (docs/performance.md, "Touch to
//! screen, quiet"). Given the same bricks, only the bits are given; a
//! brick given whose bits are now none stays, drawn not at all ([`GONE`]),
//! until the tile is given again in whole when nothing waits ([`Bricks::tidy`]).

use crate::tiles::{Drawn, Key};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use three_d::*;

/// The vertex shader, in its own file so that it is edited, highlighted
/// and checked as GLSL (as the fragment shader is: see `material`).
const VERTEX: &str = include_str!("shaders/brick.vert");

/// The side of a corner whose face lies in no side of its box (a slope, a
/// curve, a part's face inside its piece): never left out.
const NO_SIDE: f32 = 6.0;

/// A shape's mesh with each corner once: its corners' places, rims, stud
/// marks and sides, and its triangles as three corners each.
///
/// `mesh::look_mesh` gives three corners for every triangle, and each face
/// is a fan of triangles from its middle, so a cube's six faces are 24
/// triangles and 72 corners, of which 30 differ: drawn by index, the vertex
/// shader runs for a corner once, and not once for each triangle it is in.
/// A corner is the same corner only with the same normal as well, so each
/// face keeps corners of its own: they say how near the rim of their own
/// face they are, and which side the face is in, by which a face hidden by
/// its neighbour is left out (see `shaders/brick.vert`). Indices of 32
/// bits, not 16: a round brick at its finest is a few hundred corners, and
/// the index is a small part of what the card reads for a corner.
fn indexed(mesh: &crate::mesh::ShapeMesh) -> (Vec<Vec3>, Vec<f32>, Vec<Vec3>, Vec<f32>, Vec<u32>) {
    let (mut positions, mut rim, mut decal, mut side, mut triangles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::with_capacity(mesh.positions.len()));
    let mut seen: std::collections::HashMap<[u32; 10], u32> = std::collections::HashMap::new();
    for n in 0..mesh.positions.len() {
        let (p, normal, d) = (mesh.positions[n], mesh.normals[n], mesh.decal[n]);
        let key = [p[0], p[1], p[2], normal[0], normal[1], normal[2], mesh.rim[n], d[0], d[1], d[2]].map(f32::to_bits);
        let corner = *seen.entry(key).or_insert_with(|| {
            positions.push(vec3(p[0], p[1], p[2]));
            rim.push(mesh.rim[n]);
            decal.push(vec3(d[0], d[1], d[2]));
            side.push(side_of(p, normal));
            (positions.len() - 1) as u32
        });
        triangles.push(corner);
    }
    (positions, rim, decal, side, triangles)
}

/// A corner mask's mesh as [`indexed`] gives it, but with each face drawn
/// from its own corners alone, and not cut into triangles from its middle:
/// a square face two triangles of four corners where it was four of five,
/// a three-cornered face one triangle of three where it was three of four.
/// The vertex shader's work goes by the corners it is given, not by the
/// triangles they make (the Vulkan branch's spike, docs/plan/rendering.md,
/// "What the spike found": an indexed cube of 24 corners took the large
/// lawn's card time from 13.2 to 9.3 ms). So a cube is 24 corners where it
/// was 30, and a ramp or a wedge 18 where it was 23. The spike found 41% of
/// the large lawn's bricks and 61% of the oak's corner masks other than
/// the cube.
///
/// A face's rim, 0 on its edges and 1 at its middle, is no longer a
/// corner's to carry: each corner carries where across its face it is (in
/// its stud mark's second and third numbers) and a rim below 0 that says
/// how, and brick.frag works the rim out as the triangles from the middle
/// had it. Every face of a corner mask has its corners at corners of the
/// unit box, and a plane holds at most four of those, which make a
/// rectangle; so a face is a triangle or a parallelogram, and either is
/// the same shape on every brick, however it is stretched:
///
/// - a parallelogram (rim -1): its corners at 0,0, 1,0, 1,1 and 0,1 across
///   it, and its rim 1 - the larger of |2u - 1| and |2v - 1|, which is the
///   weight of the middle in the triangle from the middle the pixel is in;
/// - a triangle (rim -2): its corners at 1,0, 0,1 and 0,0, which are its
///   barycentric weights u, v and 1 - u - v, and its rim 3 times the least
///   of them, which is the weight of its middle in the same way.
///
/// None where the mesh is not of such faces, or carries a mark: that shape
/// is drawn as [`indexed`] gives it.
fn corners(mesh: &crate::mesh::ShapeMesh) -> Option<(Vec<Vec3>, Vec<f32>, Vec<Vec3>, Vec<f32>, Vec<u32>)> {
    let (mut positions, mut rim, mut decal, mut side, mut triangles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    if mesh.decal.iter().any(|d| *d != [0.0; 3]) || mesh.positions.len() % 3 != 0 {
        return None;
    }
    let mut t = 0;
    while t < mesh.positions.len() {
        // (a face's triangles come together, each its middle, then two of its corners in turn round it: see `mesh::shape_mesh`)
        let (middle, normal) = (mesh.positions[t], mesh.normals[t]);
        let mut ring: Vec<[f32; 3]> = Vec::new();
        while t < mesh.positions.len() && mesh.positions[t] == middle && mesh.normals[t] == normal && mesh.rim[t] == 1.0 {
            ring.push(mesh.positions[t + 1]);
            t += 3;
        }
        let across: &[[f32; 2]] = match ring.len() {
            3 => &[[1.0, 0.0], [0.0, 1.0], [0.0, 0.0]],
            4 if (0..3).all(|k| (ring[0][k] + ring[2][k] - ring[1][k] - ring[3][k]).abs() < 1e-5) => &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            _ => return None,
        };
        let first = positions.len() as u32;
        for (p, [u, v]) in ring.iter().zip(across) {
            positions.push(vec3(p[0], p[1], p[2]));
            rim.push(if ring.len() == 3 { -2.0 } else { -1.0 });
            decal.push(vec3(0.0, *u, *v));
            side.push(side_of(*p, normal));
        }
        // (round the face as the triangles from its middle went, which the back faces culled go by)
        for k in 1..ring.len() as u32 - 1 {
            triangles.extend([first, first + k, first + k + 1]);
        }
    }
    Some((positions, rim, decal, side, triangles))
}

/// A look's corners and its triangles, three corners each, as the bricks
/// seen through are drawn (see `through`): from its faces' corners where
/// [`corners`] can, each corner once, and nothing of rims or marks, which
/// the bricks seen through do not draw; with the side of its box each
/// corner's face lies in, so that the faces glass of one colour hides
/// (`faces::seen_bits`) can be left out.
pub fn outline(look: u16) -> (Vec<Vec3>, Vec<f32>, Vec<u32>) {
    let mesh = crate::mesh::look_mesh(look);
    let (positions, _, _, side, triangles) = (look < 256).then(|| corners(&mesh)).flatten().unwrap_or_else(|| indexed(&mesh));
    (positions, side, triangles)
}

/// The side of the unit box a corner at `p` of a face looking along
/// `normal` lies in, numbered as the visible-face bits are: where its face
/// looks straight out of the box and lies in the box's side. [`NO_SIDE`]
/// for any other.
fn side_of(p: [f32; 3], normal: [f32; 3]) -> f32 {
    let a = (0..3).max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs())).unwrap_or(0);
    let out = normal[a] > 0.0;
    let at = if out { (p[a] - 1.0).abs() < 1e-4 } else { p[a].abs() < 1e-4 };
    if normal[a].abs() > 0.999 && at { (2 * a + out as usize) as f32 } else { NO_SIDE }
}

/// Where brick.vert reads each attribute (its `layout(location = ..)`), so
/// that a shape's vertex array is made once and serves every pass's
/// program: the scene's, the shadows' and a click's. three-d asks each
/// program where its attributes are and sets them all again for every draw
/// call, which is what made a call cost what it did (see the module's doc).
const POSITION: u32 = 0;
const RIM: u32 = 1;
const DECAL: u32 = 2;
const SIDE: u32 = 3;
const AT: u32 = 4;
const SIZE: u32 = 5;
const COLOUR: u32 = 6;
const BITS: u32 = 7;
const FORM: u32 = 8;

/// A corner of a shape as the card reads it (see [`indexed`]).
#[repr(C)]
#[derive(Clone, Copy)]
struct Corner {
    position: [f32; 3],
    rim: f32,
    decal: [f32; 3],
    side: f32,
}

/// A brick as the card reads it: its lowest corner and its size on its
/// form's lattice, its colour as light, and its form, whose place
/// brick.vert reads from the table of forms (see [`Bricks::prepare`]). Its
/// visible-face bits are in a buffer of their own, so that new bits alone
/// are a byte a brick.
#[repr(C)]
#[derive(Clone, Copy)]
struct Instance {
    at: [f32; 3],
    size: [f32; 3],
    colour: [f32; 3],
    form: u32,
}

/// Plain numbers as the bytes the card is given.
fn bytes<T: Copy>(data: &[T]) -> &[u8] {
    // SAFETY: T is `Corner`, `Instance`, u32 or u8 here: `repr(C)` structs of 4-byte numbers, so no padding, every byte initialised
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, std::mem::size_of_val(data)) }
}

/// A buffer on the card of `size` bytes, its contents to be written by
/// the card alone, by copies (see `Shape::write`), and drawn from.
///
/// Made `DYNAMIC_COPY`, which says so: written again and again, from
/// the card's own buffers. Made `DYNAMIC_DRAW`, which says the program
/// writes it, NVIDIA's driver moved each new one from the card's memory
/// to the computer's once it was drawn from, and that move waits for the
/// card to finish all it has been given: with eleven frames queued (a
/// hidden editor runs ahead of the card, see `render::gl::AHEAD`), one
/// frame of the plants' arrival on the landscape 2,000 by 400 waited 250
/// to 370 ms (its debug output said "Buffer performance warning: Buffer
/// object N ... usage hint is GL_DYNAMIC_DRAW ... is being copied/moved
/// from VIDEO memory to HOST memory", 294 times in a run; with this hint,
/// never: docs/performance.md, "OpenGL's stall while plants arrive").
/// WebGL 2 takes the same hints.
/// https://registry.khronos.org/OpenGL-Refpages/es3.0/html/glBufferData.xhtml
unsafe fn buffer(gl: &Context, size: usize) -> context::Buffer {
    let buffer = gl.create_buffer().expect("the card gave no buffer for the bricks");
    gl.bind_buffer(context::ARRAY_BUFFER, Some(buffer));
    gl.buffer_data_size(context::ARRAY_BUFFER, size as i32, context::DYNAMIC_COPY);
    gl.bind_buffer(context::ARRAY_BUFFER, None);
    buffer
}

/// Bricks between two runs drawn as one call where the corners of the
/// bricks between them, drawn to no pixel (another tile's, outside the
/// view, or [`GONE`]), are no more than this: a corner the vertex shader
/// throws away is a few nanoseconds of the card's time, a draw call a few
/// microseconds of the processor's and the card's.
const JOIN_CORNERS: u64 = 1 << 14;

/// A tile that has outgrown its range is put after the rest with room for
/// an eighth more, drawn not at all until the tile grows into it: a touch
/// of the brush grows a tile a little, and the range it leaves is drawn
/// to no pixel until the buffers are put together again. With none, the
/// lawn 300 by 240 under the brush put them together 221 times in 40
/// touches (120 ms); with it, 51 (51 ms).
const SPARE: u32 = 8;

/// The least room a shape's buffers are made with, in bricks.
const LEAST_ROOM: u32 = 256;

/// One brick shape: its corners and triangles, and every brick of that
/// shape the set has, every tile's and every form's, in one pair of
/// buffers, each tile a range of them.
struct Shape {
    corners: context::Buffer,
    triangles: context::Buffer,
    /// how many indices its triangles are, and how many corners it has (what a brick costs the vertex shader)
    indices: i32,
    corner_count: u32,
    /// reads the corners, the triangles and the bricks: made once, its bricks' attributes pointed again for each run drawn
    vao: context::VertexArray,
    instances: context::Buffer,
    bits: context::Buffer,
    /// what is written is put here first (see `write`)
    staging: context::Buffer,
    /// bricks the buffers have room for, and how far into them bricks have been put
    capacity: u32,
    end: u32,
    /// bricks in the tiles (those up to `end` that are not are drawn not at all: [`GONE`])
    live: u32,
    tiles: BTreeMap<(usize, Key), Batch>,
    /// the tiles by where they start, with their boxes in the world, as drawn (made again by [`Bricks::prepare`])
    order: Vec<(u32, u32, AxisAlignedBoundingBox)>,
    /// whether `order` is out of date
    changed: bool,
    /// the brick its bricks' attributes are pointed at (u32::MAX when not known)
    pointed: Cell<u32>,
    /// bytes written since [`Bricks::take_written`] last asked (see `OWN_FILL_BYTES` in lib.rs)
    written: Cell<u64>,
}

/// The bricks of one shape in one tile: their range in the shape's buffers.
struct Batch {
    start: u32,
    count: u32,
    /// the bricks the range has room for: a tile given fewer bricks than it had keeps its range, the rest drawn not at all
    room: u32,
    /// each one's brick, as its number in the tile's bricks times 64 plus the sides of it inside its brick (always drawn), for new bits alone
    from: Vec<u32>,
    /// the box round them, on the form's lattice
    low: Vec3,
    high: Vec3,
}

impl Shape {
    fn new(gl: &Context, look: u16) -> Shape {
        let mesh = crate::mesh::look_mesh(look);
        let (positions, rim, decal, side, triangles) = (look < 256).then(|| corners(&mesh)).flatten().unwrap_or_else(|| indexed(&mesh));
        let corners: Vec<Corner> = (0..positions.len()).map(|n| Corner { position: positions[n].into(), rim: rim[n], decal: decal[n].into(), side: side[n] }).collect();
        unsafe {
            let vao = gl.create_vertex_array().expect("the card gave no vertex array for the bricks");
            gl.bind_vertex_array(Some(vao));
            let corner_buffer = gl.create_buffer().expect("the card gave no buffer for a shape");
            gl.bind_buffer(context::ARRAY_BUFFER, Some(corner_buffer));
            gl.buffer_data_u8_slice(context::ARRAY_BUFFER, bytes(&corners), context::STATIC_DRAW);
            let stride = std::mem::size_of::<Corner>() as i32;
            for (location, size, offset) in [(POSITION, 3, 0), (RIM, 1, 12), (DECAL, 3, 16), (SIDE, 1, 28)] {
                gl.enable_vertex_attrib_array(location);
                gl.vertex_attrib_pointer_f32(location, size, context::FLOAT, false, stride, offset);
            }
            for location in [AT, SIZE, COLOUR, BITS, FORM] {
                gl.enable_vertex_attrib_array(location);
                gl.vertex_attrib_divisor(location, 1);
            }
            // (the triangles' buffer bound with the vertex array bound, which keeps it)
            let triangle_buffer = gl.create_buffer().expect("the card gave no buffer for a shape");
            gl.bind_buffer(context::ELEMENT_ARRAY_BUFFER, Some(triangle_buffer));
            gl.buffer_data_u8_slice(context::ELEMENT_ARRAY_BUFFER, bytes(&triangles), context::STATIC_DRAW);
            gl.bind_vertex_array(None);
            gl.bind_buffer(context::ARRAY_BUFFER, None);
            gl.bind_buffer(context::ELEMENT_ARRAY_BUFFER, None);
            let (instances, bits) = (buffer(gl, LEAST_ROOM as usize * std::mem::size_of::<Instance>()), buffer(gl, LEAST_ROOM as usize));
            // (its storage given at each write, as the program's: `STREAM_DRAW`)
            let staging = gl.create_buffer().expect("the card gave no buffer for a shape");
            Shape { staging, corners: corner_buffer, triangles: triangle_buffer, indices: triangles.len() as i32, corner_count: corners.len() as u32, vao, instances, bits, capacity: LEAST_ROOM, end: 0, live: 0, tiles: BTreeMap::new(), order: Vec::new(), changed: true, pointed: Cell::new(u32::MAX), written: Cell::new(0) }
        }
    }

    /// Point the bricks' attributes at the buffers from brick `first` on,
    /// in the shape's vertex array, which is bound. WebGL 2 has no first
    /// instance to draw from (OpenGL has it from 4.2), so a run that starts
    /// further in is drawn from attributes that start there.
    unsafe fn point(&self, gl: &Context, first: u32) {
        if self.pointed.replace(first) == first {
            return;
        }
        let stride = std::mem::size_of::<Instance>() as i32;
        let at = first as i32 * stride;
        gl.bind_buffer(context::ARRAY_BUFFER, Some(self.instances));
        gl.vertex_attrib_pointer_f32(AT, 3, context::FLOAT, false, stride, at);
        gl.vertex_attrib_pointer_f32(SIZE, 3, context::FLOAT, false, stride, at + 12);
        gl.vertex_attrib_pointer_f32(COLOUR, 3, context::FLOAT, false, stride, at + 24);
        gl.vertex_attrib_pointer_i32(FORM, 1, context::UNSIGNED_INT, stride, at + 36);
        gl.bind_buffer(context::ARRAY_BUFFER, Some(self.bits));
        gl.vertex_attrib_pointer_i32(BITS, 1, context::UNSIGNED_BYTE, 1, first as i32);
        gl.bind_buffer(context::ARRAY_BUFFER, None);
    }

    /// Write bricks, or bits alone, from brick `start` on: into `staging`,
    /// its storage given anew each time, then copied on the card into
    /// place. The buffers drawn from are written only by the card, in the
    /// order of its work, so the driver has no cause to wait for the frame
    /// before to be drawn. Written straight into them (`bufferSubData`),
    /// giving a touch's tiles on the lawn 300 by 240 took 7.1 to 7.8 ms a
    /// frame, the slowest tenth 15; staged, 6.6 to 6.9 and 9.8 (with
    /// [`SPARE`] as well, less again: docs/performance.md, "OpenGL's draw
    /// calls").
    unsafe fn write(&self, gl: &Context, start: u32, instances: &[Instance], bits: &[u8]) {
        for (data, into, at) in [(bytes(instances), self.instances, start as usize * std::mem::size_of::<Instance>()), (bits, self.bits, start as usize)] {
            if data.is_empty() {
                continue;
            }
            self.written.set(self.written.get() + data.len() as u64);
            gl.bind_buffer(context::COPY_READ_BUFFER, Some(self.staging));
            gl.buffer_data_u8_slice(context::COPY_READ_BUFFER, data, context::STREAM_DRAW);
            gl.bind_buffer(context::COPY_WRITE_BUFFER, Some(into));
            gl.copy_buffer_sub_data(context::COPY_READ_BUFFER, context::COPY_WRITE_BUFFER, 0, at as i32, data.len() as i32);
        }
        gl.bind_buffer(context::COPY_READ_BUFFER, None);
        gl.bind_buffer(context::COPY_WRITE_BUFFER, None);
    }

    /// Draw `count` bricks from `start` on not at all: a range no tile has now.
    unsafe fn gone(&self, gl: &Context, start: u32, count: u32) {
        if count > 0 {
            self.write(gl, start, &[], &vec![GONE; count as usize]);
        }
    }

    /// Put the tile `key`'s bricks of this shape in the buffers, where it
    /// had them if they fit, or else after the rest, with room to grow by
    /// an eighth if it has outgrown its range (see [`SPARE`]).
    unsafe fn put(&mut self, gl: &Context, key: (usize, Key), instances: &[Instance], bits: &[u8], from: Vec<u32>, low: Vec3, high: Vec3) {
        let n = instances.len() as u32;
        let (start, room) = match self.tiles.remove(&key) {
            Some(old) if old.room >= n => {
                self.gone(gl, old.start + n, old.count.saturating_sub(n));
                self.live -= old.count;
                (old.start, old.room)
            }
            old => {
                // (a tile given the first time is put as it is: room no brick is in costs the card corners every frame, and most tiles are never given again)
                let room = if old.is_some() { n + n / SPARE } else { n };
                if let Some(old) = old {
                    self.gone(gl, old.start, old.count);
                    self.live -= old.count;
                }
                if self.end + room > self.capacity {
                    self.compact(gl, room);
                }
                self.end += room;
                self.gone(gl, self.end - room + n, room - n);
                (self.end - room, room)
            }
        };
        self.write(gl, start, instances, bits);
        self.live += n;
        self.tiles.insert(key, Batch { start, count: n, room, from, low, high });
        self.changed = true;
    }

    /// Take the tile `key`'s bricks of this shape away.
    unsafe fn take(&mut self, gl: &Context, key: &(usize, Key)) {
        if let Some(old) = self.tiles.remove(key) {
            self.gone(gl, old.start, old.count);
            self.live -= old.count;
            self.changed = true;
        }
        // (when more of the buffers is drawn to no pixel than is drawn, the bricks are put together again)
        if self.end - self.live > self.live.max(LEAST_ROOM) {
            self.compact(gl, 0);
        }
    }

    /// Move every tile's bricks to new buffers, one after another with
    /// nothing between but each tile's room to grow, with room for `more` after them and as many again
    /// as half of them, so that the buffers grow by half each time. Copied
    /// on the card, so nothing is held here but the ranges.
    unsafe fn compact(&mut self, gl: &Context, more: u32) {
        let kept: u32 = self.tiles.values().map(|batch| batch.room).sum();
        let capacity = (kept + more + kept / 2).max(LEAST_ROOM);
        let mut moves: Vec<(u32, u32, u32)> = Vec::new();
        let mut batches: Vec<&mut Batch> = self.tiles.values_mut().collect();
        batches.sort_unstable_by_key(|batch| batch.start);
        let mut to = 0;
        for batch in batches {
            // (ranges next to each other, as most are, copied together)
            match moves.last_mut() {
                Some((from, at, count)) if *from + *count == batch.start && *at + *count == to => *count += batch.room,
                _ => moves.push((batch.start, to, batch.room)),
            }
            batch.start = to;
            to += batch.room;
        }
        let (instances, bits) = (buffer(gl, capacity as usize * std::mem::size_of::<Instance>()), buffer(gl, capacity as usize));
        for (old, new, size) in [(self.instances, instances, std::mem::size_of::<Instance>()), (self.bits, bits, 1)] {
            gl.bind_buffer(context::COPY_READ_BUFFER, Some(old));
            gl.bind_buffer(context::COPY_WRITE_BUFFER, Some(new));
            for &(from, at, count) in moves.iter().filter(|m| m.2 > 0) {
                gl.copy_buffer_sub_data(context::COPY_READ_BUFFER, context::COPY_WRITE_BUFFER, (from as usize * size) as i32, (at as usize * size) as i32, (count as usize * size) as i32);
            }
            gl.delete_buffer(old);
        }
        gl.bind_buffer(context::COPY_READ_BUFFER, None);
        gl.bind_buffer(context::COPY_WRITE_BUFFER, None);
        (self.instances, self.bits, self.capacity, self.end) = (instances, bits, capacity, to);
        self.pointed.set(u32::MAX);
        self.changed = true;
    }

    unsafe fn delete(&self, gl: &Context) {
        gl.delete_vertex_array(self.vao);
        for buffer in [self.corners, self.triangles, self.instances, self.bits, self.staging] {
            gl.delete_buffer(buffer);
        }
    }
}

/// Take away the shapes that have no bricks left, and their buffers.
fn drop_empty(shapes: &mut BTreeMap<u16, Shape>, gl: &Context) {
    shapes.retain(|_, shape| {
        let empty = shape.tiles.is_empty();
        if empty {
            unsafe { shape.delete(gl) };
        }
        !empty
    });
}

/// A tile's bricks as last given in whole, so that new bits for the same
/// bricks are given alone (see the module's doc).
struct Held {
    /// held as `given` holds it, so it is the same allocation while it is the same bricks
    bricks: Arc<Vec<Drawn>>,
    /// which bricks were given (their bits not none then), a bit each
    kept: Vec<u64>,
    /// the bits last given alone, while a brick given is drawn not at all ([`GONE`]): the tile is then given again in whole by [`Bricks::tidy`]
    loose: Option<Vec<u8>>,
}

/// A brick's faces shown with this bit set: the brick is drawn not at all.
/// It was given, and its bits have since come to none (see [`Held`]); or
/// it is in a range of a shape's buffers that no tile has now.
pub const GONE: u8 = 0b1000_0000;

/// Each box a tile's bricks are drawn as, with the faces of it that can
/// be seen, for a renderer to give the card: its look, its low corner and
/// size on the form's lattice, its colour, and its visible-face bits.
/// `bits` are each brick's (see `faces`); a brick with none is left out.
/// Both renderers draw what this gives (`render::vulkan` too).
pub fn parts(bricks: &[Drawn], bits: &[u8], mut each: impl FnMut(u16, [f32; 3], [f32; 3], [u8; 3], u8)) {
    parts_of(bricks, bits, |look, at, size, colour, shown, _| each(look, at, size, colour, shown));
}

/// [`parts`], with each part's brick as its number in `bricks` times 64,
/// plus the sides of the part inside its brick: its bits are those sides
/// and its brick's, whatever the brick's bits.
fn parts_of(bricks: &[Drawn], bits: &[u8], mut each: impl FnMut(u16, [f32; 3], [f32; 3], [u8; 3], u8, u32)) {
    for (n, ((b, colour, half), &bits)) in bricks.iter().zip(bits).enumerate() {
        // (a brick with no face to show is not drawn at all)
        if bits == 0 {
            continue;
        }
        // (a placed brick a unit off its cells: half a cell further along that axis)
        let off = half.map(|h| if h { 0.5 } else { 0.0 });
        let ext = b.ext.map(|e| e as f32);
        // (in each box it is drawn as: its own for most, a composed plate's parts for one of those, as shares of its box)
        brickloft_core::special::each_drawn(b, |look, lo, part| {
            // A part's side in its brick's side takes the brick's bit;
            // a side of it inside the brick is always drawn (a seam,
            // whose faces are drawn as they were: see `mesh::studded`).
            let mut inside = 0u8;
            for side in 0..6 {
                let (a, high) = (side / 2, side % 2 == 1);
                let on_side = if high { lo[a] + part[a] > 1.0 - 1e-4 } else { lo[a] < 1e-4 };
                if !on_side {
                    inside |= 1 << side;
                }
            }
            each(look, [0, 1, 2].map(|k| b.min[k] as f32 + off[k] + lo[k] * ext[k]), [0, 1, 2].map(|k| part[k] * ext[k]), *colour, inside | bits & ALL_SIDES, (n as u32) << 6 | inside as u32);
        });
    }
}

/// Texels a form takes in the table of forms (its matrix's four columns,
/// then the camera on its lattice), and forms in a row of the table: a row
/// 1,024 texels wide, which every card can have (WebGL 2 promises 2,048).
const FORM_TEXELS: usize = 8;
const FORMS_A_ROW: usize = 128;

/// The bricks of one form or of many, each set of them standing where its
/// form does (the form being edited is a `Bricks` of its own, the other
/// forms together another: see `render::gl`). Every brick of a shape is in
/// one pair of buffers, whatever its tile or its form, and drawn with as
/// few calls as its tiles in the view allow (see the module's doc).
pub struct Bricks {
    context: Context,
    /// by look number: a corner mask, or a pole's, a round or an octagonal brick's look (see `brickloft_core::special::look`)
    shapes: BTreeMap<u16, Shape>,
    /// where each form stands and how its grid is turned, by its set number (the renderer's: 0 the edited form, then the others)
    places: Vec<Mat4>,
    /// the table of forms brick.vert reads each brick's form's place from, and the camera on its lattice (see [`Bricks::prepare`])
    forms: Option<Texture2D>,
    /// whether `forms` is to be written again, and whether the tiles' boxes in the world are
    forms_stale: bool,
    moved: bool,
    /// the box round every brick, in the world
    aabb: AxisAlignedBoundingBox,
    /// what each of the 256 values of a colour's red, green or blue is as light, which is what the shader works in
    linear: [f32; 256],
    /// instances, triangles and draw calls drawn since [`Bricks::take_drawn`] last asked, for `timing`
    /// (three additions a draw call, whether timing is on or not)
    drawn: Cell<[u64; 3]>,
    /// the camera, in the world, near which hidden faces are drawn (see `given::NEAR`)
    eye: Vec3,
    /// each tile's bricks as last given in whole, by set and tile
    held: BTreeMap<(usize, Key), Held>,
    /// the tiles given new bits alone in which a brick is drawn not at all (see [`Bricks::tidy`])
    loose: BTreeSet<(usize, Key)>,
    /// a vertex array of no use to anything, bound when a draw ends (see `draw`)
    spare: context::VertexArray,
}

/// The six sides' bits of a brick's visible-face bits (the seventh is `given::BURIED`).
const ALL_SIDES: u8 = crate::faces::ALL;

impl Bricks {
    pub fn new(context: &Context) -> Bricks {
        // (three-d's own conversion, so a brick is the colour here that it is in the other forms' set)
        let mut linear = [0.0; 256];
        for (value, light) in linear.iter_mut().enumerate() {
            *light = Srgba::new_opaque(value as u8, 0, 0).to_linear_srgb().x;
        }
        let spare = unsafe { context.create_vertex_array().expect("the card gave no vertex array") };
        Bricks { context: context.clone(), shapes: BTreeMap::new(), places: Vec::new(), forms: None, forms_stale: true, moved: true, aabb: AxisAlignedBoundingBox::EMPTY, linear, drawn: Default::default(), eye: vec3(f32::MAX, f32::MAX, f32::MAX), held: BTreeMap::new(), loose: BTreeSet::new(), spare }
    }

    /// Where the camera is: a brick's hidden faces near it are drawn (see `given::NEAR`).
    pub fn set_eye(&mut self, eye: Vec3) {
        if eye != self.eye {
            (self.eye, self.forms_stale) = (eye, true);
        }
    }

    /// Where the form of set `set` stands, and how its grid is turned: every brick of it is moved by this.
    pub fn set_transformation(&mut self, set: usize, transformation: Mat4) {
        // (a set new to the table is written into it even if it stands where the table's filler says, at the origin unturned: compared
        // only, a form at the origin that was not being edited was left out of the table, its bricks drawn nowhere until the camera
        // moved and casting no shadow until the next cast)
        if self.places.len() <= set {
            self.places.resize(set + 1, Mat4::identity());
            (self.forms_stale, self.moved) = (true, true);
        }
        if self.places[set] != transformation {
            self.places[set] = transformation;
            (self.forms_stale, self.moved) = (true, true);
        }
    }

    /// Keep the sets before `sets` and take the rest away (the forms taken away).
    pub fn keep_sets(&mut self, sets: usize) {
        let gone: Vec<(usize, Key)> = self.shapes.values().flat_map(|shape| shape.tiles.keys()).filter(|key| key.0 >= sets).copied().collect();
        for key in gone {
            for shape in self.shapes.values_mut() {
                unsafe { shape.take(&self.context, &key) };
            }
        }
        self.held.retain(|key, _| key.0 < sets);
        self.loose.retain(|key| key.0 < sets);
        self.places.truncate(sets);
        drop_empty(&mut self.shapes, &self.context);
    }

    /// Give the card the bricks of the tile `key` of set `set` as they now
    /// are, with each brick's visible-face bits (see `faces`, worked out on
    /// a thread of their own by `shown`), in place of what it had for that
    /// tile; none takes the tile away. The same bricks as last given (the
    /// same allocation) with no brick shown that was left out are given
    /// only their bits.
    pub fn set_tile(&mut self, set: usize, key: Key, bricks: &Arc<Vec<Drawn>>, bits: &[u8]) {
        let key = (set, key);
        let gl = &self.context;
        if let Some(held) = self.held.get_mut(&key).filter(|held| Arc::ptr_eq(&held.bricks, bricks) && bits.len() == bricks.len()) {
            if bits.iter().enumerate().all(|(n, &b)| b == 0 || held.kept[n / 64] >> (n % 64) & 1 == 1) {
                let mut gone = false;
                for shape in self.shapes.values() {
                    let Some(batch) = shape.tiles.get(&key) else { continue };
                    let shown: Vec<u8> = batch
                        .from
                        .iter()
                        .map(|&from| match bits[(from >> 6) as usize] {
                            0 => {
                                gone = true;
                                GONE
                            }
                            b => from as u8 & ALL_SIDES | b & ALL_SIDES,
                        })
                        .collect();
                    unsafe { shape.write(gl, batch.start, &[], &shown) };
                }
                held.loose = gone.then(|| bits.to_vec());
                if gone {
                    self.loose.insert(key);
                } else {
                    self.loose.remove(&key);
                }
                return;
            }
        }
        self.loose.remove(&key);
        if bricks.is_empty() {
            self.held.remove(&key);
        } else {
            let mut kept = vec![0u64; bricks.len().div_ceil(64)];
            for (n, _) in bits.iter().enumerate().filter(|(_, b)| **b != 0) {
                kept[n / 64] |= 1 << (n % 64);
            }
            self.held.insert(key, Held { bricks: bricks.clone(), kept, loose: None });
        }
        // Each brick with the others of its shape. Which list a shape's
        // bricks are in is read from a table of the look numbers there can
        // be (the 256 masks, and the round and octagonal bricks' after
        // them), and not looked up in a map for every brick.
        type Sorted = (u16, Vec<Instance>, Vec<u8>, Vec<u32>);
        let mut sorted: Vec<Sorted> = Vec::new();
        let mut list_of = vec![usize::MAX; brickloft_core::special::look_count()];
        let form = set as u32;
        parts_of(bricks, bits, |look, at, size, [r, g, blue], shown, from| {
            let look = look as usize;
            if list_of[look] == usize::MAX {
                list_of[look] = sorted.len();
                sorted.push((look as u16, Vec::new(), Vec::new(), Vec::new()));
            }
            let (_, instances, bits, froms) = &mut sorted[list_of[look]];
            instances.push(Instance { at, size, colour: [self.linear[r as usize], self.linear[g as usize], self.linear[blue as usize]], form });
            bits.push(shown);
            froms.push(from);
        });
        // (a shape the tile had bricks of and has none of now)
        for (_, shape) in self.shapes.iter_mut().filter(|(look, _)| list_of[**look as usize] == usize::MAX) {
            unsafe { shape.take(gl, &key) };
        }
        for (look, instances, bits, from) in sorted {
            let shape = self.shapes.entry(look).or_insert_with(|| Shape::new(gl, look));
            let low = instances.iter().fold(vec3(f32::MAX, f32::MAX, f32::MAX), |low, b| vec3(low.x.min(b.at[0]), low.y.min(b.at[1]), low.z.min(b.at[2])));
            let high = instances.iter().fold(vec3(f32::MIN, f32::MIN, f32::MIN), |high, b| vec3(high.x.max(b.at[0] + b.size[0]), high.y.max(b.at[1] + b.size[1]), high.z.max(b.at[2] + b.size[2])));
            unsafe { shape.put(gl, key, &instances, &bits, from, low, high) };
        }
        drop_empty(&mut self.shapes, gl);
    }

    /// Give one tile again in whole whose bricks drawn not at all ([`GONE`])
    /// are still given, so that they are left out: called when nothing
    /// waits to be given, so that it costs a touch nothing. Whether there
    /// was one.
    pub fn tidy(&mut self) -> bool {
        let Some(key) = self.loose.pop_first() else { return false };
        let Some((bricks, bits)) = self.held.get_mut(&key).and_then(|held| Some((held.bricks.clone(), held.loose.take()?))) else { return true };
        self.held.remove(&key);
        self.set_tile(key.0, key.1, &bricks, &bits);
        true
    }

    /// Make ready to draw: the table of forms written again if a form has
    /// moved or the camera has, and the tiles' boxes in the world, by
    /// which each draw leaves out the tiles outside its view, worked out
    /// again for the shapes whose tiles have changed. Called by the
    /// renderer before each pass that draws the bricks (`draw` cannot: it
    /// is given the set to read, not to change).
    pub fn prepare(&mut self) {
        if self.forms_stale {
            self.forms_stale = false;
            let rows = self.places.len().div_ceil(FORMS_A_ROW).max(1);
            let width = FORMS_A_ROW * FORM_TEXELS;
            let mut table = vec![[0.0f32; 4]; width * rows];
            for (form, place) in self.places.iter().enumerate() {
                // (row by row from the last: three-d's `Texture2D::fill` turns the rows over, as for a picture, before the card has them,
                // and brick.vert reads row form / 128 as the card has it; laid from the first, every form past the first 128 was drawn
                // where another stands)
                let at = (rows - 1 - form / FORMS_A_ROW) * width + form % FORMS_A_ROW * FORM_TEXELS;
                for (column, texel) in [place.x, place.y, place.z, place.w].into_iter().zip(&mut table[at..at + 4]) {
                    *texel = column.into();
                }
                // (the camera on the lattice, the same in every pass: the shadows' too, where faces inside a solid change nothing, the solid's surface being nearer the sun)
                let eye = place.invert().unwrap_or(Mat4::identity()) * self.eye.extend(1.0);
                table[at + 4] = [eye.x / eye.w, eye.y / eye.w, eye.z / eye.w, crate::given::NEAR];
            }
            match &self.forms {
                Some(forms) if forms.height() == rows as u32 => forms.fill(&table),
                _ => {
                    let forms = Texture2D::new_empty::<[f32; 4]>(&self.context, width as u32, rows as u32, Interpolation::Nearest, Interpolation::Nearest, None, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
                    forms.fill(&table);
                    self.forms = Some(forms);
                }
            }
        }
        if self.moved || self.shapes.values().any(|shape| shape.changed) {
            let places = &self.places;
            let mut all = AxisAlignedBoundingBox::EMPTY;
            for shape in self.shapes.values_mut() {
                if self.moved || shape.changed {
                    shape.order = shape.tiles.iter().map(|(&(set, _), batch)| (batch.start, batch.count, AxisAlignedBoundingBox::new_with_positions(&[batch.low, batch.high]).transformed(places.get(set).copied().unwrap_or(Mat4::identity())))).collect();
                    shape.order.sort_unstable_by_key(|tile| tile.0);
                    shape.changed = false;
                }
                for (_, _, world) in &shape.order {
                    all.expand_with_aabb(*world);
                }
            }
            (self.aabb, self.moved) = (all, false);
        }
    }

    /// How many bricks the card has.
    pub fn count(&self) -> u32 {
        self.shapes.values().map(|shape| shape.live).sum()
    }

    /// The bytes of bricks and bits written to the card since this was last asked.
    pub fn take_written(&self) -> u64 {
        self.shapes.values().map(|shape| shape.written.take()).sum()
    }

    /// The instances, triangles and draw calls drawn since this was last asked (see `timing`).
    pub fn take_drawn(&self) -> [u64; 3] {
        self.drawn.take()
    }
}

impl Drop for Bricks {
    fn drop(&mut self) {
        unsafe {
            for shape in self.shapes.values() {
                shape.delete(&self.context);
            }
            self.context.delete_vertex_array(self.spare);
        }
    }
}

impl<'a> IntoIterator for &'a Bricks {
    type Item = &'a dyn Geometry;
    type IntoIter = std::iter::Once<&'a dyn Geometry>;

    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
}

impl Geometry for Bricks {
    /// Each shape with as few calls as the tiles in the view allow: its
    /// tiles' ranges in the view, in the order they are in its buffers,
    /// joined into runs where few bricks lie between (see [`JOIN_CORNERS`]),
    /// a call a run. Seen whole, a shape is one call however many tiles
    /// and forms it has. The program is three-d's, with its uniforms set;
    /// the attributes are the shape's vertex array's, set once, and not
    /// three-d's, which sets every one of them again for every call.
    fn draw(&self, viewer: &dyn Viewer, program: &Program, render_states: RenderStates) {
        let Some(forms) = &self.forms else { return };
        program.use_uniform("viewProjection", viewer.projection() * viewer.view());
        program.use_texture("forms", forms);
        // Only the tiles the camera can see. three-d leaves out a whole
        // object outside the view (`RenderTarget::render`), but a set is
        // one object as large as all its tiles, so a lawn seen close up
        // drew every tile of it, behind the camera too. Each tile's box is
        // tested here against the same frustum three-d uses.
        let frustum = Frustum::new(viewer.projection() * viewer.view());
        let gl = &self.context;
        let mut runs: Vec<(u32, u32)> = Vec::new();
        let [mut instances, mut triangles, mut calls] = self.drawn.get();
        program.draw_with(render_states, viewer.viewport(), || unsafe {
            for shape in self.shapes.values() {
                runs.clear();
                for &(start, count, world) in &shape.order {
                    if count == 0 || !frustum.contains(world) {
                        continue;
                    }
                    match runs.last_mut() {
                        Some((_, end)) if u64::from(start - *end) * u64::from(shape.corner_count) <= JOIN_CORNERS => *end = start + count,
                        _ => runs.push((start, start + count)),
                    }
                }
                if runs.is_empty() {
                    continue;
                }
                gl.bind_vertex_array(Some(shape.vao));
                for &(start, end) in &runs {
                    shape.point(gl, start);
                    gl.draw_elements_instanced(context::TRIANGLES, shape.indices, context::UNSIGNED_INT, 0, (end - start) as i32);
                    let n = u64::from(end - start);
                    (instances, triangles, calls) = (instances + n, triangles + n * (shape.indices / 3) as u64, calls + 1);
                }
            }
            // (three-d switches the program's attributes off in the vertex array bound when this returns: one that nothing draws from)
            gl.bind_vertex_array(Some(self.spare));
        });
        self.drawn.set([instances, triangles, calls]);
    }

    fn vertex_shader_source(&self) -> String {
        VERTEX.to_string()
    }

    fn id(&self) -> GeometryId {
        // (ids under 0x8000 are left for geometries defined outside three-d)
        GeometryId(0x0B5C)
    }

    fn aabb(&self) -> AxisAlignedBoundingBox {
        self.aabb
    }

    fn render_with_material(&self, material: &dyn Material, viewer: &dyn Viewer, lights: &[&dyn Light]) {
        if let Err(e) = render_with_material(&self.context, viewer, self, material, lights) {
            panic!("{}", e.to_string());
        }
    }

    fn render_with_effect(&self, material: &dyn Effect, viewer: &dyn Viewer, lights: &[&dyn Light], color_texture: Option<ColorTexture>, depth_texture: Option<DepthTexture>) {
        if let Err(e) = render_with_effect(&self.context, viewer, self, material, lights, color_texture, depth_texture) {
            panic!("{}", e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every corner mask is drawn from its faces' own corners, in fewer
    /// corners than from their middles, over the same surface, each
    /// triangle facing the way its face does (which the back faces culled
    /// go by).
    #[test]
    fn every_corner_mask_is_drawn_from_its_corners() {
        let area = |p: &[Vec3], t: [u32; 3]| (p[t[1] as usize] - p[t[0] as usize]).cross(p[t[2] as usize] - p[t[0] as usize]);
        let mut shapes = 0;
        for mask in (0..=255u8).filter(|&m| brickloft_core::shapes::shape_info(m).is_some()) {
            let mesh = crate::mesh::shape_mesh(mask);
            let (fan, _, _, _, fan_triangles) = indexed(&mesh);
            let (positions, rim, _, _, triangles) = corners(&mesh).unwrap_or_else(|| panic!("mask {mask:#04x} is not drawn from its corners"));
            assert!(positions.len() < fan.len(), "mask {mask:#04x}: {} corners, from the middles {}", positions.len(), fan.len());
            assert!(rim.iter().all(|r| *r < -0.5));
            let sum = |p: &[Vec3], t: &[u32]| t.chunks(3).map(|t| area(p, [t[0], t[1], t[2]]).magnitude()).sum::<f32>();
            assert!((sum(&positions, &triangles) - sum(&fan, &fan_triangles)).abs() < 1e-4, "mask {mask:#04x}: another surface");
            // (each new triangle faces as the triangles of the fan in the same plane do)
            for t in triangles.chunks(3) {
                let n = area(&positions, [t[0], t[1], t[2]]).normalize();
                let along = fan_triangles.chunks(3).map(|f| area(&fan, [f[0], f[1], f[2]]).normalize()).any(|m| m.dot(n) > 0.999);
                assert!(along, "mask {mask:#04x}: a triangle faces the other way");
            }
            shapes += 1;
        }
        assert!(shapes > 20, "{shapes}");
    }
}
