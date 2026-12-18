//! Cinderhold: an isometric survival sandbox on a fine-grained voxel world.
//!
//! The world is a grid of small voxels, each holding one material. A fixed-step
//! simulation moves loose materials (sand falls and piles up, water flows and
//! levels out). Only chunks where something can change are updated, and the
//! result is bit-for-bit the same as updating every chunk. Frames are drawn on
//! the CPU by casting one ray per pixel through the grid.

pub mod material;
pub mod png;
pub mod render;
pub mod rng;
pub mod scenes;
pub mod sim;
pub mod world;

pub use material::Material;
pub use world::World;
