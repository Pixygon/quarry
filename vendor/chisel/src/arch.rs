//! Architectural procedural primitives: `gable`, `arch`, `mullion`, and `battlement`.
//!
//! Each primitive generates a clean, watertight, outward-wound indexed [`MeshData`]
//! with crisp hard face normals (and smooth curved intrados normals on arches),
//! plus a matching signed-distance evaluator so the same shapes can also participate
//! in boolean `cut` / `blend` / `intersect` groups.

use infinite_manifest::shape::Prim;
use serde::{Deserialize, Serialize};

use crate::MeshData;

type V3 = [f32; 3];

/// Known architectural primitive names recognized by Chisel.
pub const ARCH_PRIMS: &[&str] = &["gable", "arch", "pointed_arch", "mullion", "battlement"];

/// Returns `true` when `name` is one of Chisel's architectural primitives.
pub fn is_arch_prim(name: &str) -> bool {
    ARCH_PRIMS.contains(&name)
}

/// Pitched A-frame gable roof prism with optional overhanging eaves and verges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GableSpec {
    /// Footprint width across the gable span (X), in metres. Default `1.0`.
    #[serde(default = "one")]
    pub w: f32,
    /// Ridge height from eaves base to peak (Y), in metres. Default `1.0`.
    #[serde(default = "one")]
    pub h: f32,
    /// Ridge length along Z, in metres. Default `1.0`.
    #[serde(default = "one")]
    pub d: f32,
    /// Eave & verge overhang past the footprint, in metres. Default `0.2`.
    #[serde(default = "default_overhang", alias = "eaves")]
    pub overhang: f32,
    /// Optional roof slab fascia thickness. Defaults to `(h * 0.08).clamp(0.06, 0.20)`.
    #[serde(default)]
    pub thickness: Option<f32>,
}

impl Default for GableSpec {
    fn default() -> Self {
        Self {
            w: 1.0,
            h: 1.0,
            d: 1.0,
            overhang: default_overhang(),
            thickness: None,
        }
    }
}

impl GableSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([1.0, p.h.max(0.05), 1.0]);
        // `r2` carries explicit overhang when coming through `infinite_manifest::shape::Prim`:
        // negative `r2` means explicit 0.0 overhang; 0.0 uses the default 0.2 m eaves.
        let overhang = if p.r2 < 0.0 {
            0.0
        } else if p.r2 > 0.0 {
            p.r2
        } else {
            default_overhang().min(s[0].min(s[2]) * 0.35)
        };
        let thickness = (p.rounded > 0.0).then_some(p.rounded);
        Self {
            w: s[0].max(0.05),
            h: s[1].max(0.05),
            d: s[2].max(0.05),
            overhang,
            thickness,
        }
    }

    pub fn fascia_thickness(&self) -> f32 {
        self.thickness
            .unwrap_or_else(|| (self.h * 0.08).clamp(0.06, 0.20))
            .max(0.02)
    }

    pub fn half_extents(&self) -> V3 {
        let hw = self.w.max(0.05) * 0.5;
        let hh = self.h.max(0.05) * 0.5;
        let hd = self.d.max(0.05) * 0.5;
        let ov = self.overhang.max(0.0);
        if ov <= 1e-4 {
            return [hw, hh, hd];
        }
        let t = self.fascia_thickness();
        let slope_len = (hw * hw + hh * hh).sqrt().max(1e-5);
        let ny = (hw / slope_len).max(0.15);
        let extra_x = ov * (hw / slope_len) + t;
        let extra_y = (t / ny).max(ov * (hh / slope_len));
        [hw + extra_x, hh + extra_y, hd + ov]
    }
}

/// Stone archway / portal opening (semicircular or pointed Gothic).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchSpec {
    /// Total outer width (X), in metres. Default `2.0`.
    #[serde(default = "two")]
    pub w: f32,
    /// Total outer height (Y), in metres. Default `2.6`.
    #[serde(default = "default_arch_h")]
    pub h: f32,
    /// Wall thickness / depth along Z, in metres. Default `0.6`.
    #[serde(default = "default_arch_d")]
    pub d: f32,
    /// Clear opening width (X). Defaults to `w * 0.58` (or `w - 2 * thickness`).
    #[serde(default)]
    pub span: Option<f32>,
    /// Pier & crown stone thickness. Defaults to `(w - span) * 0.5`.
    #[serde(default)]
    pub thickness: Option<f32>,
    /// When `true`, generates a pointed Gothic / storybook ogive arch. Default `false`.
    #[serde(default)]
    pub pointed: bool,
}

impl Default for ArchSpec {
    fn default() -> Self {
        Self {
            w: 2.0,
            h: default_arch_h(),
            d: default_arch_d(),
            span: None,
            thickness: None,
            pointed: false,
        }
    }
}

impl ArchSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([2.0, p.h.max(0.1), 0.6]);
        let w = s[0].max(0.1);
        let h = s[1].max(0.1);
        let d = s[2].max(0.05);
        // Encoding convention for `infinite_manifest::shape::Prim`:
        // - `r2 > 0.0` carries explicit `span`
        // - `rounded > 0.0` carries explicit `thickness`
        // - `seed & 1 != 0` or `prim == "pointed_arch"` selects pointed Gothic arch
        let span = (p.r2 > 0.0).then_some(p.r2);
        let thickness = (p.rounded > 0.0).then_some(p.rounded);
        let pointed = p.prim == "pointed_arch" || (p.seed & 1) != 0;
        Self {
            w,
            h,
            d,
            span,
            thickness,
            pointed,
        }
    }

    /// Resolved `(half_span, crown_thickness, y_spring, arch_rise)`.
    fn resolved_dims(&self) -> (f32, f32, f32, f32) {
        let w = self.w.max(0.1);
        let h = self.h.max(0.1);
        let hw = w * 0.5;
        let hh = h * 0.5;
        let span = match (self.span, self.thickness) {
            (Some(s), _) => s,
            (None, Some(t)) => (w - 2.0 * t).max(w * 0.2),
            (None, None) => w * 0.58,
        };
        let rx = (span * 0.5).clamp(w * 0.08, hw - (w * 0.05).max(0.02));
        let pier = (hw - rx).max(0.02);
        let crown = self
            .thickness
            .unwrap_or(pier)
            .clamp(h * 0.05, h * 0.45);
        let open_h = (h - crown).max(h * 0.25);
        let arch_rise = if self.pointed {
            (rx * 1.35).min(open_h * 0.72)
        } else {
            rx.min(open_h * 0.68)
        }
        .max(0.03);
        let arch_top = hh - crown;
        let y_spring = (arch_top - arch_rise).max(-hh + 0.02 * h);
        let actual_rise = (arch_top - y_spring).max(0.02);
        (rx, crown, y_spring, actual_rise)
    }

    pub fn half_extents(&self) -> V3 {
        [
            self.w.max(0.1) * 0.5,
            self.h.max(0.1) * 0.5,
            self.d.max(0.05) * 0.5,
        ]
    }
}

