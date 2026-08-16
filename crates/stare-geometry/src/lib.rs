//! stare-geometry: hull coverage via HTM tree traversal.

pub mod convex;
pub mod geometry;
mod htm;

pub use convex::{convex_boundary, convex_interior, ConvexPolygon};
pub use geometry::Vec3;
