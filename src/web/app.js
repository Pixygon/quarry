// The Quarry's viewing room — the enhancement layer.
//
// Everything a person needs to READ the store is already in the HTML the
// binary sent. This file adds the part a page of HTML cannot do: it puts the
// actual .glb on a turntable you can turn, swaps the LOD the engine would
// swap, plays the wind out of the vertex channel the grower wrote it into,
// pulls the concept up beside it, and opens the door to make a new one.
//
// Wind is the grower's convention and not an invention of this page: vertex
// colour alpha is RIGIDITY (1 = rigid, the root; lower = sways, the tips), so
// a model with no alpha channel — everything chisel carves — stands still,
// which is correct.

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const json = (id) => { try { return JSON.parse(document.getElementById(id).textContent); } catch { return null; } };

let MODELS = json('models') || [];
const BOOT = json('boot') || {};
const GATED = !!BOOT.gated;

const state = {
  sup: 'all',
  q: '',
  design: BOOT.current || (MODELS[0] && MODELS[0].design) || null,
  lod: 0,
  wind: false,
  judge: false,
  inspect: false,
  showSockets: false,
  preview: null,   // an unshelved derive sitting on the table
  bones: false,
};

const fmt = (n) => Number(n).toLocaleString('en-US');
const dims = (s) => s.map((v) => v.toFixed(2)).join(' × ');
const supplierOf = (m) => m.supplier || (m.recipe.package === 'grove' ? 'grove' : m.recipe.package === 'terra' ? 'terra' : m.recipe.package === 'avatar' ? 'avatar' : 'chisel');
const current = () => state.preview || MODELS.find((m) => m.design === state.design) || MODELS[0] || null;

// ── the key ────────────────────────────────────────────────────────────────
// Publishing costs the store real work, so it is gated. The key lives in this
// browser and is sent as a bearer token; it is never in the page the server
// renders, and "Forget" means forget.

const KEY = 'quarry.key';
const key = () => { try { return localStorage.getItem(KEY) || ''; } catch { return ''; } };
function setKey(v) {
  try { v ? localStorage.setItem(KEY, v) : localStorage.removeItem(KEY); } catch { /* private window */ }
  paintKey();
}
function paintKey() {
  const el = $('#key');
  if (!el) return;
  el.hidden = false;
  const has = !!key();
  el.classList.toggle('locked', !has);
  el.innerHTML = has ? 'key <b>held</b> <button id="key-x">Forget</button>' : '<button id="key-in">Unlock to publish</button>';
  const x = $('#key-x'), i = $('#key-in');
  if (x) x.onclick = () => setKey('');
  if (i) i.onclick = askKey;
}
function askKey() {
  const v = prompt('Publish key (QUARRY_TOKEN). Stored in this browser only.');
  if (v !== null) setKey(v.trim());
  return !!key();
}

async function send(path, body, method = 'POST') {
  const headers = { 'content-type': 'application/json' };
  if (key()) headers.authorization = 'Bearer ' + key();
  const r = await fetch(path, { method, headers, body: JSON.stringify(body) });
  const text = await r.text();
  if (!r.ok) {
    if (r.status === 401) throw new Error('the store refused the key — unlock again');
    throw new Error(text.slice(0, 300) || ('HTTP ' + r.status));
  }
  try { return JSON.parse(text); } catch { return {}; }
}

function toast(msg, bad) {
  const t = document.createElement('div');
  t.className = 'toast' + (bad ? ' err' : '');
  t.textContent = msg;
  document.body.appendChild(t);
  setTimeout(() => t.remove(), bad ? 6000 : 2600);
}

// ── shelf ──────────────────────────────────────────────────────────────────

function shelf() {
  const list = MODELS.filter((m) =>
    (state.sup === 'all' || supplierOf(m) === state.sup) &&
    (!state.q || (m.title + ' ' + m.kind + ' ' + (m.style || '') + ' ' + m.tags.join(' ')).toLowerCase().includes(state.q)));
  $('#cards').innerHTML = list.map((m) => `<a class="card" role="listitem" href="/m/${m.design}" data-d="${m.design}" aria-current="${m.design === state.design}"><span class="thumb"><img src="${m.preview}" alt="" loading="lazy" width="192" height="64"></span><span><span class="t"><i class="sup ${supplierOf(m)}"></i><span>${esc(m.title)}</span></span><span class="m">${esc(m.kind)} · ${fmt(m.artifact.tris)} tris · ${m.facts.sockets.length} sockets</span></span></a>`).join('')
    || '<p class="note">Nothing on the shelf matches that.</p>';
  for (const a of $$('#cards .card')) {
    a.onclick = (e) => { if (e.metaKey || e.ctrlKey || e.shiftKey) return; e.preventDefault(); select(a.dataset.d, true); };
  }
  counts();
}

function counts() {
  const by = (s) => MODELS.filter((m) => supplierOf(m) === s).length;
  const set = (id, n) => { const e = $(id); if (e) e.textContent = n; };
  set('#c-all', MODELS.length); set('#n-all', MODELS.length);
  for (const s of ['chisel', 'grove', 'terra', 'avatar']) { set('#c-' + s, by(s)); set('#n-' + s, by(s)); }
  const av = $('#sup [data-sup="avatar"]');
  if (av) av.disabled = by('avatar') === 0;
}

function select(design, push) {
  state.preview = null;
  state.design = design;
  state.lod = 0;
  shelf();
  show();
  if (push) history.pushState({ design }, '', '/m/' + design);
}

// ── ledger + table ─────────────────────────────────────────────────────────

