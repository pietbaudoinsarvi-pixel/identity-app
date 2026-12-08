import { makeProjector3D, PI, TAU, PHI_CONST } from './camera3d.js';
import { modelMath, poincareBoog, spiegelPunt } from './geo-dimensies.js';

export const GODEN_LIJST = [
  { id: 'brahman', groep: 'Advaita', naam: 'Brahman · Paramatman', kort: 'SU(2) conjugatie-sferen, icosaëder-geodeten en Bindu-Om' },
  { id: 'shiva', groep: 'Trimurti', naam: 'Shiva Nataraja', kort: 'Catenoïde damaru, prolate linga en 24-vlam Prabhamandala' },
  { id: 'shakti', groep: 'Mahadevi', naam: 'Shakti · Maha Meru', kort: 'Exacte 43-kamer 3D Maha Meru Sri Chakra, lotussen en Bhupura' },
  { id: 'vishnu', groep: 'Trimurti', naam: 'Vishnu Sudarshana', kort: '24-tands 3D Sudarshana Chakra en spiraalbuis Ananta Shesha' },
  { id: 'brahma', groep: 'Trimurti', naam: 'Brahma Chaturmukha', kort: '4D Q4-hyperkubus, vier gezichten en 1000-zaads Sahasrara-lotus' },
  { id: 'kali', groep: 'Mahadevi', naam: 'Kali · Mahakala', kort: 'Vijf driehoeken in een Kerr-tijdvortex en 50 Varnamala-punten' },
  { id: 'ganesha', groep: 'Bhakti', naam: 'Ganesha Ganapati', kort: '3D Shatkona Merkaba, gouden slurfspiraal en Vastu-labyrint' },
  { id: 'saraswati', groep: 'Mahadevi', naam: 'Saraswati · Vak', kort: 'Sferische harmonischen Y(5,2), Bessel-Chladni en 7 vina-snaren' },
  { id: 'lakshmi', groep: 'Mahadevi', naam: 'Lakshmi Ashtalakshmi', kort: '4D 16-cel orthoplex met parels en 3-laags 8-bladige lotus' },
  { id: 'surya', groep: 'Vedisch', naam: 'Surya · Konark', kort: '12-spakig zonnewiel en 3D nefroïde lichtcaustiek met stralen' },
  { id: 'krishna', groep: 'Bhakti', naam: 'Krishna · Rasa Lila', kort: '16 geschakelde S³ Hopf-geodeten en 3D pauwenveer' },
  { id: 'durga', groep: 'Mahadevi', naam: 'Durga Navadurga', kort: '3-laags {9/2} stervesting, 9 bastions en 10 krachtstralen' },
  { id: 'hanuman', groep: 'Bhakti', naam: 'Hanuman Prana-Vajra', kort: 'Icosaëder-dodecaëder dualiteit en RK4 Beltrami-prana stroming' },
  { id: 'indra', groep: 'Vedisch', naam: 'Indra · Vajra Net', kort: '3D vijf-tands Vajra-spindel in een hyperbolisch Poincaré-net' },
];

const { sin, cos, sqrt, hypot } = Math;
const seq = (n, fn) => Array.from({ length: n }, (_, j) => fn(j));
const polar = (r, a, z = 0) => [r * cos(a), r * sin(a), z];
const mul = (a, s) => a.map(x => x * s);
const add = (a, b) => a.map((x, i) => x + b[i]);
const sub = (a, b) => a.map((x, i) => x - b[i]);
const dot = (a, b) => a.reduce((s, x, i) => s + x * b[i], 0);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = a => mul(a, 1 / hypot(...a));
const sym = (m, n) => m.symOverride >= 3 ? m.symOverride : n;
const loop = (n, fn) => seq(n, j => fn(TAU * j / n));
const path = (n, fn) => seq(n + 1, j => fn(j / n));
const line = (P, a, b, w) => P.seg3(...a, ...b, w);

function frame(normal) {
  const axis = Math.abs(normal[2]) < 0.8 ? [0, 0, 1] : [1, 0, 0];
  const u = unit(cross(axis, normal));
  return [u, cross(normal, u)];
}

function leaf(P, r0, r1, theta, beta, z, height, steps, w, transform) {
  P.poly3(seq(steps, i => {
    const s = i / steps, f = sin(PI * s);
    const p = polar(r0 + (r1 - r0) * f, theta + beta * sin(TAU * s), z + height * f * f);
    return transform ? transform(p) : p;
  }), w);
}