/// Recessed architectural window frame with outer timber surround, crossbars, sill, and recessed back pane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MullionSpec {
    /// Outer window width (X), in metres. Default `1.0`.
    #[serde(default = "one")]
    pub w: f32,
    /// Outer window height (Y), in metres. Default `1.4`.
    #[serde(default = "default_mullion_h")]
    pub h: f32,
    /// Outer frame depth (Z), in metres. Default `0.22`.
    #[serde(default = "default_mullion_d")]
    pub d: f32,
    /// Outer frame timber width. Defaults to `(w.min(h) * 0.11).clamp(0.05, 0.18)`.
    #[serde(default)]
    pub frame: Option<f32>,
    /// Horizontal pane count (`cols - 1` vertical mullion bars). Default `2`.
    #[serde(default = "two_u32")]
    pub cols: u32,
    /// Vertical pane count (`rows - 1` horizontal transom bars). Default `2`.
    #[serde(default = "two_u32")]
    pub rows: u32,
    /// Include projecting window sill at the bottom. Default `true`.
    #[serde(default = "default_true")]
    pub sill: bool,
    /// Back pane recess depth from front face. Defaults to `d * 0.35`.
    #[serde(default)]
    pub recess: Option<f32>,
}

impl Default for MullionSpec {
    fn default() -> Self {
        Self {
            w: 1.0,
            h: default_mullion_h(),
            d: default_mullion_d(),
            frame: None,
            cols: 2,
            rows: 2,
            sill: true,
            recess: None,
        }
    }
}

impl MullionSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([1.0, p.h.max(0.1), 0.22]);
        let frame = (p.rounded > 0.0).then_some(p.rounded);
        let recess = (p.r2 > 0.0).then_some(p.r2);
        // Optional bit-packed cols/rows/sill in `seed` when coming through `Prim`:
        // seed == 0 => default (cols=2, rows=2, sill=true).
        let (cols, rows, sill) = if p.seed != 0 {
            let c = (p.seed & 0xFF).max(1);
            let r = ((p.seed >> 8) & 0xFF).max(1);
            let no_sill = ((p.seed >> 16) & 1) != 0;
            (c, r, !no_sill)
        } else {
            (2, 2, true)
        };
        Self {
            w: s[0].max(0.12),
            h: s[1].max(0.12),
            d: s[2].max(0.04),
            frame,
            cols,
            rows,
            sill,
            recess,
        }
    }

    pub fn half_extents(&self) -> V3 {
        let w = self.w.max(0.12);
        let h = self.h.max(0.12);
        let d = self.d.max(0.04);
        let f = self
            .frame
            .unwrap_or_else(|| (w.min(h) * 0.11).clamp(0.05, 0.18))
            .min(w.min(h) * 0.35);
        if self.sill {
            let sill_over = f * 0.65;
            let sill_h = (f * 0.85).clamp(0.04, 0.16);
            let sill_proj = (d * 0.45).clamp(0.04, 0.16);
            [
                w * 0.5 + sill_over,
                h * 0.5 + sill_h * 0.75,
                d * 0.5 + sill_proj,
            ]
        } else {
            [w * 0.5, h * 0.5, d * 0.5]
        }
    }
}

/// Crenellated parapet strip with breastwork wall, spaced merlons, and coping caps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattlementSpec {
    /// Strip length along X, in metres. Default `4.0`.
    #[serde(default = "four")]
    pub w: f32,
    /// Total parapet height including merlons (Y), in metres. Default `1.2`.
    #[serde(default = "default_battlement_h")]
    pub h: f32,
    /// Wall thickness along Z, in metres. Default `0.45`.
    #[serde(default = "default_battlement_d")]
    pub d: f32,
    /// Number of merlon teeth along the strip (clamped `1..=64`). Default `4`.
    #[serde(default = "four_u32")]
    pub merlons: u32,
}

impl Default for BattlementSpec {
    fn default() -> Self {
        Self {
            w: 4.0,
            h: default_battlement_h(),
            d: default_battlement_d(),
            merlons: 4,
        }
    }
}

impl BattlementSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([4.0, p.h.max(0.1), 0.45]);
        let merlons = if p.seed > 0 {
            p.seed.clamp(1, 64)
        } else if p.r2 >= 1.0 {
            (p.r2.round() as u32).clamp(1, 64)
        } else {
            4
        };
        Self {
            w: s[0].max(0.2),
            h: s[1].max(0.15),
            d: s[2].max(0.08),
            merlons,
        }
    }

    pub fn half_extents(&self) -> V3 {
        let h = self.h.max(0.15);
        let cap_h = ((h * 0.44) * 0.16).clamp(0.02, 0.10);
        [
            self.w.max(0.2) * 0.5 + cap_h * 0.3,
            h * 0.5,
            self.d.max(0.08) * 0.5 + cap_h * 0.35,
        ]
    }
}

fn one() -> f32 {
    1.0
}
fn two() -> f32 {
    2.0
}
fn four() -> f32 {
    4.0
}
fn two_u32() -> u32 {
    2
}
fn four_u32() -> u32 {
    4
}
fn default_true() -> bool {
    true
}
fn default_overhang() -> f32 {
    0.2
}
fn default_arch_h() -> f32 {
    2.6
}
fn default_arch_d() -> f32 {
    0.6
}
fn default_mullion_h() -> f32 {
    1.4
}
fn default_mullion_d() -> f32 {
    0.22
}
fn default_battlement_h() -> f32 {
    1.2
}
fn default_battlement_d() -> f32 {
    0.45
}

// ---------------------------------------------------------------------------
// Exact analytic mesh builders
// ---------------------------------------------------------------------------