function show() {
  const m = current();
  if (!m) return;
  const lods = m.artifact.lods || [];
  const unshelved = !!state.preview;

  $('#t-title').textContent = m.title;
  $('#t-kind').textContent = [m.kind, m.style, supplierOf(m)].filter(Boolean).join(' · ') + (unshelved ? ' · not published' : '');
  for (const b of $$('#lod button')) {
    const i = +b.dataset.lod;
    b.disabled = i > 0 && !lods[i - 1];
    b.setAttribute('aria-pressed', String(i === state.lod));
  }

  const f = m.facts;
  $('#facts').innerHTML = `<dt>Size</dt><dd>${dims(f.size)} m</dd><dt>Origin</dt><dd>${f.origin}</dd><dt>Front</dt><dd>${f.front}</dd><dt>Collider</dt><dd>${f.collider}</dd><dt>Parts</dt><dd>${f.parts} · ${esc(f.materials.join(', '))}</dd><dt>Triangles</dt><dd>${fmt(m.artifact.tris)}</dd><dt>LODs</dt><dd>${lods.length ? lods.length + ' coarser' : 'none'}</dd><dt>Bytes</dt><dd>${fmt(m.artifact.bytes)}</dd>`;

  const diag = f.diagnostics;
  const diagSec = $('#diag');
  if (diagSec) {
    diagSec.hidden = !diag;
    if (diag) {
      const cls = diag.quality_score >= 80 ? 'ok' : 'warn';
      const grd = diag.grounded ? 'yes (y ≈ 0)' : 'offset from y = 0';
      const stab = diag.stable ? `stable (+${diag.stability_margin.toFixed(2)} m)` : `overhang (${diag.stability_margin.toFixed(2)} m)`;
      const isl = diag.floating_islands === 0 ? '0 floating' : `${diag.floating_islands} floating`;
      $('#diag-dl').innerHTML = `<dt>Quality</dt><dd><span class="diag-badge ${cls}">${diag.quality_score} / 100</span></dd><dt>Grounded</dt><dd>${grd}</dd><dt>Stability</dt><dd>${esc(stab)}</dd><dt>Islands</dt><dd>${esc(isl)}</dd>`;
      $('#diag-notes').innerHTML = [
        ...(diag.warnings || []).map((w) => `<li class="warn">${esc(w)}</li>`),
        ...(diag.suggestions || []).map((s) => `<li class="tip">${esc(s)}</li>`),
      ].join('');
    }
  }

  const r = m.recipe;
  const paramCount = Object.keys(r.params || {}).length;
  $('#recipe').innerHTML = r.package === 'grove'
    ? `<dt>Package</dt><dd>grove</dd><dt>Grown from</dt><dd>${Object.keys(r.recipe || {}).length} rules · seed ${(r.recipe || {}).seed ?? 'default'}</dd>`
    : r.package === 'terra'
    ? `<dt>Package</dt><dd>terra</dd><dt>Diorama</dt><dd>${Math.round((r.recipe || {}).span_m ?? 1200)} m span · seed ${(r.recipe || {}).seed ?? 1337}</dd>`
    : r.package === 'chisel'
    ? `<dt>Package</dt><dd>chisel</dd><dt>Model</dt><dd>${((r.recipe || {}).nodes || []).length} carving steps · ${((r.recipe || {}).materials || []).length} materials${paramCount ? ' · ' + paramCount + ' params' : ''}</dd>`
    : `<dt>Package</dt><dd>${esc(r.package)}</dd><dt>Export</dt><dd>${esc(r.export)}(${(r.args || []).map(trim).join(', ')})</dd><dt>Material</dt><dd>${esc(r.material || 'its own')}</dd>`;
  $('#recipe-json').textContent = JSON.stringify(r.recipe || { export: r.export, args: r.args, material: r.material }, null, 1);

  const sk = f.sockets || [];
  const byKind = {};
  for (const x of sk) byKind[x.kind] = (byKind[x.kind] || 0) + 1;
  $('#sockets').innerHTML = sk.length
    ? `<dt>Count</dt><dd>${sk.length}</dd><dt>Kinds</dt><dd>${esc(Object.entries(byKind).map(([k, n]) => `${n} ${k}`).join(' · ') || '—')}</dd><dt>First</dt><dd>${esc(sk[0].name)} @ ${sk[0].at.map((v) => v.toFixed(2)).join(', ')}</dd>`
    : '<dt>Count</dt><dd>none — nothing attaches here</dd>';
  const skBtn = $('#show-sockets');
  if (skBtn) {
    skBtn.disabled = sk.length === 0;
    skBtn.setAttribute('aria-pressed', String(state.showSockets && sk.length > 0));
  }
  const insBtn = $('#inspect');
  if (insBtn) {
    insBtn.disabled = !f.diagnostic_sheet;
    insBtn.setAttribute('aria-pressed', String(state.inspect && !!f.diagnostic_sheet));
  }
  const hung = f.hung;
  $('#hung').hidden = !hung;
  if (hung) {
    const p0 = hung.placements[0];
    $('#hung-dl').innerHTML = `<dt>Design</dt><dd class="id"><a href="/m/${hung.design}">${hung.design}</a></dd><dt>At</dt><dd>${hung.count} ${esc(hung.kind)} sockets</dd><dt>First</dt><dd>${p0 ? esc(p0.socket) + ' @ ' + p0.translation.map((v) => v.toFixed(2)).join(', ') : '— nothing to hang on at this moment'}</dd>`;
  }
  const item = f.item;
  $('#item').hidden = !item;
  if (item) {
    $('#item-dl').innerHTML = `<dt>Kind</dt><dd>${esc(item.kind)} · ${esc(item.slot)}</dd><dt>partId</dt><dd>${item.id}</dd><dt>Attach</dt><dd>${esc(item.attach)}${(item.bones || []).length ? ' · ' + item.bones.length + ' joints' : ''}</dd><dt>Textures</dt><dd>${item.textures}</dd><dt>Convention</dt><dd>${item.failed === 0 ? 'adheres' : item.failed + ' of ' + item.checks.length + ' rules failed'}</dd>`;
    $('#checks').innerHTML = checksHtml(item.checks);
  }
  const life = f.life;
  $('#life').hidden = !life;
  if (life) $('#life-dl').innerHTML = `<dt>Stage</dt><dd>${esc(life.stage)}</dd><dt>Year</dt><dd>${esc(life.phase)}</dd><dt>Maturity</dt><dd>${(life.maturity * 100).toFixed(0)} %</dd><dt>Branches</dt><dd>${fmt(life.branches)}</dd>` +
    ((r.recipe || {}).withered ? '<dt>State</dt><dd>withered</dd>' : '');

  const last = (m.verdicts || [])[(m.verdicts || []).length - 1];
  for (const b of $$('#verdict button')) {
    b.setAttribute('aria-pressed', String(!!last && b.dataset.v === last.verdict));
    b.disabled = unshelved;
  }
  // Only when the design changes: switching LOD re-renders the ledger, and
  // a half-typed note must survive that.
  if (state.notedFor !== m.design) {
    $('#note').value = last ? last.note : '';
    state.notedFor = m.design;
  }
  $('#note').disabled = unshelved;
  $('#verdict-log').innerHTML = (m.verdicts || []).slice(-4).reverse().map((v) =>
    `<span class="${v.verdict}"><b>${word(v.verdict)}</b>${v.note ? ' — ' + esc(v.note) : ''} <span>${when(v.at)}</span></span>`).join('');

  const variantHtml = m.variant_of
    ? `<dt>Variant of</dt><dd class="id"><a href="/m/${esc(m.variant_of)}" data-vlink="${esc(m.variant_of)}">${esc(m.variant_of)}</a></dd>`
    : '';
  $('#prov').innerHTML = `<dt>Design</dt><dd class="id">${m.design}</dd>${variantHtml}<dt>Origin</dt><dd>${esc(m.origin)}</dd><dt>Codex</dt><dd>${esc(m.codex || '—')}</dd><dt>License</dt><dd>${esc(m.license)}</dd><dt>Author</dt><dd>${esc(m.author || '—')}</dd><dt>sha256</dt><dd class="id">${m.artifact.sha256.slice(0, 20)}…</dd>`;
  const vlink = $('#prov [data-vlink]');
  if (vlink) {
    vlink.onclick = (e) => {
      if (e.metaKey || e.ctrlKey || e.shiftKey) return;
      const target = vlink.dataset.vlink;
      if (MODELS.some((x) => x.design === target)) { e.preventDefault(); select(target, true); }
    };
  }

  $('#foot').innerHTML = `<span>design <b>${m.design}</b></span><span>artifact <b>${m.artifact.url}</b></span><span>${lods.map((u, i) => 'lod' + (i + 1) + ' <b>' + u.split('/').pop() + '</b>').join(' · ') || 'no coarser lods'}</span>` + (unshelved ? '<span><b>not on the shelf</b> — derived to look at</span>' : '');
  $('#a-glb').href = lodUrl(m, state.lod);
  $('#a-again').disabled = unshelved;

  const still = $('#turn');
  if (still) { still.src = m.preview; still.alt = m.title + ' — three-view turntable'; }
  load(m);
  sidePane(m);
}

const lodUrl = (m, lod) => (lod === 0 ? m.artifact.url : (m.artifact.lods || [])[lod - 1] || m.artifact.url);
const word = (v) => ({ yes: 'matches', close: 'close', no: 'not it' })[v] || v;
const checksHtml = (checks) => (checks || []).map((c) => `<li class="${c.ok ? 'ok' : 'bad'}"><b>${esc(c.rule)}</b> ${esc(c.note)}</li>`).join('');
const trim = (n) => (typeof n === 'number' ? +n.toFixed(4) : n);
function when(sec) {
  if (!sec) return '';
  const d = Math.floor((Date.now() / 1000 - sec) / 86400);
  return d <= 0 ? 'today' : d === 1 ? 'yesterday' : d + ' days ago';
}
function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

// ── the live viewer ────────────────────────────────────────────────────────

const pane = $('#vpane');
const uniforms = { uTime: { value: 0 }, uWind: { value: 0 }, uAmp: { value: 0.25 } };
let renderer, scene, camera, controls, model, loader, ground, loaded, skeleton, socketGroup;
let sockSphereGeo, sockCrossGeo, sockMat, sockLineMat;
let token = 0;   // one per load, so a slow glb never replaces a newer one

function viewer() {
  const canvas = document.createElement('canvas');
  pane.insertBefore(canvas, pane.firstChild);
  renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  // A bright studio blows a pale, smooth material to white — the lantern
  // tree is blue crystal and must still read as blue here, or the table is
  // no use for judging against a concept.
  renderer.toneMappingExposure = 0.85;

  scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  scene.environment = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
  scene.environmentIntensity = 0.55;

  camera = new THREE.PerspectiveCamera(38, 1, 0.01, 500);
  controls = new OrbitControls(camera, canvas);
  controls.enableDamping = true;
  controls.dampingFactor = 0.08;
  controls.minDistance = 0.2;
  controls.maxDistance = 200;

  const key = new THREE.DirectionalLight(0xfff4e2, 1.5);
  key.position.set(3, 5, 4);
  scene.add(key);
  const rim = new THREE.DirectionalLight(0x9fd8ff, 0.55);
  rim.position.set(-4, 2, -3);
  scene.add(rim);
  scene.add(new THREE.HemisphereLight(0x6e7892, 0x14161b, 0.45));

  // A ring on the ground plane: the only honest way to see at a glance
  // whether `origin: base` is true of the mesh and how big the thing is.
  ground = new THREE.PolarGridHelper(1, 8, 4, 64, 0x353945, 0x23262f);
  ground.material.transparent = true;
  ground.material.opacity = 0.5;
  scene.add(ground);

  socketGroup = new THREE.Group();
  socketGroup.visible = state.showSockets;
  scene.add(socketGroup);

  loader = new GLTFLoader();
  new ResizeObserver(resize).observe(pane);
  resize();
  renderer.setAnimationLoop((t) => {
    uniforms.uTime.value = t / 1000;
    uniforms.uWind.value += ((state.wind ? 1 : 0) - uniforms.uWind.value) * 0.05;
    controls.update();
    renderer.render(scene, camera);
  });
}

