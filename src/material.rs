//! Materials a voxel can hold.

/// One voxel's content. Stored as one byte per voxel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Material {
    Air = 0,
    Stone = 1,
    Dirt = 2,
    Sand = 3,
    Water = 4,
    Wood = 5,
}

impl Material {
    pub const ALL: [Material; 6] = [
        Material::Air,
        Material::Stone,
        Material::Dirt,
        Material::Sand,
        Material::Water,
        Material::Wood,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Material::Air => "air",
            Material::Stone => "stone",
            Material::Dirt => "dirt",
            Material::Sand => "sand",
            Material::Water => "water",
            Material::Wood => "wood",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Base colour (sRGB) before face shading and per-voxel grain.
    pub fn base_color(self) -> [u8; 3] {
        match self {
            Material::Air => [0, 0, 0],
            Material::Stone => [112, 112, 108],
            Material::Dirt => [104, 78, 52],
            Material::Sand => [194, 170, 112],
            Material::Water => [58, 96, 140],
            Material::Wood => [120, 84, 50],
        }
    }

    /// How much the per-voxel grain may vary the colour (0 = flat).
    pub fn grain(self) -> f32 {
        match self {
            Material::Water => 0.05,
            Material::Sand => 0.12,
            _ => 0.18,
        }
    }
}