/// Build a watertight pitched A-frame gable roof prism with optional overhanging eaves.
pub fn mesh_gable(spec: &GableSpec) -> MeshData {
    let w = spec.w.max(0.05);
    let h = spec.h.max(0.05);
    let d = spec.d.max(0.05);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let mut m = MeshData::default();

    // 1. Solid gable triangular prism core (attic volume).
    let bl = [-hw, -hh];
    let br = [hw, -hh];
    let top = [0.0, hh];
    let n_r = norm2([hh, hw]);
    let n_l = norm2([-hh, hw]);

    // Front gable triangle (+Z)
    push_tri(
        &mut m,
        [bl[0], bl[1], hd],
        [br[0], br[1], hd],
        [top[0], top[1], hd],
        [0.0, 0.0, 1.0],
        0.98,
    );
    // Back gable triangle (-Z)
    push_tri(
        &mut m,
        [br[0], br[1], -hd],
        [bl[0], bl[1], -hd],
        [top[0], top[1], -hd],
        [0.0, 0.0, -1.0],
        0.98,
    );
    // Bottom face (-Y)
    push_quad(
        &mut m,
        [bl[0], bl[1], -hd],
        [br[0], br[1], -hd],
        [br[0], br[1], hd],
        [bl[0], bl[1], hd],
        [0.0, -1.0, 0.0],
        0.86,
    );
    // Right roof slope
    push_quad(
        &mut m,
        [br[0], br[1], hd],
        [br[0], br[1], -hd],
        [top[0], top[1], -hd],
        [top[0], top[1], hd],
        [n_r[0], n_r[1], 0.0],
        1.0,
    );
    // Left roof slope
    push_quad(
        &mut m,
        [top[0], top[1], hd],
        [top[0], top[1], -hd],
        [bl[0], bl[1], -hd],
        [bl[0], bl[1], hd],
        [n_l[0], n_l[1], 0.0],
        1.0,
    );

    // 2. Overhanging roof eaves & bargeboard chevron slab.
    let ov = spec.overhang.max(0.0);
    if ov > 1e-4 {
        let t = spec.fascia_thickness();
        let dir_r = norm2([hw, -hh]);
        let dir_l = norm2([-hw, -hh]);
        let ny = n_r[1].max(0.15);

        let r_in = [0.0, hh];
        let r_out = [0.0, hh + t / ny];
        let er_in = [hw + dir_r[0] * ov, -hh + dir_r[1] * ov];
        let er_out = [er_in[0] + n_r[0] * t, er_in[1] + n_r[1] * t];
        let el_in = [-hw + dir_l[0] * ov, -hh + dir_l[1] * ov];
        let el_out = [el_in[0] + n_l[0] * t, el_in[1] + n_l[1] * t];

        let zd = hd + ov;
        // Front (+Z) chevron faces (two convex quads meeting at the mitered ridge)
        push_quad(
            &mut m,
            [r_in[0], r_in[1], zd],
            [er_in[0], er_in[1], zd],
            [er_out[0], er_out[1], zd],
            [r_out[0], r_out[1], zd],
            [0.0, 0.0, 1.0],
            0.97,
        );
        push_quad(
            &mut m,
            [el_in[0], el_in[1], zd],
            [r_in[0], r_in[1], zd],
            [r_out[0], r_out[1], zd],
            [el_out[0], el_out[1], zd],
            [0.0, 0.0, 1.0],
            0.97,
        );
        // Back (-Z) chevron faces
        push_quad(
            &mut m,
            [er_in[0], er_in[1], -zd],
            [r_in[0], r_in[1], -zd],
            [r_out[0], r_out[1], -zd],
            [er_out[0], er_out[1], -zd],
            [0.0, 0.0, -1.0],
            0.97,
        );
        push_quad(
            &mut m,
            [r_in[0], r_in[1], -zd],
            [el_in[0], el_in[1], -zd],
            [el_out[0], el_out[1], -zd],
            [r_out[0], r_out[1], -zd],
            [0.0, 0.0, -1.0],
            0.97,
        );

        // Perimeter faces of the chevron extruded along Z:
        // Right top slope
        push_quad(
            &mut m,
            [er_out[0], er_out[1], zd],
            [er_out[0], er_out[1], -zd],
            [r_out[0], r_out[1], -zd],
            [r_out[0], r_out[1], zd],
            [n_r[0], n_r[1], 0.0],
            1.0,
        );
        // Right eave fascia
        push_quad(
            &mut m,
            [er_in[0], er_in[1], zd],
            [er_in[0], er_in[1], -zd],
            [er_out[0], er_out[1], -zd],
            [er_out[0], er_out[1], zd],
            [dir_r[0], dir_r[1], 0.0],
            0.94,
        );
        // Right eave soffit (underside — subtle cavity darkening)
        push_quad(
            &mut m,
            [r_in[0], r_in[1], zd],
            [r_in[0], r_in[1], -zd],
            [er_in[0], er_in[1], -zd],
            [er_in[0], er_in[1], zd],
            [-n_r[0], -n_r[1], 0.0],
            0.82,
        );
        // Left eave soffit (underside — subtle cavity darkening)
        push_quad(
            &mut m,
            [el_in[0], el_in[1], zd],
            [el_in[0], el_in[1], -zd],
            [r_in[0], r_in[1], -zd],
            [r_in[0], r_in[1], zd],
            [-n_l[0], -n_l[1], 0.0],
            0.82,
        );
        // Left eave fascia
        push_quad(
            &mut m,
            [el_out[0], el_out[1], zd],
            [el_out[0], el_out[1], -zd],
            [el_in[0], el_in[1], -zd],
            [el_in[0], el_in[1], zd],
            [dir_l[0], dir_l[1], 0.0],
            0.94,
        );
        // Left top slope
        push_quad(
            &mut m,
            [r_out[0], r_out[1], zd],
            [r_out[0], r_out[1], -zd],
            [el_out[0], el_out[1], -zd],
            [el_out[0], el_out[1], zd],
            [n_l[0], n_l[1], 0.0],
            1.0,
        );
    }

    m
}

