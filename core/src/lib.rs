//! Curves and solids fitted to Brickadia microbricks.
//!
//! Everything here works in *cell* space: one cell is the smallest microbrick,
//! a cube 2 game units on a side, and lattice points are the cells' corners.
//!
//! - [`curves`] turns control points into polylines
//! - [`sdf`] turns polylines into solids, as distance functions
//! - [`fit_planar`] and [`fit_volume`] turn solids into bricks; [`fit_round`]
//!   builds spheres and ellipsoids as one faceted solid, and [`fit_stack`]
//!   round tubes as stacked outlines joined by sloped pieces
//! - [`fit_lathe`] and [`fit_pyramid`] lay out a turned profile and a
//!   pyramid; [`shapes`] is the microbrick shapes themselves
//! - [`pattern`] lays a flat region as stepping stones or as a mosaic of coloured tiles
//! - [`curved`] lays a curved wall of bricks or cobbles in straight segments, each on a grid turned to the wall
//! - [`glass`] glazes a sphere, an arch, a box, a circle or a flat spline: panes of the game's glass in a frame, plain or stained
//! - [`canvas`] lays a picture on a form's flat faces, cell by cell: the image to bricks converter
//! - [`tree`] grows a tree, a bush or a flower as one solid of many parts
//! - [`furniture`] lays out furniture board by board, with no fitting
//! - [`grass`] lays out a lawn from the height of its ground, cell by cell, with no fitting
//! - [`maze`] lays out a maze and builds its walls
//! - [`pillar`] lays out a pillar or a colonnade part by part, and the column under an arch's foot
//! - [`mesh`] stands a mesh from a file in the lattice and fits it
//! - [`blend`] joins the forms on one grid, or takes one away from another
//! - [`volume`] a solid sampled into sparse chunks, rebuilt only where it changes: for large forms that change in places
//! - [`spec`] ties them together: a [`spec::Spec`] in, bricks out
//! - [`par`] shares a build's work out over the processor's cores
//! - [`progress`] how far a long build has got, for a progress bar, and a way to stop it
//! - [`special`] the bricks that are not corner masks: the pole, the round and octagonal bricks
//! - [`orient`] maps each brick to a game asset, orientation and size
//! - [`report`] writes a form and its fit out as text, to be read back or inspected
//! - [`occupied`] the solid a brick list fills, cell by cell, exactly: to show that joining bricks moved no surface
//! - [`surface`] measures a build's outside against the form's: steps and slopes

pub mod blend;
pub mod bricks;
pub mod canvas;
pub mod curved;
pub mod curves;
pub mod fit_lathe;
pub mod fit_planar;
pub mod fit_pyramid;
pub mod fit_round;
pub mod fit_stack;
pub mod fit_volume;
pub mod furniture;
pub mod glass;
pub mod grass;
pub mod maze;
pub mod mesh;
pub mod occupied;
pub mod orient;
pub mod par;
pub mod pattern;
pub mod pillar;
pub mod rotunda;
pub mod plates;
pub mod progress;
pub mod report;
pub mod sdf;
pub mod settings;
pub mod shapes;
pub mod snap;
pub mod special;
pub mod spec;
pub mod studded;
pub mod surface;
pub mod tree;
pub mod volume;

pub use glam::{DMat3, DQuat, DVec2, DVec3};
