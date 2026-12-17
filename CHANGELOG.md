# Changelog

All notable changes to **Quarry**. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); this file is
materialized from the Pixygon Changelog API — edit there, not here.

## [0.21.0] — 2026-12-17

_Golden World-Trees get fuller, glowing crowns, and models can use four new architectural shapes_

### Added
- Models now accept buttress, banner, dormer and ruined-arch shapes, along with new settings for arch span, banner wave and ruined-stone fracture.

### Improved
- Tall broadleaf trees now grow fuller, denser crowns, with leaf clusters that scale up with the height of the tree. The built-in World-Tree also gets larger leaves and a warm glow.
- Trees with a golden-amber leaf palette get richer lighting, with radiant gold sunlit tops, warm shadow depth and amber-tinted leaf veins.

Codex impact: none

## [0.20.0] — 2026-12-17

### Added
- Buttresses: a new architectural shape for flared, Gothic-style stone supports, with a wide base, a mid-height ledge and a sloped cap. Width, height, depth and taper are adjustable.
- Banners: a new shape for medieval swallowtail pennants hanging from a crossbar, with an adjustable wind wave. The cloth carries per-vertex flex values that can drive wind animation.
- Dormers: a new shape for attic dormers with a small gabled roof, a recessed window with crossbars and a projecting sill.
- Ruined arches: a new shape for weathered stone viaduct or aqueduct arches, with a broken, stepped top edge that varies with the seed.

### Improved
- Gable roofs with an overhang now have bargeboards along the front and back edges and a ridge cap along the roofline.
- Window frames have more depth, with a header hood, a deeper default recess and a larger sill with a support ledge underneath. Their overall bounds are larger as a result, so check windows that are placed in tight spaces.

Codex impact: none

## [0.19.0] — 2026-12-16

### Added
- Models can now include pitched gable roofs with adjustable overhanging eaves, using the new `gable` shape.
- Models can now include stone archways, either round with the new `arch` shape or Gothic-pointed with `pointed_arch`, with adjustable opening width and stone thickness.
- Models can now include recessed window frames with a configurable grid of panes and an optional projecting sill, using the new `mullion` shape.
- Models can now include crenellated castle parapets with a chosen number of merlons and stone coping caps, using the new `battlement` shape.

Codex impact: none

## [0.18.0] — 2026-12-07

### Added
- The terrain engine can now build a world on ground heights you supply, such as a real place's measured elevation, instead of generating the land from a recipe. Distant terrain keeps the supplied shape and nearby terrain is only lightly roughened, while drainage, climate, soil and ground cover are still worked out from it.

Codex impact: none

## [0.17.0] — 2026-12-07

### Added
- The terrain engine can now give the approximate height of land at any point without simulating water erosion, making it cheap enough to draw horizons tens of kilometres away. These heights are a little higher and smoother than the eroded terrain.

Codex impact: none

## [0.16.0] — 2026-12-07

### Added
- Tree species have a new "spire" setting that makes side branches shorter the higher they sprout, for the cone shape of a spruce or fir. It is off by default.

Codex impact: none

## [0.15.1] — 2026-12-07

### Internal
- Internal maintenance, no user-visible changes.

Codex impact: none

## [0.15.0] — 2026-12-07

### Added
- Terrain can now be generated as an endless landscape: request any tile, in any order, and neighbouring tiles join up. A coarser far view shows distant valleys, ridges and shores, and optional provinces let one world hold lowlands, foothills and mountain ranges.
- Procedural loose stones, including boulders, blocks, slabs and pebbles, with broken faces and a flat underside that sits on the ground. The same seed and settings always produce the same stone.
- Ferns join the default plant species, growing in clumps with a preference for damp, shaded woodland ground.

### Improved
- Grass-style blades now curve smoothly from root to tip with a slight twist and softer, rounded lighting. They are now single-sided, so custom renderers need to draw them without back-face culling. **(BREAKING)**

Codex impact: none

## [0.14.0] — 2026-12-03

### Added
- The manifest format now defines two new interaction effects: one to toggle a placement's light and glow, and one to patch a placement's live state (such as rotation, position, tint, glow or text) without writing WASM. This change covers the format definition only.

Codex impact: none

## [0.13.1] — 2026-12-02

### Changed
- Wood, veined, layered stone, woven fabric and brushed metal textures have been reworked for finer, more natural detail, so existing models using them will look different.
- Material finishes including marble, granite, terracotta, oak and walnut have been retuned with adjusted colors, gentler surface relief and softer crevice shading. Surface bumps from textures are also noticeably subtler overall, reducing the plastic, over-embossed look.
- The world manifest format now accepts a complete multi-part Chisel model or a Grove planting as a prefab's mesh source, and checks embedded models for validity.

### Improved
- Previews now add soft contact shadows in crevices and a glow around bright areas, with a slight exposure lift. Opaque previews are also lightly sharpened to keep surface grain crisp.

### Fixed
- Textures on cylindrical and spherical mappings now use a consistent whole number of repeats around the shape, so adjacent bands line up and the back seam joins cleanly. Flat or near-flat caps and steps are projected flat, avoiding distorted bullseye patterns.

