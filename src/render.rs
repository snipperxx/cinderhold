//! CPU-only isometric renderer.
//!
//! Projection (2:1 isometric, `k` pixels per voxel unit):
//!
//! ```text
//! u = (x - y) * k            + sy * k
//! v = (x + y) * k / 2 - z * k + sz * k
//! ```
//!
//! Every point on the line p + s * (1, 1, 1) maps to the same pixel, so the
//! viewer looks along (-1, -1, -1). For each pixel one ray is cast from the
//! viewer's side of the grid and stepped voxel by voxel (Amanatides & Woo);
//! the first non-air voxel gives the colour. Occlusion is therefore exact,
//! with no sorting and no depth buffer.

use crate::material::Material;
use crate::rng;
use crate::world::World;

/// Which face of a voxel a ray entered through. The viewer only ever sees
/// the top and the two faces turned toward +x and +y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    East,  // +x
    South, // +y
    Top,   // +z
}

impl Face {
    fn shade(self) -> f32 {
        match self {
            Face::Top => 1.0,
            Face::East => 0.78,
            Face::South => 0.62,
        }
    }

    fn from_axis(a: usize) -> Face {
        match a {
            0 => Face::East,
            1 => Face::South,
            _ => Face::Top,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub material: Material,
    pub face: Face,
    pub voxel: (usize, usize, usize),
}

pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Row-major RGB, 3 bytes per pixel.
    pub rgb: Vec<u8>,
}

impl Image {
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

pub const BACKGROUND: [u8; 3] = [22, 24, 28];

/// Image size for a world at `k` pixels per voxel unit.
pub fn image_size(w: &World, k: usize) -> (usize, usize) {
    let (sx, sy, sz) = w.size();
    ((sx + sy) * k, ((sx + sy) / 2 + sz) * k)
}

/// Pixel position of a world point (useful for tests and picking).
pub fn project(w: &World, k: usize, p: (f64, f64, f64)) -> (f64, f64) {
    let (_, sy, sz) = w.size();
    let k = k as f64;
    let u = (p.0 - p.1) * k + sy as f64 * k;
    let v = (p.0 + p.1) * k / 2.0 - p.2 * k + sz as f64 * k;
    (u, v)
}

/// Cast the ray through pixel (px, py) and return the first solid voxel.
pub fn cast(w: &World, k: usize, px: usize, py: usize) -> Option<Hit> {
    let (sx, sy, sz) = w.size();
    let kf = k as f64;
    // Sample the pixel centre, nudged by tiny different amounts in u and v so
    // that rays do not run exactly along voxel edges.
    let u = px as f64 + 0.5 + 1.3e-4 - sy as f64 * kf;
    let v = py as f64 + 0.5 + 0.7e-4 - sz as f64 * kf;
    // Base point on the plane z = 0: x - y = u/k, x + y = 2v/k.
    let d = u / kf;
    let s = 2.0 * v / kf;
    let b = [(s + d) / 2.0, (s - d) / 2.0, 0.0];
    let size = [sx as f64, sy as f64, sz as f64];
    // Points b + t(1,1,1) inside the box: t in [t_lo, t_hi].
    let t_hi = (0..3).map(|a| size[a] - b[a]).fold(f64::INFINITY, f64::min);
    let t_lo = (0..3).map(|a| -b[a]).fold(f64::NEG_INFINITY, f64::max);
    if t_hi <= t_lo {
        return None;
    }
    // Entry face: the axis whose upper bound limits t_hi.
    let mut axis = (0..3)
        .min_by(|&a, &c| (size[a] - b[a]).total_cmp(&(size[c] - b[c])))
        .unwrap();
    let p = [b[0] + t_hi, b[1] + t_hi, b[2] + t_hi];
    let mut vox = [0i64; 3];
    let mut next = [0f64; 3]; // ray length until the next lower boundary per axis
    for a in 0..3 {
        // Just inside the box, moving toward -inf on every axis.
        let inside = p[a] - 1e-9;
        vox[a] = inside.floor() as i64;
        if a == axis {
            vox[a] = size[a] as i64 - 1;
        }
        next[a] = p[a] - vox[a] as f64;
    }
    let span = t_hi - t_lo;
    loop {
        if vox.iter().any(|&c| c < 0) {
            return None;
        }
        let m = w.get(vox[0], vox[1], vox[2]);
        if m != Material::Air {
            return Some(Hit {
                material: m,
                face: Face::from_axis(axis),
                voxel: (vox[0] as usize, vox[1] as usize, vox[2] as usize),
            });
        }
        axis = (0..3).min_by(|&a, &c| next[a].total_cmp(&next[c])).unwrap();
        if next[axis] > span {
            return None;
        }
        vox[axis] -= 1;
        next[axis] += 1.0;
    }
}

/// Shaded colour of a hit.
pub fn shade(hit: &Hit) -> [u8; 3] {
    let base = hit.material.base_color();
    let (x, y, z) = hit.voxel;
    let g = 1.0 - hit.material.grain() / 2.0 + hit.material.grain() * rng::grain(x, y, z);
    let f = hit.face.shade() * g;
    base.map(|c| (c as f32 * f).round().clamp(0.0, 255.0) as u8)
}

/// Render the whole world at `k` pixels per voxel unit.
pub fn render(w: &World, k: usize) -> Image {
    let (width, height) = image_size(w, k);
    let mut rgb = Vec::with_capacity(width * height * 3);
    for py in 0..height {
        for px in 0..width {
            let c = cast(w, k, px, py).map(|h| shade(&h)).unwrap_or(BACKGROUND);
            rgb.extend_from_slice(&c);
        }
    }
    Image { width, height, rgb }
}
