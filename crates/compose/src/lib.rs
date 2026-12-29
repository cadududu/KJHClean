//! The drawing side of the shell. Containers live in the system compositor, which animates
//! them on its own; what is inside them is painted with Direct2D only when it changes.
pub mod bend;
pub mod effect;
pub mod gfx;
pub mod glass;
pub mod line;
pub mod painter;
pub mod parts;
pub mod play;
pub mod thumbs;

pub use bend::Bend;
pub use gfx::{Gfx, Layer};
pub use glass::{Backdrop, Finish, Glass, GlassStyle, Shape};
pub use painter::{Align, Bitmap, Painter, TextStyle};
pub use thumbs::{has_picture, Thumbs};
