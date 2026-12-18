//! The voxel grid, split into chunks that can sleep.
//!
//! Coordinates: x grows east, y grows south, z grows up. The space outside the
//! grid behaves as solid stone, so the world's edges form a closed container.

use anyhow::{bail, Result};

use crate::material::Material;

/// Edge length of a chunk in voxels.
pub const CHUNK: usize = 16;

pub struct World {
    sx: usize,
    sy: usize,
    sz: usize,
    cx: usize,
    cy: usize,
    cz: usize,
    cells: Vec<Material>,
    /// Chunks to visit in the current tick. A chunk is woken when any voxel
    /// within one step of it changes, including earlier in the same tick.
    pub(crate) active: Vec<bool>,
    /// Chunks to visit in the next tick.
    pub(crate) next_active: Vec<bool>,
    /// `stamp[i] == tick + 1` means voxel i already moved (or was displaced)
    /// in the current tick and must not move again.
    pub(crate) stamp: Vec<u64>,
    pub tick: u64,
    pub seed: u64,
}

impl World {
    /// An empty (all air) world. Every size must be a positive multiple of CHUNK.
    pub fn new(sx: usize, sy: usize, sz: usize, seed: u64) -> Result<Self> {
        for (name, v) in [("x", sx), ("y", sy), ("z", sz)] {
            if v == 0 || v % CHUNK != 0 {
                bail!("size {name} = {v} must be a positive multiple of {CHUNK}");
            }
        }
        let n = sx * sy * sz;
        let chunks = (sx / CHUNK) * (sy / CHUNK) * (sz / CHUNK);
        Ok(World {
            sx,
            sy,
            sz,
            cx: sx / CHUNK,
            cy: sy / CHUNK,
            cz: sz / CHUNK,
            cells: vec![Material::Air; n],
            active: vec![true; chunks],
            next_active: vec![false; chunks],
            stamp: vec![0; n],
            tick: 0,
            seed,
        })
    }

    pub fn size(&self) -> (usize, usize, usize) {
        (self.sx, self.sy, self.sz)
    }

    pub fn chunk_dims(&self) -> (usize, usize, usize) {
        (self.cx, self.cy, self.cz)
    }

    pub fn in_bounds(&self, x: i64, y: i64, z: i64) -> bool {
        x >= 0
            && y >= 0
            && z >= 0
            && (x as usize) < self.sx
            && (y as usize) < self.sy
            && (z as usize) < self.sz
    }

    #[inline]
    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.sy + y) * self.sx + x
    }

    /// Material at a position; outside the grid is stone.
    #[inline]
    pub fn get(&self, x: i64, y: i64, z: i64) -> Material {
        if self.in_bounds(x, y, z) {
            self.cells[self.index(x as usize, y as usize, z as usize)]
        } else {
            Material::Stone
        }
    }

    /// Set a voxel and wake the chunks around it.
    pub fn set(&mut self, x: usize, y: usize, z: usize, m: Material) {
        let i = self.index(x, y, z);
        if self.cells[i] != m {
            self.cells[i] = m;
            self.wake(x, y, z);
        }
    }

    /// Fill the half-open box [x0, x1) x [y0, y1) x [z0, z1), clipped to the grid.
    pub fn fill(&mut self, x: (usize, usize), y: (usize, usize), z: (usize, usize), m: Material) {
        for zz in z.0..z.1.min(self.sz) {
            for yy in y.0..y.1.min(self.sy) {
                for xx in x.0..x.1.min(self.sx) {
                    self.set(xx, yy, zz, m);
                }
            }
        }
    }

    pub fn cells(&self) -> &[Material] {
        &self.cells
    }

    pub(crate) fn swap(&mut self, a: usize, b: usize) {
        self.cells.swap(a, b);
    }

    #[inline]
    pub(crate) fn chunk_index(&self, cx: usize, cy: usize, cz: usize) -> usize {
        (cz * self.cy + cy) * self.cx + cx
    }

    /// Wake every chunk containing a voxel within one step of (x, y, z), for
    /// the rest of this tick and for the next one.
    pub(crate) fn wake(&mut self, x: usize, y: usize, z: usize) {
        let span = |v: usize, max: usize| {
            let lo = v.saturating_sub(1) / CHUNK;
            let hi = (v + 1).min(max - 1) / CHUNK;
            lo..=hi
        };
        for cz in span(z, self.sz) {
            for cy in span(y, self.sy) {
                for cx in span(x, self.sx) {
                    let c = self.chunk_index(cx, cy, cz);
                    self.active[c] = true;
                    self.next_active[c] = true;
                }
            }
        }
    }

    pub fn wake_all(&mut self) {
        self.active.iter_mut().for_each(|a| *a = true);
    }

    /// Number of chunks that will be visited in the next tick.
    pub fn active_chunks(&self) -> usize {
        self.active.iter().filter(|a| **a).count()
    }

    pub fn total_chunks(&self) -> usize {
        self.active.len()
    }

    /// Voxel count per material, indexed by `Material::index`.
    pub fn counts(&self) -> [usize; 6] {
        let mut c = [0usize; 6];
        for m in &self.cells {
            c[m.index()] += 1;
        }
        c
    }

    pub fn count(&self, m: Material) -> usize {
        self.counts()[m.index()]
    }

    /// FNV-1a over the size, the tick and every voxel. Two worlds with the
    /// same hash are, for all practical purposes, in the same state.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for v in [self.sx as u64, self.sy as u64, self.sz as u64, self.tick] {
            v.to_le_bytes().into_iter().for_each(&mut feed);
        }
        for m in &self.cells {
            feed(*m as u8);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_must_be_chunk_multiples() {
        assert!(World::new(16, 32, 48, 0).is_ok());
        assert!(World::new(20, 32, 48, 0).is_err());
        assert!(World::new(0, 32, 48, 0).is_err());
    }

    #[test]
    fn outside_is_stone() {
        let w = World::new(16, 16, 16, 0).unwrap();
        assert_eq!(w.get(0, 0, 0), Material::Air);
        assert_eq!(w.get(-1, 0, 0), Material::Stone);
        assert_eq!(w.get(0, 16, 0), Material::Stone);
        assert_eq!(w.get(0, 0, 16), Material::Stone);
    }

    #[test]
    fn set_wakes_neighbouring_chunks_only() {
        let mut w = World::new(64, 64, 32, 0).unwrap();
        w.active.iter_mut().for_each(|a| *a = false);
        // Voxel on the corner of four chunks in x/y and on a z boundary.
        w.set(16, 16, 16, Material::Sand);
        let mut woken = Vec::new();
        for cz in 0..2 {
            for cy in 0..4 {
                for cx in 0..4 {
                    if w.active[w.chunk_index(cx, cy, cz)] {
                        woken.push((cx, cy, cz));
                    }
                }
            }
        }
        assert_eq!(woken.len(), 8);
        assert!(woken.iter().all(|&(cx, cy, cz)| cx <= 1 && cy <= 1 && cz <= 1));
        // A voxel in the middle of a chunk wakes just that chunk.
        w.active.iter_mut().for_each(|a| *a = false);
        w.set(40, 40, 8, Material::Sand);
        assert_eq!(w.active_chunks(), 1);
    }

    #[test]
    fn hash_changes_with_content() {
        let mut w = World::new(16, 16, 16, 0).unwrap();
        let h0 = w.state_hash();
        w.set(3, 4, 5, Material::Water);
        assert_ne!(h0, w.state_hash());
        w.set(3, 4, 5, Material::Air);
        assert_eq!(h0, w.state_hash());
    }
}
