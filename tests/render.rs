use cinderhold::material::Material;
use cinderhold::png;
use cinderhold::render::{self, Face, BACKGROUND};
use cinderhold::World;

fn pixel_of(w: &World, k: usize, p: (f64, f64, f64)) -> (usize, usize) {
    let (u, v) = render::project(w, k, p);
    (u.floor() as usize, v.floor() as usize)
}

#[test]
fn nearer_voxel_hides_the_one_behind() {
    let k = 4;
    let mut w = World::new(32, 32, 32, 0).unwrap();
    w.set(10, 10, 10, Material::Stone);
    w.set(11, 11, 11, Material::Sand);
    // Both voxel centres lie on one viewing ray.
    let a = pixel_of(&w, k, (10.5, 10.5, 10.5));
    let b = pixel_of(&w, k, (11.5, 11.5, 11.5));
    assert_eq!(a, b);
    let hit = render::cast(&w, k, a.0, a.1).unwrap();
    assert_eq!((hit.material, hit.voxel), (Material::Sand, (11, 11, 11)));
    w.set(11, 11, 11, Material::Air);
    let hit = render::cast(&w, k, a.0, a.1).unwrap();
    assert_eq!((hit.material, hit.voxel), (Material::Stone, (10, 10, 10)));
}

#[test]
fn each_visible_face_is_hit_and_shaded() {
    let k = 8;
    let mut w = World::new(32, 32, 32, 0).unwrap();
    w.set(10, 10, 10, Material::Stone);
    let face_at = |p| {
        let (x, y) = pixel_of(&w, k, p);
        render::cast(&w, k, x, y).unwrap()
    };
    let top = face_at((10.5, 10.5, 11.0));
    let east = face_at((11.0, 10.5, 10.5));
    let south = face_at((10.5, 11.0, 10.5));
    assert_eq!((top.face, east.face, south.face), (Face::Top, Face::East, Face::South));
    let lum = |h| render::shade(&h).iter().map(|&c| c as u32).sum::<u32>();
    assert!(lum(top) > lum(east) && lum(east) > lum(south));
}

#[test]
fn empty_world_is_background_and_floor_fills_the_diamond() {
    let k = 4;
    let mut w = World::new(16, 16, 16, 0).unwrap();
    let img = render::render(&w, k);
    assert_eq!((img.width, img.height), render::image_size(&w, k));
    assert!(img.rgb.chunks(3).all(|p| p == BACKGROUND));
    w.fill((0, 16), (0, 16), (0, 1), Material::Stone);
    let img = render::render(&w, k);
    // Centre of the floor's top face.
    let (x, y) = pixel_of(&w, k, (8.0, 8.0, 1.0));
    assert_ne!(img.pixel(x, y), BACKGROUND);
    // Top-left corner of the image is outside the diamond.
    assert_eq!(img.pixel(0, 0), BACKGROUND);
}

/// Decode our own PNG (stored blocks only) and compare the pixels.
#[test]
fn png_round_trip() {
    let (wd, ht) = (70usize, 300usize); // more than one 64 KiB stored block
    let rgb: Vec<u8> = (0..wd * ht * 3).map(|i| (i * 7 % 251) as u8).collect();
    let file = png::encode_rgb(wd, ht, &rgb);
    assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n");
    // Walk the chunks and check every CRC.
    let mut pos = 8;
    let mut idat = Vec::new();
    while pos < file.len() {
        let len = u32::from_be_bytes(file[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &file[pos + 4..pos + 8];
        let data = &file[pos + 8..pos + 8 + len];
        let crc = u32::from_be_bytes(file[pos + 8 + len..pos + 12 + len].try_into().unwrap());
        assert_eq!(png::crc32(&file[pos + 4..pos + 8 + len]), crc);
        if kind == b"IHDR" {
            assert_eq!(u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize, wd);
            assert_eq!(u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize, ht);
        }
        if kind == b"IDAT" {
            idat.extend_from_slice(data);
        }
        pos += 12 + len;
    }
    // zlib header, stored blocks, Adler-32.
    let mut raw = Vec::new();
    let mut p = 2;
    loop {
        let last = idat[p] & 1 == 1;
        let len = u16::from_le_bytes([idat[p + 1], idat[p + 2]]) as usize;
        raw.extend_from_slice(&idat[p + 5..p + 5 + len]);
        p += 5 + len;
        if last {
            break;
        }
    }
    assert_eq!(png::adler32(&raw), u32::from_be_bytes(idat[p..p + 4].try_into().unwrap()));
    let pixels: Vec<u8> = raw.chunks(wd * 3 + 1).flat_map(|row| row[1..].to_vec()).collect();
    assert_eq!(pixels, rgb);
}