/// Build a watertight stone archway / portal (round Romanesque or pointed Gothic).
pub fn mesh_arch(spec: &ArchSpec, detail: u32) -> MeshData {
    let w = spec.w.max(0.1);
    let h = spec.h.max(0.1);
    let d = spec.d.max(0.05);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let (rx, _crown, y_spring, arch_rise) = spec.resolved_dims();

    // Multiple of 4 so top-right and top-left corners land on exact samples and the
    // apex lands cleanly at `segs / 2`.
    let segs = (((detail as usize / 2).clamp(12, 32) + 3) / 4) * 4;
    let k_r = segs / 4;
    let k_l = segs - k_r;

    let mut inner_pts: Vec<[f32; 2]> = Vec::with_capacity(segs + 1);
    let mut inner_ns: Vec<[f32; 2]> = Vec::with_capacity(segs + 1);
    let mut outer_pts: Vec<[f32; 2]> = Vec::with_capacity(segs + 1);

    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let (pt, n) = arch_curve_point(u, rx, y_spring, arch_rise, spec.pointed);
        inner_pts.push(pt);
        inner_ns.push(n);

        let opt = if i <= k_r {
            let t = i as f32 / k_r as f32;
            [hw, y_spring + (hh - y_spring) * t]
        } else if i <= k_l {
            let t = (i - k_r) as f32 / (k_l - k_r) as f32;
            [hw - w * t, hh]
        } else {
            let t = (i - k_l) as f32 / (segs - k_l) as f32;
            [-hw, hh - (hh - y_spring) * t]
        };
        outer_pts.push(opt);
    }

    let mut m = MeshData::default();

    // 1. Spandrel + arch ring (y >= y_spring)
    for i in 0..segs {
        let p0 = inner_pts[i];
        let p1 = inner_pts[i + 1];
        let q0 = outer_pts[i];
        let q1 = outer_pts[i + 1];

        // Front spandrel (+Z)
        push_quad(
            &mut m,
            [p0[0], p0[1], hd],
            [q0[0], q0[1], hd],
            [q1[0], q1[1], hd],
            [p1[0], p1[1], hd],
            [0.0, 0.0, 1.0],
            0.98,
        );
        // Back spandrel (-Z)
        push_quad(
            &mut m,
            [q0[0], q0[1], -hd],
            [p0[0], p0[1], -hd],
            [p1[0], p1[1], -hd],
            [q1[0], q1[1], -hd],
            [0.0, 0.0, -1.0],
            0.98,
        );
        // Outer perimeter wall
        let out_n = if i < k_r {
            [1.0, 0.0, 0.0]
        } else if i < k_l {
            [0.0, 1.0, 0.0]
        } else {
            [-1.0, 0.0, 0.0]
        };
        push_quad(
            &mut m,
            [q0[0], q0[1], hd],
            [q0[0], q0[1], -hd],
            [q1[0], q1[1], -hd],
            [q1[0], q1[1], hd],
            out_n,
            1.0,
        );

        // Smooth curved inner arch intrados (soffit) with subtle cavity darkening.
        // At the pointed apex, split the normal so the Gothic peak stays crisp.
        let (n0, n1) = if spec.pointed && (i + 1 == segs / 2 || i == segs / 2) {
            let fn2 = norm2([-(p1[1] - p0[1]), p1[0] - p0[0]]);
            (fn2, fn2)
        } else {
            (inner_ns[i], inner_ns[i + 1])
        };
        let shade_intrados = 0.84;
        push_smooth_quad(
            &mut m,
            ([p0[0], p0[1], -hd], [n0[0], n0[1], 0.0]),
            ([p0[0], p0[1], hd], [n0[0], n0[1], 0.0]),
            ([p1[0], p1[1], hd], [n1[0], n1[1], 0.0]),
            ([p1[0], p1[1], -hd], [n1[0], n1[1], 0.0]),
            shade_intrados,
        );
    }

    // 2. Left and right vertical jamb piers (y in [-hh, y_spring])
    if y_spring > -hh + 1e-5 {
        // Right pier: x in [rx, hw]
        // Front (+Z)
        push_quad(
            &mut m,
            [rx, -hh, hd],
            [hw, -hh, hd],
            [hw, y_spring, hd],
            [rx, y_spring, hd],
            [0.0, 0.0, 1.0],
            0.98,
        );
        // Back (-Z)
        push_quad(
            &mut m,
            [hw, -hh, -hd],
            [rx, -hh, -hd],
            [rx, y_spring, -hd],
            [hw, y_spring, -hd],
            [0.0, 0.0, -1.0],
            0.98,
        );
        // Outer right (+X)
        push_quad(
            &mut m,
            [hw, -hh, hd],
            [hw, -hh, -hd],
            [hw, y_spring, -hd],
            [hw, y_spring, hd],
            [1.0, 0.0, 0.0],
            1.0,
        );
        // Inner right jamb (-X, facing portal opening)
        push_quad(
            &mut m,
            [rx, -hh, -hd],
            [rx, -hh, hd],
            [rx, y_spring, hd],
            [rx, y_spring, -hd],
            [-1.0, 0.0, 0.0],
            0.88,
        );
        // Bottom (-Y)
        push_quad(
            &mut m,
            [rx, -hh, -hd],
            [hw, -hh, -hd],
            [hw, -hh, hd],
            [rx, -hh, hd],
            [0.0, -1.0, 0.0],
            0.82,
        );

        // Left pier: x in [-hw, -rx]
        // Front (+Z)
        push_quad(
            &mut m,
            [-hw, -hh, hd],
            [-rx, -hh, hd],
            [-rx, y_spring, hd],
            [-hw, y_spring, hd],
            [0.0, 0.0, 1.0],
            0.98,
        );
        // Back (-Z)
        push_quad(
            &mut m,
            [-rx, -hh, -hd],
            [-hw, -hh, -hd],
            [-hw, y_spring, -hd],
            [-rx, y_spring, -hd],
            [0.0, 0.0, -1.0],
            0.98,
        );
        // Outer left (-X)
        push_quad(
            &mut m,
            [-hw, -hh, -hd],
            [-hw, -hh, hd],
            [-hw, y_spring, hd],
            [-hw, y_spring, -hd],
            [-1.0, 0.0, 0.0],
            1.0,
        );
        // Inner left jamb (+X, facing portal opening)
        push_quad(
            &mut m,
            [-rx, -hh, hd],
            [-rx, -hh, -hd],
            [-rx, y_spring, -hd],
            [-rx, y_spring, hd],
            [1.0, 0.0, 0.0],
            0.88,
        );
        // Bottom (-Y)
        push_quad(
            &mut m,
            [-hw, -hh, -hd],
            [-rx, -hh, -hd],
            [-rx, -hh, hd],
            [-hw, -hh, hd],
            [0.0, -1.0, 0.0],
            0.82,
        );
    }

    m
}

