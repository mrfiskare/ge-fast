// SPDX-License-Identifier: GPL-3.0-or-later
//! Emit guest RAM for the standalone GE frontend runner.

use ge_fast::{build_cubes_scene, build_indexed_grid_scene};
use std::{env, fs, io};

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let scene = match args
        .first()
        .and_then(|s| s.to_str())
        .filter(|_| args.len() == 2)
    {
        Some("fps60") => build_cubes_scene("fps60", 16, 1),
        Some("heavy") => build_cubes_scene("heavy", 64, 1),
        Some("grid16") => build_indexed_grid_scene("grid16", 16),
        _ => {
            return Err(io::Error::other(
                "usage: ge-fast-workload {fps60|heavy|grid16} OUTPUT",
            ))
        }
    };
    fs::write(&args[1], &scene.ram)
}
