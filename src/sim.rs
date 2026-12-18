//! One fixed simulation step.
//!
//! Voxels are visited bottom-up (z ascending), in active chunks only. A loose
//! voxel moves at most one step per tick:
//!
//! * sand falls straight down into air or water; if blocked it slides
//!   diagonally down; when it sinks into water the water is pushed up;
//! * water falls into air, slides diagonally down, then spreads sideways.
//!
//! Which diagonal or sideways direction is tried first comes from
//! `rng::cell_bits(seed, tick, index)`, never from a shared generator.
//!
//! Skipping chunks is an optimisation only: `StepMode::Full` visits every chunk
//! and must give exactly the same world, tick for tick (tested).

use crate::material::Material;
use crate::rng::cell_bits;
use crate::world::{World, CHUNK};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepMode {
    /// Visit only chunks that were woken.
    Dirty,
    /// Visit every chunk (reference behaviour).
    Full,
}

const DOWN: (i64, i64, i64) = (0, 0, -1);
const DIAGONALS: [(i64, i64, i64); 4] = [(1, 0, -1), (0, 1, -1), (-1, 0, -1), (0, -1, -1)];
const SIDEWAYS: [(i64, i64, i64); 4] = [(1, 0, 0), (0, 1, 0), (-1, 0, 0), (0, -1, 0)];

/// Statistics of one step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepStats {
    pub chunks_visited: usize,
    pub moves: usize,
}