function tubeFrames(curve, radius, steps) {
  const points = path(steps, curve);
  let prev, u;
  return points.map((p, i) => {
    const tangent = unit(sub(points[Math.min(i + 1, steps)], points[Math.max(0, i - 1)]));
    if (!prev) [u] = frame(tangent);
    else {
      // Kortste rotatie van de vorige raaklijn naar de huidige (Rodrigues).
      const axis = cross(prev, tangent), q = cross(axis, u);
      u = unit(add(add(u, q), mul(cross(axis, q), 1 / (1 + dot(prev, tangent)))));
    }
    prev = tangent;
    return { p, u, v: cross(tangent, u), tangent, r: radius(i / steps) };
  });
}

function drawTube(P, frames, hoops) {
  const onTube = (f, a) => add(f.p, add(mul(f.u, f.r * cos(a)), mul(f.v, f.r * sin(a))));
  for (let j = 0; j < 8; j++) P.poly3(frames.map(f => onTube(f, TAU * j / 8)), 0.48, false);
  for (let j = 0; j < hoops; j++) {
    const f = frames[Math.round((frames.length - 1) * j / (hoops - 1))];
    P.ringBasis(...f.p, ...mul(f.u, f.r), ...mul(f.v, f.r), 0.42, 24);
  }
}

function icosaVertices(phi) {
  const vertices = [];
  for (const a of [-1, 1]) for (const b of [-phi, phi]) {
    vertices.push(unit([0, a, b]), unit([b, 0, a]), unit([a, b, 0]));
  }
  return vertices;
}
const ico = icosaVertices(PHI_CONST);
const icoFrames = ico.slice(0, 6).map(frame);

// Eigen kubische penstreken voor ॐ. De linker lobben delen één vloeiende
// taille, de rechterlus keert naar de verbindingsstreek. Daarboven ligt Maya.
const omStrokes = [
  [[-0.23, 0.10], [-0.16, 0.21], [0.06, 0.17], [-0.005, 0.073], [-0.035, 0.030], [-0.115, 0.020], [-0.144, 0.044]],
  [[-0.144, 0.044], [-0.065, 0.047], [0.010, 0.005], [-0.007, -0.072], [-0.035, -0.205], [-0.226, -0.194], [-0.257, -0.058]],
  [[-0.012, -0.012], [0.052, -0.077], [0.095, -0.006], [0.122, 0.057], [0.180, 0.179], [0.286, 0.105], [0.253, 0.011], [0.222, -0.090], [0.105, -0.082], [0.101, 0.007]],
  [[0.033, 0.210], [0.085, 0.158], [0.169, 0.174], [0.211, 0.238]],
];
const om = omStrokes.map(stroke => {
  const points = [];
  for (let j = 0; j + 3 < stroke.length; j += 3) {
    const section = path(24, s => {
      const a = 1 - s;
      const xy = [0, 1].map(d => a**3 * stroke[j][d] + 3 * a * a * s * stroke[j + 1][d]
        + 3 * a * s * s * stroke[j + 2][d] + s**3 * stroke[j + 3][d]);
      return [...xy, 0.08 + 0.011 * cos(5 * xy[0]) * sin(7 * xy[1])];
    });
    points.push(...(j ? section.slice(1) : section));
  }
  return points;
});

function brahman(P, t) {
  const breath = 1 + 0.025 * sin(0.35 * t);
  for (const radius of [0.22, 0.40, 0.61, 0.84]) {
    const r = Math.tan(breath * Math.atan(radius));
    for (const [u, v] of icoFrames) P.ringBasis(0, 0, 0, ...mul(u, r), ...mul(v, r), 0.28, 64);
  }
  for (const stroke of om) P.poly3(stroke, 1.65, false);
  const glow = 0.5 + 0.5 * sin(t);
  P.dot3(0.124, 0.243, 0.08, 0.012, 1.5);
  P.ringXY(0.124, 0.243, 0.08, 0.018 + glow * 0.006, 0.45, 28);
}

function shiva(P, t, m) {
  function drum(v, a) {
    const r = 0.55 * 0.12 * Math.cosh(v / 0.12);
    return [-0.31 + r * cos(a), 0.15 + 0.55 * v, r * sin(a)];
  }
  for (let j = 0; j < 16; j++) P.poly3(path(40, s => drum(0.48 * s - 0.24, TAU * j / 16)), 0.48, false);
  for (let j = 0; j < 10; j++) P.poly3(loop(56, a => drum(0.48 * j / 9 - 0.24, a)), 0.4);
  for (let j = 0; j < 8; j++) P.poly3(path(48, s => {
    const r = 0.18 * sin(PI * s), a = TAU * j / 8;
    return [r * cos(a), 0.38 * cos(PI * s), r * sin(a)];
  }), 0.68, false);
  for (const r of [0.73, 0.76, 0.79]) P.ringXY(0, 0, 0, r, 0.46, 96);
  const n = sym(m, 24);
  for (let j = 0; j < n; j++) {
    const a = TAU * j / n;
    leaf(P, 0.76, 0.914, a, 1.56 / n, 0, 0.07, 32, 0.60 + 0.38 * cos(a - 0.6 * t));
  }
}