function resize() {
  if (!renderer) return;
  const w = pane.clientWidth || 1, h = pane.clientHeight || 1;
  renderer.setSize(w, h, false);
  camera.aspect = w / h;
  camera.updateProjectionMatrix();
}

function say(msg, bad) {
  let el = pane.querySelector('.load');
  if (!el) { el = document.createElement('span'); el.className = 'load'; pane.appendChild(el); }
  el.className = 'load' + (bad ? ' err' : '');
  el.textContent = msg || '';
  el.hidden = !msg;
}

function syncSockets(m) {
  if (!socketGroup) return;
  while (socketGroup.children.length) socketGroup.remove(socketGroup.children[0]);
  const sk = (m && m.facts && m.facts.sockets) || [];
  socketGroup.visible = state.showSockets && sk.length > 0;
  if (!sk.length) return;
  if (!sockSphereGeo) {
    sockSphereGeo = new THREE.SphereGeometry(1, 12, 10);
    sockCrossGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(-2.4, 0, 0), new THREE.Vector3(2.4, 0, 0),
      new THREE.Vector3(0, -2.4, 0), new THREE.Vector3(0, 2.4, 0),
      new THREE.Vector3(0, 0, -2.4), new THREE.Vector3(0, 0, 2.4),
    ]);
    sockMat = new THREE.MeshBasicMaterial({ color: 0x00ffff, depthTest: false, transparent: true, opacity: 0.9 });
    sockLineMat = new THREE.LineBasicMaterial({ color: 0x00ffff, depthTest: false, transparent: true, opacity: 0.75 });
  }
  const sz = (m.facts && m.facts.size) || [1, 1, 1];
  const r = Math.max(0.015, Math.max(sz[0], sz[1], sz[2]) * 0.016);
  for (const s of sk.slice(0, 96)) {
    const marker = new THREE.Group();
    marker.position.set(s.at[0], s.at[1], s.at[2]);
    marker.scale.setScalar(r);
    const dot = new THREE.Mesh(sockSphereGeo, sockMat);
    dot.renderOrder = 9;
    const cross = new THREE.LineSegments(sockCrossGeo, sockLineMat);
    cross.renderOrder = 9;
    marker.add(dot);
    marker.add(cross);
    socketGroup.add(marker);
  }
}

function load(m) {
  if (!renderer) { try { viewer(); } catch (e) { say('no WebGL here — the turntable stands in', true); return; } }
  const url = lodUrl(m, state.lod);
  // Writing a verdict re-renders the ledger; it must not re-download a 3 MB
  // tree to tell you what you just said about it.
  if (url === loaded && model) { syncSockets(m); return; }
  loaded = url;
  const mine = ++token;
  $('#cap').textContent = `${m.title.toLowerCase()} · lod${state.lod}`;
  pane.classList.remove('live');
  say('loading ' + url.split('/').pop());
  loader.load(url, (gltf) => {
    if (mine !== token) return;
    if (model) { scene.remove(model); dispose(model); }
    if (skeleton) { scene.remove(skeleton); skeleton = null; }
    model = gltf.scene;
    // A skinned item shows its rig on request: the joints a rebind by name
    // has to find are the thing to look at.
    let rigged = null;
    model.traverse((o) => { if (o.isSkinnedMesh && !rigged) rigged = o; });
    if (rigged) {
      skeleton = new THREE.SkeletonHelper(model);
      skeleton.visible = state.bones;
      scene.add(skeleton);
    }
    $('#bones').hidden = !rigged;
    let swayable = 0;
    model.traverse((o) => {
      if (!o.isMesh) return;
      swayable += rigidity(o.geometry) ? 1 : 0;
      for (const mat of [].concat(o.material)) patch(mat);
    });
    scene.add(model);
    frame(model, m);
    syncSockets(m);
    pane.classList.add('live');
    say('');
    hangOn(m, mine);
    $('#cap').textContent = `${m.title.toLowerCase()} · lod${state.lod}` + (swayable ? '' : ' · no wind channel');
    $('#wind').disabled = swayable === 0;
    $('#wind').title = swayable ? 'Play 4-channel hierarchical Grove wind (trunk · limb · leaf flutter)' : 'This model carries no wind channel — carved stone does not sway';
  }, undefined, (err) => {
    if (mine !== token) return;
    loaded = null;
    say('could not open ' + url + ' — ' + (err && err.message ? err.message : 'the artifact did not load'), true);
  });
}

// The hung design, instanced at every placement the store measured — the
// same TRS an importer reads, so what you judge here is what Unity gets.
// The artifact stays the bare plant; the lanterns are data.
function hangOn(m, mine) {
  const h = m.facts.hung;
  if (!h || !h.placements.length) return;
  say(`hanging ${h.count} × ${h.design.slice(0, 8)}…`);
  loader.load(`/models/${h.design}.glb`, (gltf) => {
    if (mine !== token || !model) return;
    gltf.scene.traverse((o) => { if (o.isMesh) { rigidity(o.geometry); for (const mat of [].concat(o.material)) patch(mat); } });
    for (const p of h.placements) {
      const inst = gltf.scene.clone(true);
      inst.position.set(...p.translation);
      inst.quaternion.set(...p.rotation);
      inst.scale.set(...p.scale);
      inst.name = 'hung:' + p.socket;
      model.add(inst);
    }
    say('');
  }, undefined, () => say(`could not open the hung design ${h.design}`, true));
}

// Copy the grower's 4-channel hierarchical wind (`TEXCOORD_2` -> `uv2` =
// `(trunk_sway, branch_sway)`, `TEXCOORD_3` -> `uv3` = `(leaf_flutter, phase)`)
// and vertex-colour alpha rigidity into explicit attributes on EVERY geometry.
// Carved stone defaults to rigid `(0, 0)` so nothing flaps in the breeze.
function rigidity(geo) {
  const have = geo.getAttribute('aRigidity');
  if (have) return !!geo.userData.windy;
  const c = geo.getAttribute('color');
  const uv2 = geo.getAttribute('uv2');
  const uv3 = geo.getAttribute('uv3');
  const n = geo.getAttribute('position').count;
  const a = new Float32Array(n).fill(1);
  const windA = new Float32Array(n * 2);
  const windB = new Float32Array(n * 2);
  let moves = false;
  if (c && c.itemSize === 4 && c.count === n) {
    for (let i = 0; i < n; i++) { a[i] = c.getW(i); if (a[i] < 0.999) moves = true; }
  }
  const has4Ch = uv2 && uv2.count === n && uv2.itemSize >= 2;
  for (let i = 0; i < n; i++) {
    const i2 = i * 2;
    if (has4Ch) {
      const tw = uv2.getX(i), bw = uv2.getY(i);
      windA[i2] = tw;
      windA[i2 + 1] = bw;
      if (tw > 0.001 || bw > 0.001) moves = true;
    } else {
      windA[i2] = Math.max(0, 1.0 - a[i]);
      windA[i2 + 1] = 0.0;
    }
    if (uv3 && uv3.count === n && uv3.itemSize >= 2) {
      const fl = uv3.getX(i), ph = uv3.getY(i);
      windB[i2] = fl;
      windB[i2 + 1] = ph;
      if (fl > 0.001) moves = true;
    }
  }
  geo.setAttribute('aRigidity', new THREE.BufferAttribute(a, 1));
  geo.setAttribute('aWindA', new THREE.BufferAttribute(windA, 2));
  geo.setAttribute('aWindB', new THREE.BufferAttribute(windB, 2));
  geo.userData.windy = moves;
  return moves;
}

