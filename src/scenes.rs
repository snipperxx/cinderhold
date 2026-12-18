//! Small hand-built scenes for running and testing the simulation.

use anyhow::{bail, Result};

use crate::material::Material::*;
use crate::world::World;

pub const NAMES: [&str; 3] = ["hourglass", "flood", "sink"];

pub fn describe(name: &str) -> &'static str {
    match name {
        "hourglass" => "sand on a stone shelf runs through a hole and piles up below",
        "flood" => "a tall column of water collapses and floods a yard with a wooden shed",
        "sink" => "a block of sand drops into a shallow pool and pushes the water aside",
        _ => "",
    }
}

pub fn build(name: &str, seed: u64) -> Result<World> {
    match name {
        "hourglass" => hourglass(seed),
        "flood" => flood(seed),
        "sink" => sink(seed),
        _ => bail!("unknown scene {name:?}; known: {}", NAMES.join(", ")),
    }
}

fn ground(w: &mut World) {
    let (sx, sy, _) = w.size();
    w.fill((0, sx), (0, sy), (0, 1), Stone);
    w.fill((0, sx), (0, sy), (1, 2), Dirt);
}

/// 64 x 64 x 48: a shelf at z = 24 with a 2 x 2 hole, 24 x 24 x 8 sand on it.
fn hourglass(seed: u64) -> Result<World> {
    let mut w = World::new(64, 64, 48, seed)?;
    ground(&mut w);
    w.fill((16, 48), (16, 48), (24, 25), Stone);
    w.fill((31, 33), (31, 33), (24, 25), Air);
    w.fill((20, 44), (20, 44), (25, 33), Sand);
    Ok(w)
}

/// 64 x 64 x 32: a 16 x 16 x 24 water column in one corner, a shed in the middle.
fn flood(seed: u64) -> Result<World> {
    let mut w = World::new(64, 64, 32, seed)?;
    ground(&mut w);
    w.fill((4, 20), (4, 20), (2, 26), Water);
    // Shed: wooden walls with a door gap facing the water.
    w.fill((34, 50), (34, 50), (2, 8), Wood);
    w.fill((35, 49), (35, 49), (2, 8), Air);
    w.fill((34, 35), (40, 44), (2, 6), Air);
    Ok(w)
}

/// 64 x 64 x 32: a 4-deep pool across the floor, 16 x 16 x 8 sand above the middle.
fn sink(seed: u64) -> Result<World> {
    let mut w = World::new(64, 64, 32, seed)?;
    ground(&mut w);
    w.fill((0, 64), (0, 64), (2, 6), Water);
    w.fill((24, 40), (24, 40), (18, 26), Sand);
    Ok(w)
}