const sriRows = [
  [0.463000000000, 0.886956675677, 0.259847959385],
  [0.165000000000, 0.769192750346, 0.324256655534],
  [0.000000000000, 0.668000000000, 0.470930992822],
  [0.264846842944, 0.603878936096, 0.162442334359],
  [0.398000000000, 0.551232628527, 0.113844431127],
  [0.769192750346, 0.463000000000, 0.159929895375],
  [1.000000000000, 0.398000000000, 0.489485444115],
  [0.886956675677, 0.264846842944, 0.356993713482],
  [0.668000000000, 0.165000000000, 0.232955801741],
];
const det = (a, b) => a[0] * b[1] - a[1] * b[0];
function buildMeru() {
  const epsilon = 1e-8, nodes = [], neighbors = [];
  function vertex(p) {
    const id = nodes.findIndex(v => hypot(...sub(p, v)) < epsilon);
    if (id >= 0) return id;
    neighbors.push(new Set());
    return nodes.push(p) - 1;
  }
  const mothers = sriRows.map(([a, b, w]) => [[0, a - 0.5], [-w, b - 0.5], [w, b - 0.5]]);
  const sides = mothers.flatMap(tri => tri.map((a, i) => {
    const b = tri[(i + 1) % 3];
    return { a, d: sub(b, a), knots: [[0, vertex(a)], [1, vertex(b)]] };
  }));
  for (let i = 0; i < sides.length; i++) {
    const a = sides[i];
    for (const b of sides.slice(i + 1)) {
      const denom = det(a.d, b.d);
      if (Math.abs(denom) < 1e-14) continue;
      const delta = sub(b.a, a.a), u = det(delta, b.d) / denom, v = det(delta, a.d) / denom;
      if (Math.min(u, v) < -epsilon || Math.max(u, v) > 1 + epsilon) continue;
      const id = vertex(add(a.a, mul(a.d, u)));
      a.knots.push([u, id]); b.knots.push([v, id]);
    }
  }
  for (const { knots } of sides) {
    knots.sort((a, b) => a[0] - b[0]);
    for (let k = 1; k < knots.length; k++) {
      const a = knots[k - 1][1], b = knots[k][1];
      if (a !== b) { neighbors[a].add(b); neighbors[b].add(a); }
    }
  }
  const fans = neighbors.map((set, i) => {
    const angle = j => Math.atan2(nodes[j][1] - nodes[i][1], nodes[j][0] - nodes[i][0]);
    return [...set].sort((a, b) => angle(a) - angle(b));
  });
  const seen = new Set(), layers = [[], [], [], [], []];
  for (const [start, fan] of fans.entries()) for (const end of fan) {
    let a = start, b = end;
    const key = () => a * nodes.length + b;
    if (seen.has(key())) continue;
    const face = [];
    do {
      seen.add(key()); face.push(nodes[a]);
      const around = fans[b], next = around[(around.indexOf(a) + around.length - 1) % around.length];
      a = b; b = next;
    } while (a !== start || b !== end);
    const corners = face.filter((p, i) => {
      const prev = face[(i + face.length - 1) % face.length], next = face[(i + 1) % face.length];
      return Math.abs(det(sub(p, prev), sub(next, p))) > 1e-10;
    });
    if (corners.length !== 3 || det(sub(corners[1], corners[0]), sub(corners[2], corners[0])) <= 0) continue;
    const center = mul(corners.reduce(add), 1 / 3);
    const depth = mothers.filter(tri => {
      const signs = tri.map((p, i) => det(sub(tri[(i + 1) % 3], p), sub(center, p)));
      return Math.min(...signs) >= -1e-12 || Math.max(...signs) <= 1e-12;
    }).length;
    if (depth % 2) layers[(depth - 1) / 2].push(corners);
  }
  if (layers.map(a => a.length).join(',') !== '14,10,10,8,1') throw new Error('Onjuiste incidenties in Sri Chakra');
  return layers;
}
const meru = buildMeru();
const meruHeights = [0, 0.06, 0.14, 0.23, 0.33, 0.45];
const central = meru[4][0];
const opposite = central.map((_, i) => hypot(...sub(central[(i + 1) % 3], central[(i + 2) % 3])));
const incenter = mul(central.map((p, i) => mul(p, opposite[i])).reduce(add), 1 / opposite.reduce((a, b) => a + b));

function gate(P, side, gap, out, z) {
  const neck = gap * 0.52, lip = side + out * 0.45, top = side + out;
  const wall = [[-side, side], [-neck, side], [-neck, lip], [-gap, lip], [-gap, top], [gap, top], [gap, lip], [neck, lip], [neck, side], [side, side]];
  for (let j = 0; j < 4; j++) {
    const a = j * PI / 2;
    P.poly3(wall.map(([x, y]) => [x * cos(a) - y * sin(a), x * sin(a) + y * cos(a), z]), 0.48, false);
  }
}

