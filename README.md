# The Quarry — the Thread's model store

Where you go for stone that is already cut.

An asset store with one difference that changes what it can promise: **you
publish a recipe, not a file.** The Quarry runs the recipe itself — evaluates
the [Weft](https://github.com/Pixygon/thread-spec) program, carves the mesh,
bakes the PBR maps, writes the `.glb`, renders the preview — so an entry
cannot misrepresent its artifact. There is nothing to compare and nothing to
trust: the file *is* the program's output.

That also makes every model **re-derivable**: the CDN is an optimisation, not
a dependency. Lose the Quarry and every world rebuilds from recipes.

## The viewing room

It is also the room the models are **looked at** in. `quarry.pixygon.io` in a
browser is the one page every Chisel, Grove, Terra and Avatar model is opened,
turned, inspected, judged and made in:

- **Shelf** — search, a chip per supplier (`Chisel`, `Grove`, `Terra`, `Avatar`), a card per design.
- **Viewing table** — the actual `.glb` on a turntable you can turn, an
  LOD0/1/2 switch that really swaps the file the engine would swap, **Inspect**
  (splits the stage to show the 4-panel orthographic + CoM + support polygon +
  socket diagnostic proof sheet `.diag.png`), **Sockets** (live 3D cyan socket
  gizmos), a **Wind** toggle that plays 4-channel hierarchical Grove wind
  (`TEXCOORD_2` trunk & limb sway + `TEXCOORD_3` leaf flutter & phase, falling
  back cleanly to vertex-colour alpha rigidity), and **Concept beside**, which
  puts the Codex concept next to the mesh.
- **Ledger** — the measured facts, automated **Diagnostics** (quality score,
  grounding, CoM stability margin, floating islands, actionable warnings &
  suggestions), the recipe, the sockets, the provenance (including `variant_of`
  lineage), **Fork & tweak** (re-opens any shelved design in its studio door
  with live parametric sliders), and a **verdict** (*matches · close, fix noted
  · not it*) kept **on the entry**.
- **Make** — four studio doors:
  - **Chisel** — library shapes (including `fluted_column`) or raw/parametric
    JSON models with live `$param` sliders, PBR material presets, physical
    finishes, `moss`/`grime`/`weathering` controls, and raycast sockets (`top`,
    `bottom`, `front`, `back`, `left`, `right`).
  - **Grove** — species rules, seed, clock (`age`, `season`), `withered` state,
    botanical leaf silhouettes (`ovate`, `lanceolate`, `serrated`, `lobed`,
    `compound`, `needle`, `frond`, `scale`), azimuthal buttress `roots`, and
    shelf items to **hang** at sockets.
  - **Terra** — coupled uplift + stream-power river incision + competent alpine
    cliffs + sedimentary cross-section skirt walls + glass water dioramas
    (`LOD0`/`LOD1`/`LOD2` + measured `summit` socket).
  - **Avatar** — checks a *manifested GLB* against the Portable Item Convention
    rule by rule, measures it, and keeps the bytes untouched.
  Every door can **derive without publishing**, so you look before the shelf gains anything.

The page is rendered by this binary with every entry already in the HTML —
a crawler and an answer engine get the store's actual contents, and the
JavaScript only adds the parts a page of HTML cannot do.

## Routes

| | |
|---|---|
| `GET /` | the viewing room (HTML), or the index JSON for anything that did not ask for HTML |
| `GET /index.json` | index: motto, counts, kinds |
| `GET /m/<design>` | the viewing room, opened on one model |
| `GET /models` | every entry, facts included |
| `GET /models/search?kind=column&h=5.2&tol=0.3&style=classical&supplier=&socket=&max_tris=&variant_of=&min_quality=` | **ranked by fit** — for layout engines & agents |
| `GET /models/<design>.json` · `.glb` · `.png` · `.diag.png` | the entry, the artifact, the turntable, the 4-panel diagnostic sheet |
| `GET /library` | what the Make door may offer: the shapes with the arity the library itself declares, its materials, the grower's blank recipe |
| `POST /publish` | a submission (recipe + words) → derived, then stored. A body of `content-type: model/gltf-binary` is an avatar item: checked, measured, stored as it came; `?title=&tags=&style=&codex=` may add words the manifest lacks |
| `POST /derive` | the same, **kept off the shelf** → served from `/derived/<design>.glb`, swept as it fills |
| `POST /models/<design>/verdict` | `{verdict, note}` → kept on the entry |
| `POST /models/<design>/concept` | `{codex, concept}` → the Codex entity and the image to judge against |

Every `POST` is gated by `authorization: Bearer <QUARRY_TOKEN>` when that
variable is set: each one either costs the store real work or writes to an
entry.

## What an entry carries

- **design** — the hash of the recipe. Same recipe → same design, whoever asks.
  An avatar item has no recipe but the file, so its design is the hash of the
  bytes — the same file is the same design from anyone.
  The hash is over the recipe's *canonical* form: numbers rounded past f32
  noise, and — for a grown thing — every field the grower would have filled
  in by default stripped out, inside nested recipes too. A rule Grove gains
  tomorrow does not rename a tree nobody re-tuned.
- **recipe** — package, export, args, material. Re-derivable at any size or resolution.
- **artifact** — the derived `.glb`: PBR-complete (base colour, normal, metallic,
  roughness, occlusion), with its sha256 and triangle count.
- **facts** — *measured, never claimed*: bounding size, `origin: base|center`,
  facing, part count, materials, collider, and sockets (where things attach,
  typed: `tip`, `bloom`, `fruit`, `cut`). A grown thing also carries its
  **life** at this moment — stage, phase of the year, maturity, branch count.
  A layout engine cannot use "a handsome weathered column"; it can use these.
- **verdicts** — what people said when they looked at it beside its concept,
  oldest first. A judgement about a design belongs with the design.
- **codex / concept** — the Codex entity it answers to, and the gallery image
  to judge it against. The url is carried on the entry because most of the
  Codex is sealed and a browser arrives anonymous.

## Publish

```bash
curl -X POST https://quarry.pixygon.io/publish -H 'content-type: application/json' -d '{
  "title": "Doric column, 5.2 m", "kind": "column", "style": "classical",
  "tags": ["column","classical","load-bearing"],
  "export": "column", "args": [5.2, 0.44], "material": "marble" }'
```

or, from the Thread toolchain: `thread model --lib column --args '[5.2,0.44]'
--material marble --publish`.

## Running it

`PORT` (3000) · `QUARRY_DATA` (./data) · `QUARRY_TOKEN` (optional gate on
every write). An empty shelf seeds itself from the built-in `weft-model`
library, so the store is never empty on arrival.

Vendored crates are synced from the engine repo with `scripts/sync-vendor.sh`.

**Shipping.** The Quarry is a pearl of the crate type: `pearl ship` is the
last step (cargo test → changelog → the released version into `Cargo.toml` →
release on the API → commit and push). Publishing to crates.io is a separate
human step.

**Deploying.** Shipping is not deploying: a push does not redeploy, so
trigger Coolify by uuid. The store lives on persistent storage at `/data`
(since 2026-10-02) and survives a redeploy. On a fresh store the carved
starters reseed themselves; `scripts/republish-groves.sh` (with
`QUARRY_TOKEN` in the environment) puts back the grown ones, the lantern orb
and the lit tree — the design id is the hash of the recipe, so they come
back under the ids they had.
