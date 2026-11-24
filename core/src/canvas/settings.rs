//! The Canvas's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).

use super::geometrize;
use crate::settings::settings;

/// How a picture is laid on a face (the user, 2026-11-24: "Can we ensure
/// that the Geometrize stylization is opt-in, that the algorithm type
/// (e.g., circles/trapezoids) can be chosen from a dropdown when Geometrize
/// is selected, and that the fallback is just trivial pixelation at
/// decreasing resolutions").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Square blocks of cells, each the picture's mean colour over it
    /// (see [`super::picture::pixelated`]).
    Pixels,
    /// The picture fitted with flat-colour shapes, laid as patches cut on
    /// the slant (see [`super::patches`]).
    Geometrize,
}

/// The save words of the styles.
pub const STYLES: [(Style, &str); 2] = [(Style::Pixels, "pixels"), (Style::Geometrize, "geometrize")];

/// The shapes a Geometrize fit is made of: each of geometrize-lib's area
/// shapes alone, and the two mixes measured in brickloft-notes/canvas101's
/// bake-off. The library's lines and polylines are left out: they have no
/// area to be a patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shapes {
    /// rotated rectangles and triangles: the bake-off's choice, scoring
    /// next to triangles alone and the user's "rectangle/triangle patches"
    RotatedRectanglesTriangles,
    Triangles,
    Rectangles,
    RotatedRectangles,
    Ellipses,
    RotatedEllipses,
    Circles,
    /// all six area shapes
    All,
}

/// The save words of the shape choices, in the drop-down's order.
pub const SHAPES: [(Shapes, &str); 8] = [
    (Shapes::RotatedRectanglesTriangles, "rotated_rectangles_triangles"),
    (Shapes::Triangles, "triangles"),
    (Shapes::Rectangles, "rectangles"),
    (Shapes::RotatedRectangles, "rotated_rectangles"),
    (Shapes::Ellipses, "ellipses"),
    (Shapes::RotatedEllipses, "rotated_ellipses"),
    (Shapes::Circles, "circles"),
    (Shapes::All, "all"),
];

impl Shapes {
    /// The library's shape types it fits with (see [`geometrize::TYPES`]).
    pub fn types(self) -> u32 {
        match self {
            Shapes::RotatedRectanglesTriangles => geometrize::ROTATED_RECTANGLE | geometrize::TRIANGLE,
            Shapes::Triangles => geometrize::TRIANGLE,
            Shapes::Rectangles => geometrize::RECTANGLE,
            Shapes::RotatedRectangles => geometrize::ROTATED_RECTANGLE,
            Shapes::Ellipses => geometrize::ELLIPSE,
            Shapes::RotatedEllipses => geometrize::ROTATED_ELLIPSE,
            Shapes::Circles => geometrize::CIRCLE,
            Shapes::All => geometrize::TYPES.iter().fold(0, |m, t| m | t),
        }
    }

    /// Its name in the panel's drop-down.
    pub fn label(self) -> &'static str {
        match self {
            Shapes::RotatedRectanglesTriangles => "Rotated rectangles + triangles",
            Shapes::Triangles => "Triangles",
            Shapes::Rectangles => "Rectangles",
            Shapes::RotatedRectangles => "Rotated rectangles",
            Shapes::Ellipses => "Ellipses",
            Shapes::RotatedEllipses => "Rotated ellipses",
            Shapes::Circles => "Circles",
            Shapes::All => "All six",
        }
    }
}