function shakti(P, t, m) {
  // Eén schaal voor de volledige grondtekening, inclusief vierkante buitenmuur.
  const scale = 0.735, angle = 0.065 * sin(t * 0.22);
  const lift = ([x, y], z) => [scale * (x * cos(angle) - y * sin(angle)), scale * (x * sin(angle) + y * cos(angle)), z];
  for (const [k, layer] of meru.entries()) for (const tri of layer) {
    const floor = tri.map(p => lift(p, meruHeights[k])), roof = tri.map(p => lift(p, meruHeights[k + 1]));
    P.poly3(floor, 0.30); P.poly3(roof, 0.96);
    roof.forEach((p, i) => line(P, floor[i], p, 0.52));
  }
  P.dot3(...lift(incenter, 0.50), 0.012, 1.4);
  const n = sym(m, 8), split = 0.51 + 0.29 / (1 + m.phi**0.45);
  for (const [count, inner, outer, z] of [[n, 0.51, split, -0.015], [m.symOverride >= 3 ? n : 16, split + 0.01, 0.80, -0.038]]) {
    for (let j = 0; j < count; j++) leaf(P, scale * inner, scale * outer, TAU * j / count, 2.4 / count, z, 0.052, 36, 0.63);
  }
  for (const r of [0.50, split, 0.81]) P.ringXY(0, 0, -0.04, scale * r, 0.38, 80);
  for (let i = 0; i < 3; i++) gate(P, scale * (0.88 - 0.031 * i), scale * (0.14 - 0.012 * i), scale * (0.095 - 0.01 * i), -0.065);
}

const shesha = tubeFrames(s => polar(0.32 + 0.08 * s, 5 * PI * s, -0.52 + 0.96 * s), s => 0.045 * (1 - 0.35 * s), 128);
function vishnu(P, t, m) {
  const n = sym(m, 24), delta = TAU / n, rotation = 0.12 * t;
  for (let j = 0; j < n; j++) {
    const a = rotation + j * delta;
    P.poly3([polar(0.66, a), polar(0.80, a + 0.28 * delta, 0.07), polar(0.918, a + 0.76 * delta, 0.01),
      polar(0.70, a + 0.84 * delta, -0.05), polar(0.66, a + delta)], 0.82, false);
  }
  for (const r of [0.38, 0.52, 0.66]) P.ringXY(0, 0, 0, r, 0.58, 96);
  // Epicycloïde met rollende stralen in de verhouding p:q.
  const divisor = gcd(m.harmonicP, m.harmonicQ);
  const k = (m.harmonicP + m.harmonicQ) / divisor, q = m.harmonicQ / divisor, size = 0.49 / (k + q);
  P.poly3(loop(256, u => [size * (k * cos(q * u + rotation) - q * cos(k * u + rotation)),
    size * (k * sin(q * u + rotation) - q * sin(k * u + rotation)), 0.028 * sin(m.harmonicP * u)]), 0.38);
  drawTube(P, shesha, 16);
  const tip = shesha.at(-1);
  for (let j = 0; j < 5; j++) {
    const a = (j - 2) * 65 * PI / 360;
    leaf(P, 0, 0.22, PI / 2 + a, 0.24, 0, 0.025, 40, 0.76,
      ([x, y, z]) => add(tip.p, add(mul(tip.u, x), add(mul(tip.v, y), mul(tip.tangent, z)))));
  }
  const u = (t * 0.16 % 1 + 1) % 1;
  P.dot3(...polar(0.32 + 0.08 * u, 5 * PI * u, -0.52 + 0.96 * u), 0.018, 1.3);
}

function project4([x, y, z, w], a, b, scale) {
  const d = 2.8, f = scale * d / (d - x * sin(a) - w * cos(a));
  return [f * (x * cos(a) - w * sin(a)), f * (y * cos(b) - z * sin(b)), f * (y * sin(b) + z * cos(b))];
}
const tesseract = seq(16, i => seq(4, j => i & (1 << j) ? 0.35 : -0.35));
const cubeEdges = tesseract.flatMap((_, i) => seq(4, j => [i, i ^ (1 << j)]).filter(([a, b]) => a < b));
const seeds = seq(1000, i => {
  const s = (i + 0.5) / 1000;
  const r = 0.61 * sqrt(s), slope = -0.40 * r / 0.61 ** 2;
  const width = 0.012 * sqrt(3) / (2 * hypot(1, slope));
  return [r, 0.30 + 0.20 * (1 - s), width, width * slope];
});

