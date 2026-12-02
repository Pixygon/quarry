//! What the Make door is allowed to offer: the `weft-model` standard library,
//! read out of the package itself rather than typed into a list here.
//!
//! The library knows its own arity and its own types; the only thing it does
//! not carry is what the numbers *mean* to a person. So the shape of a form
//! (how many fields, integer or metre) is read from the package — it cannot
//! drift — and the words beside the fields are ours.

use serde_json::{json, Value};

/// A callable shape and what a person needs to fill it in.
struct Shape {
    export: &'static str,
    label: &'static str,
    kind: &'static str,
    /// One name per parameter, in order. Must match the library's arity or
    /// the entry is dropped — a wrong form is worse than no form.
    names: &'static [&'static str],
    defaults: &'static [f64],
    material: &'static str,
    /// The library centres this one; the door offers to rest it on the
    /// ground by default, because a placed thing stands on something.
    centred: bool,
}

/// The carved things worth a door. Combinators (`at`, `join`, `ring_of`…)
/// and the material constructors are the library's *grammar*: they compose
/// models, they are not models, so they are not offered as one-click shapes.
const SHAPES: &[Shape] = &[
    Shape { export: "column", label: "Column", kind: "column",
            names: &["height", "shaft ⌀"], defaults: &[5.2, 0.44], centred: false, material: "marble" },
    Shape { export: "fluted_column", label: "Fluted column", kind: "column",
            names: &["height", "shaft ⌀"], defaults: &[5.2, 0.44], centred: false, material: "marble" },
    Shape { export: "arch", label: "Arch", kind: "arch",
            names: &["width", "height", "depth"], defaults: &[3.0, 4.0, 0.6], centred: false, material: "sandstone" },
    Shape { export: "stairs", label: "Stairs", kind: "stairs",
            names: &["steps", "rise", "tread", "width"], defaults: &[12.0, 0.18, 0.28, 1.2], centred: false, material: "granite" },
    Shape { export: "table", label: "Table", kind: "furniture",
            names: &["width", "depth", "height"], defaults: &[1.6, 0.9, 0.75], centred: false, material: "wood" },
    Shape { export: "vase", label: "Vase", kind: "vessel",
            names: &["height", "belly r", "neck r"], defaults: &[0.9, 0.3, 0.12], centred: false, material: "terracotta" },
    Shape { export: "amphora", label: "Amphora", kind: "vessel",
            names: &["height"], defaults: &[1.2], centred: false, material: "" },
    Shape { export: "bowl", label: "Bowl", kind: "vessel",
            names: &["radius", "wall"], defaults: &[0.5, 0.06], centred: true, material: "granite" },
    Shape { export: "rock", label: "Rock", kind: "rock",
            names: &["radius", "lumpiness"], defaults: &[0.8, 3.0], centred: false, material: "granite" },
    Shape { export: "cube", label: "Block", kind: "prop",
            names: &["width", "height", "depth"], defaults: &[1.0, 1.0, 1.0], centred: true, material: "granite" },
    Shape { export: "cylinder", label: "Cylinder", kind: "prop",
            names: &["radius", "height"], defaults: &[0.4, 1.0], centred: true, material: "granite" },
    Shape { export: "sphere", label: "Sphere", kind: "prop",
            names: &["radius"], defaults: &[0.5], centred: true, material: "marble" },
    Shape { export: "capsule", label: "Capsule", kind: "prop",
            names: &["radius", "height"], defaults: &[0.3, 1.2], centred: true, material: "plaster" },
    Shape { export: "cone", label: "Cone", kind: "prop",
            names: &["base r", "top r", "height"], defaults: &[0.5, 0.0, 1.0], centred: true, material: "sandstone" },
    Shape { export: "torus", label: "Torus", kind: "prop",
            names: &["ring r", "tube r"], defaults: &[0.5, 0.1], centred: true, material: "brass" },
];

