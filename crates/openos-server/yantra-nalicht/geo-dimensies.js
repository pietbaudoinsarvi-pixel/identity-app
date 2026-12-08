import { makeProjector3D, MATH_DEFAULTS, PI, TAU } from './camera3d.js';

export const DIMENSIE_LIJST = [
  { id: 'hilbert', naam: 'Hilbert-Sfeer H∞', kort: 'ℓ²(ℂ) spectrale geodeten, priemwortel-rotaties en Lévy-evenaar' },
  { id: 'aleph', naam: 'Aleph-Toren ℵ₀', kort: 'Transfiniete Q_n hyperkubus-keten met oneindige Coxeter-Petrie zoom' },
  { id: 'hopf', naam: 'Hopf-Toren CP∞', kort: 'Geneste S²ᵐ⁺¹ → CPᵐ vezels in een Kleïniaanse Poincaré-spiegelbol' },
];

const { sin, cos, sqrt } = Math;
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
const series = (n, fn) => Array.from({ length: n }, (_, j) => fn(j));

// De twee catalogi gebruiken dezelfde eenheden als de schuifregelaars.
export function modelMath(input = {}) {
  const value = (key, lo, hi) => clamp(Number.isFinite(input?.[key]) ? input[key] : MATH_DEFAULTS[key], lo, hi);
  return {
    phi: value('phi', 1.05, 2.618), dimAlpha: value('dimAlpha', 0.35, 2.4),
    recursion: Math.round(value('recursion', 1, 5)), primeClock: value('primeClock', 0.2, 2.4),
    harmonicP: Math.round(value('harmonicP', 1, 13)), harmonicQ: Math.round(value('harmonicQ', 1, 17)),
    symOverride: Math.round(value('symOverride', 0, 32)), goldenAngle: value('goldenAngle', 110, 160),
  };
}

const primeRoots = [];
for (let p = 2; primeRoots.length < 64; p++) {
  let prime = true;
  for (let d = 2; d * d <= p; d++) {
    if (p % d === 0) { prime = false; break; }
  }
  if (prime) primeRoots.push(sqrt(p));
}

function givens(row, start, angle) {
  const c = cos(angle), s = sin(angle);
  for (let k = start; k + 1 < row.length; k += 2) {
    const x = row[k], y = row[k + 1];
    row[k] = c * x - s * y;
    row[k + 1] = s * x + c * y;
  }
}

function adjoint(row) {
  givens(row, 1, 0.23);
  givens(row, 0, -0.31);
  return row;
}

function normalize(row) {
  const norm = Math.hypot(...row);
  return row.map(x => x / norm);
}

// <b,GDRG*x> = <G*b,DRG*x>. Beide vaste basiswissels kunnen vooraf.
function hilbertBasis(n) {
  const b = normalize(series(n, k => 1 / (k + 1)));
  const signed = b.map((v, k) => k % 2 ? v : -v);
  const overlap = signed.reduce((v, x, k) => v + x * b[k], 0);
  const g = normalize(signed.map((x, k) => x - overlap * b[k]));
  const amp = normalize(series(n, k => (k + 1) ** -0.8));
  const paths = series(24, j => {
    const phase = k => TAU * j * (k + 1) / 24;
    return [adjoint(amp.map((a, k) => a * cos(phase(k)))), adjoint(amp.map((a, k) => a * sin(phase(k))))];
  });
  return { b: adjoint(b), g: adjoint(g), paths };
}

