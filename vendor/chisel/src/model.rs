//! Building models: carve every part, bake every material, compute multi-part
//! contact ambient occlusion and directional weathering, and resolve raycast sockets.
//!
//! This is the join between the [format](infinite_manifest::model) an agent
//! writes (or a Weft program computes) and the geometry a machine draws. It
//! is deliberately the *only* place that decides defaults, so a model made
//! by any route — hand-written JSON, a Weft program, a generator — comes out
//! PBR-complete: base color, normal, metallic, roughness, occlusion.

pub use infinite_manifest::model::Finish;
use infinite_manifest::model::{Model, Node, PartMaterial, ResolvedPart, PRESETS};
use infinite_manifest::shape::{Group, Lathe, Prim, Shape, DISPLACE_KINDS};

use crate::texture::Baked;
use crate::{MeshData, MeshOptions, UvMode};

/// One carved, textured part.
pub struct BuiltPart {
    pub name: String,
    pub mesh: MeshData,
    /// The baked PBR set. `None` only when the part declared neither recipe nor preset.
    pub baked: Option<Baked>,
    pub color: [f32; 4],
    pub emissive: f32,
    /// Render both faces: leaves, cloth, thin cards. Solid parts are false.
    pub double_sided: bool,
    /// The physical finish (preset already resolved): gloss, cloth, glass…
    pub finish: Finish,
}

/// A finished model: named parts, each with geometry and materials.
pub struct Built {
    pub name: String,
    pub parts: Vec<BuiltPart>,
}

impl Built {
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.mesh.indices.len() / 3).sum()
    }
    pub fn vertices(&self) -> usize {
        self.parts.iter().map(|p| p.mesh.positions.len()).sum()
    }
    /// World bounds over every part (for framing a camera).
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for part in &self.parts {
            for p in &part.mesh.positions {
                for c in 0..3 {
                    min[c] = min[c].min(p[c]);
                    max[c] = max[c].max(p[c]);
                }
            }
        }
        if min[0] > max[0] {
            return ([0.0; 3], [1.0; 3]);
        }
        (min, max)
    }
}

