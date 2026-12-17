//! Architectural procedural primitives (Chisel 2.0):
//! `gable`, `arch`, `pointed_arch`, `mullion`, `battlement`,
//! `buttress`, `banner`, `dormer`, and `ruin_arch`.
//!
//! Each primitive generates a clean, watertight, outward-wound indexed [`MeshData`]
//! with crisp hard face normals (and smooth curved normals on arches and cloth banners),
//! plus a matching signed-distance evaluator so the same shapes can also participate
//! in boolean `cut` / `blend` / `intersect` groups.

use infinite_manifest::shape::Prim;
use serde::{Deserialize, Serialize};

use crate::MeshData;

type V3 = [f32; 3];

/// Known architectural primitive names recognized by Chisel.
pub const ARCH_PRIMS: &[&str] = &[
    "gable",
    "arch",
    "pointed_arch",
    "mullion",
    "battlement",
    "buttress",
    "banner",
    "dormer",
    "ruin_arch",
];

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
        let barge_z = (ov * 0.22).clamp(0.03, 0.10);
        let barge_drop = t * 0.42;
        let ridge_h = (t * 0.55).clamp(0.03, 0.12);
        let slope_len = (hw * hw + hh * hh).sqrt().max(1e-5);
        let ny = (hw / slope_len).max(0.15);
        let extra_x = ov * (hw / slope_len) + t + barge_drop * (hh / slope_len);
        let extra_y = (t / ny + ridge_h).max(ov * (hh / slope_len) + barge_drop);
        [hw + extra_x, hh + extra_y, hd + ov + barge_z]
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
        let hood_proj = (d * 0.22).clamp(0.025, 0.10);
        let hood_over = f * 0.35;
        if self.sill {
            let sill_over = f * 0.80;
            let sill_h = (f * 0.90).clamp(0.045, 0.18);
            let corbel_h = sill_h * 0.48;
            let sill_proj = (d * 0.62).clamp(0.06, 0.22);
            [
                w * 0.5 + sill_over.max(hood_over),
                h * 0.5 + sill_h + corbel_h,
                d * 0.5 + sill_proj.max(hood_proj),
            ]
        } else {
            [w * 0.5 + hood_over, h * 0.5 + f * 0.4, d * 0.5 + hood_proj]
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

/// Flared medieval/Gothic stone buttress with wide sloped base, mid-height
/// set-off ledge, and stepped sloped stone cap. Back face is flush at `-d/2`,
/// front flares toward `+d/2`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ButtressSpec {
    /// Base width along X, in metres. Default `1.1`.
    #[serde(default = "default_buttress_w")]
    pub w: f32,
    /// Total height along Y, in metres. Default `4.0`.
    #[serde(default = "four")]
    pub h: f32,
    /// Base projection depth along Z, in metres. Default `1.2`.
    #[serde(default = "default_buttress_d")]
    pub d: f32,
    /// Upward depth taper fraction in `0.0..=0.80` (`0.0` = straight vertical pier,
    /// `0.55` = top narrows to 45% of base depth). Default `0.55`.
    #[serde(default = "default_buttress_taper")]
    pub taper: f32,
}

impl Default for ButtressSpec {
    fn default() -> Self {
        Self {
            w: default_buttress_w(),
            h: 4.0,
            d: default_buttress_d(),
            taper: default_buttress_taper(),
        }
    }
}

impl ButtressSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([default_buttress_w(), p.h.max(0.3), default_buttress_d()]);
        // Encoding convention for `Prim`:
        // - `r2 < 0.0` means explicit `0.0` taper
        // - `r2 > 0.0` means explicit taper
        // - `r2 == 0.0` uses `p.taper` if non-zero, otherwise default `0.55`
        let taper = if p.r2 < 0.0 {
            0.0
        } else if p.r2 > 0.0 {
            p.r2
        } else if p.taper > 0.0 {
            p.taper
        } else {
            default_buttress_taper()
        }
        .clamp(0.0, 0.80);
        Self {
            w: s[0].max(0.15),
            h: s[1].max(0.30),
            d: s[2].max(0.15),
            taper,
        }
    }

    pub fn half_extents(&self) -> V3 {
        let w = self.w.max(0.15);
        let h = self.h.max(0.30);
        let d = self.d.max(0.15);
        let setoff_pad = (w.min(d) * 0.08).clamp(0.02, 0.09);
        [w * 0.5 + setoff_pad, h * 0.5, d * 0.5 + setoff_pad]
    }
}

/// Medieval hanging cloth banner / swallowtail pennant suspended from a horizontal
/// timber/iron crossbar with sculpted wind wave and vertex-alpha wind flex.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BannerSpec {
    /// Cloth width along X, in metres. Default `0.9`.
    #[serde(default = "default_banner_w")]
    pub w: f32,
    /// Total height from crossbar top to pennant tip along Y, in metres. Default `2.4`.
    #[serde(default = "default_banner_h")]
    pub h: f32,
    /// Cloth & crossbar depth scale along Z, in metres. Default `0.06`.
    #[serde(default = "default_banner_d")]
    pub d: f32,
    /// Sculpted wind-wave amplitude along Z, in metres. Default `0.12`.
    #[serde(default = "default_banner_wave")]
    pub wave: f32,
}

impl Default for BannerSpec {
    fn default() -> Self {
        Self {
            w: default_banner_w(),
            h: default_banner_h(),
            d: default_banner_d(),
            wave: default_banner_wave(),
        }
    }
}

impl BannerSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([default_banner_w(), p.h.max(0.3), default_banner_d()]);
        // Encoding convention for `Prim`:
        // - `r2 < 0.0` means explicit `0.0` wave
        // - `r2 > 0.0` means explicit wave amplitude
        // - `r2 == 0.0` uses default `0.12`
        let wave = if p.r2 < 0.0 {
            0.0
        } else if p.r2 > 0.0 {
            p.r2
        } else {
            default_banner_wave()
        };
        let w = s[0].max(0.15);
        let h = s[1].max(0.30);
        let d = s[2].max(0.015);
        Self {
            w,
            h,
            d,
            wave: wave.clamp(0.0, 0.5 * w.max(h)),
        }
    }

    pub fn half_extents(&self) -> V3 {
        let w = self.w.max(0.15);
        let h = self.h.max(0.30);
        let d = self.d.max(0.015);
        let bar_w = w * 1.26;
        let bar_t = d.clamp(0.035, 0.14);
        let wave = self.wave.clamp(0.0, 0.5 * w.max(h));
        [bar_w * 0.5 + bar_t * 0.6, h * 0.5, wave * 1.25 + bar_t]
    }
}

/// Pitched storybook attic dormer with mini gabled roof, overhanging eaves,
/// recessed mullion window frame, and projecting sill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DormerSpec {
    /// Dormer body width along X, in metres. Default `1.2`.
    #[serde(default = "default_dormer_w")]
    pub w: f32,
    /// Total height from sill base to mini gable ridge along Y, in metres. Default `1.6`.
    #[serde(default = "default_dormer_h")]
    pub h: f32,
    /// Dormer projection depth along Z, in metres. Default `1.3`.
    #[serde(default = "default_dormer_d")]
    pub d: f32,
}

impl Default for DormerSpec {
    fn default() -> Self {
        Self {
            w: default_dormer_w(),
            h: default_dormer_h(),
            d: default_dormer_d(),
        }
    }
}

impl DormerSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([default_dormer_w(), p.h.max(0.4), default_dormer_d()]);
        Self {
            w: s[0].max(0.30),
            h: s[1].max(0.40),
            d: s[2].max(0.30),
        }
    }

    pub fn half_extents(&self) -> V3 {
        let w = self.w.max(0.30);
        let h = self.h.max(0.40);
        let d = self.d.max(0.30);
        let ov = (w * 0.14).clamp(0.08, 0.24);
        let t = ((h * 0.42) * 0.12).clamp(0.04, 0.12);
        let sill_proj = (w * 0.10).clamp(0.06, 0.16);
        let sill_h = (w * 0.08).clamp(0.05, 0.12);
        [
            w * 0.5 + ov + t,
            h * 0.5 + t * 2.0 + sill_h,
            d * 0.5 + ov.max(sill_proj) + t,
        ]
    }
}

