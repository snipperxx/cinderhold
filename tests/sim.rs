use cinderhold::material::Material;
use cinderhold::scenes;
use cinderhold::sim::{step, StepMode};
use cinderhold::World;

/// Material counts never change: the grid edges are closed and moves are swaps.
#[test]
fn every_scene_conserves_material() {
    for name in scenes::NAMES {
        let mut w = scenes::build(name, 5).unwrap();
        let before = w.counts();
        for _ in 0..400 {
            step(&mut w, StepMode::Dirty);
        }
        assert_eq!(w.counts(), before, "scene {name}");
    }
}

#[test]
fn same_seed_same_world_different_seed_different_world() {
    let run = |seed| {
        let mut w = scenes::build("hourglass", seed).unwrap();
        for _ in 0..300 {
            step(&mut w, StepMode::Dirty);
        }
        w.state_hash()
    };
    assert_eq!(run(11), run(11));
    assert_ne!(run(11), run(12));
}

/// Sleeping chunks are an optimisation only: visiting every chunk must give
/// the same world after every single tick.
#[test]
fn dirty_chunks_match_full_update_tick_for_tick() {
    for name in scenes::NAMES {
        let mut a = scenes::build(name, 9).unwrap();
        let mut b = scenes::build(name, 9).unwrap();
        for t in 0..300 {
            step(&mut a, StepMode::Dirty);
            step(&mut b, StepMode::Full);
            assert_eq!(a.state_hash(), b.state_hash(), "scene {name}, tick {t}");
        }
    }
}

#[test]
fn dirty_update_skips_most_chunks() {
    let mut w = scenes::build("hourglass", 1).unwrap();
    let mut visited = 0;
    let ticks = 300;
    for _ in 0..ticks {
        visited += step(&mut w, StepMode::Dirty).chunks_visited;
    }
    let per_tick = visited as f64 / ticks as f64;
    assert!(per_tick < 0.5 * w.total_chunks() as f64, "{per_tick} of {}", w.total_chunks());
}

/// Sand comes to rest: no sand voxel has air below it, and the world sleeps.
#[test]
fn hourglass_settles() {
    let mut w = scenes::build("hourglass", 3).unwrap();
    let mut ticks = 0;
    while w.active_chunks() > 0 {
        step(&mut w, StepMode::Dirty);
        ticks += 1;
        assert!(ticks < 5_000, "still moving after 5000 ticks");
    }
    let (sx, sy, sz) = w.size();
    for z in 1..sz as i64 {
        for y in 0..sy as i64 {
            for x in 0..sx as i64 {
                if w.get(x, y, z) == Material::Sand {
                    assert_ne!(w.get(x, y, z - 1), Material::Air, "floating sand at {x},{y},{z}");
                }
            }
        }
    }
    // Some sand went through the hole and landed on the ground.
    assert!((0..sy as i64).any(|y| (0..sx as i64).any(|x| w.get(x, y, 2) == Material::Sand)));
}

/// Exactly one layer of water in a closed box ends up as a flat layer.
#[test]
fn water_finds_its_level() {
    let mut w = World::new(16, 16, 32, 4).unwrap();
    w.fill((0, 16), (0, 16), (0, 1), Material::Stone);
    w.fill((6, 10), (6, 10), (1, 17), Material::Water); // 4 x 4 x 16 = 256 = 16 x 16
    for _ in 0..3_000 {
        step(&mut w, StepMode::Dirty);
    }
    for y in 0..16 {
        for x in 0..16 {
            assert_eq!(w.get(x, y, 1), Material::Water, "gap at {x},{y}");
        }
    }
    assert_eq!(w.count(Material::Water), 256);
    // A full flat layer cannot move: the world goes to sleep.
    step(&mut w, StepMode::Dirty);
    assert_eq!(w.active_chunks(), 0);
}