Codex impact: none

## [0.13.0] — 2026-12-02

### Added
- Materials now support clearcoat (for glazed porcelain, lacquer, and polished stone) and sheen (for velvet, cloth, and leather), adding realistic grazing-angle highlights to previews.
- Added six new material presets: verdigris, sandstone, celadon, velvet, obsidian, and mossy ashlar.

### Improved
- Rendered previews now use a physically-based studio lighting setup with HDR environment reflections, ACES tone mapping, and sRGB-correct color blending, giving a much more realistic, polished look to glass, metal, ceramic, and other materials.
- Added a soft ground contact shadow beneath rendered objects, helping them feel grounded in the scene instead of floating.
- Reworked marble, wood, and stone-vein texture generation for more natural, higher-contrast grain, rings, and veining patterns, plus sharper, more consistent surface bump detail across texture resolutions.
- Transparent materials like glass and water now render with more accurate light absorption and reflection, giving a richer, more realistic translucent appearance.

Codex impact: proj-quarry, sys-chisel

## [0.12.0] — 2026-12-02

### Added
- Added a new Terra door to the Make room for building landscape dioramas: coupled uplift and stream-power river incision, competent alpine cliffs, sedimentary cross-section skirt walls, and glass water — complete with LOD0/1/2 meshes and a measured 'summit' socket for stacking other models on top. _(b800b1b)_
- Added automated Diagnostics to every entry's Ledger: a quality score, grounding and centre-of-mass stability checks, floating-island detection, and actionable warnings and suggestions — plus a new 4-panel orthographic + CoM + socket diagnostic proof sheet (.diag.png) you can view alongside the turntable. _(b800b1b)_
- Added 'Fork & tweak' on the Ledger, which reopens any shelved design in its original studio door with live parametric sliders so you can derive a variant without starting from scratch. Forked entries now record which design they came from (variant_of) and it's visible in the Ledger's provenance. _(b800b1b)_
- The viewing table now has an Inspect mode showing the diagnostic proof sheet alongside the model, and live 3D cyan Sockets gizmos, making it much easier to see grounding, balance, and attachment points at a glance. _(b800b1b)_
- Chisel's carving door now supports raw/parametric JSON models with live sliders for $param values, more PBR material presets and physical finishes, moss/grime/weathering controls, and raycast sockets on all six faces (top, bottom, front, back, left, right), plus a new fluted_column library shape. _(b800b1b)_
- Grove's growing door now offers botanical leaf silhouette choices (ovate, lanceolate, serrated, lobed, compound, needle, frond, scale) and azimuthal buttress roots for more varied, realistic trees. _(b800b1b)_

### Changed
- The Shelf now shows a fourth supplier chip, Terra, alongside Chisel, Grove and Avatar, and model pages/APIs expose the new .diag.png diagnostic sheet alongside the existing .glb/.json/.png artifacts. _(b800b1b)_

### Improved
- Grove wind is now driven by richer 4-channel hierarchical animation data (trunk & limb sway plus leaf flutter & phase) when a model provides it, falling back cleanly to the old rigidity toggle otherwise. _(b800b1b)_
- The model search API gained new filters — supplier, socket, max_tris, variant_of, and min_quality — so layout engines and agents can find models by attachment points, triangle budget, lineage, or measured quality, not just dimensions and style. _(b800b1b)_

Codex impact: proj-quarry, sys-chisel, sys-grove, sys-terra

## [0.11.1] — 2026-10-02

### Changed
- The republish-groves script is now only needed to populate a fresh store, rather than being a required step after every single deploy.

### Fixed
- The store is now backed by persistent storage and survives redeploys. Previously, every redeploy wiped the store, losing grown designs, verdicts, and other data that wasn't a reseeded starter; now that data stays put across deploys.

## [0.11.0] — 2026-10-02

### Added
- The Chisel door in the Maker now has two ways to build: pick a library shape as before, or switch to "Model" mode and write (or paste) Chisel's own raw model format directly — carving steps in order, each a shape in a mode, with the materials the parts wear. A hint below the editor lists the available primitives, modes, and fields.
- When starting a model from scratch, you can now begin from a ready-made blank or from any of your previously published Chisel models, with the editor pre-filled and the title, kind, style, tags and codex carried over.

### Improved
- The recipe summary for Chisel items (in both the item page and the Maker preview) now shows the number of carving steps and materials used, instead of generic export arguments, making authored models easier to understand at a glance.

### Fixed
- Hidden elements in the Maker now reliably disappear regardless of their normal display style, fixing a case where the material selector could remain visible while editing a raw model.

## [0.10.0] — 2026-10-02

### Added
- Added support for submitting a model directly in Chisel's own format (carving steps and materials), as an alternative to the existing Weft-model library/arguments format. This lets agents author models the way they naturally write them, while still deduplicating identical designs regardless of how defaults are spelled out.
- Models can now carry a 'finish' — clearcoat, sheen/cloth, and glass/transmission — which is exported as standard glTF material extensions (clearcoat, sheen, transmission, volume, IOR). This means lacquered, fabric, and glass-like surfaces now render correctly in three.js, Unity glTFast, Blender and other standard viewers instead of looking flat.
- Added an impostor generator that bakes eight turntable views of a model into a single billboard atlas, which can stand in for the full mesh at a distance for much cheaper rendering of scenes with many repeated objects (e.g. forests).