function brahma(P, t, m) {
  const v = tesseract.map(p => project4(p, 0.19 * t + 0.3, 0.12 * t + 0.2, 1));
  for (const [a, b] of cubeEdges) line(P, v[a], v[b], 0.88);
  for (let j = 0; j < 4; j++) {
    const a = j * PI / 2;
    P.poly3(loop(64, u => {
      const r = 0.35 + 0.045 * cos(2 * u), e = 0.14 * cos(u) * (1 + 0.15 * sin(u));
      return [r * cos(a) - e * sin(a), r * sin(a) + e * cos(a), 0.20 * sin(u)];
    }), 0.85);
  }
  const gamma = m.goldenAngle * PI / 180;
  for (let j = 0; j < seeds.length; j++) {
    const [r, z, width, dz] = seeds[j], a = j * gamma, c = cos(a), s = sin(a);
    const x = r * c, y = r * s;
    P.poly3([
      [x - 0.012 * s, y + 0.012 * c, z],
      [x + 0.006 * s - width * c, y - 0.006 * c - width * s, z - dz],
      [x + 0.006 * s + width * c, y - 0.006 * c + width * s, z + dz],
    ], 0.37);
  }
}

function kali(P, t, m) {
  function vortex(s, phase) {
    const a = 0.82, r = 2.2 + 3 * s, delta = r * r - 2 * r + a * a;
    const omega = 2 * a * r / ((r * r + a * a)**2 - a * a * delta);
    return polar(0.22 + 0.62 * s, phase + 1.4 * PI * s + 2.6 * t * omega, 0.44 - 0.78 * s);
  }
  for (let j = 0; j < 5; j++) {
    const s = j / 4;
    P.poly3(seq(3, i => vortex(s, -PI / 2 + TAU * j / 15 + TAU * i / 3)), 1.0);
    P.ringXY(0, 0, 0.44 - 0.78 * s, 0.22 + 0.62 * s, 0.26, 96);
  }
  const n = sym(m, 15);
  for (let j = 0; j < n; j++) P.poly3(path(80, s => vortex(s, TAU * j / n)), 0.48, false);
  const phase = 0.18 * t;
  for (let j = 0; j < 50; j++) {
    const a = TAU * j / 50;
    P.dot3(...polar(0.226, a + phase, 0.458 + 0.014 * sin(3 * a - phase)), 0.0065, 0.85 + 0.25 * cos(2 * a - phase));
  }
}

const tetra = [[0, 0, 1], ...seq(3, j => polar(2 * sqrt(2) / 3, TAU * j / 3, -1 / 3))];
function vastu() {
  const pts = [[0, 0]], dirs = [[1, 0], [0, 1], [-1, 0], [0, -1]];
  for (let j = 0; j < 28; j++) pts.push(add(pts.at(-1), mul(dirs[j % 4], 0.055 * (1 + Math.floor(j / 2)))));
  const center = seq(2, d => {
    const v = pts.map(p => p[d]);
    return (Math.min(...v) + Math.max(...v)) / 2;
  });
  return pts.map(p => [...sub(p, center), -0.31]);
}
const maze = vastu();
let trunkPhi, trunk;
function ganesha(P, t, m) {
  for (const sign of [-1, 1]) {
    const v = tetra.map(p => mul(p, sign * 0.56));
    for (let i = 0; i < 4; i++) for (let j = i + 1; j < 4; j++) line(P, v[i], v[j], 0.78);
  }
  if (trunkPhi !== m.phi) {
    trunk = tubeFrames(s => {
      const u = TAU * s, r = 0.34 * m.phi**(-4 * s);
      return [r * cos(u) - 0.10, r * sin(u) - 0.20, 0.09 + 0.08 * u];
    }, s => 0.045 - 0.033 * s, 96);
    trunkPhi = m.phi;
  }
  drawTube(P, trunk, 12);
  const n = sym(m, 6);
  for (const sign of [-1, 1]) for (let j = 0; j < n; j++) {
    const s = j / (n - 1), a = 0.27 + s * 0.55;
    leaf(P, 0, 0.25 + 0.15 * s, a, 0.38, -0.01, 0.09, Math.min(48, Math.floor(950 / n)), 0.50,
      ([x, y, z]) => [sign * (0.24 + x), y + 0.04, z]);
  }
  P.poly3(maze, 0.42, false);
  P.dot3(...trunk.at(-1).p, 0.013, 0.8 + 0.2 * cos(t));
}

// Geassocieerde Legendrepolynomen met Condon-Shortley-fase.
function legendre(l, m, x) {
  let a = 1;
  const s = sqrt(Math.max(0, 1 - x * x));
  for (let i = 1; i <= m; i++) a *= - (2 * i - 1) * s;
  if (l === m) return a;
  let b = (2 * m + 1) * x * a;
  for (let k = m + 2; k <= l; k++) {
    const c = ((2 * k - 1) * x * b - (k + m - 1) * a) / (k - m);
    a = b; b = c;
  }
  return b;
}

