//! People on Google's GNM (Apache License 2.0, see NOTICE): a body, a face and expressions learned from
//! scans of people, dressed by [`wundur_human`].
//!
//! GNM is only a bare shape: no skin's picture, no hair, no clothes, no animations. All of those are
//! made for Wundur's own body, which was laid on GNM's once (`tools/fit.py`). So that body is always
//! there, out of sight, in the shape of GNM's: it wears the clothes and is what clips move, and
//! GNM's skin is drawn in place of its own.
//!
//! Who somebody is, is said by the settings our own builder has. [`near`] finds the person of GNM's
//! closest to the body those make, and the sliders `gnm_face` and `gnm_body` say how much of what that
//! person lacks is kept.
//!
//! - [`data`]: the packed shapes, and which of our body's places goes with which of GNM's.
//! - [`moves`]: what a face can do: single moves in words, whole faces, and sounds.
//! - [`body`]: somebody turned into a model to draw.
//! - [`lashes`]: lashes, which turn over with their lids.
//! - [`light`]: the soft light on a drawn face.
//! - [`jaw`]: where the edge of a jaw is, and how distinct; [`line`]: what is drawn along it.
//! - [`throat`]: the skin between a jaw and a neck, how firm it is and how it goes with the head.
//! - [`seams`]: where the skin goes over an edge between two pieces of its picture.
//! - [`under`]: the skin kept under what they wear, and brows over it.
//! - [`export`]: them as a file for a game.

pub mod body;
pub mod data;
pub mod export;
pub mod jaw;
pub mod lashes;
pub mod light;
pub mod line;
pub mod moves;
pub mod near;
pub mod seams;
pub mod start;
pub mod throat;
pub mod under;

pub use body::Somebody;
pub use data::Gnm;
pub use moves::{Does, FACES, MOVES};
pub use start::{newcomer, taken_in};