/// Weathered ancient stone viaduct / aqueduct arch with fractured, stepped
/// asymmetric ruined stone top edge, impost capitals, and plinth bases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuinArchSpec {
    /// Total outer width along X, in metres. Default `3.2`.
    #[serde(default = "default_ruin_arch_w")]
    pub w: f32,
    /// Maximum outer height along Y, in metres. Default `4.0`.
    #[serde(default = "four")]
    pub h: f32,
    /// Wall / masonry depth along Z, in metres. Default `0.9`.
    #[serde(default = "default_ruin_arch_d")]
    pub d: f32,
    /// Clear arch opening width (X). Defaults to `w * 0.56`.
    #[serde(default)]
    pub span: Option<f32>,
    /// Deterministic fracture seed for asymmetric stepped ruined top edge. Default `1`.
    #[serde(default = "one_u32")]
    pub fracture: u32,
}

impl Default for RuinArchSpec {
    fn default() -> Self {
        Self {
            w: default_ruin_arch_w(),
            h: 4.0,
            d: default_ruin_arch_d(),
            span: None,
            fracture: 1,
        }
    }
}

impl RuinArchSpec {
    pub fn from_prim(p: &Prim) -> Self {
        let s = p.size.unwrap_or([default_ruin_arch_w(), p.h.max(0.5), default_ruin_arch_d()]);
        let span = (p.r2 > 0.0).then_some(p.r2);
        let fracture = if p.seed == 0 { 1 } else { p.seed };
        Self {
            w: s[0].max(0.40),
            h: s[1].max(0.50),
            d: s[2].max(0.15),
            span,
            fracture,
        }
    }

    /// Resolved `(rx, y_spring, arch_rise, min_crown)`.
    fn resolved_dims(&self) -> (f32, f32, f32, f32) {
        let w = self.w.max(0.40);
        let h = self.h.max(0.50);
        let hw = w * 0.5;
        let hh = h * 0.5;
        let span = self.span.unwrap_or(w * 0.56);
        let rx = (span * 0.5).clamp(w * 0.14, hw - (w * 0.12).max(0.06));
        let min_crown = (h * 0.10).clamp(0.10, h * 0.28);
        let max_crown_band = (h * 0.34).max(min_crown + 0.08);
        let open_h = (h - max_crown_band).max(h * 0.35);
        let arch_rise = rx.min(open_h * 0.65).max(0.08);
        let arch_top = hh - max_crown_band * 0.68;
        let y_spring = (arch_top - arch_rise).max(-hh + h * 0.15);
        let actual_rise = (arch_top - y_spring).max(0.06);
        (rx, y_spring, actual_rise, min_crown)
    }

