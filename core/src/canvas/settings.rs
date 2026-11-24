//! The Canvas's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).

use crate::settings::settings;

settings! {
    /// How a picture is laid on a form's flat faces. Not given, a setting is
    /// as a Canvas starts: Detail 16, and opaque.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Canvas, table CanvasTable, new is "for a canvas the editor starts" {
        /// How much of the picture's colour the faces keep (see
        /// [`super::pixels::joined_within`]): at the top, every cell its own
        /// colour, the mean of the picture it covers; each step down joins
        /// neighbouring cells a hundredth further apart in Oklab into one
        /// piece of their mean colour. The user asked for it (2026-11-23: "It
        /// should have a sensitivity slider"), with higher meaning finer ("the
        /// highest detail level ... should basically be the maximum fidelity
        /// representation of the colours and contours in the input image"),
        /// and named it Detail. It starts at 16, joining only colours under
        /// 0.04 apart, twice the least difference the eye sees: faithful
        /// first, with a photograph's grain and a generated picture's soft
        /// shading joined (see docs/features.md for the pictures it was
        /// chosen from).
        detail: whole(0, super::pixels::MOST_DETAIL) = 16 => {
            label: "Detail",
            help: "How finely the picture's colours are kept, 0 to 20. Higher keeps finer differences in colour; at the top every cell keeps its own colour, the mean of the picture it covers. Lower joins neighbouring cells of near colours into fewer, larger pieces of one colour. A larger face keeps more of the picture: each cell covers less of it.",
            mcp: "how finely the picture's colours are kept: at 20 every cell keeps its own colour (the mean of the picture it covers), and each step down joins neighbouring cells whose colours are a hundredth further apart (in Oklab, a measure of how different two colours look) into one piece of their mean colour, up to 0.2 apart at 0",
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
    }
}
