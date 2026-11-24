//! The Canvas's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).

use crate::settings::settings;

settings! {
    /// How a picture is laid on a form's flat faces. Not given, a setting is
    /// as a Canvas starts: Detail 16, and opaque.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Canvas, table CanvasTable, new is "for a canvas the editor starts" {
        /// How many flat-colour shapes the picture is fitted with (see
        /// [`super::patches::shapes_for`]): 20 at 0 and a quarter more each
        /// step, 1730 at 20. The user asked for a Detail slider (2026-11-23),
        /// higher meaning finer; with the picture fitted with shapes
        /// (2026-11-24), low gives bold large patches and high fine ones.
        /// The default was chosen from the pictures of
        /// brickloft-notes/canvas101 (see docs/features.md).
        detail: whole(0, super::pixels::MOST_DETAIL) = 12 => {
            label: "Detail",
            help: "How many flat-colour shapes the picture is made of, 0 to 20: 20 shapes at 0, a quarter more each step, about 1700 at 20. Low gives bold, large patches of colour; high gives finer ones that follow the picture more closely and take longer to make the first time.",
            mcp: "how many flat-colour shapes the picture is fitted with before it is laid in bricks: 20 at 0 and a quarter more each step (about 290 at 12, 1730 at 20); low gives bold large patches, high fine ones",
        }
        /// One picture for each face, where on (the user, 2026-11-24: "This
        /// could be a mode which lets you assign a different canvas image per
        /// face"): each face listed by the panel is given its own picture,
        /// kept while the face is gone in case it comes back. A face not yet
        /// given its own shows the form's picture. Off, every face shows the
        /// form's picture.
        per_face: flag = false => {
            label: "One picture per face",
            help: "Give each flat face its own picture. The faces the form has now are listed below; choose one, then generate a picture or drop a file for it. A face that grows too small to carry a picture keeps its picture for when it comes back. A face given none shows the form's picture.",
            mcp: "whether each flat face has its own picture (see get_workspace's canvas_picture faces, and open_canvas_image's face); a face given none shows the form's picture",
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