const bases = new Map([32, 48, 64].map(n => [n, hilbertBasis(n)]));
const latitudeCache = new Map();
function levyLatitudes(n) {
  if (latitudeCache.has(n)) return latitudeCache.get(n);
  // z = sin(theta) geeft cos(theta)^(N-2) dtheta. Integreer via de
  // reductieformule voor even machten en keer de monotone CDF om.
  function integral(theta) {
    const c = cos(theta);
    let term = sin(theta) * c, sum = theta;
    for (let k = 2; k <= n - 2; k += 2) {
      sum = (term + (k - 1) * sum) / k;
      term *= c * c;
    }
    return sum;
  }
  const half = integral(PI / 2);
  const upper = series(12, j => {
    const target = half * (j + 0.5) / 12;
    let lo = 0, hi = PI / 2;
    for (let k = 0; k < 44; k++) {
      const mid = (lo + hi) / 2;
      if (integral(mid) < target) lo = mid;
      else hi = mid;
    }
    return sin((hi + lo) / 2);
  });
  const result = [...upper.map(x => -x).reverse(), ...upper];
  latitudeCache.set(n, result);
  return result;
}

function hilbert(P, t, m) {
  const n = m.recursion <= 2 ? 32 : m.recursion <= 4 ? 48 : 64;
  const { b, g, paths } = bases.get(n);
  const clock = 0.12 * t * m.primeClock;
  const decay = series(n, k => (k + 1) ** -m.dimAlpha);
  const cr = decay.map((d, k) => d * cos(clock * primeRoots[k]));
  const ci = decay.map((d, k) => d * sin(clock * primeRoots[k]));
  for (const [j, [re, im]] of paths.entries()) {
    let br = 0, bi = 0, gr = 0, gi = 0;
    for (let k = 0; k < n; k++) {
      const x = re[k] * cr[k] - im[k] * ci[k], y = re[k] * ci[k] + im[k] * cr[k];
      br += b[k] * x; bi += b[k] * y; gr += g[k] * x; gi += g[k] * y;
    }
    let prev = [0.90 * br, 0.90 * bi, 0.90 * gr];
    for (let i = 1; i <= 80; i++) {
      const u = TAU * i / 80, c = 0.90 * cos(u), s = 0.90 * sin(u);
      const next = [c * br - s * bi, c * bi + s * br, c * gr - s * gi];
      const wave = cos(m.harmonicP * (u - PI / 80) - 0.16 * m.harmonicQ * t - TAU * j / 24);
      P.seg3(...prev, ...next, 0.35 + 0.65 * ((1 + wave) / 2) ** 4);
      prev = next;
    }
  }
  const level = ((m.recursion - 1) / 4 + (m.dimAlpha - 0.35) / 2.05) / 2;
  const dimension = 2 * Math.round(8 * 2 ** (4 * level));
  for (const [j, z] of levyLatitudes(dimension).entries()) {
    const latitude = sqrt(1 - z * z), r = 0.82 * latitude, a = TAU * j / 24;
    P.ringXY(0, 0, 0.82 * z, r, 0.21, 48);
    for (const sign of [-1, 1]) {
      const c = sign * cos(a), s = sign * sin(a);
      const center = [r * c, r * s, 0.82 * z];
      P.poly3(series(3, k => {
        const u = 0.010 * cos(TAU * k / 3), v = 0.010 * sin(TAU * k / 3);
        return [center[0] - u * s - v * z * c, center[1] + u * c - v * z * s, center[2] + v * latitude];
      }), 0.58);
      P.dot3(...center, 0.004, 0.65);
    }
  }
}

function cubeTopology(n) {
  const crown = new Set(), edges = [];
  let bits = 0;
  for (let j = 0; j < 2 * n; j++) {
    const axis = j % n, other = bits ^ (1 << axis);
    crown.add(Math.min(bits, other) * n + axis);
    bits = other;
  }
  for (let b = 0; b < 2 ** n; b++) {
    for (let j = 0; j < n; j++) {
      if (!(b & (1 << j))) edges.push([b, b | (1 << j), crown.has(b * n + j)]);
    }
  }
  return edges;
}
const cubes = new Map(series(6, j => [j + 3, cubeTopology(j + 3)]));