pub fn step(w: &mut World, mode: StepMode) -> StepStats {
    if mode == StepMode::Full {
        w.wake_all();
    }
    let mark = w.tick + 1;
    let (ccx, ccy, ccz) = w.chunk_dims();
    let mut stats = StepStats::default();
    let mut visited = vec![false; w.total_chunks()];

    for cz in 0..ccz {
        for z in cz * CHUNK..(cz + 1) * CHUNK {
            for cy in 0..ccy {
                for cx in 0..ccx {
                    let c = w.chunk_index(cx, cy, cz);
                    if !w.active[c] {
                        continue;
                    }
                    visited[c] = true;
                    for y in cy * CHUNK..(cy + 1) * CHUNK {
                        for x in cx * CHUNK..(cx + 1) * CHUNK {
                            let i = w.index(x, y, z);
                            if w.stamp[i] == mark {
                                continue;
                            }
                            let moved = match w.cells()[i] {
                                Material::Sand => step_sand(w, x, y, z, i, mark),
                                Material::Water => step_water(w, x, y, z, i, mark),
                                _ => false,
                            };
                            if moved {
                                stats.moves += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    stats.chunks_visited = visited.iter().filter(|v| **v).count();
    let n = w.total_chunks();
    w.active = std::mem::replace(&mut w.next_active, vec![false; n]);
    w.tick += 1;
    stats
}

fn rotated(dirs: &[(i64, i64, i64); 4], r: u64) -> [(i64, i64, i64); 4] {
    let k = (r % 4) as usize;
    [dirs[k], dirs[(k + 1) % 4], dirs[(k + 2) % 4], dirs[(k + 3) % 4]]
}

fn step_sand(w: &mut World, x: usize, y: usize, z: usize, i: usize, mark: u64) -> bool {
    let sinks = |m: Material| m == Material::Air || m == Material::Water;
    if try_move(w, (x, y, z), i, DOWN, mark, sinks) {
        return true;
    }
    let r = cell_bits(w.seed, w.tick, i);
    rotated(&DIAGONALS, r)
        .into_iter()
        .any(|d| try_move(w, (x, y, z), i, d, mark, sinks))
}

fn step_water(w: &mut World, x: usize, y: usize, z: usize, i: usize, mark: u64) -> bool {
    let air = |m: Material| m == Material::Air;
    if try_move(w, (x, y, z), i, DOWN, mark, air) {
        return true;
    }
    let r = cell_bits(w.seed, w.tick, i);
    if rotated(&DIAGONALS, r)
        .into_iter()
        .any(|d| try_move(w, (x, y, z), i, d, mark, air))
    {
        return true;
    }
    rotated(&SIDEWAYS, r >> 8)
        .into_iter()
        .any(|d| try_move(w, (x, y, z), i, d, mark, air))
}

/// Swap the voxel at `from` with its neighbour in direction `d` if the
/// neighbour's material passes `accepts`. Both voxels are stamped and the
/// chunks around both are woken.
fn try_move(
    w: &mut World,
    from: (usize, usize, usize),
    i: usize,
    d: (i64, i64, i64),
    mark: u64,
    accepts: impl Fn(Material) -> bool,
) -> bool {
    let (x, y, z) = (from.0 as i64 + d.0, from.1 as i64 + d.1, from.2 as i64 + d.2);
    if !w.in_bounds(x, y, z) || !accepts(w.get(x, y, z)) {
        return false;
    }
    let (x, y, z) = (x as usize, y as usize, z as usize);
    let j = w.index(x, y, z);
    w.swap(i, j);
    w.stamp[i] = mark;
    w.stamp[j] = mark;
    w.wake(from.0, from.1, from.2);
    w.wake(x, y, z);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_falls_one_voxel_per_tick() {
        let mut w = World::new(16, 16, 16, 1).unwrap();
        w.set(5, 5, 10, Material::Sand);
        step(&mut w, StepMode::Dirty);
        assert_eq!(w.get(5, 5, 9), Material::Sand);
        assert_eq!(w.get(5, 5, 10), Material::Air);
        for _ in 0..20 {
            step(&mut w, StepMode::Dirty);
        }
        assert_eq!(w.get(5, 5, 0), Material::Sand);
    }

    #[test]
    fn sand_sinks_through_water_and_lifts_it() {
        let mut w = World::new(16, 16, 16, 1).unwrap();
        w.fill((0, 16), (0, 16), (0, 1), Material::Stone);
        w.set(5, 5, 1, Material::Water);
        w.set(5, 5, 2, Material::Sand);
        // Wall the water in so it cannot run off sideways.
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (x, y) = ((5 + dx) as usize, (5 + dy) as usize);
            w.fill((x, x + 1), (y, y + 1), (1, 4), Material::Stone);
        }
        step(&mut w, StepMode::Dirty);
        assert_eq!(w.get(5, 5, 1), Material::Sand);
        assert_eq!(w.get(5, 5, 2), Material::Water);
    }

    #[test]
    fn a_voxel_moves_once_per_tick() {
        // Water pushed up by sinking sand is stamped: it must not spread
        // sideways in the same tick, even though air is free next to it.
        let mut w = World::new(16, 16, 16, 3).unwrap();
        w.fill((0, 16), (0, 16), (0, 1), Material::Stone);
        // The water sits in a one-voxel pit, so it can only move once the
        // sand has pushed it up to z = 2, where air is free all around.
        w.fill((0, 16), (0, 16), (1, 2), Material::Stone);
        w.set(8, 8, 1, Material::Water);
        w.set(8, 8, 2, Material::Sand);
        let s = step(&mut w, StepMode::Dirty);
        assert_eq!(s.moves, 1);
        assert_eq!(w.get(8, 8, 2), Material::Water);
    }

    #[test]
    fn settled_world_goes_to_sleep() {
        let mut w = World::new(32, 32, 32, 1).unwrap();
        w.fill((0, 32), (0, 32), (0, 1), Material::Stone);
        w.fill((10, 14), (10, 14), (5, 9), Material::Sand);
        for _ in 0..200 {
            step(&mut w, StepMode::Dirty);
        }
        assert_eq!(w.active_chunks(), 0);
        let s = step(&mut w, StepMode::Dirty);
        assert_eq!(s, StepStats { chunks_visited: 0, moves: 0 });
    }
}