/// The library, read out loud: every shape with the arity the package
/// actually declares, and every material it can dress a bare part in.
pub fn catalog() -> Value {
    let package: Value = serde_json::from_str(&chisel::weft_model::standard_library())
        .unwrap_or_else(|_| json!({}));
    let exports = package["exports"].as_object().cloned().unwrap_or_default();
    let defs = package["defs"].clone();
    let params_of = |name: &str| -> Option<Vec<String>> {
        let hash = exports.get(name)?.as_str()?;
        Some(
            defs[hash]["params"]
                .as_array()?
                .iter()
                .map(|t| match t.as_str() {
                    Some("Int") => "int".to_string(),
                    Some("Fix") => "number".to_string(),
                    Some(other) => other.to_lowercase(),
                    None => "value".to_string(),
                })
                .collect(),
        )
    };

    let mut models = Vec::new();
    for s in SHAPES {
        let Some(types) = params_of(s.export) else { continue };
        // The library moved and we did not: say nothing rather than draw a
        // form that will be refused.
        if types.len() != s.names.len() {
            eprintln!("library: '{}' takes {} args, the door offers {} — hidden", s.export, types.len(), s.names.len());
            continue;
        }
        models.push(json!({
            "export": s.export,
            "label": s.label,
            "kind": s.kind,
            "material": s.material,
            "centred": s.centred,
            "args": s.names.iter().zip(types).zip(s.defaults)
                .map(|((name, ty), d)| json!({ "name": name, "type": ty, "default": d }))
                .collect::<Vec<_>>(),
        }));
    }

    // A material is an export that asks for nothing and hands back a full
    // PBR set — the library's own definition, so a new one appears here the
    // day it is added upstream.
    let mut materials: Vec<String> = exports
        .iter()
        .filter(|(_, h)| {
            let d = &defs[h.as_str().unwrap_or_default()];
            d["params"].as_array().is_some_and(|p| p.is_empty())
                && d["ret"].get("Record").is_some_and(|r| r.get("color").is_some())
        })
        .map(|(name, _)| name.clone())
        .collect();
    materials.sort();

    // Grove's door is not a list of shapes — a tree is one recipe with many
    // rules. The blank is the grower's own default, serialised here, so the
    // form gains a field the day the grower gains a rule.
    let blank = grove::Planting::default().to_value();
    let terra_blank = serde_json::to_value(chisel::terrain::TerraDioramaRecipe::default())
        .unwrap_or_else(|_| json!({}));

    json!({
        "package": "weft-model",
        "models": models,
        "materials": materials,
        "grove": { "blank": blank },
        "terra": { "blank": terra_blank },
        "chisel": chisel_blank(),
    })
}