function patch(mat) {
  if (!mat || mat.userData.windy) return;
  mat.userData.windy = true;
  mat.onBeforeCompile = (shader) => {
    shader.uniforms.uTime = uniforms.uTime;
    shader.uniforms.uWind = uniforms.uWind;
    shader.uniforms.uAmp = uniforms.uAmp;
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', `#include <common>
        attribute float aRigidity;
        attribute vec2 aWindA;
        attribute vec2 aWindB;
        uniform float uTime; uniform float uWind; uniform float uAmp;`)
      .replace('#include <begin_vertex>', `#include <begin_vertex>
        float trunkW = aWindA.x * uWind * uAmp;
        float branchW = aWindA.y * uWind * uAmp;
        float flutterW = aWindB.x * uWind * uAmp;
        float phase = aWindB.y * 6.2831853 + position.x * 0.55 + position.z * 0.45;
        float gust = 0.72 + 0.28 * sin(uTime * 0.43 + position.x * 0.15);
        float tx = sin(uTime * 0.95 + position.y * 0.18) * trunkW * gust;
        float tz = cos(uTime * 0.71 + 1.1 + position.y * 0.14) * trunkW * 0.65 * gust;
        float bx = sin(uTime * 2.15 + phase) * branchW * 0.75;
        float bz = sin(uTime * 1.78 + phase * 1.27 + 1.9) * branchW * 0.60;
        float fx = sin(uTime * 6.4 + phase * 2.3 + position.y * 3.1) * flutterW * 0.22;
        float fy = cos(uTime * 7.3 + phase * 3.1 + position.x * 4.0) * flutterW * 0.18;
        float fz = sin(uTime * 5.8 + phase * 1.9 + position.z * 3.7) * flutterW * 0.22;
        transformed.x += tx + bx + fx;
        transformed.z += tz + bz + fz;
        transformed.y += fy - abs(tx + bx) * 0.16;`);
  };
  mat.needsUpdate = true;
}

function frame(obj, m) {
  const box = new THREE.Box3().setFromObject(obj);
  const size = box.getSize(new THREE.Vector3());
  const mid = box.getCenter(new THREE.Vector3());
  const r = Math.max(size.x, size.y, size.z) || 1;
  // A 15 m tree must travel further than a 0.5 m bowl for the same wind.
  uniforms.uAmp.value = Math.max(0.04, size.y * 0.045);
  ground.scale.setScalar(Math.max(r * 0.8, 0.3));
  ground.position.y = Math.min(box.min.y, 0);
  camera.position.set(r * 1.15, mid.y + r * 0.42, r * 1.7);
  controls.target.set(0, mid.y, 0);
  controls.minDistance = r * 0.25;
  controls.maxDistance = r * 12;
  camera.near = r / 400;
  camera.far = r * 60;
  camera.updateProjectionMatrix();
  controls.update();
  void m;
}

function dispose(root) {
  root.traverse((o) => {
    if (!o.isMesh) return;
    o.geometry.dispose();
    for (const mat of [].concat(o.material)) {
      for (const k of Object.keys(mat)) { const v = mat[k]; if (v && v.isTexture) v.dispose(); }
      mat.dispose();
    }
  });
}

// ── side pane: 4-panel orthographic diagnostic OR Codex concept ────────────

const CODEX = 'https://api.pixygon.io/v1/codex/entities/';
const seen = new Map();

async function sidePane(m) {
  const cp = $('#cpane');
  const showDiag = state.inspect && !!(m && m.facts && m.facts.diagnostic_sheet);
  const split = showDiag || state.judge;
  $('#stage').classList.toggle('split', split);
  cp.hidden = !split;
  if (!split || !m) return;

  if (showDiag) {
    cp.innerHTML = `<img class="diag-img" src="${esc(m.facts.diagnostic_sheet)}" alt="4-panel diagnostic sheet for ${esc(m.title)}"><span class="cap">diagnostic · 3/4 pbr + front + right/CoM + top/support</span>`;
    return;
  }

  let url = m.concept || '';
  if (m.codex && !seen.has(m.codex)) {
    seen.set(m.codex, null);
    try {
      const r = await fetch(CODEX + encodeURIComponent(m.codex));
      if (r.ok) {
        const e = await r.json();
        const g = (e.gallery || [])[0];
        seen.set(m.codex, (g && g.url) || e.imageUrl || null);
      }
    } catch { /* sealed, offline, or CORS — the stored url still works */ }
  }
  url = seen.get(m.codex) || url;
  cp.innerHTML = url
    ? `<img src="${esc(url)}" alt="Concept for ${esc(m.title)}"><span class="cap">concept · ${esc(m.codex || 'attached')}</span>`
    : `<div class="empty">No concept for this design yet. Attach the Codex entity and its image and it appears here, every time you open it.</div>`;
  const shelved = MODELS.some((x) => x.design === m.design);
  if (shelved) {
    const at = document.createElement('div');
    at.className = 'attach';
    at.innerHTML = `<input id="cx-slug" placeholder="codex slug" value="${esc(m.codex || '')}"><input id="cx-url" placeholder="concept image url" value="${esc(m.concept || '')}"><button id="cx-save">Attach</button>`;
    cp.appendChild(at);
    $('#cx-save').onclick = async () => {
      if (GATED && !key() && !askKey()) return;
      try {
        const e = await send(`/models/${m.design}/concept`, { codex: $('#cx-slug').value.trim(), concept: $('#cx-url').value.trim() });
        replace(e);
        seen.delete(e.codex);
        show();
        toast('concept attached');
      } catch (err) { toast(err.message, true); }
    };
  }
}

function replace(e) {
  const i = MODELS.findIndex((m) => m.design === e.design);
  if (i >= 0) MODELS[i] = e; else MODELS.push(e);
  MODELS.sort((a, b) => a.title.localeCompare(b.title));
}

// ── controls ───────────────────────────────────────────────────────────────

for (const b of $$('#sup .chip')) b.onclick = () => {
  state.sup = b.dataset.sup;
  for (const x of $$('#sup .chip')) x.setAttribute('aria-pressed', String(x === b));
  shelf();
};
$('#q').oninput = (e) => { state.q = e.target.value.toLowerCase(); shelf(); };
for (const b of $$('#lod button')) b.onclick = () => { state.lod = +b.dataset.lod; show(); };
$('#inspect').onclick = () => {
  state.inspect = $('#inspect').getAttribute('aria-pressed') !== 'true';
  if (state.inspect) { state.judge = false; $('#judge').setAttribute('aria-pressed', 'false'); }
  $('#inspect').setAttribute('aria-pressed', String(state.inspect));
  sidePane(current());
  setTimeout(resize, 60);
};
$('#judge').onclick = () => {
  state.judge = $('#judge').getAttribute('aria-pressed') !== 'true';
  if (state.judge) { state.inspect = false; $('#inspect').setAttribute('aria-pressed', 'false'); }
  $('#judge').setAttribute('aria-pressed', String(state.judge));
  sidePane(current());
  setTimeout(resize, 60);
};
$('#show-sockets').onclick = () => {
  state.showSockets = $('#show-sockets').getAttribute('aria-pressed') !== 'true';
  $('#show-sockets').setAttribute('aria-pressed', String(state.showSockets));
  syncSockets(current());
};
$('#bones').onclick = () => {
  state.bones = $('#bones').getAttribute('aria-pressed') !== 'true';
  $('#bones').setAttribute('aria-pressed', String(state.bones));
  if (skeleton) skeleton.visible = state.bones;
};
$('#wind').onclick = () => {
  state.wind = $('#wind').getAttribute('aria-pressed') !== 'true';
  $('#wind').setAttribute('aria-pressed', String(state.wind));
};
addEventListener('popstate', () => {
  const d = location.pathname.startsWith('/m/') ? location.pathname.slice(3) : (MODELS[0] || {}).design;
  if (d) select(d, false);
});

for (const b of $$('#verdict button')) b.onclick = async () => {
  const m = current();
  if (!m || state.preview) return;
  if (GATED && !key() && !askKey()) return;
  try {
    const e = await send(`/models/${m.design}/verdict`, { verdict: b.dataset.v, note: $('#note').value.trim() });
    replace(e);
    show();
    toast('verdict kept with the design');
  } catch (err) { toast(err.message, true); }
};

$('#a-id').onclick = () => { navigator.clipboard.writeText(current().design); toast('design id copied'); };
$('#a-unity').onclick = () => {
  navigator.clipboard.writeText(location.origin + current().artifact.url);
  toast('glb url copied — Unity: Pixygon → Quarry → Import');
};
$('#a-again').onclick = async () => {
  const m = current();
  if (GATED && !key() && !askKey()) return;
  try {
    const e = await send('/publish', submissionOf(m));
    replace(e);
    // Same recipe, same design id, same url — and possibly a different mesh,
    // because the grower moved. Drop the cached artifact or the table shows
    // yesterday's tree.
    loaded = null;
    show();
    toast('re-derived from the recipe — ' + fmt(e.artifact.tris) + ' tris');
  } catch (err) { toast(err.message, true); }
};

function submissionOf(m) {
  const pv = m.recipe.param_values && Object.keys(m.recipe.param_values).length ? m.recipe.param_values : undefined;
  const vf = m.variant_of || undefined;
  if (m.recipe.package === 'chisel') {
    return {
      package: 'chisel', recipe: m.recipe.recipe, title: m.title, description: m.description, tags: m.tags, kind: m.kind, style: m.style,
      license: m.license, author: m.author, origin: m.origin, codex: m.codex, concept: m.concept, rest: !!m.recipe.rest,
      param_values: pv, variant_of: vf,
    };
  }
  if (m.recipe.package === 'terra') {
    return {
      package: 'terra', recipe: m.recipe.recipe, title: m.title, description: m.description, tags: m.tags, kind: m.kind, style: m.style,
      license: m.license, author: m.author, origin: m.origin, codex: m.codex, concept: m.concept,
      param_values: pv, variant_of: vf,
    };
  }
  if (m.recipe.package === 'avatar') {
    return { package: 'avatar', source: m.design, title: m.title, tags: m.tags, style: m.style, codex: m.codex, concept: m.concept, variant_of: vf };
  }
  return {
    title: m.title, description: m.description, tags: m.tags, kind: m.kind, style: m.style,
    package: m.recipe.package, export: m.recipe.export, args: m.recipe.args,
    recipe: m.recipe.recipe, material: m.recipe.material,
    license: m.license, author: m.author, origin: m.origin, codex: m.codex, concept: m.concept,
    rest: !!m.recipe.rest,
    hang: m.recipe.hang || undefined,
    param_values: pv, variant_of: vf,
  };
}

// ── the Make door & Fork-and-tweak studio ──────────────────────────────────

let LIB = null, shape = null, door = 'chisel', forkedFrom = '';
let chiselMode = 'shape';
let chiselParamValues = {};

function setFork(designId) {
  forkedFrom = designId || '';
  const bar = $('#fork-bar');
  if (!bar) return;
  bar.hidden = !forkedFrom;
  if (forkedFrom) $('#fork-id').textContent = forkedFrom;
}
if ($('#fork-clear')) $('#fork-clear').onclick = () => setFork('');

async function ensureLibrary() {
  if (LIB) return true;
  try {
    LIB = await (await fetch('/library')).json();
  } catch {
    msg('the library did not answer', true);
    return false;
  }
  chiselDoor();
  groveDoor();
  terraDoor();
  return true;
}

function switchDoor(nextDoor) {
  door = nextDoor;
  for (const x of $$('#doors button')) x.setAttribute('aria-pressed', String(x.dataset.door === door));
  for (const d of ['chisel', 'grove', 'terra', 'avatar']) {
    const el = $('#door-' + d);
    if (el) el.hidden = d !== door;
  }
  msg('');
}

function switchChiselMode(mode) {
  chiselMode = mode;
  for (const x of $$('#chisel-mode button')) x.setAttribute('aria-pressed', String(x.dataset.mode === chiselMode));
  $('#chisel-shape').hidden = chiselMode !== 'shape';
  $('#chisel-model').hidden = chiselMode !== 'model';
  $('#c-material').closest('.field').hidden = chiselMode === 'model';
}

$('#make-open').onclick = async () => {
  setFork('');
  $('#maker').showModal();
  await ensureLibrary();
};
$('#make-close').onclick = () => $('#maker').close();
for (const b of $$('#doors button')) b.onclick = () => switchDoor(b.dataset.door);

$('#a-fork').onclick = async () => {
  const m = current();
  if (!m) return;
  $('#maker').showModal();
  if (!(await ensureLibrary())) return;
  setFork(m.design);
  const pkg = m.recipe.package;
  if (pkg === 'terra') {
    switchDoor('terra');
    terraRecipe = structuredClone(m.recipe.recipe || LIB.terra.blank);
    $('#tr-title').value = m.title;
    $('#tr-style').value = m.style || '';
    $('#tr-tags').value = (m.tags || []).join(', ');
    $('#tr-codex').value = m.codex || '';
    terraForm();
  } else if (pkg === 'grove') {
    switchDoor('grove');
    recipe = structuredClone(m.recipe.recipe || LIB.grove.blank);
    $('#g-title').value = m.title;
    $('#g-style').value = m.style || '';
    $('#g-tags').value = (m.tags || []).join(', ');
    $('#g-codex').value = m.codex || '';
    const h = m.recipe.hang;
    $('#h-design').value = h ? h.design : '';
    if (h) {
      $('#h-kind').value = h.kind || 'tip';
      $('#h-count').value = h.count ?? 0;
      $('#h-scale').value = h.scale ?? 1;
      $('#h-drop').value = h.drop ?? 0.15;
      $('#h-spin').checked = h.spin !== false;
    }
    groveForm();
  } else if (pkg === 'chisel') {
    switchDoor('chisel');
    switchChiselMode('model');
    chiselParamValues = structuredClone(m.recipe.param_values || {});
    $('#c-json').value = JSON.stringify(m.recipe.recipe || {}, null, 1);
    $('#c-title').value = m.title;
    $('#c-kind').value = m.kind || 'prop';
    $('#c-style').value = m.style || '';
    $('#c-tags').value = (m.tags || []).join(', ');
    $('#c-codex').value = m.codex || '';
    $('#c-rest').checked = !!m.recipe.rest;
    syncChiselModelHelpers(true);
  } else if (pkg === 'avatar') {
    switchDoor('avatar');
    $('#a-title').value = m.title || '';
    $('#a-style').value = m.style || '';
    $('#a-tags').value = (m.tags || []).join(', ');
    $('#a-codex').value = m.codex || '';
  } else {
    switchDoor('chisel');
    switchChiselMode('shape');
    const found = LIB.models.find((s) => s.export === m.recipe.export);
    if (found) {
      pickShape(found.export);
      (m.recipe.args || []).forEach((val, idx) => {
        const inp = $('#ca-' + idx);
        if (inp) inp.value = val;
      });
    }
    $('#c-title').value = m.title;
    $('#c-kind').value = m.kind || '';
    $('#c-style').value = m.style || '';
    $('#c-material').value = m.recipe.material || '';
    $('#c-tags').value = (m.tags || []).join(', ');
    $('#c-codex').value = m.codex || '';
    $('#c-rest').checked = !!m.recipe.rest;
  }
  msg('loaded ' + m.design + ' to fork & tweak');
};

function msg(t, bad) {
  const el = $('#m-msg');
  el.textContent = t || '';
  el.className = 'msg' + (bad ? ' err' : t ? ' ok' : '');
}

// Extract `"params"` schema + implicit `$ident` tokens from a Chisel JSON recipe.
function extractRecipeParams(obj) {
  const out = {};
  if (!obj || typeof obj !== 'object') return out;
  const decl = obj.params && typeof obj.params === 'object' ? obj.params : {};
  for (const [k, v] of Object.entries(decl)) {
    if (typeof v === 'number' && Number.isFinite(v)) {
      const span = Math.max(Math.abs(v), 0.5);
      out[k] = { default: v, min: Math.max(0, +(v - span).toFixed(2)), max: +(v + span * 2).toFixed(2), step: 0.05, unit: '', label: k };
    } else if (v && typeof v === 'object') {
      const def = typeof v.default === 'number' ? v.default : 1;
      const span = Math.max(Math.abs(def), 0.5);
      out[k] = {
        default: def,
        min: typeof v.min === 'number' ? v.min : Math.max(0, +(def - span).toFixed(2)),
        max: typeof v.max === 'number' ? v.max : +(def + span * 2).toFixed(2),
        step: typeof v.step === 'number' ? v.step : 0.05,
        unit: v.unit || '',
        label: v.label || k,
      };
    }
  }
  const walk = (val, root) => {
    if (typeof val === 'string' && val.includes('$')) {
      for (const hit of val.matchAll(/\$([a-zA-Z_][a-zA-Z0-9_]*)/g)) {
        const name = hit[1];
        if (!out[name]) out[name] = { default: 1.0, min: 0.05, max: 5.0, step: 0.05, unit: '', label: name };
      }
    } else if (Array.isArray(val)) {
      for (const item of val) walk(item, false);
    } else if (val && typeof val === 'object') {
      for (const [k, sub] of Object.entries(val)) {
        if (root && k === 'params') continue;
        walk(sub, false);
      }
    }
  };
  walk(obj, true);
  return out;
}

function syncChiselModelHelpers(preserveParamValues) {
  let model;
  try { model = JSON.parse($('#c-json').value); } catch { return; }
  const specs = extractRecipeParams(model);
  const keys = Object.keys(specs);
  const box = $('#c-params');
  if (!preserveParamValues) {
    const next = {};
    for (const k of keys) {
      if (k in chiselParamValues) next[k] = chiselParamValues[k];
    }
    chiselParamValues = next;
  }
  box.hidden = keys.length === 0;
  if (keys.length > 0) {
    box.innerHTML = '<h5>Parametric controls</h5>' + keys.map((k) => {
      const s = specs[k];
      const val = k in chiselParamValues ? chiselParamValues[k] : s.default;
      const unit = s.unit ? ` <span>(${esc(s.unit)})</span>` : '';
      return `<div class="param-row"><label for="cp-r-${esc(k)}">${esc(s.label)}${unit}</label><input id="cp-r-${esc(k)}" data-pk="${esc(k)}" type="range" min="${s.min}" max="${s.max}" step="${s.step}" value="${val}"><input id="cp-n-${esc(k)}" data-pk="${esc(k)}" type="number" min="${s.min}" max="${s.max}" step="${s.step}" value="${val}"></div>`;
    }).join('');
    for (const inp of $$('#c-params input')) {
      inp.oninput = () => {
        const k = inp.dataset.pk;
        const v = parseFloat(inp.value);
        if (!Number.isFinite(v)) return;
        chiselParamValues[k] = v;
        const other = inp.type === 'range' ? $(`#cp-n-${CSS.escape(k)}`) : $(`#cp-r-${CSS.escape(k)}`);
        if (other) other.value = v;
      };
    }
  }

  // Sync Part 0 material & weathering controls from `model.materials[0]`.
  const m0 = (Array.isArray(model.materials) && model.materials[0]) || {};
  $('#c-preset').value = m0.preset || '';
  $('#c-surface').value = m0.surface || '';
  $('#c-weathering').value = m0.weathering ?? '';
  $('#c-moss').value = m0.moss ?? '';
  $('#c-grime').value = m0.grime ?? '';
}