    pub fn half_extents(&self) -> V3 {
        let w = self.w.max(0.40);
        let h = self.h.max(0.50);
        let d = self.d.max(0.15);
        let trim = (d * 0.10).clamp(0.03, 0.12);
        [w * 0.5 + trim, h * 0.5, d * 0.5 + trim]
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
fn one_u32() -> u32 {
    1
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
fn default_buttress_w() -> f32 {
    1.1
}
fn default_buttress_d() -> f32 {
    1.2
}
fn default_buttress_taper() -> f32 {
    0.55
}
fn default_banner_w() -> f32 {
    0.9
}
fn default_banner_h() -> f32 {
    2.4
}
fn default_banner_d() -> f32 {
    0.06
}
fn default_banner_wave() -> f32 {
    0.12
}
fn default_dormer_w() -> f32 {
    1.2
}
fn default_dormer_h() -> f32 {
    1.6
}
fn default_dormer_d() -> f32 {
    1.3
}
fn default_ruin_arch_w() -> f32 {
    3.2
}
fn default_ruin_arch_d() -> f32 {
    0.9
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

    // 2. Overhanging roof eaves, crisp bargeboards, and ridge cap beam.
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
        push_chevron_slab(
            &mut m,
            r_in,
            r_out,
            er_in,
            er_out,
            el_in,
            el_out,
            n_r,
            n_l,
            dir_r,
            dir_l,
            -zd,
            zd,
            0.97,
            1.0,
            0.80,
        );

        // Crisp overhanging front & back bargeboards dropping below the eave soffit
        // so gable verges catch bright edge highlights and crisp shadow lines.
        let barge_z = (ov * 0.22).clamp(0.03, 0.10);
        let barge_drop = t * 0.42;
        let barge_ext = ov * 0.12;
        let br_in = [0.0, hh - barge_drop / ny];
        let br_out = [0.0, hh + (t * 1.08) / ny];
        let ber_in = [
            er_in[0] + dir_r[0] * barge_ext - n_r[0] * barge_drop,
            er_in[1] + dir_r[1] * barge_ext - n_r[1] * barge_drop,
        ];
        let ber_out = [
            er_in[0] + dir_r[0] * barge_ext + n_r[0] * (t * 1.08),
            er_in[1] + dir_r[1] * barge_ext + n_r[1] * (t * 1.08),
        ];
        let bel_in = [
            el_in[0] + dir_l[0] * barge_ext - n_l[0] * barge_drop,
            el_in[1] + dir_l[1] * barge_ext - n_l[1] * barge_drop,
        ];
        let bel_out = [
            el_in[0] + dir_l[0] * barge_ext + n_l[0] * (t * 1.08),
            el_in[1] + dir_l[1] * barge_ext + n_l[1] * (t * 1.08),
        ];
        // Front (+Z) bargeboard
        push_chevron_slab(
            &mut m,
            br_in,
            br_out,
            ber_in,
            ber_out,
            bel_in,
            bel_out,
            n_r,
            n_l,
            dir_r,
            dir_l,
            zd - barge_z * 0.45,
            zd + barge_z,
            0.99,
            1.0,
            0.78,
        );
        // Back (-Z) bargeboard
        push_chevron_slab(
            &mut m,
            br_in,
            br_out,
            ber_in,
            ber_out,
            bel_in,
            bel_out,
            n_r,
            n_l,
            dir_r,
            dir_l,
            -zd - barge_z,
            -zd + barge_z * 0.45,
            0.99,
            1.0,
            0.78,
        );

        // Crisp ridge cap beam running the full length of the roofline.
        let ridge_w = (t * 1.45).clamp(0.06, 0.24);
        let ridge_h = (t * 0.55).clamp(0.03, 0.12);
        push_box(
            &mut m,
            [0.0, r_out[1] + ridge_h * 0.35, 0.0],
            [ridge_w, ridge_h, 2.0 * (zd + barge_z)],
            1.0,
        );
    }

    m
}

#[allow(clippy::too_many_arguments)]
fn push_chevron_slab(
    m: &mut MeshData,
    r_in: [f32; 2],
    r_out: [f32; 2],
    er_in: [f32; 2],
    er_out: [f32; 2],
    el_in: [f32; 2],
    el_out: [f32; 2],
    n_r: [f32; 2],
    n_l: [f32; 2],
    dir_r: [f32; 2],
    dir_l: [f32; 2],
    z0: f32,
    z1: f32,
    end_shade: f32,
    top_shade: f32,
    soffit_shade: f32,
) {
    // Front (+Z = z1) chevron faces
    push_quad(
        m,
        [r_in[0], r_in[1], z1],
        [er_in[0], er_in[1], z1],
        [er_out[0], er_out[1], z1],
        [r_out[0], r_out[1], z1],
        [0.0, 0.0, 1.0],
        end_shade,
    );
    push_quad(
        m,
        [el_in[0], el_in[1], z1],
        [r_in[0], r_in[1], z1],
        [r_out[0], r_out[1], z1],
        [el_out[0], el_out[1], z1],
        [0.0, 0.0, 1.0],
        end_shade,
    );
    // Back (-Z = z0) chevron faces
    push_quad(
        m,
        [er_in[0], er_in[1], z0],
        [r_in[0], r_in[1], z0],
        [r_out[0], r_out[1], z0],
        [er_out[0], er_out[1], z0],
        [0.0, 0.0, -1.0],
        end_shade,
    );
    push_quad(
        m,
        [r_in[0], r_in[1], z0],
        [el_in[0], el_in[1], z0],
        [el_out[0], el_out[1], z0],
        [r_out[0], r_out[1], z0],
        [0.0, 0.0, -1.0],
        end_shade,
    );
    // Right top slope
    push_quad(
        m,
        [er_out[0], er_out[1], z1],
        [er_out[0], er_out[1], z0],
        [r_out[0], r_out[1], z0],
        [r_out[0], r_out[1], z1],
        [n_r[0], n_r[1], 0.0],
        top_shade,
    );
    // Right eave fascia
    push_quad(
        m,
        [er_in[0], er_in[1], z1],
        [er_in[0], er_in[1], z0],
        [er_out[0], er_out[1], z0],
        [er_out[0], er_out[1], z1],
        [dir_r[0], dir_r[1], 0.0],
        0.94,
    );
    // Right eave soffit
    push_quad(
        m,
        [r_in[0], r_in[1], z1],
        [r_in[0], r_in[1], z0],
        [er_in[0], er_in[1], z0],
        [er_in[0], er_in[1], z1],
        [-n_r[0], -n_r[1], 0.0],
        soffit_shade,
    );
    // Left eave soffit
    push_quad(
        m,
        [el_in[0], el_in[1], z1],
        [el_in[0], el_in[1], z0],
        [r_in[0], r_in[1], z0],
        [r_in[0], r_in[1], z1],
        [-n_l[0], -n_l[1], 0.0],
        soffit_shade,
    );
    // Left eave fascia
    push_quad(
        m,
        [el_out[0], el_out[1], z1],
        [el_out[0], el_out[1], z0],
        [el_in[0], el_in[1], z0],
        [el_in[0], el_in[1], z1],
        [dir_l[0], dir_l[1], 0.0],
        0.94,
    );
    // Left top slope
    push_quad(
        m,
        [r_out[0], r_out[1], z1],
        [r_out[0], r_out[1], z0],
        [el_out[0], el_out[1], z0],
        [el_out[0], el_out[1], z1],
        [n_l[0], n_l[1], 0.0],
        top_shade,
    );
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

/// Build a watertight recessed window frame with outer surround, header hood,
/// deeply recessed timber crossbars, stepped projecting stone/timber sill, and recessed back pane.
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

    // 1. Outer timber/stone surround (left jamb, right jamb, top lintel, bottom rail)
    push_box(&mut m, [-hw + f * 0.5, 0.0, 0.0], [f, h, d], 0.98);
    push_box(&mut m, [hw - f * 0.5, 0.0, 0.0], [f, h, d], 0.98);
    push_box(&mut m, [0.0, hh - f * 0.5, 0.0], [inner_w, f, d], 0.98);
    push_box(&mut m, [0.0, -hh + f * 0.5, 0.0], [inner_w, f, d], 0.95);

    // 1b. Subtle projecting header drip hood / lintel cornice at top
    let hood_h = (f * 0.48).clamp(0.025, 0.10);
    let hood_over = f * 0.35;
    let hood_proj = (d * 0.22).clamp(0.025, 0.10);
    push_box(
        &mut m,
        [0.0, hh + hood_h * 0.30, hood_proj * 0.5],
        [w + 2.0 * hood_over, hood_h, d + hood_proj],
        0.97,
    );

    // 2. Stepped projecting stone/timber window sill + underside corbel apron
    if spec.sill {
        let sill_over = f * 0.80;
        let sill_h = (f * 0.90).clamp(0.045, 0.18);
        let sill_proj = (d * 0.62).clamp(0.06, 0.22);
        push_box(
            &mut m,
            [0.0, -hh - sill_h * 0.28, sill_proj * 0.5],
            [w + 2.0 * sill_over, sill_h, d + sill_proj],
            0.97,
        );
        // Underside drip apron / corbel support casting a crisp shadow line below the sill
        let corbel_h = sill_h * 0.48;
        let corbel_proj = sill_proj * 0.58;
        push_box(
            &mut m,
            [0.0, -hh - sill_h * 0.78 - corbel_h * 0.45, corbel_proj * 0.5],
            [w + 1.1 * sill_over, corbel_h, d + corbel_proj],
            0.84,
        );
    }

    // 3. Deeply recessed back pane (inset inside the frame so the window catches shadow)
    let recess = spec
        .recess
        .unwrap_or(d * 0.52)
        .clamp(d * 0.16, d * 0.80);
    let pane_d = (d * 0.16).clamp(0.015, (d - recess).max(0.015));
    let pane_z = (hd - recess - pane_d * 0.5).clamp(-hd + pane_d * 0.5, hd - pane_d * 0.5);
    push_box(&mut m, [0.0, 0.0, pane_z], [inner_w, inner_h, pane_d], 0.78);

    // 4. Deeper recessed interior timber mullion crossbars (vertical mullions & horizontal transoms)
    let bar_w = (f * 0.48).clamp(0.020, inner_w.min(inner_h) * 0.22);
    let cavity_front = hd - (f * 0.18).min(recess * 0.28);
    let pane_front = pane_z + pane_d * 0.5;
    let bar_d = ((cavity_front - pane_front) * 0.88).clamp(0.020, d * 0.68);
    let bar_z = (pane_front + bar_d * 0.5).min(hd - bar_d * 0.5);

    for c in 1..cols {
        let x = -inner_w * 0.5 + inner_w * (c as f32 / cols as f32);
        push_box(&mut m, [x, 0.0, bar_z], [bar_w, inner_h, bar_d], 0.90);
    }
    for r in 1..rows {
        let y = -inner_h * 0.5 + inner_h * (r as f32 / rows as f32);
        push_box(&mut m, [0.0, y, bar_z], [inner_w, bar_w, bar_d], 0.88);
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

/// Build a watertight flared medieval/Gothic stone buttress (`buttress`).
/// Back face sits flush at `z = -d/2`; front face flares toward `z = +d/2` at
/// the base and tapers upward with a mid-height set-off ledge and sloped stone cap.
pub fn mesh_buttress(spec: &ButtressSpec) -> MeshData {
    let w = spec.w.max(0.15);
    let h = spec.h.max(0.30);
    let d = spec.d.max(0.15);
    let taper = spec.taper.clamp(0.0, 0.80);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let z_back = -hd;

    let d_top = (d * (1.0 - taper)).max(d * 0.20);
    let hw_top = hw * (1.0 - taper * 0.26);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let z_front_at = |u: f32| z_back + lerp(d, d_top, u.clamp(0.0, 1.0));
    let hw_at = |u: f32| lerp(hw, hw_top, u.clamp(0.0, 1.0));

    let y0 = -hh;
    let y1 = -hh + h * 0.14; // Plinth vertical base
    let y2 = -hh + h * 0.21; // Plinth sloped weathering
    let y3 = -hh + h * 0.55; // Lower battered shaft top
    let y4 = -hh + h * 0.61; // Mid-height Gothic set-off drip-cap top
    let cap_h = (h * 0.14).clamp(0.10, h * 0.26);
    let y5 = hh - cap_h; // Upper shaft top
    let y6 = y5 + cap_h * 0.28; // Moulded cap necking collar
    let y7 = hh; // Sloped stone cap peak against wall

    let setoff = (w.min(d) * 0.06).clamp(0.02, 0.08);
    let mut m = MeshData::default();

    // 1. Plinth base
    push_frustum(&mut m, y0, y1, hw, z_back, hd, hw, z_back, hd, 0.92);
    // 2. Plinth weathering bevel
    push_frustum(
        &mut m,
        y1,
        y2,
        hw,
        z_back,
        hd,
        hw_at(0.21) * 0.96,
        z_back,
        z_front_at(0.24),
        0.97,
    );
    // 3. Lower battered shaft
    push_frustum(
        &mut m,
        y2,
        y3,
        hw_at(0.21) * 0.96,
        z_back,
        z_front_at(0.24),
        hw_at(0.55),
        z_back,
        z_front_at(0.58),
        0.96,
    );
    // 4. Mid-height Gothic set-off / weathered drip ledge
    let mid_hw = hw_at(0.55) + setoff;
    let mid_zf = (z_front_at(0.58) + setoff).min(hd + setoff);
    push_frustum(
        &mut m,
        y3,
        y4,
        mid_hw,
        z_back,
        mid_zf,
        hw_at(0.64) * 0.96,
        z_back,
        z_front_at(0.66),
        1.0,
    );
    // 5. Upper tapered shaft
    push_frustum(
        &mut m,
        y4,
        y5,
        hw_at(0.64) * 0.96,
        z_back,
        z_front_at(0.66),
        hw_top,
        z_back,
        z_back + d_top,
        0.97,
    );
    // 6. Stepped stone cap collar + steep sloped Gothic weathering hood
    let cap_hw = hw_top + setoff * 0.85;
    let cap_zf = z_back + d_top + setoff * 0.95;
    push_frustum(&mut m, y5, y6, cap_hw, z_back, cap_zf, cap_hw, z_back, cap_zf, 0.98);
    push_frustum(
        &mut m,
        y6,
        y7,
        cap_hw,
        z_back,
        cap_zf,
        (hw_top * 0.84).max(0.05),
        z_back,
        z_back + (d_top * 0.28).max(0.04),
        1.0,
    );

    m
}

/// Sculpted cloth wave Z offset for `banner` at normalized width `u ∈ [-1, 1]`
/// and hang fraction `v ∈ [0, 1]` (`0` = top crossbar hem, `1` = bottom tip).
fn banner_wave_z(u: f32, v: f32, wave: f32) -> f32 {
    if wave <= 1e-6 {
        return 0.0;
    }
    let pi = std::f32::consts::PI;
    let amp = wave * v.powf(1.25);
    amp * ((v * 2.2 * pi + u * 0.85).sin() * 0.72 + (v * pi).sin() * 0.45)
}

/// Build a watertight medieval hanging cloth banner / swallowtail pennant (`banner`)
/// with horizontal timber/iron crossbar, finials, sculpted wind wave, and vertex-alpha
/// rigidity/flex encoding (`alpha = 1.0` at rigid crossbar -> `0.05` at bottom tips).
pub fn mesh_banner(spec: &BannerSpec) -> MeshData {
    let w = spec.w.max(0.15);
    let h = spec.h.max(0.30);
    let d = spec.d.max(0.015);
    let wave = spec.wave.clamp(0.0, 0.5 * w.max(h));
    let (hw, hh) = (w * 0.5, h * 0.5);

    let bar_t = d.clamp(0.035, 0.14);
    let bar_w = w * 1.24;
    let y_bar = hh - bar_t * 0.5;
    let y_top = hh - bar_t;
    let cloth_t = (d * 0.35).clamp(0.012, 0.04);
    let swallow_notch = (h * 0.18).min((y_top + hh) * 0.45);

    let mut m = MeshData::default();

    // 1. Rigid horizontal timber/iron crossbar, finials, and hanging rings (alpha = 1.0)
    push_box(&mut m, [0.0, y_bar, 0.0], [bar_w, bar_t, bar_t], 0.94);
    let fin_w = (bar_t * 0.9).clamp(0.03, 0.12);
    let fin_s = bar_t * 1.45;
    for side in [-1.0f32, 1.0] {
        // Finial collar
        push_box(
            &mut m,
            [side * (bar_w * 0.5 + fin_w * 0.35), y_bar, 0.0],
            [fin_w * 0.7, fin_s, fin_s],
            0.98,
        );
        // Finial tip
        push_box(
            &mut m,
            [side * (bar_w * 0.5 + fin_w * 0.95), y_bar, 0.0],
            [fin_w * 0.55, bar_t * 0.85, bar_t * 0.85],
            1.0,
        );
        // Hanging ring / bracket
        push_box(
            &mut m,
            [side * (hw * 0.72), y_bar - bar_t * 0.35, 0.0],
            [bar_t * 0.55, bar_t * 1.15, bar_t * 1.25],
            0.90,
        );
    }

    // 2. Sculpted waving cloth swallowtail slab with smooth normals & vertex-alpha flex
    let nx: usize = 8;
    let ny: usize = 14;
    let half_t = cloth_t * 0.5;

    let cloth_pos = |u: f32, v: f32| -> V3 {
        let x = u * hw;
        let y_bot = -hh + swallow_notch * (1.0 - u.abs());
        let y = y_top + (y_bot - y_top) * v;
        let z = banner_wave_z(u, v, wave);
        [x, y, z]
    };

    let cloth_normal = |u: f32, v: f32| -> V3 {
        let eps = 0.01;
        let pu0 = cloth_pos((u - eps).max(-1.0), v);
        let pu1 = cloth_pos((u + eps).min(1.0), v);
        let pv0 = cloth_pos(u, (v - eps).max(0.0));
        let pv1 = cloth_pos(u, (v + eps).min(1.0));
        let du = [pu1[0] - pu0[0], pu1[1] - pu0[1], pu1[2] - pu0[2]];
        let dv = [pv1[0] - pv0[0], pv1[1] - pv0[1], pv1[2] - pv0[2]];
        // du is +X, dv is -Y => cross(dv, du) points +Z
        let mut n = norm3(cross3(dv, du));
        if n[2] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        n
    };

    let cloth_alpha = |u: f32, v: f32| -> f32 {
        let sway = (v.powf(1.35) * (0.85 + 0.15 * u.abs())).clamp(0.0, 0.95);
        (1.0 - sway).clamp(0.05, 1.0)
    };

    let mut front_grid = vec![([0.0f32; 3], [0.0f32; 3], 1.0f32, 1.0f32); (nx + 1) * (ny + 1)];
    let mut back_grid = vec![([0.0f32; 3], [0.0f32; 3], 1.0f32, 1.0f32); (nx + 1) * (ny + 1)];
    let gidx = |ix: usize, iy: usize| iy * (nx + 1) + ix;

    for iy in 0..=ny {
        let v = iy as f32 / ny as f32;
        for ix in 0..=nx {
            let u = -1.0 + 2.0 * (ix as f32 / nx as f32);
            let p = cloth_pos(u, v);
            let n = cloth_normal(u, v);
            let alpha = cloth_alpha(u, v);
            // Subtle fold lighting modulation from wave slope + top crossbar shadow
            let top_ao = 0.88 + 0.12 * (v * 3.5).clamp(0.0, 1.0);
            let fold = (0.94 + 0.06 * n[1]).clamp(0.86, 1.0);
            let shade = (top_ao * fold).clamp(0.75, 1.0);
            front_grid[gidx(ix, iy)] = (
                [p[0] + n[0] * half_t, p[1] + n[1] * half_t, p[2] + n[2] * half_t],
                n,
                shade,
                alpha,
            );
            back_grid[gidx(ix, iy)] = (
                [p[0] - n[0] * half_t, p[1] - n[1] * half_t, p[2] - n[2] * half_t],
                [-n[0], -n[1], -n[2]],
                shade,
                alpha,
            );
        }
    }

    // Front (+Z) and Back (-Z) cloth surfaces
    for iy in 0..ny {
        for ix in 0..nx {
            let f00 = front_grid[gidx(ix, iy)];
            let f10 = front_grid[gidx(ix + 1, iy)];
            let f11 = front_grid[gidx(ix + 1, iy + 1)];
            let f01 = front_grid[gidx(ix, iy + 1)];
            push_smooth_quad_alpha(&mut m, f00, f01, f11, f10);

            let b00 = back_grid[gidx(ix, iy)];
            let b10 = back_grid[gidx(ix + 1, iy)];
            let b11 = back_grid[gidx(ix + 1, iy + 1)];
            let b01 = back_grid[gidx(ix, iy + 1)];
            push_smooth_quad_alpha(&mut m, b00, b10, b11, b01);
        }
    }

    // Watertight perimeter rim stitching (top, bottom swallowtail, left, right)
    for ix in 0..nx {
        // Top hem (+Y)
        let f0 = front_grid[gidx(ix, 0)];
        let f1 = front_grid[gidx(ix + 1, 0)];
        let b1 = back_grid[gidx(ix + 1, 0)];
        let b0 = back_grid[gidx(ix, 0)];
        push_quad_alpha(&mut m, f0.0, f1.0, b1.0, b0.0, [0.0, 1.0, 0.0], 0.90, [f0.3, f1.3, b1.3, b0.3]);

        // Bottom swallowtail edge (-Y)
        let f0 = front_grid[gidx(ix, ny)];
        let f1 = front_grid[gidx(ix + 1, ny)];
        let b1 = back_grid[gidx(ix + 1, ny)];
        let b0 = back_grid[gidx(ix, ny)];
        let edge_n = norm3(cross3(
            [f1.0[0] - f0.0[0], f1.0[1] - f0.0[1], f1.0[2] - f0.0[2]],
            [b0.0[0] - f0.0[0], b0.0[1] - f0.0[1], b0.0[2] - f0.0[2]],
        ));
        let bn = if edge_n[1] <= 0.0 { edge_n } else { [-edge_n[0], -edge_n[1], -edge_n[2]] };
        push_quad_alpha(&mut m, b0.0, b1.0, f1.0, f0.0, bn, 0.88, [b0.3, b1.3, f1.3, f0.3]);
    }
    for iy in 0..ny {
        // Left edge (-X)
        let f0 = front_grid[gidx(0, iy)];
        let f1 = front_grid[gidx(0, iy + 1)];
        let b1 = back_grid[gidx(0, iy + 1)];
        let b0 = back_grid[gidx(0, iy)];
        push_quad_alpha(&mut m, b0.0, b1.0, f1.0, f0.0, [-1.0, 0.0, 0.0], 0.92, [b0.3, b1.3, f1.3, f0.3]);

        // Right edge (+X)
        let f0 = front_grid[gidx(nx, iy)];
        let f1 = front_grid[gidx(nx, iy + 1)];
        let b1 = back_grid[gidx(nx, iy + 1)];
        let b0 = back_grid[gidx(nx, iy)];
        push_quad_alpha(&mut m, f0.0, f1.0, b1.0, b0.0, [1.0, 0.0, 0.0], 0.92, [f0.3, f1.3, b1.3, b0.3]);
    }

    m
}

/// Build a watertight pitched storybook attic dormer (`dormer`) with mini gabled roof,
/// overhanging eaves & bargeboards, side cheeks, recessed mullion window frame, and projecting sill.
pub fn mesh_dormer(spec: &DormerSpec) -> MeshData {
    let w = spec.w.max(0.30);
    let h = spec.h.max(0.40);
    let d = spec.d.max(0.30);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);

    let wall_h = h * 0.58;
    let roof_h = h - wall_h;
    let y_eave = -hh + wall_h;
    let cheek_t = (w * 0.13).clamp(0.05, 0.22);
    let inner_w = (w - 2.0 * cheek_t).max(0.08);
    let frame_t = (w.min(wall_h) * 0.09).clamp(0.035, 0.12);
    let recess = (d * 0.24).clamp(0.07, d * 0.45);

    let mut m = MeshData::default();

    // 1. Dormer housing cheeks, back block, bottom apron, and top lintel
    push_box(&mut m, [-hw + cheek_t * 0.5, -hh + wall_h * 0.5, 0.0], [cheek_t, wall_h, d], 0.96);
    push_box(&mut m, [hw - cheek_t * 0.5, -hh + wall_h * 0.5, 0.0], [cheek_t, wall_h, d], 0.96);
    let back_d = (d - recess).max(0.05);
    push_box(
        &mut m,
        [0.0, -hh + wall_h * 0.5, -hd + back_d * 0.5],
        [inner_w, wall_h, back_d],
        0.82,
    );
    // Top and bottom horizontal window rails flush with front
    push_box(
        &mut m,
        [0.0, y_eave - frame_t * 0.5, hd - recess * 0.5],
        [inner_w, frame_t, recess],
        0.95,
    );
    push_box(
        &mut m,
        [0.0, -hh + frame_t * 0.5, hd - recess * 0.5],
        [inner_w, frame_t, recess],
        0.93,
    );

    // 2. Recessed 2x2 timber mullion crossbars inside the dormer window pocket
    let win_h = (wall_h - 2.0 * frame_t).max(0.06);
    let bar_w = (frame_t * 0.48).clamp(0.02, inner_w.min(win_h) * 0.20);
    let bar_d = (recess * 0.55).clamp(0.02, recess * 0.80);
    let bar_z = -hd + back_d + bar_d * 0.5;
    let win_cy = -hh + wall_h * 0.5;
    push_box(&mut m, [0.0, win_cy, bar_z], [bar_w, win_h, bar_d], 0.89);
    push_box(&mut m, [0.0, win_cy, bar_z], [inner_w, bar_w, bar_d], 0.88);

    // 3. Projecting bottom window sill + underside corbel ledge
    let sill_over = (w * 0.08).clamp(0.04, 0.14);
    let sill_h = (frame_t * 0.95).clamp(0.04, 0.14);
    let sill_proj = (w * 0.10).clamp(0.06, 0.18);
    push_box(
        &mut m,
        [0.0, -hh - sill_h * 0.28, hd - recess * 0.5 + sill_proj * 0.5],
        [w + 2.0 * sill_over, sill_h, recess + sill_proj],
        0.97,
    );
    let corb_h = sill_h * 0.45;
    push_box(
        &mut m,
        [0.0, -hh - sill_h * 0.78 - corb_h * 0.45, hd - recess * 0.5 + sill_proj * 0.28],
        [w + sill_over, corb_h, recess + sill_proj * 0.55],
        0.84,
    );

    // 4. Mini pitched gable roof with overhanging eaves, bargeboards & ridge cap
    let ov = (w * 0.14).clamp(0.08, 0.24);
    let t = (roof_h * 0.12).clamp(0.04, 0.12);
    let mini_gable = mesh_gable(&GableSpec {
        w,
        h: roof_h,
        d,
        overhang: ov,
        thickness: Some(t),
    });
    let roof_y_off = y_eave + roof_h * 0.5;
    append_translated(&mut m, &mini_gable, [0.0, roof_y_off, 0.0]);

    m
}

/// Deterministic hash in `[0.0, 1.0]` for ancient stone fracture stepping.
fn ruin_hash(seed: u32, idx: u32) -> f32 {
    let mut h = (seed as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((idx as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ 0xD1B5_4A32_D192_ED03;
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    ((h & 0xFFFF) as f32) / 65535.0
}

/// Compute the stepped asymmetric ruined top heights `(y_pier_r, y_steps, y_pier_l)`
/// for a `RuinArchSpec` over `n_arch` arch columns (`0` = right side `+rx`, `n_arch-1` = left `-rx`).
fn ruin_arch_profile(spec: &RuinArchSpec, n_arch: usize) -> (f32, Vec<f32>, f32) {
    let h = spec.h.max(0.50);
    let hh = h * 0.5;
    let (rx, y_spring, rise, min_crown) = spec.resolved_dims();
    let seed = spec.fracture.max(1);
    let course_h = (h * 0.075).clamp(0.10, 0.36);

    // Asymmetric lean: one side of the ancient viaduct survives taller than the other
    let lean_dir = if (seed & 1) == 0 { 1.0f32 } else { -1.0f32 };
    let intact_band = (hh - (y_spring + rise + min_crown)).max(0.04);

    let eval_col = |x_norm: f32, floor_y: f32, col_id: u32| -> f32 {
        // x_norm in [-1, 1] (+1 = right, -1 = left)
        let asym = 0.5 + 0.5 * (x_norm * lean_dir); // 1.0 on tall side, 0.0 on broken side
        let h1 = ruin_hash(seed, col_id);
        let h2 = ruin_hash(seed.wrapping_mul(31).wrapping_add(7), col_id / 2);
        // Dramatic broken drop toward the ruined side + mid-span weathered dip
        let dip = 1.0 - 0.35 * (1.0 - x_norm.abs());
        let frac = (0.18 + 0.62 * asym * dip + 0.32 * h1 + 0.18 * h2 - 0.24).clamp(0.0, 1.0);
        let raw_y = floor_y + frac * (hh - floor_y).max(0.0);
        // Quantize to blocky ashlar stone courses for authentic stepped masonry silhouette
        let steps = ((raw_y - floor_y) / course_h).round();
        (floor_y + steps * course_h).clamp(floor_y, hh)
    };

    let y_pier_r = eval_col(1.0, (y_spring + min_crown).min(hh - intact_band * 0.1), 100);
    let y_pier_l = eval_col(-1.0, (y_spring + min_crown).min(hh - intact_band * 0.1), 200);

    let mut y_steps = Vec::with_capacity(n_arch);
    for j in 0..n_arch {
        let th0 = j as f32 / n_arch as f32 * std::f32::consts::PI;
        let th1 = (j + 1) as f32 / n_arch as f32 * std::f32::consts::PI;
        let y_a0 = y_spring + rise * th0.sin();
        let y_a1 = y_spring + rise * th1.sin();
        let floor_y = (y_a0.max(y_a1) + min_crown).min(hh);
        let x_mid = 0.5 * (th0.cos() + th1.cos()) * (rx / (spec.w.max(0.40) * 0.5));
        y_steps.push(eval_col(x_mid, floor_y, j as u32 + 1));
    }
    (y_pier_r, y_steps, y_pier_l)
}

/// Build a watertight weathered ancient stone viaduct/aqueduct arch (`ruin_arch`)
/// with plinth bases, impost capitals, smooth Romanesque arch intrados, and
/// fractured/stepped asymmetric ruined stone top courses.
pub fn mesh_ruin_arch(spec: &RuinArchSpec, detail: u32) -> MeshData {
    let w = spec.w.max(0.40);
    let h = spec.h.max(0.50);
    let d = spec.d.max(0.15);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let (rx, y_spring, rise, _min_crown) = spec.resolved_dims();

    let n_arch = (detail as usize / 3).clamp(10, 20);
    let (y_pier_r, y_steps, y_pier_l) = ruin_arch_profile(spec, n_arch);

    let mut m = MeshData::default();

    // 1. Arch spandrel columns (each column is a watertight convex trapezoid in XY extruded in Z)
    let mut xs = Vec::with_capacity(n_arch + 1);
    let mut ys = Vec::with_capacity(n_arch + 1);
    let mut ns = Vec::with_capacity(n_arch + 1);
    for i in 0..=n_arch {
        let th = i as f32 / n_arch as f32 * std::f32::consts::PI;
        let (st, ct) = th.sin_cos();
        xs.push(rx * ct);
        ys.push(y_spring + rise * st);
        ns.push(norm2([-ct / rx.max(1e-4), -st / rise.max(1e-4)]));
    }

    for j in 0..n_arch {
        let xr = xs[j];
        let xl = xs[j + 1];
        let yar = ys[j];
        let yal = ys[j + 1];
        let yt = y_steps[j];
        let nr = ns[j];
        let nl = ns[j + 1];

        // Front (+Z)
        push_quad(
            &mut m,
            [xl, yal, hd],
            [xr, yar, hd],
            [xr, yt, hd],
            [xl, yt, hd],
            [0.0, 0.0, 1.0],
            0.97,
        );
        // Back (-Z)
        push_quad(
            &mut m,
            [xr, yar, -hd],
            [xl, yal, -hd],
            [xl, yt, -hd],
            [xr, yt, -hd],
            [0.0, 0.0, -1.0],
            0.97,
        );
        // Broken horizontal stone top (+Y)
        push_quad(
            &mut m,
            [xl, yt, hd],
            [xr, yt, hd],
            [xr, yt, -hd],
            [xl, yt, -hd],
            [0.0, 1.0, 0.0],
            1.0,
        );
        // Smooth curved inner arch intrados
        push_smooth_quad(
            &mut m,
            ([xr, yar, -hd], [nr[0], nr[1], 0.0]),
            ([xr, yar, hd], [nr[0], nr[1], 0.0]),
            ([xl, yal, hd], [nl[0], nl[1], 0.0]),
            ([xl, yal, -hd], [nl[0], nl[1], 0.0]),
            0.82,
        );

        // Exposed vertical broken stone riser between column j and j+1
        if j + 1 < n_arch {
            let yn = y_steps[j + 1];
            if yt > yn + 1e-5 {
                // Step drops going left -> face points -X
                push_quad(
                    &mut m,
                    [xl, yn, -hd],
                    [xl, yn, hd],
                    [xl, yt, hd],
                    [xl, yt, -hd],
                    [-1.0, 0.0, 0.0],
                    0.93,
                );
            } else if yn > yt + 1e-5 {
                // Step rises going left -> face points +X
                push_quad(
                    &mut m,
                    [xl, yt, hd],
                    [xl, yt, -hd],
                    [xl, yn, -hd],
                    [xl, yn, hd],
                    [1.0, 0.0, 0.0],
                    0.95,
                );
            }
        }
    }

    // 2. Right pier (full height -hh..y_pier_r) and Left pier (full height -hh..y_pier_l)
    // Emit piers seamlessly attached to the arch spring seams (no internal gaps).
    let emit_pier = |m: &mut MeshData, x_lo: f32, x_hi: f32, y_top: f32, seam_x: f32, seam_y_adj: f32, is_right: bool| {
        // Front (+Z)
        push_quad(m, [x_lo, -hh, hd], [x_hi, -hh, hd], [x_hi, y_top, hd], [x_lo, y_top, hd], [0.0, 0.0, 1.0], 0.96);
        // Back (-Z)
        push_quad(m, [x_hi, -hh, -hd], [x_lo, -hh, -hd], [x_lo, y_top, -hd], [x_hi, y_top, -hd], [0.0, 0.0, -1.0], 0.96);
        // Top (+Y)
        push_quad(m, [x_lo, y_top, hd], [x_hi, y_top, hd], [x_hi, y_top, -hd], [x_lo, y_top, -hd], [0.0, 1.0, 0.0], 1.0);
        // Bottom (-Y)
        push_quad(m, [x_lo, -hh, -hd], [x_hi, -hh, -hd], [x_hi, -hh, hd], [x_lo, -hh, hd], [0.0, -1.0, 0.0], 0.80);

        if is_right {
            // Outer right (+X)
            push_quad(m, [x_hi, -hh, hd], [x_hi, -hh, -hd], [x_hi, y_top, -hd], [x_hi, y_top, hd], [1.0, 0.0, 0.0], 0.98);
            // Inner right jamb below y_spring (-X)
            if y_spring > -hh + 1e-5 {
                push_quad(m, [x_lo, -hh, -hd], [x_lo, -hh, hd], [x_lo, y_spring, hd], [x_lo, y_spring, -hd], [-1.0, 0.0, 0.0], 0.86);
            }
            // Exposed riser at seam x = rx
            if y_top > seam_y_adj + 1e-5 {
                push_quad(m, [seam_x, seam_y_adj, -hd], [seam_x, seam_y_adj, hd], [seam_x, y_top, hd], [seam_x, y_top, -hd], [-1.0, 0.0, 0.0], 0.93);
            } else if seam_y_adj > y_top + 1e-5 {
                push_quad(m, [seam_x, y_top, hd], [seam_x, y_top, -hd], [seam_x, seam_y_adj, -hd], [seam_x, seam_y_adj, hd], [1.0, 0.0, 0.0], 0.95);
            }
        } else {
            // Outer left (-X)
            push_quad(m, [x_lo, -hh, -hd], [x_lo, -hh, hd], [x_lo, y_top, hd], [x_lo, y_top, -hd], [-1.0, 0.0, 0.0], 0.98);
            // Inner left jamb below y_spring (+X)
            if y_spring > -hh + 1e-5 {
                push_quad(m, [x_hi, -hh, hd], [x_hi, -hh, -hd], [x_hi, y_spring, -hd], [x_hi, y_spring, hd], [1.0, 0.0, 0.0], 0.86);
            }
            // Exposed riser at seam x = -rx
            if y_top > seam_y_adj + 1e-5 {
                push_quad(m, [seam_x, seam_y_adj, hd], [seam_x, seam_y_adj, -hd], [seam_x, y_top, -hd], [seam_x, y_top, hd], [1.0, 0.0, 0.0], 0.95);
            } else if seam_y_adj > y_top + 1e-5 {
                push_quad(m, [seam_x, y_top, -hd], [seam_x, y_top, hd], [seam_x, seam_y_adj, hd], [seam_x, seam_y_adj, -hd], [-1.0, 0.0, 0.0], 0.93);
            }
        }
    };

    emit_pier(&mut m, rx, hw, y_pier_r, rx, y_steps[0], true);
    emit_pier(&mut m, -hw, -rx, y_pier_l, -rx, *y_steps.last().unwrap(), false);

    // 3. Subtle projecting stone plinth bases & impost capitals at arch springline
    let pier_w = (hw - rx).max(0.05);
    let trim = (d * 0.09).clamp(0.03, 0.11);
    let plinth_h = (h * 0.08).clamp(0.08, 0.35);
    let impost_h = (h * 0.055).clamp(0.06, 0.22);
    for cx in [-(rx + pier_w * 0.5), rx + pier_w * 0.5] {
        // Plinth base
        push_box(
            &mut m,
            [cx, -hh + plinth_h * 0.5, 0.0],
            [pier_w + trim * 1.4, plinth_h, d + trim * 1.6],
            0.90,
        );
        // Impost capital band at y_spring
        push_box(
            &mut m,
            [cx, y_spring - impost_h * 0.5, 0.0],
            [pier_w + trim * 1.2, impost_h, d + trim * 1.4],
            0.97,
        );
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

    let barge_z = (ov * 0.22).clamp(0.03, 0.10);
    let barge_drop = t * 0.42;
    let barge_ext = ov * 0.12;
    let beave_x = eave_x + dir_r[0] * barge_ext;
    let beave_y = eave_y + dir_r[1] * barge_ext;
    let bd_end = (p[0].abs() - beave_x) * dir_r[0] + (p[1] - beave_y) * dir_r[1];
    let bd_z = (p[2].abs() - (hd + ov + barge_z * 0.275)).abs() - barge_z * 0.725;
    let barge = (d_slope - t * 1.08)
        .max(-(d_slope + barge_drop))
        .max(bd_end)
        .max(bd_z);

    let ny = n[1].max(0.15);
    let ridge_w = (t * 1.45).clamp(0.06, 0.24);
    let ridge_h = (t * 0.55).clamp(0.03, 0.12);
    let ridge = sd_box(
        p,
        [0.0, hh + t / ny + ridge_h * 0.35, 0.0],
        [ridge_w, ridge_h, 2.0 * (hd + ov + barge_z)],
    );

    core.min(slab).min(barge).min(ridge)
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

    let hood_h = (f * 0.48).clamp(0.025, 0.10);
    let hood_over = f * 0.35;
    let hood_proj = (d * 0.22).clamp(0.025, 0.10);
    dist = dist.min(sd_box(
        p,
        [0.0, hh + hood_h * 0.30, hood_proj * 0.5],
        [w + 2.0 * hood_over, hood_h, d + hood_proj],
    ));

    if spec.sill {
        let sill_over = f * 0.80;
        let sill_h = (f * 0.90).clamp(0.045, 0.18);
        let sill_proj = (d * 0.62).clamp(0.06, 0.22);
        dist = dist.min(sd_box(
            p,
            [0.0, -hh - sill_h * 0.28, sill_proj * 0.5],
            [w + 2.0 * sill_over, sill_h, d + sill_proj],
        ));
        let corbel_h = sill_h * 0.48;
        let corbel_proj = sill_proj * 0.58;
        dist = dist.min(sd_box(
            p,
            [0.0, -hh - sill_h * 0.78 - corbel_h * 0.45, corbel_proj * 0.5],
            [w + 1.1 * sill_over, corbel_h, d + corbel_proj],
        ));
    }

    let recess = spec.recess.unwrap_or(d * 0.52).clamp(d * 0.16, d * 0.80);
    let pane_d = (d * 0.16).clamp(0.015, (d - recess).max(0.015));
    let pane_z = (hd - recess - pane_d * 0.5).clamp(-hd + pane_d * 0.5, hd - pane_d * 0.5);
    dist = dist.min(sd_box(p, [0.0, 0.0, pane_z], [inner_w, inner_h, pane_d]));

    let bar_w = (f * 0.48).clamp(0.020, inner_w.min(inner_h) * 0.22);
    let cavity_front = hd - (f * 0.18).min(recess * 0.28);
    let pane_front = pane_z + pane_d * 0.5;
    let bar_d = ((cavity_front - pane_front) * 0.88).clamp(0.020, d * 0.68);
    let bar_z = (pane_front + bar_d * 0.5).min(hd - bar_d * 0.5);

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

/// Signed distance to a flared Gothic buttress (`buttress`).
pub fn eval_buttress(spec: &ButtressSpec, p: V3) -> f32 {
    let w = spec.w.max(0.15);
    let h = spec.h.max(0.30);
    let d = spec.d.max(0.15);
    let taper = spec.taper.clamp(0.0, 0.80);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let z_back = -hd;
    let d_top = (d * (1.0 - taper)).max(d * 0.20);
    let hw_top = hw * (1.0 - taper * 0.26);
    let u = ((p[1] + hh) / h).clamp(0.0, 1.0);
    let cur_d = d + (d_top - d) * u;
    let cur_hw = hw + (hw_top - hw) * u;
    let z_front = z_back + cur_d;
    let body = (p[0].abs() - cur_hw)
        .max(z_back - p[2])
        .max(p[2] - z_front)
        .max(p[1].abs() - hh);
    let setoff = (w.min(d) * 0.06).clamp(0.02, 0.08);
    let mid_d = d + (d_top - d) * 0.58 + setoff;
    let mid_w = 2.0 * (hw + (hw_top - hw) * 0.55 + setoff);
    let mid_ledge = sd_box(
        p,
        [0.0, -hh + h * 0.58, z_back + mid_d * 0.5],
        [mid_w, h * 0.06, mid_d],
    );
    body.min(mid_ledge)
}

/// Signed distance to a medieval hanging cloth banner (`banner`).
pub fn eval_banner(spec: &BannerSpec, p: V3) -> f32 {
    let w = spec.w.max(0.15);
    let h = spec.h.max(0.30);
    let d = spec.d.max(0.015);
    let wave = spec.wave.clamp(0.0, 0.5 * w.max(h));
    let (hw, hh) = (w * 0.5, h * 0.5);
    let bar_t = d.clamp(0.035, 0.14);
    let bar_w = w * 1.24;
    let y_bar = hh - bar_t * 0.5;
    let y_top = hh - bar_t;
    let cloth_t = (d * 0.35).clamp(0.012, 0.04);
    let swallow_notch = (h * 0.18).min((y_top + hh) * 0.45);

    let bar = sd_box(p, [0.0, y_bar, 0.0], [bar_w + bar_t * 1.5, bar_t * 1.4, bar_t * 1.4]);
    let u = (p[0] / hw.max(1e-4)).clamp(-1.0, 1.0);
    let y_bot = -hh + swallow_notch * (1.0 - u.abs());
    let span_y = (y_top - y_bot).max(1e-4);
    let v = ((y_top - p[1]) / span_y).clamp(0.0, 1.0);
    let zc = banner_wave_z(u, v, wave);
    let dx = p[0].abs() - hw;
    let dy = (p[1] - y_top).max(y_bot - p[1]);
    let dz = (p[2] - zc).abs() - cloth_t * 0.5;
    let cloth = dx.max(dy).max(dz);
    bar.min(cloth)
}

/// Signed distance to a pitched storybook attic dormer (`dormer`).
pub fn eval_dormer(spec: &DormerSpec, p: V3) -> f32 {
    let w = spec.w.max(0.30);
    let h = spec.h.max(0.40);
    let d = spec.d.max(0.30);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let wall_h = h * 0.58;
    let roof_h = h - wall_h;
    let y_eave = -hh + wall_h;
    let cheek_t = (w * 0.13).clamp(0.05, 0.22);
    let inner_w = (w - 2.0 * cheek_t).max(0.08);
    let frame_t = (w.min(wall_h) * 0.09).clamp(0.035, 0.12);
    let recess = (d * 0.24).clamp(0.07, d * 0.45);
    let back_d = (d - recess).max(0.05);

    let mut dist = sd_box(p, [-hw + cheek_t * 0.5, -hh + wall_h * 0.5, 0.0], [cheek_t, wall_h, d])
        .min(sd_box(p, [hw - cheek_t * 0.5, -hh + wall_h * 0.5, 0.0], [cheek_t, wall_h, d]))
        .min(sd_box(p, [0.0, -hh + wall_h * 0.5, -hd + back_d * 0.5], [inner_w, wall_h, back_d]))
        .min(sd_box(p, [0.0, y_eave - frame_t * 0.5, hd - recess * 0.5], [inner_w, frame_t, recess]))
        .min(sd_box(p, [0.0, -hh + frame_t * 0.5, hd - recess * 0.5], [inner_w, frame_t, recess]));

    let sill_over = (w * 0.08).clamp(0.04, 0.14);
    let sill_h = (frame_t * 0.95).clamp(0.04, 0.14);
    let sill_proj = (w * 0.10).clamp(0.06, 0.18);
    dist = dist.min(sd_box(
        p,
        [0.0, -hh - sill_h * 0.28, hd - recess * 0.5 + sill_proj * 0.5],
        [w + 2.0 * sill_over, sill_h, recess + sill_proj],
    ));

    let ov = (w * 0.14).clamp(0.08, 0.24);
    let t = (roof_h * 0.12).clamp(0.04, 0.12);
    let gable_spec = GableSpec {
        w,
        h: roof_h,
        d,
        overhang: ov,
        thickness: Some(t),
    };
    let roof_y_off = y_eave + roof_h * 0.5;
    let roof = eval_gable(&gable_spec, [p[0], p[1] - roof_y_off, p[2]]);
    dist.min(roof)
}

/// Signed distance to a weathered ancient ruined viaduct arch (`ruin_arch`).
pub fn eval_ruin_arch(spec: &RuinArchSpec, p: V3) -> f32 {
    let w = spec.w.max(0.40);
    let h = spec.h.max(0.50);
    let d = spec.d.max(0.15);
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let (rx, y_spring, rise, _min_crown) = spec.resolved_dims();

    let n_arch = 14usize;
    let (y_pier_r, y_steps, y_pier_l) = ruin_arch_profile(spec, n_arch);
    let y_top = if p[0] >= rx {
        y_pier_r
    } else if p[0] <= -rx {
        y_pier_l
    } else {
        let th = (p[0] / rx.max(1e-4)).clamp(-1.0, 1.0).acos();
        let j = ((th / std::f32::consts::PI) * n_arch as f32).floor() as usize;
        y_steps[j.min(n_arch - 1)]
    };

    let outer = (p[0].abs() - hw)
        .max(p[2].abs() - hd)
        .max(-hh - p[1])
        .max(p[1] - y_top);

    let ax = p[0].abs();
    let d_open = if p[1] <= y_spring {
        ax - rx
    } else {
        let ex = ax / rx.max(1e-4);
        let ey = (p[1] - y_spring) / rise.max(1e-4);
        ((ex * ex + ey * ey).sqrt() - 1.0) * rx.min(rise)
    };
    outer.max(-d_open)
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
    push_v_alpha(m, p, n, shade, 1.0)
}

fn push_v_alpha(m: &mut MeshData, p: V3, n: V3, shade: f32, alpha: f32) -> u32 {
    m.positions.push(p);
    m.normals.push(norm3(n));
    m.colors.push([shade, shade, shade, alpha.clamp(0.0, 1.0)]);
    (m.positions.len() - 1) as u32
}

fn push_quad_alpha(
    m: &mut MeshData,
    a: V3,
    b: V3,
    c: V3,
    d: V3,
    normal: V3,
    shade: f32,
    alphas: [f32; 4],
) {
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let fn3 = cross3(e1, e2);
    let ia = push_v_alpha(m, a, normal, shade, alphas[0]);
    let ib = push_v_alpha(m, b, normal, shade, alphas[1]);
    let ic = push_v_alpha(m, c, normal, shade, alphas[2]);
    let id = push_v_alpha(m, d, normal, shade, alphas[3]);
    if dot3(fn3, normal) >= 0.0 {
        m.indices.extend_from_slice(&[ia, ib, ic, ia, ic, id]);
    } else {
        m.indices.extend_from_slice(&[ia, ic, ib, ia, id, ic]);
    }
}

fn push_smooth_quad_alpha(
    m: &mut MeshData,
    a: (V3, V3, f32, f32),
    b: (V3, V3, f32, f32),
    c: (V3, V3, f32, f32),
    d: (V3, V3, f32, f32),
) {
    let avg_n = [
        a.1[0] + b.1[0] + c.1[0] + d.1[0],
        a.1[1] + b.1[1] + c.1[1] + d.1[1],
        a.1[2] + b.1[2] + c.1[2] + d.1[2],
    ];
    let e1 = [b.0[0] - a.0[0], b.0[1] - a.0[1], b.0[2] - a.0[2]];
    let e2 = [c.0[0] - a.0[0], c.0[1] - a.0[1], c.0[2] - a.0[2]];
    let fn3 = cross3(e1, e2);
    let ia = push_v_alpha(m, a.0, a.1, a.2, a.3);
    let ib = push_v_alpha(m, b.0, b.1, b.2, b.3);
    let ic = push_v_alpha(m, c.0, c.1, c.2, c.3);
    let id = push_v_alpha(m, d.0, d.1, d.2, d.3);
    if dot3(fn3, avg_n) >= 0.0 {
        m.indices.extend_from_slice(&[ia, ib, ic, ia, ic, id]);
    } else {
        m.indices.extend_from_slice(&[ia, ic, ib, ia, id, ic]);
    }
}

/// Emit a watertight tapered hexahedron (frustum) spanning `y ∈ [y0, y1]`,
/// bottom footprint `[-x0..x0] × [zb0..zf0]` and top footprint `[-x1..x1] × [zb1..zf1]`.
#[allow(clippy::too_many_arguments)]
fn push_frustum(
    m: &mut MeshData,
    y0: f32,
    y1: f32,
    x0: f32,
    zb0: f32,
    zf0: f32,
    x1: f32,
    zb1: f32,
    zf1: f32,
    shade: f32,
) {
    let b0 = [-x0, y0, zf0]; // bottom front left
    let b1 = [x0, y0, zf0]; // bottom front right
    let b2 = [x0, y0, zb0]; // bottom back right
    let b3 = [-x0, y0, zb0]; // bottom back left

    let t0 = [-x1, y1, zf1]; // top front left
    let t1 = [x1, y1, zf1]; // top front right
    let t2 = [x1, y1, zb1]; // top back right
    let t3 = [-x1, y1, zb1]; // top back left

    let dy = (y1 - y0).max(1e-5);
    // Front (+Z, sloped inward as y rises)
    let nf = norm3([0.0, zf0 - zf1, dy]);
    push_quad(m, b0, b1, t1, t0, nf, shade);
    // Back (-Z)
    let nb = norm3([0.0, zb1 - zb0, -dy]);
    push_quad(m, b2, b3, t3, t2, nb, shade * 0.96);
    // Right (+X)
    let nr = norm3([dy, x0 - x1, 0.0]);
    push_quad(m, b1, b2, t2, t1, nr, shade);
    // Left (-X)
    let nl = norm3([-dy, x0 - x1, 0.0]);
    push_quad(m, b3, b0, t0, t3, nl, shade);
    // Top (+Y)
    push_quad(m, t0, t1, t2, t3, [0.0, 1.0, 0.0], (shade * 1.03).clamp(0.0, 1.0));
    // Bottom (-Y)
    push_quad(m, b3, b2, b1, b0, [0.0, -1.0, 0.0], (shade * 0.88).clamp(0.0, 1.0));
}

fn append_translated(dst: &mut MeshData, src: &MeshData, offset: V3) {
    let base = dst.positions.len() as u32;
    dst.positions
        .extend(src.positions.iter().map(|p| [p[0] + offset[0], p[1] + offset[1], p[2] + offset[2]]));
    dst.normals.extend_from_slice(&src.normals);
    dst.colors.extend_from_slice(&src.colors);
    dst.indices.extend(src.indices.iter().map(|i| i + base));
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

    #[test]
    fn buttress_flared_and_straight_are_valid_solids() {
        for taper in [0.0, 0.55, 0.75] {
            let b = mesh_buttress(&ButtressSpec {
                w: 1.2,
                h: 4.5,
                d: 1.4,
                taper,
            });
            assert_valid_solid(&format!("buttress_taper_{taper}"), &b);
        }
        let flared = mesh_buttress(&ButtressSpec {
            w: 1.2,
            h: 4.5,
            d: 1.4,
            taper: 0.6,
        });
        let base_max_z = flared
            .positions
            .iter()
            .filter(|p| p[1] < -1.8)
            .map(|p| p[2])
            .fold(f32::NEG_INFINITY, f32::max);
        let top_max_z = flared
            .positions
            .iter()
            .filter(|p| p[1] > 1.8)
            .map(|p| p[2])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            base_max_z > top_max_z + 0.3,
            "buttress flares wider at base ({base_max_z}) than top ({top_max_z})"
        );
    }

    #[test]
    fn banner_waving_has_valid_solid_and_vertex_alpha_wind_flex() {
        let flat = mesh_banner(&BannerSpec {
            w: 0.9,
            h: 2.4,
            d: 0.06,
            wave: 0.0,
        });
        assert_valid_solid("banner_flat", &flat);

        let waving = mesh_banner(&BannerSpec {
            w: 1.0,
            h: 2.8,
            d: 0.06,
            wave: 0.16,
        });
        assert_valid_solid("banner_waving", &waving);

        // Crossbar vertices near the top are rigid (alpha == 1.0); bottom pennant tips flex (alpha < 0.25).
        let top_alpha = waving
            .positions
            .iter()
            .zip(&waving.colors)
            .filter(|(p, _)| p[1] > 1.25)
            .map(|(_, c)| c[3])
            .fold(0.0f32, f32::max);
        let tip_alpha = waving
            .positions
            .iter()
            .zip(&waving.colors)
            .filter(|(p, _)| p[1] < -1.25)
            .map(|(_, c)| c[3])
            .fold(1.0f32, f32::min);
        assert!(top_alpha > 0.99, "crossbar is rigid: {top_alpha}");
        assert!(tip_alpha < 0.20, "bottom tip has live wind flex: {tip_alpha}");
    }

    #[test]
    fn dormer_storybook_attic_is_valid_solid() {
        let d = mesh_dormer(&DormerSpec {
            w: 1.3,
            h: 1.7,
            d: 1.4,
        });
        assert_valid_solid("dormer", &d);
    }

    #[test]
    fn ruin_arch_has_valid_solid_and_asymmetric_fractured_top() {
        for fracture in [1, 2, 7, 42] {
            let r = mesh_ruin_arch(
                &RuinArchSpec {
                    w: 3.6,
                    h: 4.2,
                    d: 0.95,
                    span: Some(2.0),
                    fracture,
                },
                36,
            );
            assert_valid_solid(&format!("ruin_arch_{fracture}"), &r);
        }
        let a1 = mesh_ruin_arch(&RuinArchSpec { fracture: 1, ..Default::default() }, 36);
        let a1_repeat = mesh_ruin_arch(&RuinArchSpec { fracture: 1, ..Default::default() }, 36);
        let a2 = mesh_ruin_arch(&RuinArchSpec { fracture: 2, ..Default::default() }, 36);
        assert_eq!(a1.positions, a1_repeat.positions, "fracture seed is deterministic");
        assert_ne!(a1.positions, a2.positions, "different fracture seeds produce distinct ruins");
    }
}
