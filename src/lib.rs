// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic synthetic GE workload generators, timing helpers, and
//! equivalence checks for profiling and verifying `ge-gxm` optimizations.

use std::time::{Duration, Instant};

pub const RAM_BASE: u32 = 0x0800_0000;
pub const VRAM_BASE: u32 = 0x0400_0000;
pub const LIST_OFFSET: usize = 0x0000_0000;
pub const VERTS_OFFSET: usize = 0x0004_0000;
pub const INDICES_OFFSET: usize = 0x0005_0000;
pub const TEX_OFFSET: usize = 0x0006_0000;
pub const RAM_SIZE: usize = 0x0010_0000;

#[inline]
pub fn cmd(op: u8, data: u32) -> u32 {
    (u32::from(op) << 24) | (data & 0x00FF_FFFF)
}

#[inline]
pub fn cmd_f24(op: u8, val: f32) -> u32 {
    cmd(op, val.to_bits() >> 8)
}

/// A self-contained synthetic PSP GE scene residing in flat guest RAM.
#[derive(Clone)]
pub struct SyntheticScene {
    pub name: &'static str,
    pub ram: Vec<u8>,
    pub list_pc: u32,
    pub expected_draws: usize,
    pub expected_tris: usize,
}

impl SyntheticScene {
    fn write_u32(&mut self, offset: usize, value: u32) {
        self.ram[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn write_words(&mut self, offset: usize, words: &[u32]) {
        for (i, &w) in words.iter().enumerate() {
            self.write_u32(offset + i * 4, w);
        }
    }

    fn write_f32(&mut self, offset: usize, value: f32) {
        self.write_u32(offset, value.to_bits());
    }
}

fn push_identity_matrix(list: &mut Vec<u32>, num_op: u8, data_op: u8, cols: usize, rows: usize) {
    list.push(cmd(num_op, 0));
    for r in 0..rows {
        for c in 0..cols {
            let v = if r == c { 1.0f32 } else { 0.0f32 };
            list.push(cmd_f24(data_op, v));
        }
    }
}

fn push_perspective(list: &mut Vec<u32>, fovy_deg: f32, aspect: f32, near: f32, far: f32) {
    let f = 1.0f32 / (fovy_deg.to_radians() * 0.5).tan();
    let m = [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        (far + near) / (near - far),
        -1.0,
        0.0,
        0.0,
        (2.0 * far * near) / (near - far),
        0.0,
    ];
    list.push(cmd(0x3e, 0));
    for &v in &m {
        list.push(cmd_f24(0x3f, v));
    }
}

fn push_model_rot_trans(list: &mut Vec<u32>, tx: f32, ty: f32, tz: f32, rx: f32, ry: f32) {
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    // Ry * Rx matching simple spinning cube transform.
    let m = [
        cy,
        0.0,
        -sy,
        sx * sy,
        cx,
        sx * cy,
        cx * sy,
        -sx,
        cx * cy,
        tx,
        ty,
        tz,
    ];
    list.push(cmd(0x3a, 0));
    for &v in &m {
        list.push(cmd_f24(0x3b, v));
    }
}

/// Builds a scene matching `ge-bench/device/scene/main.c` (`cubes = 16` for
/// `fps60`, `cubes = 64` for `heavy`): 64×64 RGBA8888 checkerboard texture,
/// linear-filtered modulate, depth test GEQUAL, 36 vertices (12 triangles) per cube.
pub fn build_cubes_scene(name: &'static str, cubes: usize, frame: u32) -> SyntheticScene {
    assert!((1..=64).contains(&cubes));
    let mut scene = SyntheticScene {
        name,
        ram: vec![0u8; RAM_SIZE],
        list_pc: RAM_BASE + LIST_OFFSET as u32,
        expected_draws: cubes,
        expected_tris: cubes * 12,
    };

    // 64x64 RGBA8888 checkerboard texture.
    for i in 0..(64 * 64) {
        let color = if ((i ^ (i >> 6)) & 8) != 0 {
            0xFFFF_FFFF
        } else {
            0xFF40_4040
        };
        scene.write_u32(TEX_OFFSET + i * 4, color);
    }

    // Cube vertices: { float u, v; u32 color; float x, y, z; } (24 bytes each, 36 verts).
    const CORNER: [[i32; 2]; 6] = [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]];
    const SHADE: [u32; 6] = [
        0xFFFF_FFFF,
        0xFFC0_C0C0,
        0xFF80_C0FF,
        0xFFC0_80FF,
        0xFF80_FFC0,
        0xFFFF_C080,
    ];
    let mut off = VERTS_OFFSET;
    for face in 0..6 {
        let c = if (face & 1) != 0 { 1.0f32 } else { -1.0f32 };
        for corner in &CORNER {
            let a = (corner[0] * 2 - 1) as f32;
            let b = (corner[1] * 2 - 1) as f32;
            let mut p = [0.0f32; 3];
            p[face / 2] = c;
            p[(face / 2 + 1) % 3] = a;
            p[(face / 2 + 2) % 3] = b;
            scene.write_f32(off, corner[0] as f32);
            scene.write_f32(off + 4, corner[1] as f32);
            scene.write_u32(off + 8, SHADE[face]);
            scene.write_f32(off + 12, p[0]);
            scene.write_f32(off + 16, p[1]);
            scene.write_f32(off + 20, p[2]);
            off += 24;
        }
    }

    let tex_addr = RAM_BASE + TEX_OFFSET as u32;
    let vtx_addr = RAM_BASE + VERTS_OFFSET as u32;
    let mut list = Vec::with_capacity(cubes * 20 + 64);

    // Initial state matching `sceGuInit` + `draw_ge`.
    list.extend([
        cmd(0x9c, 0x000000),
        cmd(0x9d, 0x040200),
        cmd(0xd2, 3),
        cmd(0x9e, 0x110000),
        cmd(0x9f, 0x040200),
        cmd(0x15, 0),
        cmd(0x16, (271 << 10) | 479),
        cmd(0xd4, 0),
        cmd(0xd5, (271 << 10) | 479),
        cmd(0xd6, 0),
        cmd(0xd7, 65535),
        cmd_f24(0x42, 240.0),
        cmd_f24(0x43, -136.0),
        cmd_f24(0x44, 32767.5),
        cmd_f24(0x45, 2048.0),
        cmd_f24(0x46, 2048.0),
        cmd_f24(0x47, 32767.5),
        cmd(0x4c, (2048 - 240) * 16),
        cmd(0x4d, (2048 - 136) * 16),
        cmd(0x23, 1), // DEPTH_TEST
        cmd(0xde, 7), // GEQUAL
        cmd(0x1e, 1), // TEXTURE_ENABLE
        cmd(0x1c, 1), // CLIP_ENABLE
        cmd(0x50, 1), // SHADE_MODE SMOOTH
        cmd(0x10, (tex_addr >> 8) & 0x0F_0000),
        cmd(0xa0, tex_addr & 0x00FF_FFFF),
        cmd(0xa8, ((tex_addr >> 8) & 0x0F_0000) | 64),
        cmd(0xb8, (6 << 8) | 6), // 64x64
        cmd(0xc2, 0),            // non-swizzled
        cmd(0xc3, 3),            // RGBA8888
        cmd(0xc6, 0x0101),       // LINEAR / LINEAR
        cmd(0xc7, 0x0101),       // CLAMP / CLAMP
        cmd(0xc9, 0x0000),       // MODULATE, RGB
        cmd(0xcb, 0),            // TEXFLUSH
    ]);
    push_perspective(&mut list, 60.0, 16.0 / 9.0, 1.0, 200.0);
    push_identity_matrix(&mut list, 0x3c, 0x3d, 3, 4);

    // Vertex format: TEX_32F (3) | COL_8888 (7<<2) | POS_32F (3<<7) = 0x19F.
    let vtype = 0x0000_019F;
    list.push(cmd(0x12, vtype));
    list.push(cmd(0x10, (vtx_addr >> 8) & 0x0F_0000));

    let cols = if cubes > 16 { 16 } else { 8 };
    let rows = cubes.div_ceil(cols);
    let spacing = 4.0f32;
    for i in 0..cubes {
        let tx = ((i % cols) as f32 - (cols - 1) as f32 * 0.5) * spacing;
        let ty = ((i / cols) as f32 - (rows - 1) as f32 * 0.5) * spacing;
        let tz = if cubes > 16 { -35.0 } else { -18.0 };
        let angle = ((frame % 360) as f32 + (i * 7) as f32) * (std::f32::consts::PI / 180.0);
        push_model_rot_trans(&mut list, tx, ty, tz, angle, angle * 2.0);
        // A nonindexed PRIM advances VADDR. Each cube shares the same mesh.
        list.push(cmd(0x01, vtx_addr & 0x00FF_FFFF));
        list.push(cmd(0x04, (3 << 16) | 36));
    }
    list.push(cmd(0x0f, 0));
    list.push(cmd(0x0c, 0));
    scene.write_words(LIST_OFFSET, &list);
    scene
}

/// Builds an indexed 3D grid mesh exercising shared-vertex cache reuse (U16 indices).
pub fn build_indexed_grid_scene(name: &'static str, grid: usize) -> SyntheticScene {
    assert!(
        (1..=51).contains(&grid),
        "vertex block must fit before the index block"
    );
    let mut scene = SyntheticScene {
        name,
        ram: vec![0u8; RAM_SIZE],
        list_pc: RAM_BASE + LIST_OFFSET as u32,
        expected_draws: 1,
        expected_tris: grid * grid * 2,
    };
    for i in 0..(64 * 64) {
        let color = if ((i ^ (i >> 6)) & 8) != 0 {
            0xFFFF_FFFF
        } else {
            0xFF30_60C0
        };
        scene.write_u32(TEX_OFFSET + i * 4, color);
    }
    let stride_v = grid + 1;
    let mut voff = VERTS_OFFSET;
    for y in 0..stride_v {
        for x in 0..stride_v {
            let fx = (x as f32 / grid as f32) * 2.0 - 1.0;
            let fy = (y as f32 / grid as f32) * 2.0 - 1.0;
            scene.write_f32(voff, x as f32 / grid as f32);
            scene.write_f32(voff + 4, y as f32 / grid as f32);
            scene.write_u32(voff + 8, 0xFFFF_FFFF);
            scene.write_f32(voff + 12, fx * 8.0);
            scene.write_f32(voff + 16, fy * 5.0);
            scene.write_f32(voff + 20, -10.0);
            voff += 24;
        }
    }
    let mut ioff = INDICES_OFFSET;
    let mut count = 0u32;
    for y in 0..grid {
        for x in 0..grid {
            let i0 = (y * stride_v + x) as u16;
            let i1 = i0 + 1;
            let i2 = i0 + stride_v as u16;
            let i3 = i2 + 1;
            for idx in [i0, i1, i3, i0, i3, i2] {
                scene.ram[ioff..ioff + 2].copy_from_slice(&idx.to_le_bytes());
                ioff += 2;
                count += 1;
            }
        }
    }
    let tex_addr = RAM_BASE + TEX_OFFSET as u32;
    let vtx_addr = RAM_BASE + VERTS_OFFSET as u32;
    let idx_addr = RAM_BASE + INDICES_OFFSET as u32;
    let mut list = vec![
        cmd(0x9c, 0x000000),
        cmd(0x9d, 0x040200),
        cmd(0xd2, 3),
        cmd(0x9e, 0x110000),
        cmd(0x9f, 0x040200),
        cmd(0x15, 0),
        cmd(0x16, (271 << 10) | 479),
        cmd(0xd4, 0),
        cmd(0xd5, (271 << 10) | 479),
        cmd(0xd6, 0),
        cmd(0xd7, 65535),
        cmd_f24(0x42, 240.0),
        cmd_f24(0x43, -136.0),
        cmd_f24(0x44, 32767.5),
        cmd_f24(0x45, 2048.0),
        cmd_f24(0x46, 2048.0),
        cmd_f24(0x47, 32767.5),
        cmd(0x4c, (2048 - 240) * 16),
        cmd(0x4d, (2048 - 136) * 16),
        cmd(0x23, 1),
        cmd(0xde, 7),
        cmd(0x1e, 1),
        cmd(0x1c, 1),
        cmd(0x50, 1),
        cmd(0xa0, tex_addr & 0x00FF_FFFF),
        cmd(0xa8, ((tex_addr >> 8) & 0x0F_0000) | 64),
        cmd(0xb8, (6 << 8) | 6),
        cmd(0xc3, 3),
        cmd(0xc6, 0x0101),
        cmd(0xc7, 0x0101),
        cmd(0xc9, 0x0000),
        cmd(0xcb, 0),
    ];
    push_perspective(&mut list, 60.0, 16.0 / 9.0, 1.0, 200.0);
    push_identity_matrix(&mut list, 0x3c, 0x3d, 3, 4);
    push_identity_matrix(&mut list, 0x3a, 0x3b, 3, 4);
    // TEX_32F | COL_8888 | POS_32F | INDEX_U16 (2 << 11) = 0x119F.
    list.push(cmd(0x12, 0x119F));
    list.push(cmd(0x10, (vtx_addr >> 8) & 0x0F_0000));
    list.push(cmd(0x01, vtx_addr & 0x00FF_FFFF));
    list.push(cmd(0x10, (idx_addr >> 8) & 0x0F_0000));
    list.push(cmd(0x02, idx_addr & 0x00FF_FFFF));
    list.push(cmd(0x04, (3 << 16) | count));
    list.push(cmd(0x0f, 0));
    list.push(cmd(0x0c, 0));
    scene.write_words(LIST_OFFSET, &list);
    scene
}

/// Summary statistics for repeated benchmark timings (microseconds).
#[derive(Clone, Debug)]
pub struct TimingStats {
    pub runs: usize,
    pub min_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub max_us: f64,
    pub mean_us: f64,
}

impl TimingStats {
    pub fn from_durations(mut samples: Vec<Duration>) -> Self {
        assert!(!samples.is_empty());
        samples.sort_unstable();
        let us: Vec<f64> = samples
            .iter()
            .map(|d| d.as_secs_f64() * 1_000_000.0)
            .collect();
        let n = us.len();
        let pct = |p: f64| us[((n - 1) as f64 * p).round() as usize];
        Self {
            runs: n,
            min_us: us[0],
            p50_us: pct(0.50),
            p95_us: pct(0.95),
            max_us: us[n - 1],
            mean_us: us.iter().sum::<f64>() / n as f64,
        }
    }
}

pub fn measure<F: FnMut()>(warmup: usize, runs: usize, mut f: F) -> TimingStats {
    for _ in 0..warmup {
        f();
    }
    let mut samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let t0 = Instant::now();
        f();
        samples.push(t0.elapsed());
    }
    TimingStats::from_durations(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_and_fps60_scenes_have_expected_structure() {
        let fps60 = build_cubes_scene("fps60", 16, 1);
        let heavy = build_cubes_scene("heavy", 64, 1);
        assert_eq!(fps60.expected_draws, 16);
        assert_eq!(fps60.expected_tris, 192);
        assert_eq!(heavy.expected_draws, 64);
        assert_eq!(heavy.expected_tris, 768);
        assert_eq!(
            u32::from_le_bytes(heavy.ram[0..4].try_into().unwrap()) >> 24,
            0x9c
        );
    }

    #[test]
    fn indexed_grid_scene_has_valid_indices() {
        let grid = build_indexed_grid_scene("grid8", 8);
        assert_eq!(grid.expected_tris, 128);
        let mut max_idx = 0u16;
        for i in 0..(grid.expected_tris * 3) {
            let off = INDICES_OFFSET + i * 2;
            let idx = u16::from_le_bytes(grid.ram[off..off + 2].try_into().unwrap());
            max_idx = max_idx.max(idx);
        }
        assert_eq!(max_idx, 80); // 9 * 9 - 1
    }

    #[test]
    fn timing_stats_computes_percentiles() {
        let stats = TimingStats::from_durations(
            [10u64, 20, 30, 40, 50]
                .into_iter()
                .map(Duration::from_micros)
                .collect(),
        );
        assert_eq!(stats.runs, 5);
        assert_eq!(stats.min_us, 10.0);
        assert_eq!(stats.p50_us, 30.0);
        assert_eq!(stats.max_us, 50.0);
        assert_eq!(stats.mean_us, 30.0);
    }
}