/// Parse a JSON [`Model`] while preserving Chisel's architectural primitive
/// extension fields (`overhang` / `eaves`, `span`, `thickness`, `pointed`,
/// `merlons`, `frame`, `cols`, `rows`, `sill`, `recess`).
pub fn parse_model_json(value: &serde_json::Value) -> Result<Model, String> {
    let mut model: Model =
        serde_json::from_value(value.clone()).map_err(|e| format!("not a Chisel model: {e}"))?;
    if let Some(raw_nodes) = value.get("nodes").and_then(serde_json::Value::as_array) {
        for (node, raw) in model.nodes.iter_mut().zip(raw_nodes.iter()) {
            let Some(obj) = raw.as_object() else { continue };
            match node.prim.as_str() {
                "gable" => {
                    let ov = obj
                        .get("overhang")
                        .or_else(|| obj.get("eaves"))
                        .and_then(serde_json::Value::as_f64);
                    if let Some(v) = ov {
                        node.r2 = if v <= 0.0 { -1.0 } else { v as f32 };
                    }
                    if let Some(t) = obj.get("thickness").and_then(serde_json::Value::as_f64) {
                        node.round = (t as f32).max(0.0);
                    }
                }
                "arch" | "pointed_arch" => {
                    if !obj.contains_key("w") {
                        node.w = 2.0;
                    }
                    if !obj.contains_key("h") {
                        node.h = 2.6;
                    }
                    if !obj.contains_key("d") {
                        node.d = 0.6;
                    }
                    if let Some(s) = obj.get("span").and_then(serde_json::Value::as_f64) {
                        node.r2 = (s as f32).max(0.0);
                    }
                    if let Some(t) = obj.get("thickness").and_then(serde_json::Value::as_f64) {
                        node.round = (t as f32).max(0.0);
                    }
                    if obj
                        .get("pointed")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false)
                        || node.prim == "pointed_arch"
                    {
                        node.seed |= 1;
                    }
                }
                "mullion" => {
                    if !obj.contains_key("h") {
                        node.h = 1.4;
                    }
                    if !obj.contains_key("d") {
                        node.d = 0.22;
                    }
                    if let Some(f) = obj.get("frame").and_then(serde_json::Value::as_f64) {
                        node.round = (f as f32).max(0.0);
                    }
                    if let Some(r) = obj.get("recess").and_then(serde_json::Value::as_f64) {
                        node.r2 = (r as f32).max(0.0);
                    }
                    let has_grid = obj.contains_key("cols")
                        || obj.contains_key("rows")
                        || obj.contains_key("sill");
                    if has_grid {
                        let cols = obj
                            .get("cols")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(2)
                            .clamp(1, 12) as u32;
                        let rows = obj
                            .get("rows")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(2)
                            .clamp(1, 12) as u32;
                        let sill = obj
                            .get("sill")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(true);
                        node.seed = cols | (rows << 8) | (u32::from(!sill) << 16);
                    }
                }
                "battlement" => {
                    if !obj.contains_key("w") {
                        node.w = 4.0;
                    }
                    if !obj.contains_key("h") {
                        node.h = 1.2;
                    }
                    if !obj.contains_key("d") {
                        node.d = 0.45;
                    }
                    if let Some(m) = obj.get("merlons").and_then(serde_json::Value::as_u64) {
                        node.seed = m.clamp(1, 64) as u32;
                    }
                }
                "buttress" => {
                    if !obj.contains_key("w") {
                        node.w = 1.1;
                    }
                    if !obj.contains_key("h") {
                        node.h = 4.0;
                    }
                    if !obj.contains_key("d") {
                        node.d = 1.2;
                    }
                    if let Some(t) = obj.get("taper").and_then(serde_json::Value::as_f64) {
                        node.r2 = if t <= 0.0 { -1.0 } else { t as f32 };
                    }
                    // Clear generic SDF taper modifier so buttress stays on the exact analytic path.
                    node.taper = 0.0;
                }
                "banner" => {
                    if !obj.contains_key("w") {
                        node.w = 0.9;
                    }
                    if !obj.contains_key("h") {
                        node.h = 2.4;
                    }
                    if !obj.contains_key("d") {
                        node.d = 0.06;
                    }
                    if let Some(wv) = obj.get("wave").and_then(serde_json::Value::as_f64) {
                        node.r2 = if wv <= 0.0 { -1.0 } else { wv as f32 };
                    }
                }
                "dormer" => {
                    if !obj.contains_key("w") {
                        node.w = 1.2;
                    }
                    if !obj.contains_key("h") {
                        node.h = 1.6;
                    }
                    if !obj.contains_key("d") {
                        node.d = 1.3;
                    }
                }
                "ruin_arch" => {
                    if !obj.contains_key("w") {
                        node.w = 3.2;
                    }
                    if !obj.contains_key("h") {
                        node.h = 4.0;
                    }
                    if !obj.contains_key("d") {
                        node.d = 0.9;
                    }
                    if let Some(s) = obj.get("span").and_then(serde_json::Value::as_f64) {
                        node.r2 = (s as f32).max(0.0);
                    }
                    if let Some(f) = obj.get("fracture").and_then(serde_json::Value::as_u64) {
                        node.seed = (f as u32).max(1);
                    } else if node.seed == 0 {
                        node.seed = 1;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(model)
}

/// Build a model directly from a JSON [`serde_json::Value`], supporting all
/// standard Chisel primitives plus `gable`, `arch`, `mullion`, and `battlement`.
pub fn build_json(value: &serde_json::Value) -> Result<Built, String> {
    let model = parse_model_json(value)?;
    build(&model)
}

/// Build a model directly from a JSON string.
pub fn build_str(json: &str) -> Result<Built, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("invalid JSON: {e}"))?;
    build_json(&value)
}

/// Carve + bake a model, including preset synthesis, multi-part contact AO,
/// under-eave cavity darkening, ground-contact weathering, and directional
/// `moss` / `grime` vertex shading.
pub fn build(model: &Model) -> Result<Built, String> {
    let resolved = if model
        .nodes
        .iter()
        .any(|n| crate::arch::is_arch_prim(&n.prim))
    {
        validate_and_resolve_with_arch(model)?
    } else {
        model.validate()?;
        model.resolve()?
    };
    let parts: Vec<BuiltPart> = resolved
        .into_iter()
        .map(|rp| {
            let m: &PartMaterial = &rp.material;
            let mut finish = m.finish.resolved();
            let crease_deg = finish.crease_angle.unwrap_or(crate::DEFAULT_CREASE_DEG);
            let uv_scale = if (m.uv_scale - 0.5).abs() < 1e-6
                && m.texture.is_none()
                && !m.finish.preset.is_empty()
            {
                1.35
            } else if m.uv_scale > 0.0 {
                m.uv_scale
            } else {
                0.5
            };
            let mesh = mesh_components(
                &rp.shape,
                MeshOptions {
                    resolution: m.resolution,
                    uv: UvMode::parse(&m.uv),
                    uv_scale,
                },
                crease_deg,
            );
            let baked = m
                .texture
                .as_ref()
                .map(crate::texture::bake)
                .or_else(|| m.finish.preset_texture().as_ref().map(crate::texture::bake));
            if let Some(ms) = finish.moss.filter(|v| *v > 0.15) {
                if let Some(r) = &mut finish.roughness {
                    *r = (*r + ms.clamp(0.0, 1.0) * (0.92 - *r).max(0.0)).clamp(0.0, 1.0);
                }
            }
            BuiltPart {
                name: rp.name,
                mesh,
                baked,
                color: m.color,
                emissive: m.emissive,
                double_sided: false,
                finish,
            }
        })
        .collect();

    let mut built = Built {
        name: model.name.clone(),
        parts,
    };
    bake_multipart_ao_and_weathering(&mut built);
    Ok(built)
}

/// Resolve declarative [`Model::sockets`] against `built` (explicit `at` points
/// or raycasts `"top"`, `"bottom"`, `"front"`, `"back"`, `"left"`, `"right"`).
pub fn compute_sockets(model: &Model, built: &Built) -> Vec<([f32; 3], String)> {
    if model.sockets.is_empty() {
        return Vec::new();
    }
    let (bmin, bmax) = built.bounds();
    let center = [
        0.5 * (bmin[0] + bmax[0]),
        0.5 * (bmin[1] + bmax[1]),
        0.5 * (bmin[2] + bmax[2]),
    ];
    let diag = len3(sub3(bmax, bmin)).max(0.1);
    let pad = diag * 0.5;
    let bvh = TriBvh::from_built(built, true);

    model
        .sockets
        .iter()
        .map(|s| {
            if s.ray.is_empty() {
                return (s.at, s.name.clone());
            }
            let (orig, dir, fallback, post_offset) = match s.ray.as_str() {
                "top" => (
                    [center[0] + s.at[0], bmax[1] + pad, center[2] + s.at[2]],
                    [0.0, -1.0, 0.0],
                    [center[0] + s.at[0], bmax[1], center[2] + s.at[2]],
                    [0.0, s.at[1], 0.0],
                ),
                "bottom" => (
                    [center[0] + s.at[0], bmin[1] - pad, center[2] + s.at[2]],
                    [0.0, 1.0, 0.0],
                    [center[0] + s.at[0], bmin[1], center[2] + s.at[2]],
                    [0.0, s.at[1], 0.0],
                ),
                "front" => (
                    [center[0] + s.at[0], center[1] + s.at[1], bmax[2] + pad],
                    [0.0, 0.0, -1.0],
                    [center[0] + s.at[0], center[1] + s.at[1], bmax[2]],
                    [0.0, 0.0, s.at[2]],
                ),
                "back" => (
                    [center[0] + s.at[0], center[1] + s.at[1], bmin[2] - pad],
                    [0.0, 0.0, 1.0],
                    [center[0] + s.at[0], center[1] + s.at[1], bmin[2]],
                    [0.0, 0.0, s.at[2]],
                ),
                "right" => (
                    [bmax[0] + pad, center[1] + s.at[1], center[2] + s.at[2]],
                    [-1.0, 0.0, 0.0],
                    [bmax[0], center[1] + s.at[1], center[2] + s.at[2]],
                    [s.at[0], 0.0, 0.0],
                ),
                "left" => (
                    [bmin[0] - pad, center[1] + s.at[1], center[2] + s.at[2]],
                    [1.0, 0.0, 0.0],
                    [bmin[0], center[1] + s.at[1], center[2] + s.at[2]],
                    [s.at[0], 0.0, 0.0],
                ),
                _ => return (s.at, s.name.clone()),
            };
            let hit = bvh
                .closest_hit(orig, dir, 0.0, diag * 2.5)
                .map(|t| [orig[0] + dir[0] * t, orig[1] + dir[1] * t, orig[2] + dir[2] * t])
                .unwrap_or(fallback);
            (
                [
                    hit[0] + post_offset[0],
                    hit[1] + post_offset[1],
                    hit[2] + post_offset[2],
                ],
                s.name.clone(),
            )
        })
        .collect()
}

/// Bake 12-ray hemisphere multi-part contact AO + curvature wear + directional
/// `moss` / `grime` into `mesh.colors` clamped strictly to `[0.0, 1.0]`.
fn bake_multipart_ao_and_weathering(built: &mut Built) {
    let (bmin, bmax) = built.bounds();
    let diag = len3(sub3(bmax, bmin));
    if !diag.is_finite() || diag < 1e-5 {
        return;
    }
    let bvh = TriBvh::from_built(built, false);
    let max_dist = (diag * 0.25).max(1e-3);
    let eps = (diag * 1.5e-3).max(1e-4);

    // 12 stratified Fibonacci hemisphere directions (elevation >= ~17° above tangent plane).
    let local_dirs: [[f32; 3]; 12] = {
        let mut arr = [[0.0f32; 3]; 12];
        let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
        for (i, slot) in arr.iter_mut().enumerate() {
            let y = 0.30 + 0.68 * ((i as f32 + 0.5) / 12.0);
            let r = (1.0 - y * y).max(0.0).sqrt();
            let phi = i as f32 * golden;
            *slot = [r * phi.cos(), y, r * phi.sin()];
        }
        arr
    };

    for part in &mut built.parts {
        let is_emissive = part.emissive >= 0.8;
        let is_glass = part.finish.transmission.unwrap_or(0.0) > 0.5;
        let wear_w = part.finish.weathering.unwrap_or(1.0).clamp(0.0, 1.0);
        let moss_amt = part.finish.moss.unwrap_or(0.0).clamp(0.0, 1.0);
        let grime_amt = part.finish.grime.unwrap_or(0.0).clamp(0.0, 1.0);

        let n_verts = part.mesh.positions.len();
        if part.mesh.colors.len() < n_verts {
            part.mesh.colors.resize(n_verts, [1.0; 4]);
        }

        for i in 0..n_verts {
            let p = part.mesh.positions[i];
            let n = part
                .mesh
                .normals
                .get(i)
                .copied()
                .map(norm3)
                .unwrap_or([0.0, 1.0, 0.0]);
            let raw_c = part.mesh.colors[i][0].clamp(0.0, 1.0);
            let alpha = part.mesh.colors[i][3].clamp(0.0, 1.0);

            let occl = if is_emissive || is_glass || bvh.nodes.is_empty() {
                0.0
            } else {
                let (t1, t2) = tangent_basis(n);
                let spin = pos_hash(p, 0xA341) * std::f32::consts::TAU;
                let (ss, cs) = spin.sin_cos();
                let u_ax = [t1[0] * cs + t2[0] * ss, t1[1] * cs + t2[1] * ss, t1[2] * cs + t2[2] * ss];
                let v_ax = [-t1[0] * ss + t2[0] * cs, -t1[1] * ss + t2[1] * cs, -t1[2] * ss + t2[2] * cs];
                let orig = [p[0] + n[0] * eps, p[1] + n[1] * eps, p[2] + n[2] * eps];
                let mut hit_acc = 0.0f32;
                for ld in &local_dirs {
                    let dir = [
                        u_ax[0] * ld[0] + n[0] * ld[1] + v_ax[0] * ld[2],
                        u_ax[1] * ld[0] + n[1] * ld[1] + v_ax[1] * ld[2],
                        u_ax[2] * ld[0] + n[2] * ld[1] + v_ax[2] * ld[2],
                    ];
                    if let Some(t) = bvh.any_hit_dist(orig, dir, eps * 0.5, max_dist) {
                        hit_acc += (1.0 - t / max_dist).clamp(0.0, 1.0);
                    }
                }
                (hit_acc / 12.0).clamp(0.0, 1.0)
            };

            let ao = (1.0 - 0.72 * occl).clamp(0.24, 1.0);
            let wear_shade = (1.0 - wear_w * (1.0 - raw_c)).clamp(0.0, 1.0);
            // Under-eave / downward-facing cavity AO: soffits, overhangs, arch intrados,
            // and undersides naturally receive less sky illumination.
            let eave_ao = if is_emissive || is_glass {
                1.0
            } else {
                let down = (-n[1]).clamp(0.0, 1.0);
                (1.0 - 0.20 * wear_w * down).clamp(0.68, 1.0)
            };
            let base_shade = (wear_shade * ao * eave_ao).clamp(0.0, 1.0);
            let mut rgb = [base_shade, base_shade, base_shade];

            // Subtle bottom-edge ground-contact weathering near y = 0 so stone
            // foundations and timber posts seat naturally into terrain.
            let grounded = bmin[1] >= -0.35 && bmin[1] <= 0.15;
            if grounded && !is_emissive && !is_glass && wear_w > 0.0 {
                let model_h = (bmax[1] - bmin[1]).max(0.05);
                let ground_band = (model_h * 0.18).clamp(0.10, 0.55);
                let ground_y = bmin[1].max(0.0);
                let h_above = (p[1] - ground_y).max(0.0);
                if h_above < ground_band {
                    let t = (h_above / ground_band).clamp(0.0, 1.0);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    let contact = 1.0 - smooth;
                    let wall_w = (1.0 - n[1].max(0.0) * 0.45).clamp(0.55, 1.0);
                    let damp = (0.24 * wear_w * contact * wall_w).clamp(0.0, 0.35);
                    rgb[0] *= 1.0 - damp;
                    rgb[1] *= 1.0 - damp * 1.03;
                    rgb[2] *= 1.0 - damp * 1.08;
                }
            }

            if grime_amt > 0.0 {
                let cavity = ((1.0 - raw_c).max(0.0) * 2.2 + occl).clamp(0.0, 1.0);
                let g = (grime_amt * (0.25 + 0.75 * cavity) * 0.8).clamp(0.0, 0.85);
                let soot = [0.20, 0.17, 0.14];
                for c in 0..3 {
                    rgb[c] = rgb[c] * (1.0 - g) + soot[c] * base_shade * g;
                }
            }

            if moss_amt > 0.0 && n[1] > 0.35 {
                let up = ((n[1] - 0.35) / 0.65).clamp(0.0, 1.0);
                let patch = 0.68 + 0.32 * pos_hash(p, 0x55CC);
                let m = (moss_amt * up * patch).clamp(0.0, 0.92);
                let moss_rgb = [0.28, 0.46, 0.20];
                for c in 0..3 {
                    rgb[c] = rgb[c] * (1.0 - m) + moss_rgb[c] * ao * m;
                }
            }

            part.mesh.colors[i] = [
                rgb[0].clamp(0.0, 1.0),
                rgb[1].clamp(0.0, 1.0),
                rgb[2].clamp(0.0, 1.0),
                alpha,
            ];
        }
    }
}

fn pos_hash(p: [f32; 3], seed: u64) -> f32 {
    let qx = (p[0] * 4096.0).round() as i64 as u64;
    let qy = (p[1] * 4096.0).round() as i64 as u64;
    let qz = (p[2] * 4096.0).round() as i64 as u64;
    let mut h = qx
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(qy.wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(qz.wrapping_mul(0x1656_67B1_9E37_79F9))
        .wrapping_add(seed);
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    ((h & 0xFF_FFFF) as f32) / (0xFF_FFFF as f32)
}

fn tangent_basis(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let up = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let t1 = norm3(cross3(up, n));
    let t2 = cross3(n, t1);
    (t1, t2)
}

#[derive(Clone, Copy)]
struct TriPrim {
    p0: [f32; 3],
    e1: [f32; 3],
    e2: [f32; 3],
    bmin: [f32; 3],
    bmax: [f32; 3],
    centroid: [f32; 3],
}

#[derive(Clone, Copy)]
struct BvhNode {
    bmin: [f32; 3],
    bmax: [f32; 3],
    /// When `count > 0`, `start..start+count` indexes `tris`; otherwise `start` is left child
    /// and `right` is right child.
    start: u32,
    right: u32,
    count: u32,
}

struct TriBvh {
    tris: Vec<TriPrim>,
    nodes: Vec<BvhNode>,
}

impl TriBvh {
    fn from_built(built: &Built, include_glass: bool) -> Self {
        let mut tris = Vec::new();
        for part in &built.parts {
            if !include_glass && part.finish.transmission.unwrap_or(0.0) > 0.5 {
                continue;
            }
            let m = &part.mesh;
            for tri in m.indices.chunks_exact(3) {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if i0 >= m.positions.len() || i1 >= m.positions.len() || i2 >= m.positions.len() {
                    continue;
                }
                let (p0, p1, p2) = (m.positions[i0], m.positions[i1], m.positions[i2]);
                let e1 = sub3(p1, p0);
                let e2 = sub3(p2, p0);
                if len3(cross3(e1, e2)) < 1e-10 {
                    continue;
                }
                let mut bmin = p0;
                let mut bmax = p0;
                for q in [p1, p2] {
                    for c in 0..3 {
                        bmin[c] = bmin[c].min(q[c]);
                        bmax[c] = bmax[c].max(q[c]);
                    }
                }
                let centroid = [
                    (p0[0] + p1[0] + p2[0]) / 3.0,
                    (p0[1] + p1[1] + p2[1]) / 3.0,
                    (p0[2] + p1[2] + p2[2]) / 3.0,
                ];
                tris.push(TriPrim {
                    p0,
                    e1,
                    e2,
                    bmin,
                    bmax,
                    centroid,
                });
            }
        }
        let mut bvh = TriBvh {
            tris,
            nodes: Vec::new(),
        };
        if !bvh.tris.is_empty() {
            let total = bvh.tris.len();
            bvh.build_range(0, total);
        }
        bvh
    }

    fn build_range(&mut self, start: usize, end: usize) -> u32 {
        let node_idx = self.nodes.len() as u32;
        self.nodes.push(BvhNode {
            bmin: [0.0; 3],
            bmax: [0.0; 3],
            start: 0,
            right: 0,
            count: 0,
        });
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        let mut cmin = [f32::INFINITY; 3];
        let mut cmax = [f32::NEG_INFINITY; 3];
        for t in &self.tris[start..end] {
            for c in 0..3 {
                bmin[c] = bmin[c].min(t.bmin[c]);
                bmax[c] = bmax[c].max(t.bmax[c]);
                cmin[c] = cmin[c].min(t.centroid[c]);
                cmax[c] = cmax[c].max(t.centroid[c]);
            }
        }
        let count = end - start;
        if count <= 8 {
            self.nodes[node_idx as usize] = BvhNode {
                bmin,
                bmax,
                start: start as u32,
                right: 0,
                count: count as u32,
            };
            return node_idx;
        }
        let span = sub3(cmax, cmin);
        let axis = if span[0] >= span[1] && span[0] >= span[2] {
            0
        } else if span[1] >= span[2] {
            1
        } else {
            2
        };
        if span[axis] < 1e-6 {
            self.nodes[node_idx as usize] = BvhNode {
                bmin,
                bmax,
                start: start as u32,
                right: 0,
                count: count as u32,
            };
            return node_idx;
        }
        let mid = start + count / 2;
        self.tris[start..end].select_nth_unstable_by(mid - start, |a, b| {
            a.centroid[axis].total_cmp(&b.centroid[axis])
        });
        let left = self.build_range(start, mid);
        let right = self.build_range(mid, end);
        self.nodes[node_idx as usize] = BvhNode {
            bmin,
            bmax,
            start: left,
            right,
            count: 0,
        };
        node_idx
    }

    fn closest_hit(&self, orig: [f32; 3], dir: [f32; 3], tmin: f32, mut tmax: f32) -> Option<f32> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_d = [
            1.0 / if dir[0].abs() < 1e-12 { 1e-12 } else { dir[0] },
            1.0 / if dir[1].abs() < 1e-12 { 1e-12 } else { dir[1] },
            1.0 / if dir[2].abs() < 1e-12 { 1e-12 } else { dir[2] },
        ];
        let mut hit = None;
        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let n = self.nodes[stack[sp] as usize];
            if !ray_aabb(orig, inv_d, n.bmin, n.bmax, tmin, tmax) {
                continue;
            }
            if n.count > 0 {
                let s = n.start as usize;
                for tri in &self.tris[s..s + n.count as usize] {
                    if let Some(t) = ray_tri(orig, dir, tri, tmin, tmax) {
                        tmax = t;
                        hit = Some(t);
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = n.start;
                stack[sp + 1] = n.right;
                sp += 2;
            }
        }
        hit
    }

    fn any_hit_dist(&self, orig: [f32; 3], dir: [f32; 3], tmin: f32, tmax: f32) -> Option<f32> {
        self.closest_hit(orig, dir, tmin, tmax)
    }
}

fn ray_aabb(
    orig: [f32; 3],
    inv_d: [f32; 3],
    bmin: [f32; 3],
    bmax: [f32; 3],
    mut tmin: f32,
    mut tmax: f32,
) -> bool {
    for c in 0..3 {
        let t0 = (bmin[c] - orig[c]) * inv_d[c];
        let t1 = (bmax[c] - orig[c]) * inv_d[c];
        let (lo, hi) = if t0 < t1 { (t0, t1) } else { (t1, t0) };
        tmin = tmin.max(lo);
        tmax = tmax.min(hi);
        if tmax < tmin {
            return false;
        }
    }
    true
}

fn ray_tri(orig: [f32; 3], dir: [f32; 3], tri: &TriPrim, tmin: f32, tmax: f32) -> Option<f32> {
    let h = cross3(dir, tri.e2);
    let a = dot3(tri.e1, h);
    if a.abs() < 1e-9 {
        return None;
    }
    let f = 1.0 / a;
    let s = sub3(orig, tri.p0);
    let u = f * dot3(s, h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross3(s, tri.e1);
    let v = f * dot3(dir, q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * dot3(tri.e2, q);
    if t > tmin && t < tmax {
        Some(t)
    } else {
        None
    }
}

/// Mesh a shape, splitting plain unions into their own grids first.
fn mesh_components(
    shape: &infinite_manifest::shape::Shape,
    opts: MeshOptions,
    crease_deg: f32,
) -> MeshData {
    use infinite_manifest::shape::Shape;
    let splittable = match shape {
        Shape::Group(g) => {
            (g.op == "union")
                && g.at == [0.0; 3]
                && g.rot == 0.0
                && g.rx == 0.0
                && g.rz == 0.0
                && g.parts.len() > 1
        }
        _ => false,
    };
    if !splittable {
        return crate::mesh_with_crease(shape, opts, crease_deg);
    }
    let Shape::Group(g) = shape else {
        unreachable!()
    };
    let mut out = MeshData::default();
    for part in &g.parts {
        let piece = mesh_components(part, opts, crease_deg);
        let base = out.positions.len() as u32;
        out.positions.extend(piece.positions);
        out.normals.extend(piece.normals);
        out.uvs.extend(piece.uvs);
        out.tangents.extend(piece.tangents);
        out.colors.extend(piece.colors);
        out.indices.extend(piece.indices.iter().map(|i| i + base));
    }
    out
}

/// Export a built model as one self-contained binary glTF — every part a
/// mesh, every material complete.
pub fn export_glb(built: &Built) -> Result<Vec<u8>, String> {
    let meshes: Vec<crate::gltf::SceneMesh> = built
        .parts
        .iter()
        .map(|p| crate::gltf::SceneMesh {
            name: p.name.clone(),
            mesh: &p.mesh,
            baked: p.baked.as_ref(),
            base_color: p.color,
            emissive: p.emissive,
            finish: p.finish.clone(),
            double_sided: p.double_sided,
        })
        .collect();
    let nodes: Vec<crate::gltf::SceneNode> = built
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| crate::gltf::SceneNode {
            name: p.name.clone(),
            mesh: i,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        })
        .collect();
    crate::gltf::write_glb_scene(&meshes, &nodes)
}

/// Validate and resolve a [`Model`] that contains one or more Chisel architectural
/// primitives (`gable`, `arch`, `pointed_arch`, `mullion`, `battlement`).
fn validate_and_resolve_with_arch(model: &Model) -> Result<Vec<ResolvedPart>, String> {
    if model.nodes.is_empty() {
        return Err("a model needs at least one carving step".into());
    }
    for (i, n) in model.nodes.iter().enumerate() {
        if !matches!(
            n.prim.as_str(),
            "sphere"
                | "box"
                | "cube"
                | "cylinder"
                | "cyl"
                | "capsule"
                | "cone"
                | "torus"
                | "ellipsoid"
                | "lathe"
        ) && !crate::arch::is_arch_prim(&n.prim)
        {
            return Err(format!("step {i}: unknown prim '{}'", n.prim));
        }
        if !matches!(
            n.mode.as_str(),
            "add" | "union" | "blend" | "cut" | "intersect"
        ) {
            return Err(format!("step {i}: unknown mode '{}'", n.mode));
        }
        if n.prim == "lathe" && n.profile.len() < 6 {
            return Err(format!("step {i}: a lathe profile needs 3+ `r y` pairs"));
        }
        if !DISPLACE_KINDS.contains(&n.displace.as_str()) {
            return Err(format!("step {i}: unknown displace '{}'", n.displace));
        }
        if !matches!(
            n.mirror.as_str(),
            "" | "x" | "y" | "z" | "xz" | "xy" | "yz" | "xyz"
        ) {
            return Err(format!("step {i}: unknown mirror '{}'", n.mirror));
        }
    }
    for (i, m) in model.materials.iter().enumerate() {
        if let Some(t) = &m.texture {
            t.validate()?;
        }
        if !m.finish.preset.is_empty() && !PRESETS.contains(&m.finish.preset.as_str()) {
            return Err(format!(
                "material {i}: unknown preset '{}' — one of {PRESETS:?}",
                m.finish.preset
            ));
        }
    }
    for (i, s) in model.sockets.iter().enumerate() {
        if s.name.trim().is_empty() {
            return Err(format!("socket {i}: name must not be empty"));
        }
        if !matches!(
            s.ray.as_str(),
            "" | "top" | "bottom" | "front" | "back" | "left" | "right"
        ) {
            return Err(format!("socket {i}: unknown ray '{}'", s.ray));
        }
    }

    let mut parts: Vec<(u32, Option<Shape>)> = Vec::new();
    for raw_node in &model.nodes {
        for n in expand_node_arch(raw_node) {
            let leaf = node_shape_arch(&n);
            let slot = match parts.iter_mut().find(|(p, _)| *p == n.part) {
                Some(s) => s,
                None => {
                    parts.push((n.part, None));
                    parts.last_mut().expect("just pushed")
                }
            };
            slot.1 = Some(match slot.1.take() {
                None => leaf,
                Some(acc) => {
                    let op = match n.mode.as_str() {
                        "blend" => "blend",
                        "cut" => "cut",
                        "intersect" => "intersect",
                        _ => "union",
                    };
                    Shape::Group(Group {
                        op: op.to_string(),
                        k: n.k,
                        at: [0.0; 3],
                        rot: 0.0,
                        rx: 0.0,
                        rz: 0.0,
                        parts: vec![acc, leaf],
                    })
                }
            });
        }
    }
    let mut out = Vec::new();
    for (part, shape) in parts {
        let Some(shape) = shape else { continue };
        let material = model
            .materials
            .get(part as usize)
            .cloned()
            .unwrap_or_default();
        let name = if material.name == "part" && !model.name.is_empty() {
            if model.materials.len() > 1 {
                format!("{}-{}", model.name, part)
            } else {
                model.name.clone()
            }
        } else {
            material.name.clone()
        };
        out.push(ResolvedPart {
            name,
            shape,
            material,
        });
    }
    if out.is_empty() {
        return Err("no parts resolved".into());
    }
    Ok(out)
}

fn expand_node_arch(base: &Node) -> Vec<Node> {
    let mut one = base.clone();
    one.repeat = 0;
    one.repeat_r = 0.0;
    one.repeat_step = [0.0; 3];
    one.mirror.clear();

    let count = base.repeat.min(256);
    let mut repeated = Vec::new();
    if count > 1 {
        let zero_step = base.repeat_step[0] == 0.0
            && base.repeat_step[1] == 0.0
            && base.repeat_step[2] == 0.0;
        let is_radial = base.repeat_r > 0.0 || zero_step;
        for i in 0..count {
            let mut c = one.clone();
            if is_radial {
                let deg = i as f32 * 360.0 / count as f32;
                let (s, cs) = deg.to_radians().sin_cos();
                if base.repeat_r > 0.0 {
                    c.x = base.x + base.repeat_r * s;
                    c.z = base.z + base.repeat_r * cs;
                } else {
                    c.x = base.x * cs + base.z * s;
                    c.z = base.z * cs - base.x * s;
                }
                c.rot = base.rot + deg;
            } else {
                let t = i as f32;
                c.x = base.x + t * base.repeat_step[0];
                c.y = base.y + t * base.repeat_step[1];
                c.z = base.z + t * base.repeat_step[2];
            }
            repeated.push(c);
        }
    } else {
        repeated.push(one);
    }

    let mut out = repeated;
    for axis in ['x', 'y', 'z'] {
        if base.mirror.contains(axis) {
            let cur = std::mem::take(&mut out);
            for item in cur {
                let mut m = item.clone();
                match axis {
                    'x' => {
                        m.x = -m.x;
                        m.rot = -m.rot;
                        m.rz = -m.rz;
                    }
                    'y' => {
                        m.y = -m.y;
                        m.rx = -m.rx;
                        m.rz = -m.rz;
                    }
                    'z' => {
                        m.z = -m.z;
                        m.rot = -m.rot;
                        m.rx = -m.rx;
                    }
                    _ => {}
                }
                let same = m == item;
                out.push(item);
                if !same {
                    out.push(m);
                }
            }
        }
    }
    out
}

fn node_shape_arch(n: &Node) -> Shape {
    let at = [n.x, n.y, n.z];
    if n.prim == "lathe" {
        let pts: Vec<[f32; 2]> = n.profile.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
        return Shape::Lathe(Lathe { lathe: pts, at });
    }
    let prim = match n.prim.as_str() {
        "cube" => "box",
        "cyl" => "cylinder",
        other => other,
    };
    let uses_size = prim == "box" || prim == "ellipsoid" || crate::arch::is_arch_prim(prim);
    let (r2, taper) = if prim == "buttress" {
        let enc = if n.r2 != 0.0 {
            n.r2
        } else if n.taper != 0.0 {
            n.taper
        } else {
            0.0
        };
        (enc, 0.0)
    } else {
        (n.r2, n.taper)
    };
    Shape::Prim(Prim {
        prim: prim.to_string(),
        at,
        rot: n.rot,
        rx: n.rx,
        rz: n.rz,
        r: n.r,
        size: uses_size.then_some([n.w, n.h, n.d]),
        h: n.h,
        r2,
        rounded: n.round,
        axis: n.axis.clone(),
        shell: n.shell,
        bevel: n.bevel,
        displace: n.displace.clone(),
        displace_amp: n.displace_amp,
        displace_scale: n.displace_scale,
        seed: n.seed,
        taper,
        twist: n.twist,
    })
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len3(a: [f32; 3]) -> f32 {
    dot3(a, a).sqrt()
}
fn norm3(a: [f32; 3]) -> [f32; 3] {
    let l = len3(a).max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANTERN: &str = r#"{
      "name": "lantern",
      "nodes": [
        { "prim": "box", "w": 0.4, "h": 0.5, "d": 0.4, "y": 0.6, "round": 0.06 },
        { "prim": "box", "mode": "cut", "w": 0.3, "h": 0.36, "d": 0.6, "y": 0.6 },
        { "prim": "cylinder", "mode": "add", "r": 0.05, "h": 0.3, "y": 1.0 },
        { "prim": "sphere", "part": 1, "r": 0.12, "y": 0.6 }
      ],
      "materials": [
        { "name": "iron", "texture": { "kind": "fbm", "colors": [[0.2,0.19,0.22],[0.35,0.33,0.36]],
                                        "smoothness": [0.5, 0.7], "metallic": [0.9, 1.0], "height": 0.2, "size": 64 } },
        { "name": "flame", "color": [1.0, 0.7, 0.3, 1.0], "emissive": 1.0 }
      ]
    }"#;

    #[test]
    fn a_model_builds_pbr_complete_parts_and_exports() {
        let model: Model = serde_json::from_str(LANTERN).unwrap();
        let built = build(&model).unwrap();
        assert_eq!(built.parts.len(), 2, "two materials → two parts");
        assert!(
            built.triangles() > 100,
            "geometry: {} tris",
            built.triangles()
        );

        let iron = &built.parts[0];
        let baked = iron.baked.as_ref().expect("recipe baked");
        // Smoothness (Unity spelling) inverted into roughness: 0.5→0.5, 0.7→0.3.
        let roughs: Vec<u8> = baked.orm.chunks(4).map(|p| p[1]).collect();
        let min = *roughs.iter().min().unwrap() as f32 / 255.0;
        let max = *roughs.iter().max().unwrap() as f32 / 255.0;
        assert!(
            min > 0.25 && max < 0.55,
            "smoothness → roughness band: {min}..{max}"
        );
        // Metallic band came through.
        assert!(baked.orm.chunks(4).all(|p| p[2] > 200), "metal");
        // The emissive part carries its glow.
        assert_eq!(built.parts[1].emissive, 1.0);
        // All vertex color channels are strictly clamped to [0, 1].
        for p in &built.parts {
            for c in &p.mesh.colors {
                assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "clamped color {c:?}");
            }
        }

        let glb = export_glb(&built).unwrap();
        assert_eq!(&glb[0..4], b"glTF");
        let json = String::from_utf8_lossy(&glb[20..(20 + 4000).min(glb.len())]).to_string();
        for key in [
            "baseColorTexture",
            "metallicRoughnessTexture",
            "occlusionTexture",
            "normalTexture",
            "emissiveFactor",
        ] {
            assert!(json.contains(key), "glTF declares {key}");
        }
    }

    #[test]
    fn the_smallest_legal_model_still_comes_out_textured() {
        let model: Model =
            serde_json::from_str(r#"{ "nodes": [ { "prim": "sphere", "r": 0.5 } ] }"#).unwrap();
        let built = build(&model).unwrap();
        assert_eq!(built.parts.len(), 1);
        assert!(!built.parts[0].mesh.uvs.is_empty(), "UVs regardless");
        assert!(
            !built.parts[0].mesh.tangents.is_empty(),
            "tangents regardless"
        );
        assert!(export_glb(&built).is_ok());
    }

    #[test]
    fn preset_synthesizes_baked_pbr_and_multipart_ao_darkens_contact_joints() {
        let model: Model = serde_json::from_str(
            r#"{
                "name": "walnut_pedestal",
                "nodes": [
                    { "prim": "cylinder", "part": 0, "r": 0.6, "h": 0.12, "y": 0.06, "bevel": 0.01 },
                    { "prim": "cylinder", "part": 1, "r": 0.22, "h": 0.8, "y": 0.52 }
                ],
                "materials": [
                    { "name": "base", "preset": "walnut", "moss": 0.6, "grime": 0.4, "resolution": 40 },
                    { "name": "pillar", "preset": "marble", "resolution": 32 }
                ],
                "sockets": [
                    { "name": "top_mount", "ray": "top" },
                    { "name": "origin", "at": [0.0, 0.0, 0.0] }
                ]
            }"#,
        )
        .unwrap();
        let built = build(&model).unwrap();
        assert!(built.parts[0].baked.is_some(), "walnut preset synthesized PBR");
        assert!(built.parts[1].baked.is_some(), "marble preset synthesized PBR");
        assert!(built.parts[0].finish.clearcoat.unwrap_or(0.0) > 0.1);

        // Vertices on the base top near the pillar joint (r < 0.30, y > 0.10) get darker AO
        // than exposed outer rim vertices (r > 0.50, y > 0.10).
        let base_mesh = &built.parts[0].mesh;
        let mut inner_luma = Vec::new();
        let mut outer_luma = Vec::new();
        for (i, p) in base_mesh.positions.iter().enumerate() {
            let n = base_mesh.normals[i];
            if n[1] > 0.8 {
                let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
                let c = base_mesh.colors[i];
                let luma = (c[0] + c[1] + c[2]) / 3.0;
                if r > 0.23 && r < 0.34 {
                    inner_luma.push(luma);
                } else if r > 0.48 && r < 0.58 {
                    outer_luma.push(luma);
                }
            }
        }
        let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        assert!(!inner_luma.is_empty() && !outer_luma.is_empty());
        assert!(
            avg(&inner_luma) < avg(&outer_luma),
            "contact AO darkens joint: inner {} vs outer {}",
            avg(&inner_luma),
            avg(&outer_luma)
        );

        let sockets = compute_sockets(&model, &built);
        assert_eq!(sockets.len(), 2);
        assert!((sockets[0].0[1] - 0.92).abs() < 0.03, "top ray hit pillar top: {:?}", sockets[0]);
        assert_eq!(sockets[1].0, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn architectural_primitives_build_from_json_with_valid_uvs_normals_and_glb() {
        let cottage_json = r#"{
            "name": "elderglen_gatehouse",
            "nodes": [
                { "prim": "box", "part": 0, "w": 6.0, "h": 3.0, "d": 5.0, "y": 1.5 },
                { "prim": "gable", "part": 1, "w": 6.0, "h": 2.2, "d": 5.0, "y": 4.1, "overhang": 0.45 },
                { "prim": "arch", "part": 0, "w": 2.6, "h": 2.8, "d": 0.7, "span": 1.5, "pointed": true, "y": 1.4, "z": 2.6 },
                { "prim": "mullion", "part": 2, "w": 1.1, "h": 1.3, "d": 0.24, "cols": 2, "rows": 2, "sill": true, "x": 1.8, "y": 1.7, "z": 2.52 },
                { "prim": "battlement", "part": 0, "w": 6.0, "h": 1.1, "d": 0.45, "merlons": 5, "y": 3.55, "z": 2.3 }
            ],
            "materials": [
                { "name": "stone", "preset": "ashlar", "weathering": 0.8 },
                { "name": "roof", "preset": "terracotta", "weathering": 0.6 },
                { "name": "timber", "preset": "oak", "weathering": 0.5 }
            ]
        }"#;
        let built = build_str(cottage_json).expect("architectural model builds");
        assert_eq!(built.parts.len(), 3);
        for part in &built.parts {
            let m = &part.mesh;
            assert!(!m.positions.is_empty(), "{} non-empty", part.name);
            assert_eq!(m.normals.len(), m.positions.len());
            assert_eq!(m.uvs.len(), m.positions.len());
            assert_eq!(m.tangents.len(), m.positions.len());
            assert_eq!(m.colors.len(), m.positions.len());
            assert!(!m.indices.is_empty() && m.indices.len() % 3 == 0);
            for n in &m.normals {
                assert!(n.iter().all(|v| v.is_finite()));
            }
            for uv in &m.uvs {
                assert!(uv.iter().all(|v| v.is_finite()));
            }
            for c in &m.colors {
                assert!(c.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
            }
        }
        let glb = export_glb(&built).expect("exports GLB");
        assert_eq!(&glb[0..4], b"glTF");
    }

    #[test]
    fn cavity_ao_darkens_under_eaves_and_ground_contact_near_y0() {
        // 1. Grounded stone foundation wall (y = 0..3): bottom vertices near y = 0
        //    are darker than upper wall vertices due to ground-contact weathering.
        let wall_json = r#"{
            "name": "weathered_foundation",
            "nodes": [
                { "prim": "box", "part": 0, "w": 4.0, "h": 3.0, "d": 2.0, "y": 1.5 }
            ],
            "materials": [
                { "name": "stone", "preset": "ashlar", "weathering": 1.0 }
            ]
        }"#;
        let wall_built = build_str(wall_json).expect("builds wall");
        let wall = &wall_built.parts[0].mesh;
        let mut base_luma = Vec::new();
        let mut top_wall_luma = Vec::new();
        for (i, p) in wall.positions.iter().enumerate() {
            let n = wall.normals[i];
            if n[2] > 0.8 {
                let c = wall.colors[i];
                let luma = (c[0] + c[1] + c[2]) / 3.0;
                if p[1] < 0.05 {
                    base_luma.push(luma);
                } else if p[1] > 2.5 {
                    top_wall_luma.push(luma);
                }
            }
        }
        let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        assert!(!base_luma.is_empty() && !top_wall_luma.is_empty());
        assert!(
            avg(&base_luma) < avg(&top_wall_luma),
            "ground-contact weathering darkens y=0 base: {} vs upper {}",
            avg(&base_luma),
            avg(&top_wall_luma)
        );

        // 2. Overhanging gable roof: downward-facing eave soffit normals are darker
        //    than upward-facing roof slope normals.
        let roof_json = r#"{
            "name": "weathered_gable",
            "nodes": [
                { "prim": "gable", "part": 0, "w": 4.0, "h": 1.8, "d": 2.0, "y": 3.9, "overhang": 0.5 }
            ],
            "materials": [
                { "name": "roof", "preset": "terracotta", "weathering": 1.0 }
            ]
        }"#;
        let roof_built = build_str(roof_json).expect("builds roof");
        let roof = &roof_built.parts[0].mesh;
        let mut soffit_luma = Vec::new();
        let mut top_luma = Vec::new();
        for (i, n) in roof.normals.iter().enumerate() {
            if roof.positions[i][2].abs() <= 1.1 {
                continue;
            }
            let c = roof.colors[i];
            let luma = (c[0] + c[1] + c[2]) / 3.0;
            if n[1] < -0.4 {
                soffit_luma.push(luma);
            } else if n[1] > 0.4 {
                top_luma.push(luma);
            }
        }
        assert!(!soffit_luma.is_empty() && !top_luma.is_empty());
        assert!(
            avg(&soffit_luma) < avg(&top_luma),
            "under-eave AO darkens soffits: {} vs top {}",
            avg(&soffit_luma),
            avg(&top_luma)
        );
    }

    #[test]
    fn architectural_primitives_also_work_via_manifest_model_and_boolean_cut() {
        let model: Model = serde_json::from_str(
            r#"{
                "name": "cut_gable",
                "nodes": [
                    { "prim": "gable", "w": 3.0, "h": 1.6, "d": 3.0, "y": 0.8 },
                    { "prim": "box", "mode": "cut", "w": 0.8, "h": 0.8, "d": 4.0, "y": 0.6 }
                ],
                "materials": [{ "name": "roof", "preset": "terracotta", "resolution": 24 }]
            }"#,
        )
        .unwrap();
        let built = build(&model).expect("manifest Model with gable + cut builds");
        assert!(built.triangles() > 20);
    }

    #[test]
    fn chisel_2_0_primitives_build_from_json_with_valid_uvs_normals_flex_and_glb() {
        let keep_json = r#"{
            "name": "elderglen_keep_v2",
            "nodes": [
                { "prim": "buttress", "part": 0, "w": 1.2, "h": 4.6, "d": 1.3, "taper": 0.6, "x": -2.4, "y": 2.3, "z": 2.2 },
                { "prim": "ruin_arch", "part": 0, "w": 3.6, "h": 4.4, "d": 0.9, "span": 2.1, "fracture": 7, "x": 3.8, "y": 2.2 },
                { "prim": "dormer", "part": 1, "w": 1.3, "h": 1.7, "d": 1.3, "y": 4.2, "z": 1.8 },
                { "prim": "banner", "part": 2, "w": 0.95, "h": 2.6, "d": 0.06, "wave": 0.14, "y": 3.1, "z": 2.6 },
                { "prim": "gable", "part": 1, "w": 5.0, "h": 2.2, "d": 4.5, "overhang": 0.4, "y": 5.5 },
                { "prim": "mullion", "part": 1, "w": 1.1, "h": 1.5, "d": 0.26, "cols": 2, "rows": 3, "sill": true, "y": 2.4, "z": 2.3 }
            ],
            "materials": [
                { "name": "ancient_stone", "preset": "ashlar", "weathering": 0.9, "moss": 0.3 },
                { "name": "roof_and_trim", "preset": "oak", "weathering": 0.6 },
                { "name": "heraldic_cloth", "preset": "linen", "color": [0.72, 0.14, 0.16, 1.0], "weathering": 0.4 }
            ]
        }"#;
        let built = build_str(keep_json).expect("Chisel 2.0 keep model builds");
        assert_eq!(built.parts.len(), 3);
        for part in &built.parts {
            let m = &part.mesh;
            assert!(!m.positions.is_empty(), "{} non-empty", part.name);
            assert_eq!(m.normals.len(), m.positions.len());
            assert_eq!(m.uvs.len(), m.positions.len());
            assert_eq!(m.tangents.len(), m.positions.len());
            assert_eq!(m.colors.len(), m.positions.len());
            assert!(!m.indices.is_empty() && m.indices.len() % 3 == 0);
            for p in &m.positions {
                assert!(p.iter().all(|v| v.is_finite()));
            }
            for n in &m.normals {
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!(n.iter().all(|v| v.is_finite()) && (len - 1.0).abs() < 1e-2);
            }
            for uv in &m.uvs {
                assert!(uv.iter().all(|v| v.is_finite()));
            }
            for c in &m.colors {
                assert!(c.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
            }
        }

        // Verify banner preserves vertex-alpha wind-flex gradient after welding + AO bake.
        let banner_mesh = &built.parts[2].mesh;
        let max_a = banner_mesh.colors.iter().map(|c| c[3]).fold(0.0f32, f32::max);
        let min_a = banner_mesh.colors.iter().map(|c| c[3]).fold(1.0f32, f32::min);
        assert!(max_a > 0.99, "banner crossbar stays rigid: {max_a}");
        assert!(min_a < 0.20, "banner pennant tips keep wind flex: {min_a}");

        // Verify boolean SDF cut works on new primitives too.
        let cut_ruin = build_str(
            r#"{
                "name": "cut_buttress",
                "nodes": [
                    { "prim": "buttress", "w": 1.2, "h": 3.6, "d": 1.2, "taper": 0.5, "y": 1.8 },
                    { "prim": "box", "mode": "cut", "w": 2.0, "h": 0.6, "d": 0.6, "y": 1.5, "z": 0.4 }
                ],
                "materials": [{ "name": "stone", "preset": "ashlar", "resolution": 24 }]
            }"#,
        )
        .expect("buttress with boolean cut builds");
        assert!(cut_ruin.triangles() > 20);

        let glb = export_glb(&built).expect("exports GLB");
        assert_eq!(&glb[0..4], b"glTF");
    }
}