const harmonicCache = new Map();
function nodalData(l, m) {
  const key = l * 32 + m;
  if (harmonicCache.has(key)) return harmonicCache.get(key);
  const roots = [];
  let max = 0, left = -1 + 1e-10, y = legendre(l, m, left);
  for (let j = 1; j <= 512; j++) {
    const x = Math.min(1 - 1e-10, -1 + j / 256), next = legendre(l, m, x);
    max = Math.max(max, Math.abs(next));
    if (y * next < 0 || next === 0) {
      let a = left, b = x;
      if (next !== 0) for (let k = 0; k < 48; k++) {
        const mid = (a + b) / 2;
        if (legendre(l, m, mid) * y > 0) a = mid;
        else b = mid;
      }
      roots.push(next === 0 ? x : (a + b) / 2);
    }
    left = x; y = next;
  }
  const result = { roots, max };
  harmonicCache.set(key, result);
  return result;
}

function saraswati(P, t, m) {
  const l = m.harmonicQ, order = Math.min(l, m.harmonicP - 1);
  const {roots, max} = nodalData(l, order), r = 0.48;
  for (const z of roots) P.ringXY(0, 0, r * z, r * sqrt(1 - z * z), 0.82, 56);
  for (let j = 0; j < 2 * order; j++) {
    const a = PI * (j + 0.5) / order;
    P.poly3(path(36, s => polar(r * sin(PI * s), a, r * cos(PI * s))), 0.78, false);
  }
  for (let j = 0; j < 12; j++) {
    const a = TAU * j / 12;
    P.poly3(path(54, s => {
      const theta = PI * s, z = cos(theta), Y = legendre(l, order, z) * cos(order * a) / max;
      const rr = r * (1 + 0.12 * Y * cos(0.9 * t));
      return polar(rr * sin(theta), a, rr * z);
    }), 0.36, false);
  }
  // Eerste en tweede positieve nul van J_3.
  for (const rr of [0.36, 0.36 * 6.380161895923984 / 9.76102312998167]) P.ringXY(0, 0, -0.28, rr, 0.55, 96);
  for (let j = 0; j < 6; j++) line(P, [0, 0, -0.28], polar(0.36, PI / 6 + j * PI / 3, -0.28), 0.56);
  for (let j = 1; j <= 7; j++) P.poly3(path(60, s => [-0.58 + 1.16 * s, 0.055 * (j - 4),
    0.24 + 0.024 * sin(j * PI * s) * cos(0.6 * j * t)]), 0.81, false);
}

const orthoplex = seq(8, i => seq(4, j => j === (i >> 1) ? (i % 2 ? 1 : -1) : 0));
function lakshmi(P, t, m) {
  const v = orthoplex.map(p => project4(p, 0.35 + 0.16 * t, 0.52 - 0.09 * t, 0.42));
  for (const [i, p] of v.entries()) {
    for (let j = (i | 1) + 1; j < 8; j++) line(P, p, v[j], 0.69);
    for (let j = 0; j < 3; j++) {
      const u = [0, 0, 0], v = [0, 0, 0]; u[j] = 0.026; v[(j + 1) % 3] = 0.026;
      P.ringBasis(...p, ...u, ...v, 0.96, 16);
    }
  }
  const n = sym(m, 8), steps = Math.min(64, Math.floor(2400 / (3 * n)));
  for (let k = 0; k < 3; k++) {
    const outer = 0.56 + 0.26 * (k / 2)**(m.phi / PHI_CONST);
    for (let j = 0; j < n; j++) leaf(P, 0.18 + 0.06 * k, outer, TAU * j / n + k * PI / (2 * n), 1.6 / n, -0.08 * k, 0.22 - 0.04 * k, steps, 0.64);
  }
  for (let j = 0; j < 144; j++) {
    const s = (j + 0.5) / 144;
    P.dot3(...polar(0.49 * sqrt(s), j * m.goldenAngle * PI / 180, -0.19 + 0.09 * s), 0.005 + 0.003 * s, 0.52);
  }
}

