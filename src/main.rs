use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use cinderhold::material::Material;
use cinderhold::sim::{self, StepMode};
use cinderhold::{png, render, scenes};

#[derive(Parser)]
#[command(name = "cinderhold", about = "Fine-grained voxel sandbox: simulation and CPU renderer")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the built-in scenes.
    Scenes,
    /// Run a scene for a number of ticks and report its state.
    Run {
        #[arg(long, default_value = "hourglass")]
        scene: String,
        #[arg(long, default_value_t = 300)]
        ticks: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Print a status line every N ticks (0 = only at the end).
        #[arg(long, default_value_t = 50)]
        every: u64,
        /// Visit every chunk each tick instead of only woken ones.
        #[arg(long)]
        full: bool,
        /// Write the final frame to this PNG file.
        #[arg(long)]
        png: Option<PathBuf>,
        /// Also write a frame every `every` ticks into this folder.
        #[arg(long)]
        frames: Option<PathBuf>,
        /// Pixels per voxel unit.
        #[arg(long, default_value_t = 4)]
        scale: usize,
    },
}

fn status(w: &cinderhold::World) -> String {
    let c = w.counts();
    format!(
        "tick {:>6}  active chunks {:>4}/{:<4} sand {:>6} water {:>6}  hash {:016x}",
        w.tick,
        w.active_chunks(),
        w.total_chunks(),
        c[Material::Sand.index()],
        c[Material::Water.index()],
        w.state_hash()
    )
}

fn save(w: &cinderhold::World, scale: usize, path: &PathBuf) -> Result<()> {
    let img = render::render(w, scale);
    std::fs::write(path, png::encode_rgb(img.width, img.height, &img.rgb))
        .with_context(|| format!("writing {}", path.display()))
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Scenes => {
            for n in scenes::NAMES {
                println!("{n:<10} {}", scenes::describe(n));
            }
        }
        Cmd::Run { scene, ticks, seed, every, full, png, frames, scale } => {
            anyhow::ensure!(scale >= 2 && scale % 2 == 0, "--scale must be an even number >= 2");
            let mut w = scenes::build(&scene, seed)?;
            let mode = if full { StepMode::Full } else { StepMode::Dirty };
            if let Some(dir) = &frames {
                std::fs::create_dir_all(dir)?;
            }
            println!("{}", status(&w));
            let start = Instant::now();
            let mut visited = 0usize;
            for _ in 0..ticks {
                visited += sim::step(&mut w, mode).chunks_visited;
                if every > 0 && w.tick % every == 0 {
                    println!("{}", status(&w));
                    if let Some(dir) = &frames {
                        save(&w, scale, &dir.join(format!("{scene}-{:06}.png", w.tick)))?;
                    }
                }
            }
            let secs = start.elapsed().as_secs_f64();
            if every == 0 || ticks % every != 0 {
                println!("{}", status(&w));
            }
            println!(
                "{ticks} ticks in {secs:.3} s ({:.0} ticks/s), {:.1} chunks visited per tick",
                ticks as f64 / secs.max(1e-9),
                visited as f64 / ticks.max(1) as f64
            );
            if let Some(p) = &png {
                let t = Instant::now();
                save(&w, scale, p)?;
                println!("wrote {} in {:.3} s", p.display(), t.elapsed().as_secs_f64());
            }
        }
    }
    Ok(())
}