/// A raw Chisel model to start from: one rounded box on the ground in one
/// plain stone, spelled tersely so the textarea reads as a recipe a person
/// would write — and proved to parse as a `Model`, so the door never hands
/// out a blank the store would refuse.
pub fn chisel_blank() -> Value {
    let blank = json!({
        "name": "thing",
        "nodes": [
            { "prim": "box", "w": 1.0, "h": 0.6, "d": 0.6, "y": 0.3, "round": 0.04 }
        ],
        "materials": [
            { "name": "stone", "color": [0.72, 0.70, 0.66, 1.0] }
        ]
    });
    let parametric_example = json!({
        "name": "shrine_pedestal",
        "params": {
            "height": { "default": 1.2, "min": 0.5, "max": 3.2, "step": 0.05, "unit": "m", "label": "Height" },
            "span": { "default": 0.72, "min": 0.35, "max": 1.8, "step": 0.05, "unit": "m", "label": "Plinth span" },
            "flutes": { "default": 16.0, "min": 6.0, "max": 28.0, "step": 2.0, "label": "Flutes" }
        },
        "nodes": [
            { "prim": "box", "part": 0, "w": "$span", "h": 0.14, "d": "$span", "y": 0.07, "bevel": 0.015 },
            { "prim": "cylinder", "part": 0, "r": "0.34 * $span", "h": "$height - 0.26", "y": "0.14 + 0.5 * ($height - 0.26)", "taper": -0.1, "displace": "flutes", "displace_amp": 0.014, "displace_scale": "$flutes" },
            { "prim": "box", "part": 1, "w": "0.92 * $span", "h": 0.12, "d": "0.92 * $span", "y": "$height - 0.06", "round": 0.015 }
        ],
        "materials": [
            { "name": "limestone", "preset": "ashlar", "moss": 0.2, "grime": 0.25 },
            { "name": "cap", "preset": "marble", "weathering": 0.2 }
        ],
        "sockets": [
            { "name": "top", "ray": "top" }
        ]
    });
    debug_assert!(serde_json::from_value::<infinite_manifest::model::Model>(blank.clone()).is_ok());
    json!({
        "blank": blank,
        "parametric_example": parametric_example,
        // The vocabulary, from the manifest crate's own docs — a hint under
        // the textarea, not a schema.
        "prims": ["box", "sphere", "cylinder", "capsule", "cone", "torus", "lathe", "ellipsoid"],
        "modes": ["add", "blend", "cut", "intersect"],
        "presets": infinite_manifest::model::PRESETS,
        "surfaces": ["gloss", "matte", "plastic", "fabric", "metal", "gold", "shine", "glass", "jelly"],
        "modifiers": "shell · bevel · displace (fbm|voronoi|strata|flutes) · taper · twist · mirror · repeat",
        "fields": "prim · mode · part · x y z · rot rx rz · axis · r r2 · h w d · round · k · profile",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The door's forms are shaped by the library's own declared arity. If a
    /// shape's arg list and the library disagree the shape is hidden rather
    /// than drawn wrong — so an empty or shrinking catalog is the signal that
    /// `weft-model` moved under us.
    #[test]
    fn every_offered_shape_matches_the_library() {
        let c = catalog();
        let models = c["models"].as_array().expect("models");
        assert_eq!(
            models.len(),
            SHAPES.len(),
            "the library no longer agrees with the door — check which shape was dropped"
        );
        let column = models
            .iter()
            .find(|m| m["export"] == "column")
            .expect("the library still carves columns");
        let args = column["args"].as_array().unwrap();
        assert_eq!(args.len(), 2, "column(height, diameter)");
        assert_eq!(args[0]["name"], "height");
        assert_eq!(args[0]["type"], "number");
        assert_eq!(models.iter().find(|m| m["export"] == "stairs").unwrap()["args"][0]["type"], "int",
                   "a stair count is a whole number, and the library says so");
    }

    /// A material is an export that asks for nothing and returns a full PBR
    /// set — found, not listed, so a new one upstream appears by itself.
    #[test]
    fn the_materials_come_from_the_library() {
        let c = catalog();
        let mats: Vec<&str> = c["materials"].as_array().unwrap().iter().map(|m| m.as_str().unwrap()).collect();
        for expected in ["marble", "granite", "terracotta", "wood"] {
            assert!(mats.contains(&expected), "{expected} is missing from {mats:?}");
        }
        assert!(!mats.contains(&"column"), "a shape is not a material");
        assert!(!mats.contains(&"tint"), "a material *modifier* takes arguments");
    }

    /// The raw-model blank must be a model the store accepts, or the door
    /// opens on a refusal.
    #[test]
    fn the_chisel_blank_is_a_model() {
        let b = chisel_blank();
        let m: infinite_manifest::model::Model = serde_json::from_value(b["blank"].clone()).expect("the blank parses");
        assert_eq!(m.nodes.len(), 1);
        assert!(chisel::model::build(&m).is_ok(), "and it carves");
    }

    /// Grove's form is built from the grower's own blank, and Terra's from its diorama default.
    #[test]
    fn the_grove_door_starts_from_the_growers_default() {
        let c = catalog();
        let blank = c["grove"]["blank"].as_object().expect("a blank recipe");
        for rule in ["seed", "height", "trunk_radius", "forks", "levels"] {
            assert!(blank.contains_key(rule), "{rule} is missing from the blank");
        }
        let terra = c["terra"]["blank"].as_object().expect("a terra blank recipe");
        for rule in ["seed", "span_m", "relief", "cliff_hardness", "river_incision", "plinth_scale"] {
            assert!(terra.contains_key(rule), "{rule} is missing from terra blank");
        }
        let ex = &c["chisel"]["parametric_example"];
        let resolved = chisel::params::apply_params(ex, &std::collections::BTreeMap::new()).expect("params resolve");
        let m: infinite_manifest::model::Model = serde_json::from_value(resolved).expect("example parses");
        assert!(chisel::model::build(&m).is_ok(), "parametric example carves");
    }
}