/// Sample point and inward-facing normal (pointing into the portal opening) along the arch curve.
/// `u` runs `0.0` (right spring) → `0.5` (apex) → `1.0` (left spring).
fn arch_curve_point(u: f32, rx: f32, y_spring: f32, rise: f32, pointed: bool) -> ([f32; 2], [f32; 2]) {
    if !pointed {
        let th = u * std::f32::consts::PI;
        let (st, ct) = th.sin_cos();
        let pt = [rx * ct, y_spring + rise * st];
        let n = norm2([-ct / rx.max(1e-4), -st / rise.max(1e-4)]);
        return (pt, n);
    }

    let left = u > 0.5;
    let t = if left { (1.0 - u) * 2.0 } else { u * 2.0 }.clamp(0.0, 1.0);

    let (x, y, nx, ny) = if rise > rx * 1.001 {
        // True circular Gothic ogive: circle centered at (-cx, y_spring) of radius R = rx + cx
        // passing through (+rx, y_spring) and (0, y_spring + rise).
        let cx = (rise * rise - rx * rx) / (2.0 * rx);
        let r = rx + cx;
        let a_max = rise.atan2(cx);
        let a = t * a_max;
        let (sa, ca) = a.sin_cos();
        (-cx + r * ca, y_spring + r * sa, -ca, -sa)
    } else {
        // Pointed power arch when rise <= half-span.
        let s = (1.0 - t).max(0.0);
        let exp = 1.45f32;
        let x = rx * s;
        let y = y_spring + rise * (1.0 - s.powf(exp));
        // Tangent wrt t: dx/dt = -rx, dy/dt = rise * exp * s^(exp - 1)
        let dydt = rise * exp * s.max(1e-4).powf(exp - 1.0);
        let n = norm2([-dydt, -rx]);
        (x, y, n[0], n[1])
    };

    if left {
        ([-x, y], [-nx, ny])
    } else {
        ([x, y], [nx, ny])
    }
}

/// Build a watertight recessed window frame with outer surround, crossbars, sill, and recessed back pane.
pub fn mesh_mullion(spec: &MullionSpec) -> MeshData {
    let w = spec.w.max(0.12);
    let h = spec.h.max(0.12);
    let d = spec.d.max(0.04);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let f = spec
        .frame
        .unwrap_or_else(|| (w.min(h) * 0.11).clamp(0.05, 0.18))
        .clamp(0.02, w.min(h) * 0.35);

    let inner_w = (w - 2.0 * f).max(0.04);
    let inner_h = (h - 2.0 * f).max(0.04);
    let cols = spec.cols.clamp(1, 12);
    let rows = spec.rows.clamp(1, 12);

    let mut m = MeshData::default();

    // 1. Outer timber surround (left jamb, right jamb, top lintel, bottom rail)
    push_box(&mut m, [-hw + f * 0.5, 0.0, 0.0], [f, h, d], 0.98);
    push_box(&mut m, [hw - f * 0.5, 0.0, 0.0], [f, h, d], 0.98);
    push_box(&mut m, [0.0, hh - f * 0.5, 0.0], [inner_w, f, d], 0.98);
    push_box(&mut m, [0.0, -hh + f * 0.5, 0.0], [inner_w, f, d], 0.96);

    // 2. Projecting bottom window sill
    if spec.sill {
        let sill_over = f * 0.65;
        let sill_h = (f * 0.85).clamp(0.04, 0.16);
        let sill_proj = (d * 0.45).clamp(0.04, 0.16);
        push_box(
            &mut m,
            [0.0, -hh - sill_h * 0.25, sill_proj * 0.5],
            [w + 2.0 * sill_over, sill_h, d + sill_proj],
            0.95,
        );
    }

    // 3. Recessed back pane (inset inside the frame so the window has real depth)
    let recess = spec
        .recess
        .unwrap_or(d * 0.35)
        .clamp(d * 0.1, d * 0.78);
    let pane_d = (d * 0.18).clamp(0.015, (d - recess).max(0.015));
    let pane_z = (hd - recess - pane_d * 0.5).clamp(-hd + pane_d * 0.5, hd - pane_d * 0.5);
    push_box(&mut m, [0.0, 0.0, pane_z], [inner_w, inner_h, pane_d], 0.86);

    // 4. Interior mullion crossbars (vertical mullions & horizontal transoms)
    let bar_w = (f * 0.45).clamp(0.018, inner_w.min(inner_h) * 0.22);
    let bar_d = ((hd - (pane_z + pane_d * 0.5)) * 0.72).clamp(0.015, d * 0.55);
    let bar_z = (pane_z + pane_d * 0.5 + bar_d * 0.5).min(hd - bar_d * 0.5);

    for c in 1..cols {
        let x = -inner_w * 0.5 + inner_w * (c as f32 / cols as f32);
        push_box(&mut m, [x, 0.0, bar_z], [bar_w, inner_h, bar_d], 0.93);
    }
    for r in 1..rows {
        let y = -inner_h * 0.5 + inner_h * (r as f32 / rows as f32);
        push_box(&mut m, [0.0, y, bar_z], [inner_w, bar_w, bar_d], 0.93);
    }

    m
}

