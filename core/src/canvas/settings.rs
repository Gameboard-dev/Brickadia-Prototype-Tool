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
/// bake-off. The library's lines and polylines are left out: a line a
/// pixel wide is narrower than a cell, so has no area to be a patch; thin
/// bars a cell or two wide take their place in the default mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shapes {
    /// rotated rectangles and triangles: the bake-off's choice, scoring
    /// next to triangles alone and the user's "rectangle/triangle patches";
    /// with thin bars once a fit has blocked in its areas
    /// ([`geometrize::BARS_FROM`]), which keep a stained-glass picture's
    /// lead lines and a drawing's outlines (brickloft-notes/canvas109/bars)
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
    /// The shape types it fits with (see [`geometrize::KINDS`]).
    pub fn types(self) -> u32 {
        match self {
            Shapes::RotatedRectanglesTriangles => geometrize::ROTATED_RECTANGLE | geometrize::TRIANGLE | geometrize::BAR,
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
            Shapes::RotatedRectanglesTriangles => "Rotated rectangles + triangles + bars",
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
    /// as a Canvas starts: Pixels in blocks of one microbrick, and opaque.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Canvas, table CanvasTable, new is "for a canvas the editor starts" {
        /// How finely Geometrize fits the picture: how many shapes it is
        /// fitted with for each part of the face's width
        /// ([`super::patches::shapes_for`]), a quarter more each step, so
        /// that a Detail looks as fine on a small face as on a large one
        /// (the user, 2026-11-24, after a face 34 across at about 290
        /// shapes looked "like a busy mosaic"). Pixels has its own
        /// [`Canvas::block`] (the user's choice of 2026-11-24): a slider of
        /// blocks gives the size as it is, where a Detail had to be turned
        /// into one.
        detail: whole(0, super::patches::MOST_DETAIL) = 12 => {
            label: "Detail",
            help: "Geometrize: how many flat-colour shapes the picture is made of, for the size of the face, so that a Detail looks as fine on a small face as on a large one. A quarter more shapes each step up. More shapes follow the picture more closely, its thin lines among them, and take longer to make the first time.",
            mcp: "read for `geometrize` only: how many flat-colour shapes the picture is fitted with, for the face's size: 20 * 1.25^detail shapes for each 100 microbricks of the face's width (the root of its area; about 290 at 12 on a face 100 across, about 100 at 34 across), at least 8 and at most 5000",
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
            help: "Pixels: the picture in square blocks of one colour each, the mean of the picture it covers; Block size sets their size. Geometrize: the picture redrawn as flat-colour shapes, laid as patches whose edges are cut on the slant with ramps and wedges; Shapes chooses which shapes, and Detail how many.",
            mcp: "`pixels`, square blocks each the picture's mean colour over it (block sets their size), or `geometrize`, the picture fitted with flat-colour shapes (see shapes) laid as patches cut on the slant",
        }
        /// The shapes a Geometrize fit is made of (see [`Shapes`]); Pixels
        /// takes no notice of it.
        shapes: word(Shapes, SHAPES) = Shapes::RotatedRectanglesTriangles => {
            label: "Shapes",
            help: "Which shapes Geometrize redraws the picture with: rotated rectangles and triangles, with thin bars for its lines once the first 100 shapes have blocked in its areas (the default, crisp and close to the picture); one kind alone; or all six of the library's. Ellipses and circles read as soft blobs; rectangles alone lose slanted edges.",
            mcp: "read for `geometrize` only: the shapes the picture is fitted with, `rotated_rectangles_triangles` (with thin bars for its lines from the 100th shape on), `triangles`, `rectangles`, `rotated_rectangles`, `ellipses`, `rotated_ellipses`, `circles` or `all` (the library's six)",
        }
        /// The size of Pixels' square blocks, in cells (the user's choice,
        /// 2026-11-24, in place of a Detail that set it): 1, every cell its
        /// own pixel, to [`super::picture::MOST_BLOCK`], a step a cell.
        /// Geometrize takes no notice of it.
        block: whole(1, super::picture::MOST_BLOCK) = 1 => {
            label: "Block size",
            unit: "microbricks",
            help: "Pixels: how wide each square block of one colour is, in microbricks. At 1 every microbrick is its own colour; larger blocks give a coarser picture. The blocks are centred on the face, so a block cut by the face's edge is cut alike on both sides.",
            mcp: "read for `pixels` only: how wide each square block of one colour is, in microbricks (1, every microbrick its own colour, to 21); the blocks are centred on the face",
        }
    }
}