function writePart0Material(patchFn) {
  let model;
  try { model = JSON.parse($('#c-json').value); } catch { return; }
  if (!Array.isArray(model.materials) || !model.materials.length) {
    model.materials = [{ name: 'part' }];
  }
  patchFn(model.materials[0]);
  $('#c-json').value = JSON.stringify(model, null, 1);
}

function chiselDoor() {
  for (const b of $$('#chisel-mode button')) b.onclick = () => {
    switchChiselMode(b.dataset.mode);
    // The words follow the mode: a blank model is a prop until it is named,
    // not whatever the last library shape was.
    if (chiselMode === 'model' && !$('#c-from').value) { $('#c-title').value = ''; $('#c-kind').value = 'prop'; $('#c-tags').value = ''; $('#c-rest').checked = false; }
    else if (chiselMode === 'shape' && shape) pickShape(shape.export);
    msg('');
  };
  const c = LIB.chisel || {};
  $('#c-hint').textContent = `prims: ${(c.prims || []).join(' · ')} — modes: ${(c.modes || []).join(' · ')} — modifiers: ${c.modifiers || ''} — fields: ${c.fields || ''}`;
  $('#c-preset').innerHTML = '<option value="">custom / none</option>' + (c.presets || []).map((p) => `<option value="${p}">${p}</option>`).join('');
  $('#c-surface').innerHTML = '<option value="">preset default</option>' + (c.surfaces || []).map((s) => `<option value="${s}">${s}</option>`).join('');

  $('#c-preset').onchange = () => writePart0Material((m0) => {
    if ($('#c-preset').value) m0.preset = $('#c-preset').value; else delete m0.preset;
  });
  $('#c-surface').onchange = () => writePart0Material((m0) => {
    if ($('#c-surface').value) m0.surface = $('#c-surface').value; else delete m0.surface;
  });
  for (const [id, keyName] of [['#c-weathering', 'weathering'], ['#c-moss', 'moss'], ['#c-grime', 'grime']]) {
    $(id).oninput = () => writePart0Material((m0) => {
      const v = parseFloat($(id).value);
      if (Number.isFinite(v)) m0[keyName] = Math.min(1, Math.max(0, v)); else delete m0[keyName];
    });
  }

  modelList();
  $('#c-from').onchange = () => {
    const sel = $('#c-from').value;
    chiselParamValues = {};
    if (sel === '__parametric__') {
      const ex = c.parametric_example || c.blank || {};
      $('#c-json').value = JSON.stringify(ex, null, 1);
      $('#c-title').value = 'Carved shrine pedestal';
      $('#c-kind').value = 'pedestal';
      $('#c-style').value = 'classical';
      $('#c-tags').value = 'pedestal, shrine, parametric';
      $('#c-rest').checked = false;
      syncChiselModelHelpers(false);
      msg('');
      return;
    }
    const m = MODELS.find((x) => x.design === sel);
    const modelObj = m ? (m.recipe.recipe || {}) : (c.blank || {});
    if (m && m.recipe.param_values) chiselParamValues = structuredClone(m.recipe.param_values);
    $('#c-json').value = JSON.stringify(modelObj, null, 1);
    if (m) {
      $('#c-title').value = m.title; $('#c-kind').value = m.kind; $('#c-style').value = m.style || '';
      $('#c-tags').value = m.tags.join(', '); $('#c-codex').value = m.codex || ''; $('#c-rest').checked = !!m.recipe.rest;
    }
    syncChiselModelHelpers(true);
    msg('');
  };
  $('#c-json').value = JSON.stringify(c.blank || {}, null, 1);
  $('#c-json').oninput = () => {
    try { JSON.parse($('#c-json').value); msg(''); syncChiselModelHelpers(false); }
    catch { msg('the model is not valid JSON yet', true); }
  };
  syncChiselModelHelpers(false);
  $('#shapes').innerHTML = LIB.models.map((s) => `<button data-e="${s.export}">${s.label}</button>`).join('');
  $('#c-material').innerHTML = '<option value="">its own</option>' + LIB.materials.map((m) => `<option>${m}</option>`).join('');
  for (const b of $$('#shapes button')) b.onclick = () => pickShape(b.dataset.e);
  pickShape(LIB.models[0].export);
}