/// Build a watertight crenellated parapet strip (`battlement`) with breastwork, merlons, and coping caps.
pub fn mesh_battlement(spec: &BattlementSpec) -> MeshData {
    let w = spec.w.max(0.2);
    let h = spec.h.max(0.15);
    let d = spec.d.max(0.08);
    let (hw, hh) = (w * 0.5, h * 0.5);
    let n = spec.merlons.clamp(1, 64);

    let base_h = h * 0.56;
    let merlon_total_h = h - base_h;
    let cap_h = (merlon_total_h * 0.16).clamp(0.02, 0.10);
    let body_h = (merlon_total_h - cap_h).max(0.02);

    let mut m = MeshData::default();

    // 1. Lower continuous parapet breastwork
    push_box(&mut m, [0.0, -hh + base_h * 0.5, 0.0], [w, base_h, d], 0.96);

    // 2. Spaced merlons + subtle stone coping caps
    if n == 1 {
        let mw = w * 0.5;
        push_box(
            &mut m,
            [0.0, -hh + base_h + body_h * 0.5, 0.0],
            [mw, body_h, d],
            0.98,
        );
        push_box(
            &mut m,
            [0.0, hh - cap_h * 0.5, 0.0],
            [mw + cap_h * 0.5, cap_h, d + cap_h * 0.6],
            1.0,
        );
    } else {
        let gap_ratio = 0.65f32;
        let mw = w / (n as f32 + (n - 1) as f32 * gap_ratio);
        let gap_w = mw * gap_ratio;
        let step = mw + gap_w;
        for i in 0..n {
            let x = -hw + mw * 0.5 + i as f32 * step;
            push_box(
                &mut m,
                [x, -hh + base_h + body_h * 0.5, 0.0],
                [mw, body_h, d],
                0.98,
            );
            push_box(
                &mut m,
                [x, hh - cap_h * 0.5, 0.0],
                [mw + cap_h * 0.5, cap_h, d + cap_h * 0.6],
                1.0,
            );
        }
    }

    m
}

// ---------------------------------------------------------------------------
// Signed-distance evaluators (for boolean cut / blend / intersect groups)
// ---------------------------------------------------------------------------

fn sd_box(p: V3, c: V3, s: V3) -> f32 {
    let q = [
        (p[0] - c[0]).abs() - s[0] * 0.5,
        (p[1] - c[1]).abs() - s[1] * 0.5,
        (p[2] - c[2]).abs() - s[2] * 0.5,
    ];
    let out = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2) + q[2].max(0.0).powi(2)).sqrt();
    out + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// Signed distance to a gable roof prism (negative inside).
pub fn eval_gable(spec: &GableSpec, p: V3) -> f32 {
    let w = spec.w.max(0.05);
    let h = spec.h.max(0.05);
    let d = spec.d.max(0.05);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let n = norm2([hh, hw]);
    // Core triangular prism: bounded by y >= -hh, |x|*n.x + (y - hh)*n.y <= 0, |z| <= hd
    let d_slope = p[0].abs() * n[0] + (p[1] - hh) * n[1];
    let d_bot = -hh - p[1];
    let d_z = p[2].abs() - hd;
    let core = d_slope.max(d_bot).max(d_z);

    let ov = spec.overhang.max(0.0);
    if ov <= 1e-4 {
        return core;
    }
    let t = spec.fascia_thickness();
    let dir_r = norm2([hw, -hh]);
    let eave_x = hw + dir_r[0] * ov;
    let eave_y = -hh + dir_r[1] * ov;
    let d_top = d_slope - t;
    let d_under = -d_slope;
    let d_end = (p[0].abs() - eave_x) * dir_r[0] + (p[1] - eave_y) * dir_r[1];
    let d_z_ov = p[2].abs() - (hd + ov);
    let slab = d_top.max(d_under).max(d_end).max(d_z_ov);
    core.min(slab)
}

/// Signed distance to an archway (outer box minus arch portal opening).
pub fn eval_arch(spec: &ArchSpec, p: V3) -> f32 {
    let w = spec.w.max(0.1);
    let h = spec.h.max(0.1);
    let d = spec.d.max(0.05);
    let (rx, _crown, y_spring, rise) = spec.resolved_dims();
    let outer = sd_box(p, [0.0; 3], [w, h, d]);

    // Opening volume (infinite in Z, open at bottom)
    let ax = p[0].abs();
    let d_open = if p[1] <= y_spring {
        ax - rx
    } else if !spec.pointed {
        let ex = ax / rx.max(1e-4);
        let ey = (p[1] - y_spring) / rise.max(1e-4);
        ((ex * ex + ey * ey).sqrt() - 1.0) * rx.min(rise)
    } else if rise > rx * 1.001 {
        let cx = (rise * rise - rx * rx) / (2.0 * rx);
        let r = rx + cx;
        let dx = ax + cx;
        let dy = p[1] - y_spring;
        (dx * dx + dy * dy).sqrt() - r
    } else {
        let s = (ax / rx.max(1e-4)).clamp(0.0, 2.0);
        let y_curve = y_spring + rise * (1.0 - s.powf(1.45));
        (p[1] - y_curve).max(ax - rx)
    };
    outer.max(-d_open)
}

/// Signed distance to a recessed mullion window frame.
pub fn eval_mullion(spec: &MullionSpec, p: V3) -> f32 {
    let w = spec.w.max(0.12);
    let h = spec.h.max(0.12);
    let d = spec.d.max(0.04);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let f = spec
        .frame
        .unwrap_or_else(|| (w.min(h) * 0.11).clamp(0.05, 0.18))
        .clamp(0.02, w.min(h) * 0.35);
    let inner_w = (w - 2.0 * f).max(0.04);
    let inner_h = (h - 2.0 * f).max(0.04);
    let cols = spec.cols.clamp(1, 12);
    let rows = spec.rows.clamp(1, 12);

    let mut dist = sd_box(p, [-hw + f * 0.5, 0.0, 0.0], [f, h, d])
        .min(sd_box(p, [hw - f * 0.5, 0.0, 0.0], [f, h, d]))
        .min(sd_box(p, [0.0, hh - f * 0.5, 0.0], [inner_w, f, d]))
        .min(sd_box(p, [0.0, -hh + f * 0.5, 0.0], [inner_w, f, d]));

    if spec.sill {
        let sill_over = f * 0.65;
        let sill_h = (f * 0.85).clamp(0.04, 0.16);
        let sill_proj = (d * 0.45).clamp(0.04, 0.16);
        dist = dist.min(sd_box(
            p,
            [0.0, -hh - sill_h * 0.25, sill_proj * 0.5],
            [w + 2.0 * sill_over, sill_h, d + sill_proj],
        ));
    }

    let recess = spec.recess.unwrap_or(d * 0.35).clamp(d * 0.1, d * 0.78);
    let pane_d = (d * 0.18).clamp(0.015, (d - recess).max(0.015));
    let pane_z = (hd - recess - pane_d * 0.5).clamp(-hd + pane_d * 0.5, hd - pane_d * 0.5);
    dist = dist.min(sd_box(p, [0.0, 0.0, pane_z], [inner_w, inner_h, pane_d]));

    let bar_w = (f * 0.45).clamp(0.018, inner_w.min(inner_h) * 0.22);
    let bar_d = ((hd - (pane_z + pane_d * 0.5)) * 0.72).clamp(0.015, d * 0.55);
    let bar_z = (pane_z + pane_d * 0.5 + bar_d * 0.5).min(hd - bar_d * 0.5);

    for c in 1..cols {
        let x = -inner_w * 0.5 + inner_w * (c as f32 / cols as f32);
        dist = dist.min(sd_box(p, [x, 0.0, bar_z], [bar_w, inner_h, bar_d]));
    }
    for r in 1..rows {
        let y = -inner_h * 0.5 + inner_h * (r as f32 / rows as f32);
        dist = dist.min(sd_box(p, [0.0, y, bar_z], [inner_w, bar_w, bar_d]));
    }
    dist
}