function surya(P, t, m) {
  const n = sym(m, 12), r = 0.72;
  for (const rr of [0.16, 0.69, 0.78, 0.82]) P.ringXY(0, 0, 0, rr, 0.55, 96);
  for (let j = 0; j < n; j++) line(P, polar(0.16, TAU * j / n), polar(0.82, TAU * j / n), 0.85);
  // Bij de basiseenheden zijn de frequenties 1 en 3, met stralen 3R/4 en R/4.
  const carrier = 1 + Math.abs(m.harmonicQ - 5), overtone = carrier + Math.max(1, m.harmonicP - 1);
  const divisor = gcd(carrier, overtone), inner = carrier / divisor, outer = overtone / divisor;
  const section = loop(Math.min(144, Math.floor(2304 / n)), u => [
    r * (outer * cos(inner * u) - inner * cos(outer * u)) / (inner + outer),
    r * (outer * sin(inner * u) - inner * sin(outer * u)) / (inner + outer),
  ]);
  for (let j = 0; j < n; j++) {
    const a = PI * j / n;
    P.poly3(section.map(([x, y]) => [x, y * cos(a), y * sin(a)]), 0.46);
  }
  for (let j = 0; j < 2 * n; j++) {
    const a = TAU * (j + 0.5) / (2 * n), c = cos(a), s = sin(a), direction = Math.sign(c);
    const hit = [r * c, r * s, 0], reflected = [direction * (1 - 2 * c * c), -2 * direction * c * s, 0];
    const light = 0.40 + 0.18 * cos(a - 0.45 * t);
    line(P, add(hit, [-0.18 * direction, 0, 0]), hit, light);
    line(P, hit, add(hit, mul(reflected, 0.68 * r * Math.abs(c))), light + 0.12);
  }
}

function gcd(a, b) { return b ? gcd(b, a % b) : a; }
const plume = s => [0.22 * s, 1.18 * s - 0.56, 0.12 * sin(PI * s)];
function feather() {
  const curves = [path(64, plume)];
  for (let j = 1; j <= 16; j++) for (const sign of [-1, 1]) {
    const s = j / 18, span = sign * sin(PI * s), a = plume(s);
    const b = add(a, [0.18 * span, 0, 0.11]), c = add(plume(s + 0.09), [0.23 * span, 0, 0.07]);
    curves.push(path(24, u => a.map((x, i) => (1 - u)**2 * x + 2 * (1 - u) * u * b[i] + u * u * c[i])));
  }
  return curves;
}
const featherCurves = feather();
function krishna(P, t, m) {
  const n = sym(m, 16), steps = Math.min(112, Math.floor(2200 / n));
  // (1,1) is de diagonale Hopf-actie. Afwijkende standen tekenen
  // primitieve (p,q)-torusbanen zonder meervoudig omlopen.
  const p = 1 + Math.abs(m.harmonicP - 3), q = 1 + Math.abs(m.harmonicQ - 5), divisor = gcd(p, q);
  for (let j = 0; j < n; j++) {
    const phase = TAU * j / n, eta = 0.62 + 0.10 * sin(phase), a = cos(eta), b = sin(eta);
    function point(u) {
      const ua = p * u / divisor, ub = q * u / divisor + phase, f = 0.28 / (1 - b * sin(ub));
      return [f * a * cos(ua), f * a * sin(ua), f * b * cos(ub)];
    }
    let prev = point(0);
    for (let k = 1; k <= steps; k++) {
      const u = TAU * k / steps, next = point(u);
      line(P, prev, next, 0.29 + 0.65 * ((1 + cos(u - 0.6 * t - phase)) / 2)**5);
      prev = next;
    }
  }
  featherCurves.forEach((curve, i) => P.poly3(curve, i ? 0.59 : 1.04, false));
}

function durga(P, t, m) {
  const n = sym(m, 9), rays = sym(m, 10);
  const layers = [[0.78, -0.18], [0.70, 0], [0.58, 0.22]].map(([r, z]) => loop(n, a => polar(r, a, z)));
  const skip = n === 4 ? 1 : 2;
  for (const [k, v] of layers.entries()) for (let j = 0; j < n; j++) {
    line(P, v[j], v[(j + skip) % n], 0.74);
    if (k) line(P, v[j], layers[k - 1][j], 0.56);
  }
  for (const [x, y, z] of layers[0]) {
    for (const [i, r] of [0.060, 0.049, 0.036].entries()) P.ringXY(x, y, z + i * 0.045, r, 0.59, Math.min(48, Math.floor(1500 / (3 * n))));
  }
  for (let j = 0; j < rays; j++) for (const sign of [-1, 1]) {
    P.poly3(path(Math.min(32, Math.floor(1152 / (2 * rays))), s => polar(0.12 + 0.78 * s,
      TAU * j / rays + 0.06 * t + sign * 0.045 * sin(PI * s), 0.12 + 0.15 * sin(PI * s))), 0.76, false);
  }
}