// Knip uitsluitend de zichtbare koorde van een uitzoomende rib af.
function ballSegment(P, a, b, weight) {
  const r2 = 0.92 ** 2, aa = a.reduce((v, x) => v + x * x, 0);
  if (aa <= r2 && b.reduce((v, x) => v + x * x, 0) <= r2) {
    P.seg3(...a, ...b, weight);
    return;
  }
  const d = b.map((x, i) => x - a[i]), dd = d.reduce((v, x) => v + x * x, 0);
  const ad = a.reduce((v, x, i) => v + x * d[i], 0), disc = ad * ad - dd * (aa - r2);
  if (disc <= 0 || !dd) return;
  const lo = Math.max(0, (-ad - sqrt(disc)) / dd), hi = Math.min(1, (-ad + sqrt(disc)) / dd);
  if (lo < hi) P.seg3(...a.map((x, i) => x + lo * d[i]), ...a.map((x, i) => x + hi * d[i]), weight);
}

function aleph(P, t, m) {
  const tau = t / 6.5, center = Math.floor(tau), fraction = tau - center;
  const rank = 5 + m.recursion + Math.log2(m.phi / MATH_DEFAULTS.phi) + Math.log2(m.dimAlpha);
  const n = m.symOverride >= 3 ? Math.min(8, m.symOverride) : clamp(Math.round(rank), 3, 8);
  const width = Math.min(1.5, 1 + 0.16 * (m.recursion - 1) + 0.18 * m.dimAlpha);
  for (let offset = -1; offset <= 2; offset++) {
    const age = fraction - offset;
    if (Math.abs(age) >= width) continue;
    const k = center + offset, s = 2 ** age;
    const f = clamp((width - Math.abs(age)) / 0.35, 0, 1), w = f * f * (3 - 2 * f);
    // Globale as nu(k+j), met nulbits buiten het venster. Een niveau
    // behoudt zijn eigen oriëntatie aan beide kanten van een zoomovergang.
    const first = k + Math.max(0, m.symOverride - 8);
    const axisId = j => j >= 0 ? 2 * j + 1 : -2 * j;
    const delta = 0.25 * sin(Math.SQRT2 * axisId(first)) + 0.15 * (m.dimAlpha - 1);
    const phase = (m.phi - MATH_DEFAULTS.phi) * axisId(first);
    const axes = series(n, j => {
      const u = PI * j / n, h = s * 0.78 * Math.SQRT2 / n;
      return [h * cos(u + phase), h * sin(u + phase), h * cos(3 * u + delta)];
    });
    const vertices = series(2 ** n, bits => {
      const p = [0, 0, 0];
      for (let j = 0; j < n; j++) {
        const sign = bits & (1 << j) ? 1 : -1;
        for (let d = 0; d < 3; d++) p[d] += sign * axes[j][d];
      }
      return p;
    });
    for (const [a, b, bright] of cubes.get(n)) ballSegment(P, vertices[a], vertices[b], w * (bright ? 1 : 0.18));
    const poles = axes.flatMap(v => [-1, 1].map(sign => v.map(x => x * sign * sqrt(n))));
    for (let i = 0; i < poles.length; i++) {
      for (let j = (i | 1) + 1; j < poles.length; j++) ballSegment(P, poles[i], poles[j], w * 0.38);
    }
  }
}

const mirrorDistance = 1.28, rho2 = mirrorDistance ** 2 - 1;
const mirrors = [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]]
  .map(v => v.map(x => x * mirrorDistance / sqrt(3)));

export function spiegelPunt(p, index) {
  const c = mirrors[index], d = p.map((x, i) => x - c[i]);
  const factor = rho2 / d.reduce((sum, x) => sum + x * x, 0);
  return c.map((x, i) => x + factor * d[i]);
}

// Hyperboloïde-interpolatie in de eenheidsbol, vóór schaling naar wereldruimte.
export function poincareBoog(a, b, steps) {
  function lift(p) {
    const r2 = p.reduce((v, x) => v + x * x, 0);
    return [(1 + r2) / (1 - r2), ...p.map(x => 2 * x / (1 - r2))];
  }
  const x = lift(a), y = lift(b);
  const d = Math.acosh(Math.max(1, x[0] * y[0] - x[1] * y[1] - x[2] * y[2] - x[3] * y[3]));
  return series(steps + 1, j => {
    const u = j / steps;
    if (d < 1e-6) return a.map((v, i) => v + u * (b[i] - v));
    const l = Math.sinh((1 - u) * d), r = Math.sinh(u * d), w = Math.sinh(d) + l * x[0] + r * y[0];
    return a.map((_, i) => (l * x[i + 1] + r * y[i + 1]) / w);
  });
}