settings! {
    /// How a picture is laid on a form's flat faces. Not given, a setting is
    /// as a Canvas starts: Pixels at Detail 16, and opaque.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Canvas, table CanvasTable, new is "for a canvas the editor starts" {
        /// How finely the picture is laid. The user asked for a Detail
        /// slider (2026-11-23), higher meaning finer. In Pixels, the size of
        /// the blocks ([`super::picture::block_for`]): a cell each at 20,
        /// doubling every four steps down, 2 at 16 and 32 at 0. In
        /// Geometrize, how many shapes the picture is fitted with
        /// ([`super::patches::shapes_for`]): 20 at 0 and a quarter more each
        /// step, 711 at 16 and 1730 at 20. Each step is the same share
        /// finer either way, as the eye judges detail. The default, 16, is
        /// the Canvas's as it was (every cell its own colour at 20), and
        /// two-cell blocks keep a picture's shapes at the sizes a Canvas is
        /// built.
        detail: whole(0, super::pixels::MOST_DETAIL) = 16 => {
            label: "Detail",
            help: "How finely the picture is laid, 0 to 20. Pixels: the size of the square blocks, each one colour; at 20 every microbrick is its own colour, and each four steps down the blocks are twice as wide (2 at 16, 32 at 0). Geometrize: how many flat-colour shapes the picture is made of, 20 at 0 and a quarter more each step (about 290 at 12, 710 at 16, 1700 at 20); more shapes follow the picture more closely and take longer to make the first time.",
            mcp: "how finely the picture is laid: for `pixels`, the blocks are 2^((20 - detail) / 4) microbricks square, rounded (1 at 20, 2 at 16, 4 at 12, 32 at 0); for `geometrize`, the picture is fitted with 20 * 1.25^detail flat-colour shapes (about 290 at 12, 711 at 16, 1730 at 20)",
        }
        /// How see-through the picture is: 0 opaque, the picture's bricks
        /// plain bricks of its colours, and 1 to 10 the game's steps of glass
        /// from 1 to wholly clear ([`crate::glass::alpha_clear`]). The user,
        /// 2026-11-23: "The transparency of the canvas can then be adjusted
        /// from opaque to fully transparent"; a picture in glass is the
        /// Canvas made see-through, where it was stained glass's Pictorial
        /// family. Glass's own step 0, glass not seen through, is left out:
        /// beside opaque brick it differs only in its sheen. It changes no
        /// brick, so a change of it builds nothing (see [`super::alpha`]).
        transparency: whole(0, 10) = 0 => {
            label: "Transparency",
            help: "How see-through the picture is. 0: opaque, plain bricks in the picture's colours. 1 to 10: the game's glass, from barely see-through to wholly clear. The frame stays solid. It changes no brick, so nothing is built again.",
            mcp: "how see-through the picture is: 0 opaque (plain bricks in the picture's colours), 1 to 10 the game's glass from barely see-through to wholly clear; the frame stays opaque, and changing Transparency builds nothing",
        }
        /// One picture for each face, where on (the user, 2026-11-24: "This
        /// could be a mode which lets you assign a different canvas image per
        /// face"): each face listed by the panel is given its own picture,
        /// kept while the face is gone in case it comes back. A face not yet
        /// given its own shows the form's picture. Off, every face shows the
        /// form's picture. For both styles.
        per_face: flag = false => {
            label: "One picture per face",
            help: "Give each flat face its own picture. The faces the form has now are listed below; choose one, then generate a picture or drop a file for it. A face that grows too small to carry a picture keeps its picture for when it comes back. A face given none shows the form's picture.",
            mcp: "whether each flat face has its own picture (see get_workspace's canvas_picture faces, and open_canvas_image's and generate_canvas_picture's face); a face given none shows the form's picture",
        }
        /// How the picture is laid: square blocks (the default), or fitted
        /// with shapes, which is asked for (see [`Style`]).
        style: word(Style, STYLES) = Style::Pixels => {
            label: "Style",
            help: "Pixels: the picture in square blocks of one colour each, the mean of the picture it covers; Detail sets the block size. Geometrize: the picture redrawn as flat-colour shapes, laid as patches whose edges are cut on the slant with ramps and wedges; Shapes chooses which shapes, and Detail how many.",
            mcp: "`pixels`, square blocks each the picture's mean colour over it (Detail sets their size), or `geometrize`, the picture fitted with flat-colour shapes (see shapes) laid as patches cut on the slant",
        }
        /// The shapes a Geometrize fit is made of (see [`Shapes`]); Pixels
        /// takes no notice of it.
        shapes: word(Shapes, SHAPES) = Shapes::RotatedRectanglesTriangles => {
            label: "Shapes",
            help: "Which shapes Geometrize redraws the picture with: rotated rectangles and triangles (the default, crisp and close to the picture), one kind alone, or all six. Ellipses and circles read as soft blobs; rectangles alone lose slanted edges.",
            mcp: "read for `geometrize` only: the shapes the picture is fitted with, `rotated_rectangles_triangles`, `triangles`, `rectangles`, `rotated_rectangles`, `ellipses`, `rotated_ellipses`, `circles` or `all`",
        }
    }
}