function pickShape(name) {
  shape = LIB.models.find((s) => s.export === name);
  for (const b of $$('#shapes button')) b.setAttribute('aria-pressed', String(b.dataset.e === name));
  $('#chisel-args').innerHTML = shape.args.map((a, i) =>
    `<div class="field"><label for="ca-${i}">${esc(a.name)}</label><input id="ca-${i}" type="number" step="${a.type === 'int' ? 1 : 0.01}" value="${a.default}"></div>`).join('');
  $('#c-title').value = shape.label;
  $('#c-kind').value = shape.kind;
  $('#c-material').value = shape.material;
  $('#c-tags').value = shape.kind;
  // The library centres its primitives; a placed thing stands on something.
  $('#c-rest').checked = !!shape.centred;
}

function modelList() {
  const raw = MODELS.filter((m) => m.recipe.package === 'chisel');
  $('#c-from').innerHTML = '<option value="">a blank model</option><option value="__parametric__">load parametric example (pedestal)</option>' +
    raw.map((m) => `<option value="${m.design}">${esc(m.title)}</option>`).join('');
}

function chiselSubmission() {
  if (chiselMode === 'model') {
    let modelObj;
    try { modelObj = JSON.parse($('#c-json').value); } catch { throw new Error('the model is not valid JSON'); }
    const hasPv = Object.keys(chiselParamValues).length > 0;
    return {
      title: $('#c-title').value.trim() || modelObj.name || 'A model',
      kind: $('#c-kind').value.trim() || 'prop',
      style: $('#c-style').value.trim(),
      tags: $('#c-tags').value.split(',').map((t) => t.trim()).filter(Boolean),
      package: 'chisel', export: '', args: [], recipe: modelObj, material: '',
      codex: $('#c-codex').value.trim(),
      origin: 'authored',
      rest: $('#c-rest').checked,
      param_values: hasPv ? chiselParamValues : undefined,
      variant_of: forkedFrom || undefined,
    };
  }
  const args = shape.args.map((a, i) => {
    const v = parseFloat($('#ca-' + i).value);
    return Number.isFinite(v) ? v : a.default;
  });
  return {
    title: $('#c-title').value.trim() || shape.label,
    kind: $('#c-kind').value.trim() || shape.kind,
    style: $('#c-style').value.trim(),
    tags: $('#c-tags').value.split(',').map((t) => t.trim()).filter(Boolean),
    package: 'weft-model', export: shape.export, args,
    material: $('#c-material').value,
    codex: $('#c-codex').value.trim(),
    origin: 'authored',
    rest: $('#c-rest').checked,
    variant_of: forkedFrom || undefined,
  };
}

// Grove's form is built from the grower's own default recipe — a rule added
// upstream shows up here the day it lands — but the ORDER is ours: a tree is
// read trunk-first, and serde hands the keys over alphabetically. Any key
// the grower has that is not named below lives in the JSON beside the form.
// `seed` is deliberately absent: it has its own field above.
const GROVE_HELP = {
  name: 'name', height: 'trunk to 1st fork (m)', trunk_radius: 'trunk radius (m)',
  flare: 'root flare', lean: 'lean °', trunk_curve: 'trunk bend °',
  levels: 'branch generations', forks: 'forks / level', branches: 'laterals / level',
  angle: 'branch angle °', length: 'child length ×', child_radius: 'child radius ×',
  curve: 'branch bend °', gravity: 'gravity', wobble: 'wobble', taper: 'taper',
  sprout_from: 'sprout from', sway: 'sway', emissive: 'glow',
  seasons_to_grown: 'seasons to grown', sprout_size: 'sprout size ×', seasons_of_life: 'seasons of life',
  evergreen: 'evergreen', sides: 'ring sides', segments: 'segments', lods: 'lod detail ×',
};
// The planting's own fields — the individual, the moment, what happened to
// it — have their own controls above the rules and are kept out of the grid.
const PLANTING = ['seed', 'age', 'season', 'withered', 'cut', 'taken', 'clock', 'state', 'roots'];

// f32 through f64 prints 0.550000011920929. Show the number a person typed,
// and only write it back when they actually touch the field — rounding an
// untouched value would fork the design id off the recipe it came from.
const tidy = (v) => (typeof v === 'number' ? +v.toPrecision(7) : v);
let recipe = {};

function hangList() {
  // Anything on the shelf can hang — a carved orb, a Trellis fruit, another
  // tree if you must. Sorted so the small things a socket can carry come first.
  const things = [...MODELS].sort((a, b) => a.facts.size[1] - b.facts.size[1]);
  $('#h-design').innerHTML = '<option value="">nothing</option>' + things.map((m) => `<option value="${m.design}">${esc(m.title)} · ${m.facts.size.map((v) => v.toFixed(2)).join('×')} m</option>`).join('');
}