/// Signed distance to a crenellated battlement parapet strip.
pub fn eval_battlement(spec: &BattlementSpec, p: V3) -> f32 {
    let w = spec.w.max(0.2);
    let h = spec.h.max(0.15);
    let d = spec.d.max(0.08);
    let (hw, hh) = (w * 0.5, h * 0.5);
    let n = spec.merlons.clamp(1, 64);

    let base_h = h * 0.56;
    let merlon_total_h = h - base_h;
    let cap_h = (merlon_total_h * 0.16).clamp(0.02, 0.10);
    let body_h = (merlon_total_h - cap_h).max(0.02);

    let mut dist = sd_box(p, [0.0, -hh + base_h * 0.5, 0.0], [w, base_h, d]);
    if n == 1 {
        let mw = w * 0.5;
        dist = dist
            .min(sd_box(
                p,
                [0.0, -hh + base_h + body_h * 0.5, 0.0],
                [mw, body_h, d],
            ))
            .min(sd_box(
                p,
                [0.0, hh - cap_h * 0.5, 0.0],
                [mw + cap_h * 0.5, cap_h, d + cap_h * 0.6],
            ));
    } else {
        let gap_ratio = 0.65f32;
        let mw = w / (n as f32 + (n - 1) as f32 * gap_ratio);
        let step = mw * (1.0 + gap_ratio);
        for i in 0..n {
            let x = -hw + mw * 0.5 + i as f32 * step;
            dist = dist
                .min(sd_box(
                    p,
                    [x, -hh + base_h + body_h * 0.5, 0.0],
                    [mw, body_h, d],
                ))
                .min(sd_box(
                    p,
                    [x, hh - cap_h * 0.5, 0.0],
                    [mw + cap_h * 0.5, cap_h, d + cap_h * 0.6],
                ));
        }
    }
    dist
}

// ---------------------------------------------------------------------------
// Low-level mesh emission helpers
// ---------------------------------------------------------------------------

fn norm2(v: [f32; 2]) -> [f32; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l]
}

fn norm3(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}