### Improved
- Single primitive shapes (boxes, cylinders, cones, capsules, spheres, ellipsoids, and tori) are now meshed with exact analytic geometry instead of the general surface-nets carving pipeline. This produces far fewer triangles with crisp, exact rounding and normals for simple parts, while more complex carved shapes are unaffected.
- Exported glTF files now support up to three extra UV channels (TEXCOORD_1 through TEXCOORD_3) where needed, and base-color textures with transparent holes (e.g. leaf cards, impostor atlases) are now correctly marked as alpha-cutout materials so renderers don't fill in the holes.

## [0.9.0] — 2026-09-28

### Added
- Grove trees can now hang another design from the shelf at their sockets — for example, lanterns hung at every fruit socket on a lantern tree. The hung items are stored as placement data, not baked into the tree's geometry, so an importer (or Quarry's own turntable) instances the real design at each socket while the base plant model stays lightweight.
- The design page now shows a 'Hung' section listing what is hung, how many sockets it occupies, and the position of the first placement, so you can inspect a tree's lanterns (or other hung items) without opening the recipe JSON.
- The 3D preview for grove designs now renders hung items (like lanterns) placed on the tree in the live viewer, matching exactly what an importer would see.
- The publishing form for grove recipes now has a 'Hang at the sockets' section, letting you pick any published design, choose which socket kind to attach it to (fruit, tip, or bloom), and control count, scale, drop, and spin — all without editing raw JSON.

## [0.8.0] — 2026-09-27

### Added
- Carved shapes made with Chisel now automatically get two lower-detail levels (LOD1/LOD2), generated from the same recipe at coarser meshing. Distant objects render with dramatically fewer triangles while keeping the same design identity, and LOD switching on the turntable now actually swaps geometry.
- Chisel submissions can now be told to "rest on the ground" — for library shapes that are centred by default (block, cylinder, sphere, capsule, cone, torus, bowl), this stands the carving on its base instead of half-burying it when placed. The Make door pre-checks this option automatically for shapes that need it, and it's part of the recipe so existing designs are unaffected.
- Documentation added covering the Avatar system's current state and roadmap, and findings on Chisel's primitive shapes (including a known issue with the bowl shape's hollow rendering incorrectly, now marked as "not it" on the live shelf).

## [0.7.0] — 2026-09-27

### Added
- Quarry can now accept avatar items directly: post a manifested GLB (a Unity-exported file carrying the Portable Item Convention's manifest) to /publish and it is checked, measured, and stored byte-for-byte — no re-export, no data loss. The same file always produces the same design id, no matter who submits it.
- Avatar items are validated against every rule of the Portable Item Convention — manifest schema, valid slot, embedded textures, metallic-roughness materials, correctly-scaled metres, ground-aligned origin, and named skin joints for bodies and garments. Each rule's pass/fail result is recorded with the entry so exporters can see exactly what needs fixing.

### Changed
- Publishing an avatar item auto-fills its title, description, kind, tags, and linked Codex concept straight from the item's own manifest, so you no longer need to supply that information separately unless you want to override it.
- The upload size limit is now higher (64MB instead of 8MB) specifically for GLB uploads, since avatar items with embedded textures are much larger than ordinary recipes.
- The Make page's Avatar door now shows a live checklist of convention rules against an uploaded GLB instead of just being marked as unavailable.

## [0.6.0] — 2026-09-27

### Added
- Grove's door now models a plant's whole life, not just its species: you can set a seed, an age in seasons, and where in the year it stands (bud, leaf, bloom, fruit, seed drop, bare), plus mark it as withered. The entry page shows a new 'This moment' panel with stage, year, maturity and branch count for anything grown this way.

### Changed
- Sockets are now typed (tip, bloom, fruit, cut) and the entry page and maker UI group them by kind with counts (e.g. '124 tip · 28 fruit') instead of just listing unique kind names.
- The Grove maker form now exposes editable Seed, Age, Season, and Withered controls in place of the previous disabled placeholders, so age and season can actually be set when creating or editing a grown design.

### Improved
- Design hashing for grown recipes is now more stable: floating-point noise is rounded away everywhere (including inside nested species rules like leaves, bloom, fruit and wither curves), and fields left at their default no longer change a design's identity — even when a new rule is added later. This means republishing an existing tree, or upgrading Grove, won't silently fork or orphan existing designs.

## [0.5.1] — 2026-09-26

### Changed
- Documentation now clarifies the release process: this repo ships via `pearl ship` (tests, changelog, version bump, release, commit and push), while publishing to crates.io remains a separate manual step, and deploying is a separate step from shipping.

### Security
- Fixed a page-rendering issue where a specially crafted title or description in a published design could break out of the embedded data script and inject markup into the page. All embedded JSON is now escaped so it can no longer terminate its containing script tag.