function hangOf() {
  const d = $('#h-design').value;
  if (!d) return undefined;
  return {
    design: d, kind: $('#h-kind').value,
    count: Math.max(0, parseInt($('#h-count').value, 10) || 0),
    scale: parseFloat($('#h-scale').value) || 1,
    drop: parseFloat($('#h-drop').value) || 0,
    spin: $('#h-spin').checked,
  };
}

function groveList() {
  const grown = MODELS.filter((m) => m.recipe.package === 'grove');
  $('#g-from').innerHTML = '<option value="">a blank recipe</option>' + grown.map((m) => `<option value="${m.design}">${esc(m.title)}</option>`).join('');
}

function groveDoor() {
  hangList();
  groveList();
  $('#g-from').onchange = () => {
    const m = MODELS.find((x) => x.recipe.package === 'grove' && x.design === $('#g-from').value);
    recipe = structuredClone(m ? (m.recipe.recipe || {}) : LIB.grove.blank);
    if (m) {
      $('#g-title').value = m.title; $('#g-style').value = m.style || ''; $('#g-tags').value = m.tags.join(', '); $('#g-codex').value = m.codex || '';
      const h = m.recipe.hang;
      $('#h-design').value = h ? h.design : '';
      if (h) { $('#h-kind').value = h.kind || 'tip'; $('#h-count').value = h.count ?? 0; $('#h-scale').value = h.scale ?? 1; $('#h-drop').value = h.drop ?? 0.15; $('#h-spin').checked = h.spin !== false; }
    }
    groveForm();
  };
  recipe = structuredClone(LIB.grove.blank);
  groveForm();
  $('#g-json').oninput = () => {
    try { recipe = JSON.parse($('#g-json').value); msg(''); groveForm(true); }
    catch { msg('the recipe is not valid JSON yet', true); }
  };
  $('#g-seed').oninput = () => { recipe.seed = Math.max(0, parseInt($('#g-seed').value, 10) || 0); groveForm(); };
  $('#g-age').oninput = () => {
    const v = parseFloat($('#g-age').value);
    if (Number.isFinite(v) && v >= 0) recipe.age = v; else delete recipe.age;
    groveForm();
  };
  $('#g-season').onchange = () => { recipe.season = parseFloat($('#g-season').value); groveForm(); };
  $('#g-leaf-shape').onchange = () => {
    const sh = $('#g-leaf-shape').value;
    if (sh) {
      if (!recipe.leaves || typeof recipe.leaves !== 'object') {
        recipe.leaves = { per_tip: 6, along: 0.5, along_count: 6 };
      }
      recipe.leaves.shape = sh;
    } else if (recipe.leaves && typeof recipe.leaves === 'object') {
      delete recipe.leaves.shape;
    }
    groveForm();
  };
  $('#g-roots').oninput = () => {
    const r = parseInt($('#g-roots').value, 10);
    if (Number.isFinite(r) && r > 0) recipe.roots = Math.min(12, r);
    else delete recipe.roots;
    groveForm();
  };
  $('#g-withered').onchange = () => { if ($('#g-withered').checked) recipe.withered = true; else delete recipe.withered; groveForm(); };
}

const SEASONS = [[0.05, 'bud'], [0.2, 'leaf'], [0.35, 'bloom'], [0.55, 'fruit'], [0.75, 'seed drop'], [0.92, 'bare']];

function groveForm(fromJson) {
  const blank = LIB.grove.blank;
  const keys = Object.keys(GROVE_HELP).filter((k) => k in blank && !PLANTING.includes(k));
  $('#grove-args').innerHTML = keys.map((k) => {
    const v = recipe[k] ?? blank[k];
    const arr = Array.isArray(v);
    if (typeof v === 'boolean') {
      return `<div class="field"><label for="ga-${k}">${esc(GROVE_HELP[k])}</label><input id="ga-${k}" data-k="${k}" type="checkbox" ${v ? 'checked' : ''}></div>`;
    }
    const val = arr ? v.map(tidy).join(', ') : tidy(v);
    return `<div class="field"><label for="ga-${k}">${esc(GROVE_HELP[k])}</label><input id="ga-${k}" data-k="${k}" data-arr="${arr}" ${arr || typeof v === 'string' ? '' : 'type="number" step="any"'} value="${esc(val)}"></div>`;
  }).join('');
  for (const i of $$('#grove-args input')) i.oninput = () => {
    const k = i.dataset.k;
    if (i.type === 'checkbox') {
      recipe[k] = i.checked;
    } else if (i.dataset.arr === 'true') {
      recipe[k] = i.value.split(',').map((x) => parseFloat(x)).filter((x) => Number.isFinite(x));
    } else if (typeof (recipe[k] ?? LIB.grove.blank[k]) === 'string') {
      recipe[k] = i.value;
    } else {
      const n = parseFloat(i.value);
      if (Number.isFinite(n)) recipe[k] = n;
    }
    $('#g-json').value = JSON.stringify(recipe, null, 1);
  };
  $('#g-seed').value = recipe.seed ?? blank.seed ?? 1;
  $('#g-age').value = recipe.age ?? '';
  const season = recipe.season ?? blank.season ?? 0.35;
  $('#g-season').innerHTML = SEASONS.map(([v, n]) => `<option value="${v}">${n}</option>`).join('') +
    (SEASONS.some(([v]) => Math.abs(v - season) < 0.001) ? '' : `<option value="${season}">${season.toFixed(2)} (as written)</option>`);
  $('#g-season').value = String(SEASONS.find(([v]) => Math.abs(v - season) < 0.001)?.[0] ?? season);
  $('#g-leaf-shape').value = (recipe.leaves && recipe.leaves.shape) || '';
  $('#g-roots').value = recipe.roots || '';
  $('#g-withered').checked = !!recipe.withered;
  if (!fromJson) $('#g-json').value = JSON.stringify(recipe, null, 1);
}

function groveSubmission() {
  return {
    title: $('#g-title').value.trim() || recipe.name || 'A tree',
    kind: 'tree',
    style: $('#g-style').value.trim(),
    tags: $('#g-tags').value.split(',').map((t) => t.trim()).filter(Boolean),
    package: 'grove', recipe,
    codex: $('#g-codex').value.trim(),
    origin: 'grown',
    hang: hangOf(),
    variant_of: forkedFrom || undefined,
  };
}

// ── Terra door: coupled uplift, stream-power rivers, cliffs & dioramas ─────

const TERRA_SLIDERS = [
  { key: 'span_m', label: 'World span', unit: 'm', min: 200, max: 4000, step: 50, def: 1200 },
  { key: 'relief', label: 'Relief', unit: 'm', min: 20, max: 1200, step: 10, def: 340 },
  { key: 'cliff_hardness', label: 'Cliff hardness', unit: '0–1', min: 0, max: 1, step: 0.02, def: 0.6 },
  { key: 'river_incision', label: 'River incision', unit: '0–1', min: 0, max: 1, step: 0.02, def: 0.55 },
  { key: 'strata', label: 'Strata ledges', unit: '0–1', min: 0, max: 1, step: 0.02, def: 0.35 },
  { key: 'sea_level', label: 'Sea level', unit: 'm', min: -120, max: 150, step: 1, def: 0 },
  { key: 'humidity', label: 'Humidity', unit: '0–1', min: 0, max: 1, step: 0.02, def: 0.55 },
  { key: 'latitude', label: 'Latitude', unit: '°', min: 0, max: 90, step: 1, def: 61 },
  { key: 'plinth_scale', label: 'Plinth width', unit: 'm', min: 0.8, max: 6.0, step: 0.1, def: 2.4 },
];

const TERRA_PRESETS = {
  __fjord__: {
    title: 'Nordic fjord diorama', style: 'nordic', tags: 'landscape, fjord, alpine',
    recipe: { name: 'nordic_fjord', seed: 2026, span_m: 1200, resolution: 96, relief: 340, sea_level: 12, cliff_hardness: 0.75, river_incision: 0.68, strata: 0.42, humidity: 0.62, latitude: 61, plinth_scale: 2.4 },
  },
  __badlands__: {
    title: 'Redrock canyon mesas', style: 'arid', tags: 'landscape, badlands, canyon, mesas',
    recipe: { name: 'redrock_badlands', seed: 404, span_m: 1400, resolution: 96, relief: 290, sea_level: -80, cliff_hardness: 0.82, river_incision: 0.78, strata: 0.88, humidity: 0.18, latitude: 36, plinth_scale: 2.4 },
  },
  __archipelago__: {
    title: 'Submerged crag islands', style: 'coastal', tags: 'landscape, island, coastal, water',
    recipe: { name: 'crag_archipelago', seed: 808, span_m: 1600, resolution: 96, relief: 260, sea_level: 42, cliff_hardness: 0.64, river_incision: 0.48, strata: 0.32, humidity: 0.72, latitude: 48, plinth_scale: 2.4 },
  },
};