fn cross3(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn push_v(m: &mut MeshData, p: V3, n: V3, shade: f32) -> u32 {
    m.positions.push(p);
    m.normals.push(norm3(n));
    m.colors.push([shade, shade, shade, 1.0]);
    (m.positions.len() - 1) as u32
}

fn push_tri(m: &mut MeshData, a: V3, b: V3, c: V3, normal: V3, shade: f32) {
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let fn3 = cross3(e1, e2);
    let ia = push_v(m, a, normal, shade);
    let ib = push_v(m, b, normal, shade);
    let ic = push_v(m, c, normal, shade);
    if dot3(fn3, normal) >= 0.0 {
        m.indices.extend_from_slice(&[ia, ib, ic]);
    } else {
        m.indices.extend_from_slice(&[ia, ic, ib]);
    }
}

fn push_quad(m: &mut MeshData, a: V3, b: V3, c: V3, d: V3, normal: V3, shade: f32) {
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let fn3 = cross3(e1, e2);
    let ia = push_v(m, a, normal, shade);
    let ib = push_v(m, b, normal, shade);
    let ic = push_v(m, c, normal, shade);
    let id = push_v(m, d, normal, shade);
    if dot3(fn3, normal) >= 0.0 {
        m.indices.extend_from_slice(&[ia, ib, ic, ia, ic, id]);
    } else {
        m.indices.extend_from_slice(&[ia, ic, ib, ia, id, ic]);
    }
}

fn push_smooth_quad(
    m: &mut MeshData,
    a: (V3, V3),
    b: (V3, V3),
    c: (V3, V3),
    d: (V3, V3),
    shade: f32,
) {
    let avg_n = [
        a.1[0] + b.1[0] + c.1[0] + d.1[0],
        a.1[1] + b.1[1] + c.1[1] + d.1[1],
        a.1[2] + b.1[2] + c.1[2] + d.1[2],
    ];
    let e1 = [b.0[0] - a.0[0], b.0[1] - a.0[1], b.0[2] - a.0[2]];
    let e2 = [c.0[0] - a.0[0], c.0[1] - a.0[1], c.0[2] - a.0[2]];
    let fn3 = cross3(e1, e2);
    let ia = push_v(m, a.0, a.1, shade);
    let ib = push_v(m, b.0, b.1, shade);
    let ic = push_v(m, c.0, c.1, shade);
    let id = push_v(m, d.0, d.1, shade);
    if dot3(fn3, avg_n) >= 0.0 {
        m.indices.extend_from_slice(&[ia, ib, ic, ia, ic, id]);
    } else {
        m.indices.extend_from_slice(&[ia, ic, ib, ia, id, ic]);
    }
}

fn push_box(m: &mut MeshData, center: V3, size: V3, shade: f32) {
    let (cx, cy, cz) = (center[0], center[1], center[2]);
    let (hx, hy, hz) = (size[0] * 0.5, size[1] * 0.5, size[2] * 0.5);
    // +X
    push_quad(
        m,
        [cx + hx, cy - hy, cz + hz],
        [cx + hx, cy - hy, cz - hz],
        [cx + hx, cy + hy, cz - hz],
        [cx + hx, cy + hy, cz + hz],
        [1.0, 0.0, 0.0],
        shade,
    );
    // -X
    push_quad(
        m,
        [cx - hx, cy - hy, cz - hz],
        [cx - hx, cy - hy, cz + hz],
        [cx - hx, cy + hy, cz + hz],
        [cx - hx, cy + hy, cz - hz],
        [-1.0, 0.0, 0.0],
        shade,
    );
    // +Y
    push_quad(
        m,
        [cx - hx, cy + hy, cz + hz],
        [cx + hx, cy + hy, cz + hz],
        [cx + hx, cy + hy, cz - hz],
        [cx - hx, cy + hy, cz - hz],
        [0.0, 1.0, 0.0],
        shade,
    );
    // -Y
    push_quad(
        m,
        [cx - hx, cy - hy, cz - hz],
        [cx + hx, cy - hy, cz - hz],
        [cx + hx, cy - hy, cz + hz],
        [cx - hx, cy - hy, cz + hz],
        [0.0, -1.0, 0.0],
        (shade * 0.90).clamp(0.0, 1.0),
    );
    // +Z
    push_quad(
        m,
        [cx - hx, cy - hy, cz + hz],
        [cx + hx, cy - hy, cz + hz],
        [cx + hx, cy + hy, cz + hz],
        [cx - hx, cy + hy, cz + hz],
        [0.0, 0.0, 1.0],
        shade,
    );
    // -Z
    push_quad(
        m,
        [cx + hx, cy - hy, cz - hz],
        [cx - hx, cy - hy, cz - hz],
        [cx - hx, cy + hy, cz - hz],
        [cx + hx, cy + hy, cz - hz],
        [0.0, 0.0, -1.0],
        shade,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_solid(name: &str, m: &MeshData) {
        assert!(!m.positions.is_empty(), "{name}: positions non-empty");
        assert_eq!(m.normals.len(), m.positions.len(), "{name}: normals match");
        assert_eq!(m.colors.len(), m.positions.len(), "{name}: colors match");
        assert!(!m.indices.is_empty(), "{name}: indices non-empty");
        assert_eq!(m.indices.len() % 3, 0, "{name}: whole triangles");

        for (i, p) in m.positions.iter().enumerate() {
            assert!(
                p.iter().all(|v| v.is_finite()),
                "{name}: finite pos at {i}: {p:?}"
            );
        }
        for (i, n) in m.normals.iter().enumerate() {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!(
                n.iter().all(|v| v.is_finite()) && (l - 1.0).abs() < 1e-3,
                "{name}: unit normal at {i}: {n:?} (len {l})"
            );
        }
        for (i, c) in m.colors.iter().enumerate() {
            assert!(
                c.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                "{name}: clamped color at {i}: {c:?}"
            );
        }

        let mut signed_vol = 0.0f64;
        for tri in m.indices.chunks_exact(3) {
            let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            assert!(
                ia < m.positions.len() && ib < m.positions.len() && ic < m.positions.len(),
                "{name}: index in bounds"
            );
            let (a, b, c) = (m.positions[ia], m.positions[ib], m.positions[ic]);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let fn3 = cross3(e1, e2);
            let avg_n = [
                m.normals[ia][0] + m.normals[ib][0] + m.normals[ic][0],
                m.normals[ia][1] + m.normals[ib][1] + m.normals[ic][1],
                m.normals[ia][2] + m.normals[ib][2] + m.normals[ic][2],
            ];
            let area = (fn3[0] * fn3[0] + fn3[1] * fn3[1] + fn3[2] * fn3[2]).sqrt();
            if area > 1e-7 {
                assert!(
                    dot3(fn3, avg_n) > 0.0,
                    "{name}: triangle wound inward (dot={})",
                    dot3(fn3, avg_n)
                );
            }
            // Signed tetrahedron volume (positive for closed CCW outward solids)
            let cr = [
                b[1] as f64 * c[2] as f64 - b[2] as f64 * c[1] as f64,
                b[2] as f64 * c[0] as f64 - b[0] as f64 * c[2] as f64,
                b[0] as f64 * c[1] as f64 - b[1] as f64 * c[0] as f64,
            ];
            signed_vol += (a[0] as f64 * cr[0] + a[1] as f64 * cr[1] + a[2] as f64 * cr[2]) / 6.0;
        }
        assert!(
            signed_vol > 0.0,
            "{name}: positive outward signed volume, got {signed_vol}"
        );
    }

    #[test]
    fn gable_flush_and_overhang_are_valid_solids() {
        let flush = mesh_gable(&GableSpec {
            w: 6.0,
            h: 2.5,
            d: 8.0,
            overhang: 0.0,
            thickness: None,
        });
        assert_valid_solid("gable_flush", &flush);

        let eaves = mesh_gable(&GableSpec {
            w: 6.0,
            h: 2.5,
            d: 8.0,
            overhang: 0.4,
            thickness: Some(0.14),
        });
        assert_valid_solid("gable_eaves", &eaves);
        assert!(
            eaves.indices.len() > flush.indices.len(),
            "eaves add roof slab geometry"
        );
    }

    #[test]
    fn arch_round_and_pointed_gothic_are_valid_solids() {
        let round = mesh_arch(
            &ArchSpec {
                w: 3.0,
                h: 3.6,
                d: 0.8,
                span: Some(1.8),
                thickness: None,
                pointed: false,
            },
            40,
        );
        assert_valid_solid("arch_round", &round);

        let gothic = mesh_arch(
            &ArchSpec {
                w: 3.0,
                h: 4.2,
                d: 0.8,
                span: Some(1.8),
                thickness: Some(0.55),
                pointed: true,
            },
            40,
        );
        assert_valid_solid("arch_pointed", &gothic);
    }

    #[test]
    fn mullion_window_frame_is_valid_solid() {
        let win = mesh_mullion(&MullionSpec {
            w: 1.2,
            h: 1.6,
            d: 0.24,
            frame: None,
            cols: 2,
            rows: 3,
            sill: true,
            recess: None,
        });
        assert_valid_solid("mullion", &win);

        let no_sill = mesh_mullion(&MullionSpec {
            sill: false,
            cols: 3,
            rows: 2,
            ..Default::default()
        });
        assert_valid_solid("mullion_no_sill", &no_sill);
    }

    #[test]
    fn battlement_parapet_is_valid_solid() {
        for merlons in [1, 4, 7] {
            let bat = mesh_battlement(&BattlementSpec {
                w: 5.0,
                h: 1.3,
                d: 0.5,
                merlons,
            });
            assert_valid_solid(&format!("battlement_{merlons}"), &bat);
        }
    }
}
