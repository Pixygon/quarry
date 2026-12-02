#!/usr/bin/env bash
# Vendor the six crates the Quarry needs to DERIVE and CHECK models from recipes:
# thread-id, infinite-manifest, weft, chisel (carve, bake, terrain, critic, preview),
# grove, and infinite-avatar. Uses Node.js (zero Python, per estate-no-python).
set -euo pipefail
SRC="${1:-$HOME/repos/thread-engine}"
DST="$(cd "$(dirname "$0")/.." && pwd)/vendor"
for c in thread-id infinite-manifest weft chisel grove infinite-avatar; do
  rm -rf "$DST/$c"
  mkdir -p "$DST/$c"
  cp -r "$SRC/crates/$c/src" "$DST/$c/src"
  cp "$SRC/crates/$c/Cargo.toml" "$DST/$c/Cargo.toml"
done

node - "$DST" <<'JS'
const fs = require('node:fs');
const path = require('node:path');

const dst = process.argv[2];
const versions = {
  serde: '{ version = "1", features = ["derive"] }',
  serde_json: '"1"',
  sha2: '"0.10"',
  glam: '{ version = "0.29", features = ["serde"] }',
  gltf: '"1.4"',
  image: '{ version = "0.25", default-features = false, features = ["png"] }',
};
const paths = {
  'thread-id': '{ package = "thread-structured-id", path = "../thread-id" }',
  'infinite-manifest': '{ package = "thread-manifest", path = "../infinite-manifest" }',
  weft: '{ package = "weft-lang", path = "../weft" }',
  chisel: '{ package = "thread-chisel", path = "../chisel" }',
  grove: '{ package = "thread-grove", path = "../grove" }',
  'infinite-avatar': '{ package = "thread-avatar", path = "../infinite-avatar" }',
};
const fixedFields = {
  version: '"0.1.0"',
  edition: '"2021"',
  authors: '["Pixygon"]',
  license: '"MIT OR Apache-2.0"',
  repository: '"https://github.com/Pixygon/quarry"',
  description: '"vendored for the Quarry"',
};

function stripTests(dir) {
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) {
      stripTests(full);
    } else if (ent.isFile() && ent.name.endsWith('.rs')) {
      const t = fs.readFileSync(full, 'utf8');
      const m = t.match(/\n#\[cfg\(test\)\]\s*mod\s+tests\b/);
      if (m && m.index > 0) {
        fs.writeFileSync(full, t.slice(0, m.index).trimEnd() + '\n');
      }
    }
  }
}

const crates = ['thread-id', 'infinite-manifest', 'weft', 'chisel', 'grove', 'infinite-avatar'];
for (const crate of crates) {
  const cargoPath = path.join(dst, crate, 'Cargo.toml');
  const lines = fs.readFileSync(cargoPath, 'utf8').split(/\r?\n/);
  const out = [];
  let inDev = false;
  for (const line of lines) {
    const s = line.trim();
    if (s.startsWith('[')) {
      inDev = s.startsWith('[dev-dependencies]');
    }
    if (inDev && !s.startsWith('[')) continue;
    if (line.includes('workspace = true') || line.includes('path = ')) {
      const name = s.split('=')[0].split('.')[0].trim();
      if (versions[name]) {
        out.push(`${name} = ${versions[name]}`);
        continue;
      }
      if (paths[name]) {
        out.push(`${name} = ${paths[name]}`);
        continue;
      }
      const field = Object.keys(fixedFields).find((f) => s.startsWith(f));
      if (field) {
        out.push(`${field} = ${fixedFields[field]}`);
      }
      continue;
    }
    out.push(line);
  }
  fs.writeFileSync(cargoPath, out.join('\n').trimEnd() + '\n');
}
console.log('vendored:', fs.readdirSync(dst).sort().join(', '));
JS