let terraRecipe = {};

function terraList() {
  const terras = MODELS.filter((m) => m.recipe.package === 'terra');
  $('#t-from').innerHTML =
    '<option value="">a blank diorama</option>' +
    '<option value="__fjord__">preset: Nordic fjord</option>' +
    '<option value="__badlands__">preset: Redrock canyon mesas</option>' +
    '<option value="__archipelago__">preset: Submerged crag islands</option>' +
    terras.map((m) => `<option value="${m.design}">${esc(m.title)}</option>`).join('');
}

function terraDoor() {
  terraList();
  const blank = (LIB.terra && LIB.terra.blank) || { name: 'terra_diorama', seed: 1337, span_m: 1200, resolution: 96, relief: 340, sea_level: 0, cliff_hardness: 0.6, river_incision: 0.55, strata: 0.35, humidity: 0.55, latitude: 61, plinth_scale: 2.4 };
  terraRecipe = structuredClone(blank);
  $('#terra-sliders').innerHTML = TERRA_SLIDERS.map((s) =>
    `<div class="param-row"><label for="ts-r-${s.key}">${esc(s.label)} <span>(${esc(s.unit)})</span></label><input id="ts-r-${s.key}" data-tk="${s.key}" type="range" min="${s.min}" max="${s.max}" step="${s.step}" value="${s.def}"><input id="ts-n-${s.key}" data-tk="${s.key}" type="number" min="${s.min}" max="${s.max}" step="${s.step}" value="${s.def}"></div>`
  ).join('');
  for (const inp of $$('#terra-sliders input')) {
    inp.oninput = () => {
      const k = inp.dataset.tk;
      const v = parseFloat(inp.value);
      if (!Number.isFinite(v)) return;
      terraRecipe[k] = v;
      const other = inp.type === 'range' ? $(`#ts-n-${k}`) : $(`#ts-r-${k}`);
      if (other) other.value = v;
      $('#t-json').value = JSON.stringify(terraRecipe, null, 1);
    };
  }
  $('#tr-seed').oninput = () => {
    terraRecipe.seed = Math.max(0, parseInt($('#tr-seed').value, 10) || 0);
    $('#t-json').value = JSON.stringify(terraRecipe, null, 1);
  };
  $('#tr-res').onchange = () => {
    terraRecipe.resolution = parseInt($('#tr-res').value, 10) || 96;
    $('#t-json').value = JSON.stringify(terraRecipe, null, 1);
  };
  $('#t-from').onchange = () => {
    const sel = $('#t-from').value;
    if (TERRA_PRESETS[sel]) {
      const p = TERRA_PRESETS[sel];
      terraRecipe = structuredClone(p.recipe);
      $('#tr-title').value = p.title;
      $('#tr-style').value = p.style;
      $('#tr-tags').value = p.tags;
      terraForm();
      msg('');
      return;
    }
    const m = MODELS.find((x) => x.recipe.package === 'terra' && x.design === sel);
    terraRecipe = structuredClone(m ? { ...blank, ...(m.recipe.recipe || {}) } : blank);
    if (m) {
      $('#tr-title').value = m.title;
      $('#tr-style').value = m.style || '';
      $('#tr-tags').value = (m.tags || []).join(', ');
      $('#tr-codex').value = m.codex || '';
    }
    terraForm();
    msg('');
  };
  $('#t-json').oninput = () => {
    try { terraRecipe = JSON.parse($('#t-json').value); msg(''); terraForm(true); }
    catch { msg('the diorama recipe is not valid JSON yet', true); }
  };
  terraForm();
}

function terraForm(fromJson) {
  const blank = (LIB.terra && LIB.terra.blank) || {};
  $('#tr-seed').value = terraRecipe.seed ?? blank.seed ?? 1337;
  const res = terraRecipe.resolution ?? blank.resolution ?? 96;
  $('#tr-res').value = String([48, 64, 96, 128].includes(res) ? res : 96);
  for (const s of TERRA_SLIDERS) {
    const v = tidy(terraRecipe[s.key] ?? blank[s.key] ?? s.def);
    const r = $(`#ts-r-${s.key}`), n = $(`#ts-n-${s.key}`);
    if (r) r.value = v;
    if (n) n.value = v;
  }
  if (!fromJson) $('#t-json').value = JSON.stringify(terraRecipe, null, 1);
}

function terraSubmission() {
  let rec;
  try { rec = JSON.parse($('#t-json').value); } catch { throw new Error('the diorama recipe is not valid JSON'); }
  return {
    title: $('#tr-title').value.trim() || rec.name || 'Landscape diorama',
    kind: 'landscape',
    style: $('#tr-style').value.trim(),
    tags: $('#tr-tags').value.split(',').map((t) => t.trim()).filter(Boolean),
    package: 'terra',
    recipe: rec,
    codex: $('#tr-codex').value.trim(),
    origin: 'authored',
    variant_of: forkedFrom || undefined,
  };
}

const submission = () => (door === 'grove' ? groveSubmission() : door === 'terra' ? terraSubmission() : chiselSubmission());

// The Avatar door sends a file, not a recipe: the GLB is the body and the
// words ride in the query, because the manifest inside already carries most
// of them.
let glbFile = null;
const drop = $('.drop');
$('#a-file').onchange = () => pickFile($('#a-file').files[0]);
drop.ondragover = (e) => { e.preventDefault(); drop.classList.add('over'); };
drop.ondragleave = () => drop.classList.remove('over');
drop.ondrop = (e) => { e.preventDefault(); drop.classList.remove('over'); pickFile(e.dataTransfer.files[0]); };
function pickFile(f) {
  glbFile = f || null;
  $('#a-drop-text').textContent = f ? `${f.name} · ${(f.size / 1024 / 1024).toFixed(2)} MB` : 'Drop a manifested .glb here, or choose one';
  $('#a-checks').innerHTML = '';
  msg('');
}
async function sendGlb(path) {
  if (!glbFile) throw new Error('choose a .glb first');
  const q = new URLSearchParams();
  for (const [k, id] of [['title', '#a-title'], ['style', '#a-style'], ['tags', '#a-tags'], ['codex', '#a-codex']]) {
    const v = $(id).value.trim();
    if (v) q.set(k, v);
  }
  if (forkedFrom) q.set('variant_of', forkedFrom);
  const headers = { 'content-type': 'model/gltf-binary' };
  if (key()) headers.authorization = 'Bearer ' + key();
  const r = await fetch(path + '?' + q, { method: 'POST', headers, body: glbFile });
  const text = await r.text();
  if (!r.ok) {
    if (r.status === 401) throw new Error('the store refused the key — unlock again');
    throw new Error(text.slice(0, 300) || ('HTTP ' + r.status));
  }
  return JSON.parse(text);
}

async function run(path, then) {
  if (GATED && !key() && !askKey()) return;
  const foot = $('.maker .foot');
  foot.setAttribute('aria-busy', 'true');
  msg(door === 'avatar' ? 'the store is reading the file…' : 'the store is running the recipe…');
  try {
    const e = door === 'avatar' ? await sendGlb(path) : await send(path, submission());
    if (door === 'avatar' && e.facts && e.facts.item) $('#a-checks').innerHTML = checksHtml(e.facts.item.checks);
    then(e);
  } catch (err) {
    msg(err.message, true);
  } finally {
    foot.removeAttribute('aria-busy');
  }
}

$('#m-derive').onclick = () => run('/derive', (e) => {
  state.preview = e;
  state.lod = 0;
  const item = e.facts.item;
  const qBadge = e.facts.diagnostics ? ` · quality ${e.facts.diagnostics.quality_score}/100` : '';
  msg(item
    ? (item.failed === 0 ? `adheres — ${item.checks.length} rules kept. ` : `${item.failed} of ${item.checks.length} rules failed — see below. `) + fmt(e.artifact.tris) + ' tris, ' + dims(e.facts.size) + ' m.'
    : 'derived — ' + fmt(e.artifact.tris) + ' tris, ' + dims(e.facts.size) + ' m' + qBadge + '. Nothing is on the shelf yet.');
  show();
  // A failed check is the point of looking: keep the list in front of you.
  if (!item || item.failed === 0) $('#maker').close();
  toast('on the table, not on the shelf');
});

$('#m-publish').onclick = () => run('/publish', (e) => {
  replace(e);
  if (LIB) { hangList(); modelList(); groveList(); terraList(); }
  state.preview = null;
  state.design = e.design;
  state.lod = 0;
  msg('published as ' + e.design);
  shelf();
  show();
  history.pushState({ design: e.design }, '', '/m/' + e.design);
  $('#maker').close();
  toast('on the shelf — ' + e.title);
});

// ── go ─────────────────────────────────────────────────────────────────────

if (GATED) paintKey();
shelf();
show();