// Leg de combinatoriek vast bij de regelmatige icosaëder. Bij een levende
// phi veranderen de lengten, maar iedere duale rib houdt haar twee buren.
function icoDual() {
  const edges = [], faces = [], dual = [];
  const dist = Math.min(...ico.slice(1).map(p => hypot(...sub(ico[0], p))));
  const adjacent = (i, j) => Math.abs(hypot(...sub(ico[i], ico[j])) - dist) < 1e-8;
  for (let i = 0; i < 12; i++) for (let j = i + 1; j < 12; j++) {
    if (!adjacent(i, j)) continue;
    edges.push([i, j]);
    for (let k = j + 1; k < 12; k++) if (adjacent(i, k) && adjacent(j, k)) faces.push([i, j, k]);
  }
  faces.forEach((f, i) => {
    for (let j = i + 1; j < faces.length; j++) if (f.filter(k => faces[j].includes(k)).length === 2) dual.push([i, j]);
  });
  return {edges, faces, dual};
}
const solids = icoDual();

function beltramiDirection([x, y, z]) {
  const k = 4.2, v = [sin(k * z) + cos(k * y), sin(k * x) + cos(k * z), sin(k * y) + cos(k * x)];
  const norm = hypot(...v);
  return norm < 1e-5 ? null : mul(v, 1 / norm);
}
function integratePrana(j) {
  const z = 1 - 2 * (j + 0.5) / 18, a = j * PI * (3 - sqrt(5)), h = 0.0045;
  let p = polar(0.30 * sqrt(1 - z * z), a, 0.30 * z);
  const points = [p], arc = [0];
  for (let i = 0; i < 128; i++) {
    const k1 = beltramiDirection(p);
    const k2 = k1 && beltramiDirection(add(p, mul(k1, h / 2)));
    const k3 = k2 && beltramiDirection(add(p, mul(k2, h / 2)));
    const k4 = k3 && beltramiDirection(add(p, mul(k3, h)));
    if (!k4) break;
    const next = p.map((v, d) => v + h * (k1[d] + 2 * k2[d] + 2 * k3[d] + k4[d]) / 6);
    arc.push(arc.at(-1) + hypot(...sub(next, p))); points.push(next);
    p = next;
  }
  return {points, arc};
}
const streams = seq(18, integratePrana);
function hanuman(P, t, m) {
  const vertices = icosaVertices(m.phi);
  const centers = solids.faces.map(f => mul(unit(f.map(i => vertices[i]).reduce(add)), 0.70));
  const shell = vertices.map(p => mul(p, 0.91));
  for (const [a, b] of solids.edges) line(P, shell[a], shell[b], 0.82);
  for (const [a, b] of solids.dual) line(P, centers[a], centers[b], 0.59);
  for (const [j, {points, arc}] of streams.entries()) {
    const len = arc.at(-1);
    for (let i = 1; i < points.length; i++) {
      const phase = TAU * ((arc[i] + arc[i - 1]) / (2 * len) - 0.25 * t * m.primeClock + j / 18);
      line(P, points[i - 1], points[i], 0.22 + 0.94 * ((1 + cos(phase)) / 2)**9);
    }
  }
}

function indraNet() {
  const v = seq(6, i => seq(3, j => j === (i >> 1) ? (i % 2 ? 0.52 : -0.52) : 0)), net = [];
  for (let i = 0; i < 6; i++) for (let j = (i | 1) + 1; j < 6; j++) {
    const arc = poincareBoog(v[i], v[j], 16);
    for (let mirror = -1; mirror < 4; mirror++) {
      net.push({points: arc.map(p => mul(mirror < 0 ? p : spiegelPunt(p, mirror), 0.92)), w : mirror < 0 ? 0.58 : 0.32});
    }
  }
  return net;
}
const net = indraNet();
function indra(P, t, m) {
  for (const {points, w} of net) P.poly3(points, w, false);
  const n = sym(m, 5) - 1, steps = Math.min(64, Math.floor(1984 / (2 * n)));
  for (const sign of [-1, 1]) {
    line(P, [0, sign * 0.09, 0], [0, sign * 0.73, 0], 0.95);
    for (let j = 0; j < n; j++) {
      const a = TAU * j / n + 0.12 * t;
      P.poly3(path(steps, s => {
        const r = 0.055 * (1 - s) + 0.20 * sin(PI * s);
        return [r * cos(a), sign * (0.09 + 0.64 * s), r * sin(a)];
      }), 0.85, false);
    }
  }
  for (const y of [-0.07, 0, 0.07]) P.ringBasis(0, y, 0, 0.085, 0, 0, 0, 0, 0.085, 0.79, 48);
  line(P, [0, -0.09, 0], [0, 0.09, 0], 0.76);
}

const gods = new Map(Object.entries({
  brahman, shiva, shakti, vishnu, brahma, kali, ganesha, saraswati,
  lakshmi, surya, krishna, durga, hanuman, indra,
}));
export function bouwGod(id, t, buf, cam = {}, math = {}, opts = {}) {
  const P = makeProjector3D(buf, cam, math, opts);
  gods.get(id)?.(P, t, modelMath(math));
  P.commit();
}