function fibre(m, theta, u) {
  const a = cos(0.68), b = sin(0.68) / sqrt(m);
  const f = 0.28 / (Math.hypot(a, b) - b * sin(u + theta));
  return [f * a * cos(u), f * a * sin(u), f * b * cos(u + theta)];
}

const world = p => p.map(x => 0.91 * x);
const mirrorTree = [];
function buildMirrors(word, parent) {
  if (word.length === 3) return;
  for (let i = 0; i < 4; i++) {
    if (i === word.at(-1)) continue;
    const next = [...word, i];
    // Append rechts: het kind blijft binnen de spiegelkamer van de ouder.
    const invert = p => next.reduceRight((v, index) => spiegelPunt(v, index), p);
    const center = invert([0, 0, 0]);
    mirrorTree.push({
      depth: next.length,
      ring: series(24, j => world(invert(fibre(1, 0.18, TAU * j / 24)))),
      link: poincareBoog(parent, center, 8).map(world),
    });
    buildMirrors(next, center);
  }
}
buildMirrors([], [0, 0, 0]);

// Elke spiegelsfeer tonen we met haar randcirkel en twee meridianen
// binnen de Poincaré-bol. De raakvlakken bij de rand staan loodrecht.
function mirrorCaps() {
  return mirrors.map(c => {
    const n = c.map(x => x / mirrorDistance), h = Math.hypot(n[0], n[1]);
    const u = [-n[1] / h, n[0] / h, 0], v = [-n[2] * u[1], n[2] * u[0], h];
    const rho = sqrt(rho2), angle = Math.acos(rho / mirrorDistance);
    const arc = axis => series(17, j => {
      const a = angle * (j / 8 - 1);
      return world(c.map((x, k) => x + rho * (-cos(a) * n[k] + sin(a) * axis[k])));
    });
    return { center: world(n.map(x => x / mirrorDistance)),
      u: world(u.map(x => x * rho / mirrorDistance)), v: world(v.map(x => x * rho / mirrorDistance)),
      arcs: [arc(u), arc(v)] };
  });
}
const caps = mirrorCaps();

let lastFibreCount, centralFibres;
function hopf(P, t, m) {
  const count = m.symOverride >= 3 ? m.symOverride : 10;
  if (count !== lastFibreCount) {
    const steps = Math.min(56, Math.floor(1420 / (3 * count)));
    centralFibres = [1, 2, 3].flatMap(stage => series(count, j => {
      const theta = TAU * j / count + 0.18 * stage;
      return { stage, theta, points: series(steps, i => world(fibre(stage, theta, TAU * i / steps))) };
    }));
    lastFibreCount = count;
  }
  for (const { stage, theta, points } of centralFibres) {
    P.poly3(points, 0.35 + 0.11 * stage);
    P.dot3(...world(fibre(stage, theta, 0.4 * t * m.primeClock + theta)), 0.009, 0.9);
  }
  for (const cap of caps) {
    P.ringBasis(...cap.center, ...cap.u, ...cap.v, 0.26, 40);
    for (const arc of cap.arcs) P.poly3(arc, 0.20, false);
  }
  for (const node of mirrorTree) {
    if (node.depth > m.recursion) continue;
    P.poly3(node.ring, 0.75 / node.depth);
    P.poly3(node.link, 0.45 / node.depth, false);
  }
}

const dimensions = new Map(Object.entries({ hilbert, aleph, hopf }));
export function bouwDimensie(id, t, buf, cam = {}, math = {}, opts = {}) {
  const P = makeProjector3D(buf, cam, math, opts);
  dimensions.get(id)?.(P, t, modelMath(math));
  P.commit();
}
