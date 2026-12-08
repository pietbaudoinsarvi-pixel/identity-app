import { makeProjector3D, PI, TAU, PHI_CONST, CAM_DEFAULTS, MATH_DEFAULTS } from './camera3d.js';

export const TEMPEL_LIJST = [
  { id: 'vastu', naam: 'Vastu Purusha Mandala', kort: '9 × 9 grondveld, marma-knopen en oprijzende garbhagriha' },
  { id: 'kandariya', naam: 'Kandariya Mahadeva', kort: 'Nagara Shekhari: 3 fractale generaties urusringa-spitsen' },
  { id: 'brihadeeswarar', naam: 'Brihadeeswarar Vimana', kort: 'Dravida: getrapte tala-terrassen, hara en 4 gopurams' },
  { id: 'hoysala', naam: 'Keshava Hoysala', kort: 'Vesara: 3 gedraaide ster-schrijnen en Bhuvaneshwari-plafond' },
  { id: 'chandbaori', naam: 'Chand Baori · Bhumija', kort: 'Omgekeerde fractale trappenput met jharokha en waterreflectie' },
  { id: 'mahameru', naam: 'Maha Meru Tempelkosmos', kort: 'Exacte 43-kamer Sri Chakra gevouwen over een 3D-tempelberg' },
  { id: 'angkor', naam: 'Angkor Wat · Meru Quincunx', kort: 'Khmer: 5 lotus-prasat torens, 3 galerijen, kruishof en gracht' },
];

const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
const lerp = (a, b, t) => a + (b - a) * t;
function smoothstep(lo, hi, x) {
  const u = clamp((x - lo) / (hi - lo), 0, 1);
  return u * u * (3 - 2 * u);
}

const SIDE = [[1, 0], [0, 1], [-1, 0], [0, -1]];
const NORMAL = 0, PLAN = 1, RELIEF = 2, CEILING = 3;
// Een regel in een mesh bevat twee XYZ-punten, lijngewicht, hoekfase en zichtgroep.
const STRIDE = 9;
function line(mesh, a, b, weight, group = NORMAL) {
  mesh.push(...a, ...b, weight, Math.atan2(a[1] + b[1], a[0] + b[0]), group);
}
function path(mesh, points, weight, closed = true, group = NORMAL) {
  for (let i = 1; i < points.length; i++) line(mesh, points[i - 1], points[i], weight, group);
  if (closed) line(mesh, points[points.length - 1], points[0], weight, group);
}
function ribs(mesh, a, b, weight, stride = 1, group = NORMAL, offset = 0) {
  for (let i = offset; i < a.length; i += stride) line(mesh, a[i], b[i], weight, group);
}
function liftLoop(plan, x, y, z, r = 1) {
  return plan.map(([px, py]) => [x + px * r, y + py * r, z]);
}
function orbit(n, phase = 0, radius = () => 1) {
  return Array.from({ length: n }, (_, i) => {
    const a = phase + TAU * i / n;
    const r = radius(a, i);
    return [r * Math.cos(a), r * Math.sin(a)];
  });
}
function local(x, y, nx, ny, u, v, z) {
  return [x + nx * v - ny * u, y + ny * v + nx * u, z];
}
function rectangle(x, y, u, v, z, nx = 1, ny = 0) {
  return [
    local(x, y, nx, ny, -u, -v, z), local(x, y, nx, ny, u, -v, z),
    local(x, y, nx, ny, u, v, z), local(x, y, nx, ny, -u, v, z),
  ];
}
function box(mesh, x, y, u, v, z0, z1, weight, nx = 1, ny = 0) {
  const foot = rectangle(x, y, u, v, z0, nx, ny);
  const top = rectangle(x, y, u, v, z1, nx, ny);
  path(mesh, foot, weight);
  path(mesh, top, weight);
  ribs(mesh, foot, top, weight);
}
function peak(mesh, x, y, radius, z, eave, top, weight) {
  const foot = rectangle(x, y, radius, radius, z);
  const roof = rectangle(x, y, radius, radius, eave);
  path(mesh, foot, weight);
  path(mesh, roof, weight);
  ribs(mesh, foot, roof, weight);
  for (const p of roof) line(mesh, p, [x, y, top], weight);
}
function around(mesh, x, y, profile, n, weight, ribStride, phase = 0, group = NORMAL) {
  const plan = orbit(n, phase);
  let prev;
  for (const [z, r] of profile) {
    const current = liftLoop(plan, x, y, z, r);
    path(mesh, current, weight, true, group);
    if (prev) ribs(mesh, prev, current, weight * .68, ribStride, group);
    prev = current;
  }
}
function arch(mesh, point, halfWidth, z, jamb, rise, weight, steps = 4) {
  let prev = point(halfWidth, z + jamb);
  line(mesh, point(halfWidth, z), prev, weight);
  for (let i = 1; i <= steps; i++) {
    const a = PI * i / steps;
    const next = point(halfWidth * Math.cos(a), z + jamb + rise * Math.sin(a));
    line(mesh, prev, next, weight);
    prev = next;
  }
  line(mesh, prev, point(-halfWidth, z), weight);
}
function pack(mesh) {
  return new Float32Array(mesh);
}
function prepare(parts, low, high) {
  const center = (low + high) / 2;
  let radius2 = 0;
  for (const mesh of parts) {
    for (let i = 0; i < mesh.length; i += STRIDE) {
      for (let j = i; j <= i + 3; j += 3) {
        const dz = mesh[j + 2] - center;
        radius2 = Math.max(radius2, mesh[j] ** 2 + mesh[j + 1] ** 2 + dz * dz);
      }
    }
  }
  return { parts, center, halfHeight: (high - low) / 2, radius: Math.sqrt(radius2) };
}

// Vastu Purusha: drie vakbanden rond een open kern.
function vastuField(n) {
  const mesh = [];
  const a = n / 2, c = a - 3;
  const depths = [-.24, -.16, -.09];
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      const x = i + .5 - a, y = j + .5 - a;
      const band = Math.floor(Math.max(Math.abs(x), Math.abs(y)) - c);
      if (band >= 0) box(mesh, x, y, .46, .46, depths[band], 0, [.30, .24, .20][band]);
    }
  }

  const z = .015;
  const marma = new Map();
  for (const v of [-c, 0, c]) {
    line(mesh, [-a, v, z], [a, v, z], .36);
    line(mesh, [v, -a, z], [v, a, z], .36);
    for (const d of [-2 * c, 0, 2 * c]) {
      for (const side of [-1, 1]) {
        for (const [x, y] of [[v, side * (d - v)], [d - side * v, v]]) {
          if (Math.max(Math.abs(x), Math.abs(y)) <= a - .12) marma.set(`${x},${y}`, [x, y]);
        }
      }
    }
  }
  for (const d of [-2 * c, 0, 2 * c]) {
    const x0 = Math.max(-a, d - a), x1 = Math.min(a, d + a);
    for (const side of [-1, 1]) {
      line(mesh, [x0, side * (d - x0), z], [x1, side * (d - x1), z], .27);
    }
  }
  const octagon = orbit(8);
  for (const [x, y] of marma.values()) path(mesh, liftLoop(octagon, x, y, z, .12), .69);

  const outer = c + .32, inner = c + .16;
  const wallMid = (outer + inner) / 2, wallHalf = (outer - inner) / 2;
  for (const [nx, ny] of SIDE.slice(1)) {
    box(mesh, nx * wallMid, ny * wallMid, nx ? inner : outer, wallHalf, 0, 1.30, .57, nx, ny);
  }
  for (const side of [-1, 1]) {
    box(mesh, wallMid, side * (inner + .5) / 2, (inner - .5) / 2, wallHalf, 0, 1.30, .57);
  }
  line(mesh, [0, 0, 0], [0, 0, 3.85], .82, RELIEF);
  return pack(mesh);
}
function vastuGates(n, count) {
  const mesh = [];
  for (let i = 0; i < count; i++) {
    const a = TAU * i / count, nx = Math.cos(a), ny = Math.sin(a);
    const r = n / (2 * Math.max(Math.abs(nx), Math.abs(ny))) + .28;
    const x = r * nx, y = r * ny, w = i * 4 % count === 0 ? .57 : .40;
    for (const side of [-1, 1]) {
      box(mesh, x - ny * side * .29, y + nx * side * .29, .05, .12, 0, .52, w, nx, ny);
    }
    box(mesh, x, y, .34, .12, .52, .64, w, nx, ny);
    if (i * 4 % count === 0) {
      line(mesh, local(x, y, nx, ny, -.24, 0, 0), local(x, y, nx, ny, .24, 0, 0), w);
    }
  }
  return pack(mesh);
}
function vastuRoof(n, depth) {
  const mesh = [];
  const steps = 2 * depth + 5;
  let prev;
  for (let i = 0; i <= steps; i++) {
    const u = i / steps;
    const plan = orbit(32, 0, a => {
      const square = 1 / Math.max(Math.abs(Math.cos(a)), Math.abs(Math.sin(a)));
      const octagon = Math.cos(PI / 8) / Math.cos(a - Math.round(a / (PI / 4)) * PI / 4);
      return lerp(square, octagon, u);
    });
    const r = (n / 2 - 3 + .32) * (1 - u) ** 1.42 + .09 * u;
    const ring = liftLoop(plan, 0, 0, 1.30 + 2.55 * u, r);
    path(mesh, ring, i === 0 ? .67 : .43, true, i === 0 ? NORMAL : RELIEF);
    if (prev) ribs(mesh, prev, ring, .30, 1, RELIEF);
    prev = ring;
  }
  return pack(mesh);
}
function makeVastuScenes() {
  const fields = [vastuField(9), vastuField(8)];
  const roofs = [9, 8].map(n => Array.from({ length: 5 }, (_, i) => vastuRoof(n, i + 1)));
  return Array.from({ length: 33 }, (_, order) => {
    const index = Number(order === 8);
    const gates = vastuGates(9 - index, order || 8);
    return roofs[index].map(roof => prepare([fields[index], gates, roof], -.24, 3.85));
  });
}

// Kandariya: saptaratha of navaratha, met geneste urusringa's op de rekha.
function rathaPlan(nine) {
  const breaks = nine ? [-.62, -.49, -.32, -.16, .16, .32, .49, .62] : [-.58, -.39, -.18, .18, .39, .58];
  const walls = nine ? [.72, .77, .83, .91, 1, .91, .83, .77, .72] : [.72, .80, .89, 1, .89, .80, .72];
  const plan = [];
  for (const [nx, ny] of SIDE) {
    plan.push(local(0, 0, nx, ny, -.72, .72, 0));
    for (let i = 0; i < breaks.length; i++) {
      plan.push(local(0, 0, nx, ny, breaks[i], walls[i], 0));
      plan.push(local(0, 0, nx, ny, breaks[i], walls[i + 1], 0));
    }
  }
  return plan;
}
const rekha = u => 1 - .89 * (.12 * u + .88 * u * u);
function urusringa(mesh, depth, generation, x, y, z, a, b, h) {
  const sides = generation === 1 ? 8 : 4;
  const shape = orbit(sides, a + PI / sides, () => 1 / Math.cos(PI / sides));
  const bands = [0, 7, 4, 2, 1, 1][generation];
  const steps = [0, 12, 5, depth > 3 ? 2 : 3, 1, 1][generation];
  const w = [.0, .46, .31, .23, .16, .12][generation];
  for (let i = 0; i < bands; i++) {
    const u = bands === 1 ? 0 : i / (bands - 1);
    if (generation < 4) path(mesh, liftLoop(shape, x, y, z + h * u, b * rekha(u)), w);
  }
  for (let k = 0; k < (generation < 4 ? 4 : 2); k++) {
    const [dx, dy] = shape[k * sides / 4];
    let prev = [x + dx * b, y + dy * b, z];
    for (let i = 1; i <= steps; i++) {
      const u = i / steps, r = b * rekha(u);
      const next = [x + dx * r, y + dy * r, z + h * u];
      line(mesh, prev, next, w);
      prev = next;
    }
  }
  if (generation === depth) return;
  const u = generation === 1 ? .21 : .24;
  const childB = .44 * b, childH = (generation === 1 ? .48 : .51) * h;
  // De kindrichting ligt op een achthoeksnormaal of op de diagonaal van een vierkant.
  const reach = b * rekha(u) * (sides === 8 ? 1 : Math.SQRT2) - .45 * childB;
  for (const side of [-1, 1]) {
    const direction = a + side * PI / 4;
    urusringa(mesh, depth, generation + 1, x + reach * Math.cos(direction),
      y + reach * Math.sin(direction), z + h * u, direction, childB, childH);
  }
}
function kandariyaTower(nine, depth) {
  const mesh = [];
  const plan = rathaPlan(nine);
  let prev;
  const footZ = [0, .07, .15, .46, .72], footR = [1.16, 1.14, 1.02, 1, 1];
  for (let i = 0; i < footZ.length; i++) {
    const ring = liftLoop(plan, 0, 0, footZ[i], footR[i]);
    path(mesh, ring, i === 0 ? .76 : .53);
    if (prev) ribs(mesh, prev, ring, .37, depth > 3 ? 3 : 2);
    prev = ring;
  }
  for (const u of nine ? [.25, .60, 1] : [.10, .25, .40, .60, .80, 1]) {
    path(mesh, liftLoop(plan, 0, 0, .72 + 2.28 * u, rekha(u)), .49);
  }
  const steps = depth === 5 ? 8 : depth === 4 ? 11 : 16;
  const faceSize = plan.length / 4;
  for (let face = 0; face < 4; face++) {
    for (let k = 0; k < 6; k++) {
      const [x, y] = plan[face * faceSize + k];
      prev = [x, y, .72];
      for (let i = 1; i <= steps; i++) {
        const u = i / steps, r = rekha(u);
        const next = [x * r, y * r, .72 + 2.28 * u];
        line(mesh, prev, next, .46);
        prev = next;
      }
    }
    const [nx, ny] = SIDE[face];
    for (const [u, b, height] of [[.12, .26, .52], [.53, .155, .29]]) {
      const r = rekha(u) - .45 * b;
      urusringa(mesh, depth, 1, r * nx, r * ny, .72 + 2.28 * u, face * PI / 2, b, 2.28 * height);
    }
    for (const u of [.83, .88]) {
      for (const offset of [-.10, 0, .10]) {
        arch(mesh, (s, z) => {
          const r = rekha((z - .72) / 2.28);
          return local(0, 0, nx, ny, (offset + s) * r, r + .007, z);
        }, .032, .72 + 2.28 * u, .008 * 2.28, .025 * 2.28, .22);
      }
    }
  }
  path(mesh, rectangle(0, 0, .28, .28, .15), .42);
  for (const [nx, ny] of SIDE) {
    if (nx !== 1) {
      path(mesh, [local(0, 0, nx, ny, -.28, .28, .15), local(0, 0, nx, ny, .28, .28, .15),
        local(0, 0, nx, ny, .28, .28, .54), local(0, 0, nx, ny, -.28, .28, .54)], .42);
    }
  }
  for (const [x0, x1, z] of [[-.28, -.11, .15], [.11, .28, .15], [-.11, .11, .38]]) {
    path(mesh, [[.28, x0, z], [.28, x1, z], [.28, x1, .54], [.28, x0, .54]], .42);
  }
  line(mesh, [0, 0, .15], [0, 0, 3.44], .58, RELIEF);
  return pack(mesh);
}
function amalaka(mesh, n, profile, w, group = NORMAL) {
  let prev;
  for (const [z, r, fluting] of profile) {
    const plan = orbit(2 * n, 0, (_, i) => r + fluting * (i % 2 === 0 ? 1 : -1));
    const ring = liftLoop(plan, 0, 0, z);
    path(mesh, ring, w, true, group);
    if (prev) ribs(mesh, prev, ring, w * .68, 2, group);
    prev = ring;
  }
}
function kandariyaCrown(n) {
  const mesh = [];
  amalaka(mesh, n, [[3.00, .10, .008], [3.04, .158, .01264], [3.13, .158, .01264],
    [3.19, .084, .00672]], .60);
  around(mesh, 0, 0, [[3.19, .084], [3.24, .104], [3.31, .078], [3.38, .034], [3.44, .012]], 16, .63, 2);
  return pack(mesh);
}
function makeKandariyaScenes() {
  const towers = [false, true].map(nine => Array.from({ length: 5 }, (_, i) => kandariyaTower(nine, i + 1)));
  return Array.from({ length: 33 }, (_, order) => {
    const crown = kandariyaCrown(order || 32);
    return towers[Number(order >= 9)].map(tower => prepare([tower, crown], 0, 3.44));
  });
}

// Dravida: tala's met drie soorten hara-daken, binnen twee muren.
function barrel(mesh, x, y, nx, ny, u, v, z, height, weight, fine = true) {
  path(mesh, rectangle(x, y, u, v, z, nx, ny), weight);
  const steps = fine ? 5 : 3;
  for (const end of [-1, 1]) {
    let prev = local(x, y, nx, ny, end * u, v, z);
    for (let i = 1; i <= steps; i++) {
      const a = PI * i / steps;
      const r = v * Math.cos(a), top = z + height * Math.sin(a);
      const next = local(x, y, nx, ny, end * u, r, top);
      line(mesh, prev, next, weight);
      if (end === 1 && i < steps) line(mesh, next, local(x, y, nx, ny, -u, r, top), weight);
      prev = next;
    }
  }
}
function gopuram(mesh, x, y, nx, ny) {
  for (const side of [-1, 1]) {
    box(mesh, x - ny * .33 * side, y + nx * .33 * side, .15, .21, 0, .42, .53, nx, ny);
  }
  box(mesh, x, y, .48, .21, .42, .54, .53, nx, ny);
  let foot = rectangle(x, y, .48, .21, .54, nx, ny);
  for (let j = 0; j < 9; j++) {
    const z = .54 + .22 * (j + 1), r = 1 - .62 * j / 9;
    const upper = rectangle(x, y, .48 * r * .96, .21 * r * .96, z, nx, ny);
    const next = rectangle(x, y, .48 * (r - .62 / 9), .21 * (r - .62 / 9), z, nx, ny);
    path(mesh, foot, .49);
    ribs(mesh, foot, upper, .36);
    ribs(mesh, upper, next, .38);
    foot = next;
  }
  barrel(mesh, x, y, nx, ny, .48 * .38, .21 * .38, 2.52, .14, .56);
}
function dravidaCourt(mesh) {
  for (const [a, b, top, opening] of [[2.70, 1.90, .25, .20], [3.45, 2.50, .36, .48]]) {
    for (const [nx, ny] of SIDE) {
      const normal = nx ? a : b, tangent = nx ? b : a;
      for (const side of [-1, 1]) {
        const corner = (z) => local(0, 0, nx, ny, side * tangent, normal, z);
        const jamb = (z) => local(0, 0, nx, ny, side * opening, normal, z);
        line(mesh, corner(0), jamb(0), .33);
        line(mesh, corner(top), jamb(top), .44);
        line(mesh, jamb(0), jamb(top), .37);
        if (side === 1) line(mesh, corner(0), corner(top), .37);
      }
      if (a === 3.45) gopuram(mesh, nx * normal, ny * normal, nx, ny);
    }
  }
  path(mesh, rectangle(1.72, 0, .48, .40, 0), .44);
  path(mesh, rectangle(1.72, 0, .48, .40, .56), .49);
  for (let i = -2; i <= 2; i++) {
    for (let j = -1; j <= 1; j++) {
      const x = 1.72 + .16 * i, y = .32 * j;
      const foot = rectangle(x, y, .035, .035, 0), top = rectangle(x, y, .035, .035, .56);
      ribs(mesh, foot, top, .31);
      path(mesh, top, .31);
    }
  }
}
function dravidaTower(count) {
  const mesh = [];
  const z = j => .72 + 3 * (1 - .91 ** j) / (1 - .91 ** count);
  const width = j => .23 + .77 * (1 - j / count) ** 1.08;
  const base = rectangle(0, 0, 1.12, 1.12, 0);
  path(mesh, base, .76);
  ribs(mesh, base, rectangle(0, 0, 1, 1, .72), .49);
  for (let j = 0; j < count; j++) {
    const low = z(j), delta = z(j + 1) - low, b = width(j);
    let prev;
    for (const [v, r] of [[0, 1], [.18, .99], [.72, .97], [1, .97]]) {
      const ring = rectangle(0, 0, b * r, b * r, low + delta * v);
      path(mesh, ring, v === 0 || v === 1 ? .63 : .32);
      if (prev) ribs(mesh, prev, ring, .36);
      prev = ring;
    }
    ribs(mesh, prev, rectangle(0, 0, width(j + 1), width(j + 1), z(j + 1)), .37);
    const fine = j < Math.min(5, 16 - count), hara = low + .20 * delta;
    for (const sx of [-1, 1]) {
      for (const sy of [-1, 1]) {
        peak(mesh, sx * .88 * b, sy * .88 * b, .135 * b, hara,
          hara + .24 * delta, hara + .56 * delta, .28);
      }
    }
    for (const [nx, ny] of SIDE) {
      barrel(mesh, nx * b, ny * b, nx, ny, .22 * b, .12 * b, hara + .16 * delta, .34 * delta, .29, fine);
      for (const side of [-1, 1]) {
        arch(mesh, (s, z) => local(0, 0, nx, ny, side * .43 * b + s, b * 1.012, z),
          .055 * b, hara, .12 * delta, .19 * delta, .23, fine ? 4 : 2);
      }
    }
  }
  return pack(mesh);
}
function dravidaCrown(n) {
  const mesh = [];
  around(mesh, 0, 0, [[3.72, .23], [3.81, .23], [3.95, .28], [4.13, .24], [4.28, .10]], 8, .66, 1, PI / 8);
  around(mesh, 0, 0, [[4.28, .10], [4.36, .13], [4.47, .07], [4.56, .014]],
    n, .66, Math.ceil(n / 8) * (n === 8 ? 2 : 1), PI / 8);
  return pack(mesh);
}
function makeDravidaScenes() {
  const court = [];
  dravidaCourt(court);
  const base = pack(court);
  const towers = [5, 9, 13, 14, 15].map(dravidaTower);
  return Array.from({ length: 33 }, (_, order) => {
    const crown = dravidaCrown(order || 8);
    return towers.map(tower => prepare([base, tower, crown], 0, 4.56));
  });
}

// Hoysala: vereniging van gedraaide vierkanten en een uitgekraagd lotusplafond.
function starPlan(n) {
  const valley = 1 / (Math.cos(PI / n) + Math.sin(PI / n));
  return orbit(2 * n, 0, (_, i) => i % 2 === 0 ? 1 : valley);
}
const STAR_PLANS = Array.from({ length: 9 }, (_, i) => i ? starPlan(i * 4) : null);
const starIndex = order => order ? clamp(Math.round(order / 4), 1, 8) : 4;
function petals(mesh, n, steps, r0, r1, x, y, z, depth, w, group = NORMAL, lift = null) {
  for (let k = 0; k < n; k++) {
    const mid = TAU * k / n;
    const points = Array.from({ length: steps + 1 }, (_, i) => {
      const u = i / steps, wave = Math.sin(PI * u);
      const a = mid + (2 * u - 1) * PI / n, r = lerp(r0, r1, wave);
      const px = x + r * Math.cos(a), py = y + r * Math.sin(a);
      return lift ? lift(px, py) : [px, py, z - depth * wave];
    });
    path(mesh, points, w, false, group);
  }
}
function hoysalaCeiling(mesh) {
  let prev;
  for (let j = 0; j < 9; j++) {
    const a = .60 * .69 ** j, z = .77 + .045 * j, phase = j * PI / 4;
    const current = liftLoop(orbit(4, PI / 4 + phase), .10, 0, z, a * Math.SQRT2);
    path(mesh, current, .46, true, CEILING);
    if (prev) ribs(mesh, prev, current, .28, 1, CEILING);
    prev = current;
  }
  petals(mesh, 16, 10, .13, .39, .10, 0, .98, .08, .68, CEILING);
  petals(mesh, 8, 10, .035, .14, .10, 0, .95, .11, .71, CEILING);
  around(mesh, .10, 0, [[1.13, .030], [1.05, .075], [.97, .062], [.91, .018]],
    32, .62, 2, 0, CEILING);
}
function hoysalaHall(columnSides) {
  const mesh = [];
  box(mesh, .10, 0, .69, .70, 0, .14, .47);
  box(mesh, .10, 0, .69, .70, 1.20, 1.26, .53);
  box(mesh, -.785, 0, .19, .235, .14, .65, .35);
  for (const side of [-1, 1]) box(mesh, .05, side * .795, .225, .19, .14, .65, .35);
  const grid = [-.55, -.22, .22, .55];
  for (let i = 0; i < grid.length; i++) {
    for (let j = 0; j < grid.length; j++) {
      if (i === 0 || j === 0 || i === 3 || j === 3) {
        around(mesh, .10 + grid[i], grid[j], [[.14, .070], [.20, .070], [.27, .042], [.68, .042], [.77, .062]],
          columnSides, .32, columnSides / 4);
      }
    }
  }
  hoysalaCeiling(mesh);
  return pack(mesh);
}
function hoysalaShrines(plan, depth) {
  const mesh = [];
  const roofZ = [.63, .88, 1.11, 1.30], roofR = [1.06, .81, .56, .34];
  for (const [x, y, r] of [[-1.52, 0, .56], [.05, 1.45, .48], [.05, -1.45, .48]]) {
    let prev;
    for (const [z, scale] of [[0, 1.18], [.10, 1.18], [.18, 1.05], [.56, 1], [.63, 1.06]]) {
      const ring = liftLoop(plan, x, y, z, r * scale);
      path(mesh, ring, z === 0 || z === .63 ? .70 : .44);
      if (z === .56) ribs(mesh, prev, ring, .40, 2);
      prev = ring;
    }
    for (let i = 1; i <= depth; i++) {
      const u = 3 * i / depth, j = Math.min(2, Math.floor(u));
      const z = lerp(roofZ[j], roofZ[j + 1], u - j);
      const scale = lerp(roofR[j], roofR[j + 1], u - j);
      const ring = liftLoop(plan, x, y, z, r * scale);
      path(mesh, ring, .57);
      if (i <= 2) ribs(mesh, prev, ring, .44, 2);
      prev = ring;
    }
    if (x < 0) {
      const friezes = 5 - 2 * Math.max(0, depth - 3);
      for (let k = 1; k <= friezes; k++) {
        const u = k / (friezes + 1);
        path(mesh, liftLoop(plan, x, y, lerp(.18, .56, u), r * (lerp(1.05, 1, u) + .03)), .24);
      }
    }
    around(mesh, x, y, [[1.30, .34 * r], [1.38, .26 * r], [1.48, .05 * r]], 12, .68, 3);
  }
  return pack(mesh);
}
function makeHoysalaScenes() {
  const hall = hoysalaHall(12), smallHall = hoysalaHall(8);
  return STAR_PLANS.map((plan, i) => plan && Array.from({ length: 5 }, (_, d) =>
    prepare([hoysalaShrines(plan, d + 1), i >= 7 && d >= 3 ? smallHall : hall], 0, 1.48)));
}

// Chand Baori: drie trapwanden, galerijen aan de noordkant en een spiegelvlak.
const BASIN_Z = -.104 * 13;
const BASIN_HALF = .94 * (1.45 - .079 * 13);
const BASIN_CORNERS = rectangle(0, 0, BASIN_HALF, BASIN_HALF, BASIN_Z);
function wellGallery(mesh, a, z) {
  for (const side of [-1, 1]) box(mesh, side * .75 * a, a + .10, .045, .045, z, z + .16, .43);
  box(mesh, 0, a + .10, .045, .75 * a + .045, z + .16, z + .20, .52);
  for (const i of [-1, 0, 1]) {
    arch(mesh, (s, h) => [i * .50 * a + s, a + .055, h], .045, z + .045, .055, .035, .46);
    const x = i * .57 * a, y = a + .22;
    box(mesh, x, y, .031, .031, z, z + .075, .32);
    const a0 = rectangle(x, y, .042, .042, z + .075), a1 = rectangle(x, y, .034, .034, z + .10);
    path(mesh, a0, .35);
    path(mesh, a1, .35);
    ribs(mesh, a0, a1, .33);
    for (const p of a1) line(mesh, p, [x, y, z + .15], .38);
  }
}
function makeWell(count) {
  const mesh = [], reflection = [];
  const dz = -BASIN_Z / count, da = .079 * 13 / count;
  const full = count > 13 ? 3 : 5, half = count > 13 ? 7 : 11;
  let prev;
  for (let j = 0; j <= count; j++) {
    const a = 1.45 - da * j, z = -dz * j;
    const ring = rectangle(0, 0, a, a, z);
    path(mesh, ring, j === 0 ? .70 : .44);
    if (prev) ribs(mesh, prev, ring, .38);
    prev = ring;
    if (j === count) break;
    if (j % 2 === 0) wellGallery(mesh, a, z);
    for (const face of [0, 2, 3]) {
      const [nx, ny] = SIDE[face];
      for (const side of [-1, 1]) {
        const edge = (v, s, h) => {
          const r = a - da * v;
          return local(0, 0, nx, ny, r * (side * (.65 - .48 * v) + s * .14), r, h);
        };
        for (let k = 0; k < 7; k++) {
          const v = k / 7, u = (k + 1) / 7, top = z - dz * v, next = z - dz * u;
          const left = edge(u, -1, top), right = edge(u, 1, top);
          line(mesh, edge(v, -1, top), left, .24);
          line(mesh, edge(v, 1, top), right, .24);
          if (j < full || (j < half && k % 2 === 0)) line(mesh, left, edge(u, -1, next), .29);
          if (j < full || (j < half && k % 2 !== 0)) line(mesh, right, edge(u, 1, next), .29);
          line(mesh, left, right, .43);
          if (j >= count - 4 && k >= 2) {
            left[2] = right[2] = 2 * BASIN_Z - top;
            line(reflection, left, right, .43 * .15);
          }
        }
      }
    }
  }
  path(mesh, BASIN_CORNERS, .67);
  const scene = prepare([pack(mesh)], BASIN_Z, .20);
  scene.reflection = pack(reflection);
  return scene;
}

// Maha Meru: verdeel Huets negen driehoeken in 142 unieke randen.
const HUET_BINDU_Y = .520610516490960;
const MAP_CENTER_Y = (0.5 - HUET_BINDU_Y) * 1.32;
const HUET_TRIANGLES = [
  [0, .667700000000000, .471037907179454],
  [1, .398122826804229, .489511022941914],
  [.165437787467674, .768727942751789, .324624039363709],
  [.265073995313144, .603341989099629, .162971049731975],
  [.462700000000000, .887036735965963, .260811847471763],
  [.667700000000000, .165437787467674, .233276123872312],
  [.887036735965963, .265073995313144, .357292201769686],
  [.768727942751789, .462700000000000, .159953646412466],
  [.398122826804229, .550934409190493, .113835584897685],
];
function huetEdges() {
  const eps = 1e-10;
  const sides = [], nodes = [];
  function node(x, y) {
    if (!nodes.some(([px, py]) => Math.hypot(x - px, y - py) <= eps)) nodes.push([x, y]);
  }
  for (const [apex, base, half] of HUET_TRIANGLES) {
    const a = [0, apex], b = [-half, base], c = [half, base];
    sides.push([a, b], [b, c], [c, a]);
    node(...a);
    node(...b);
    node(...c);
  }
  for (let i = 0; i < sides.length; i++) {
    const [[ax, ay], [bx, by]] = sides[i], dx = bx - ax, dy = by - ay;
    for (let j = 0; j < i; j++) {
      const [[cx, cy], [ex, ey]] = sides[j], vx = ex - cx, vy = ey - cy;
      const det = dx * vy - dy * vx;
      if (Math.abs(det) <= eps) continue;
      const t = ((cx - ax) * vy - (cy - ay) * vx) / det;
      const u = ((cx - ax) * dy - (cy - ay) * dx) / det;
      if (Math.min(t, u) >= -eps && Math.max(t, u) <= 1 + eps) node(ax + t * dx, ay + t * dy);
    }
  }
  const edges = new Map();
  for (const [[ax, ay], [bx, by]] of sides) {
    const dx = bx - ax, dy = by - ay, length2 = dx * dx + dy * dy;
    const cuts = [];
    for (let id = 0; id < nodes.length; id++) {
      const [x, y] = nodes[id], px = x - ax, py = y - ay;
      const t = (px * dx + py * dy) / length2;
      if (t >= -eps && t <= 1 + eps && Math.abs(px * dy - py * dx) <= eps * Math.sqrt(length2)) {
        cuts.push([t, id]);
      }
    }
    cuts.sort((a, b) => a[0] - b[0]);
    for (let i = 1; i < cuts.length; i++) {
      const a = cuts[i - 1][1], b = cuts[i][1];
      edges.set(Math.min(a, b) * nodes.length + Math.max(a, b), [nodes[a], nodes[b]]);
    }
  }
  if (nodes.length !== 69 || edges.size !== 142) throw new Error('Onvolledige Sri Chakra-constructie');
  return edges.values();
}
const MERU_TOP = 3.48;
const MERU_PROFILE = [
  [0, MERU_TOP], [.026, 3.33], [.057, 3.27], [.085, 3.03], [.13, 2.95], [.30, 2.50], [.50, 1.56],
  [.61, 1], [.638, .92], [.666, .35], [.74, .27], [.80, .15], [.91, .06], [1, 0],
];
function meruHeight(q) {
  for (let i = 1; i < MERU_PROFILE.length; i++) {
    const [a, z0] = MERU_PROFILE[i - 1], [b, z1] = MERU_PROFILE[i];
    if (q <= b) return lerp(z0, z1, (q - a) / (b - a));
  }
  return 0;
}
function meruRadius(q, m) {
  return 1.48 * q * (1 + smoothstep(.66, .93, q) * (1 / m - 1));
}
function meruLift(x, y) {
  const r = Math.hypot(x, y);
  if (r <= 1e-12) return [x, y, MERU_TOP];
  const m = Math.max(Math.abs(x), Math.abs(y)) / r;
  let lo = 0, hi = 1;
  for (let i = 0; i < 32; i++) {
    const q = (lo + hi) / 2;
    if (meruRadius(q, m) < r) lo = q;
    else hi = q;
  }
  return [x, y, meruHeight((lo + hi) / 2)];
}
function meruMap() {
  const mesh = [];
  for (const [[ax, ay], [bx, by]] of huetEdges()) {
    let prev = meruLift(1.32 * ax, 1.32 * (ay - HUET_BINDU_Y));
    for (let i = 1; i <= 3; i++) {
      const u = i / 3;
      const next = meruLift(1.32 * lerp(ax, bx, u), 1.32 * (lerp(ay, by, u) - HUET_BINDU_Y));
      line(mesh, prev, next, .77, PLAN);
      prev = next;
    }
  }
  for (const [i, r] of [.965, 1.025, 1.085].entries()) {
    const ring = orbit(64).map(([x, y]) => meruLift(r * x, MAP_CENTER_Y + r * y));
    path(mesh, ring, .43 - .06 * i, true, PLAN);
  }
  petals(mesh, 8, 12, .685, .775, 0, MAP_CENTER_Y, 0, 0, .51, PLAN, meruLift);
  petals(mesh, 16, 12, .80, .935, 0, MAP_CENTER_Y, 0, 0, .45, PLAN, meruLift);
  for (const [i, a] of [1.17, 1.23, 1.29].entries()) {
    const gate = .10 + .02 * i, neck = .52 * gate, out = .07 + .015 * i;
    for (const [nx, ny] of SIDE) {
      const plan = [[-a, 0], [-neck, 0], [-neck, .45 * out], [-gate, .45 * out], [-gate, out],
        [gate, out], [gate, .45 * out], [neck, .45 * out], [neck, 0], [a, 0]];
      const gatePath = plan.map(([u, v]) => meruLift(nx * (a + v) - ny * u, ny * (a + v) + nx * u));
      path(mesh, gatePath, .51 - i * .06, false, PLAN);
    }
  }
  return pack(mesh);
}
function meruTower(depth) {
  const mesh = [];
  const levels = MERU_PROFILE.slice(1).map(([q]) => q);
  levels.push(...[.18, .40, .57, .86].slice(0, depth - 1));
  levels.sort((a, b) => a - b);
  const circle = orbit(72);
  let prev = Array(72).fill([0, 0, MERU_TOP]);
  for (const q of levels) {
    const z = meruHeight(q);
    const ring = circle.map(([x, y]) => {
      const r = meruRadius(q, Math.max(Math.abs(x), Math.abs(y)));
      return [r * x, r * y, z];
    });
    path(mesh, ring, q >= .61 ? .63 : .53, true, RELIEF);
    ribs(mesh, prev, ring, .35, 3, RELIEF);
    prev = ring;
  }
  return pack(mesh);
}
function makeMeruScenes() {
  const map = meruMap();
  const towers = Array.from({ length: 5 }, (_, i) => meruTower(i + 1));
  return Array.from({ length: 33 }, (_, order) => {
    const mesh = [];
    amalaka(mesh, order || 24, [[3.01, .101, 0], [3.06, .146, .010],
      [3.14, .147, .010], [3.21, .100, 0]], .68, RELIEF);
    const crown = pack(mesh);
    return towers.map(tower => prepare([map, tower, crown], 0, MERU_TOP));
  });
}

// =========================================================================
// 7. ANGKOR WAT · KHMER MERU QUINCUNX (5 Lotus-Prasat torens, 3 galerijen,
//    Preah Poan kruishof, kosmische gracht en westelijke Naga-processieweg)
// =========================================================================
const KHMER_PLAN = [
  [ 1.00, -0.46], [ 1.00,  0.46], [ 0.76,  0.46], [ 0.76,  0.76], [ 0.46,  0.76], [ 0.46,  1.00],
  [-0.46,  1.00], [-0.46,  0.76], [-0.76,  0.76], [-0.76,  0.46], [-1.00,  0.46], [-1.00, -0.46],
  [-0.76, -0.46], [-0.76, -0.76], [-0.46, -0.76], [-0.46, -1.00], [ 0.46, -1.00], [ 0.46, -0.76],
  [ 0.76, -0.76], [ 0.76, -0.46],
];

function angkorPrasat(mesh, cx, cy, zBase, rad, height, tiers, weight) {
  let prev = null;
  for (let i = 0; i <= tiers; i++) {
    const u = i / tiers;
    // Karakteristiek Khmer lotusknop-profiel (bolle schouder die spits toeloopt naar de ratna)
    const rho = u < 0.999 ? Math.max(0.08, Math.pow(1 - Math.pow(u, 1.48), 0.62)) : 0.06;
    const z = zBase + height * u;
    const ring = liftLoop(KHMER_PLAN, cx, cy, z, rad * rho);
    path(mesh, ring, weight * (i === 0 ? 1.1 : (0.95 - 0.25 * u)));
    if (prev) ribs(mesh, prev, ring, weight * 0.56, 2);
    prev = ring;
  }
  // Ratna top-lotusknop
  const apex = [cx, cy, zBase + height * 1.11];
  for (let i = 0; i < prev.length; i += 4) line(mesh, prev[i], apex, weight * 0.92);
}

function angkorGallery(mesh, hx, hy, z0, z1, wallT, weight) {
  path(mesh, rectangle(0, 0, hx, hy, z0), weight * 0.86);
  path(mesh, rectangle(0, 0, hx, hy, z1), weight);
  path(mesh, rectangle(0, 0, hx - wallT, hy - wallT, z0), weight * 0.62);
  path(mesh, rectangle(0, 0, hx - wallT, hy - wallT, z1), weight * 0.78);
  ribs(mesh, rectangle(0, 0, hx, hy, z0), rectangle(0, 0, hx, hy, z1), weight * 0.8);
  // Verhoogde dakrug rondom de galerij
  const ridgeZ = z1 + wallT * 0.82;
  path(mesh, rectangle(0, 0, hx - wallT * 0.5, hy - wallT * 0.5, ridgeZ), weight * 0.88);
  // 4 kardinale Gopura-poorttorens + 4 hoekpaviljoens
  for (const [nx, ny] of SIDE) {
    const gx = nx * hx, gy = ny * hy;
    const isX = Math.abs(nx) > 0.5;
    box(mesh, gx, gy, isX ? wallT * 1.6 : wallT * 0.85, isX ? wallT * 0.85 : wallT * 1.6, z0, z1 + wallT * 1.1, weight * 0.85);
    peak(mesh, gx, gy, wallT * 0.95, z1 + wallT * 1.0, z1 + wallT * 1.5, z1 + wallT * 2.4, weight * 0.76);
  }
  for (const sx of [-1, 1]) {
    for (const sy of [-1, 1]) {
      peak(mesh, sx * hx, sy * hy, wallT * 0.75, z1, z1 + wallT * 0.65, z1 + wallT * 1.55, weight * 0.64);
    }
  }
}

function angkorStair(mesh, nx, ny, rIn, rOut, zLow, zHigh, halfW, steps, weight) {
  for (let i = 0; i <= steps; i++) {
    const u = i / steps;
    const r = lerp(rOut, rIn, u);
    const z = lerp(zLow, zHigh, u);
    line(mesh, local(0, 0, nx, ny, -halfW, r, z), local(0, 0, nx, ny, halfW, r, z), weight * 0.62);
  }
  for (const s of [-halfW, halfW]) {
    line(mesh, local(0, 0, nx, ny, s, rOut, zLow), local(0, 0, nx, ny, s, rIn, zHigh), weight * 0.88);
  }
}

function makeAngkorScene(order, depth) {
  const mesh = [];
  const mainTiers = 4 + depth;
  const subTiers = 3 + Math.min(4, depth);

  // 1. Kosmische gracht (Baray) + westelijke Naga-processieweg (-x is West!)
  path(mesh, rectangle(0, 0, 2.86, 2.32, 0), .44);
  path(mesh, rectangle(0, 0, 2.52, 2.04, 0), .38);
  // Waterrimpels in de gracht
  path(mesh, rectangle(0, 0, 2.70, 2.18, -.02), .22);
  // Westelijke processieweg met dubbele Naga-balustrades
  for (const sy of [-.17, .17]) {
    line(mesh, [-2.86, sy, .04], [-2.08, sy, .04], .72);
    line(mesh, [-2.86, sy, .11], [-2.08, sy, .11], .48);
  }
  for (let k = 0; k <= 6; k++) {
    const x = lerp(-2.82, -2.14, k / 6);
    line(mesh, [x, -.17, .04], [x, .17, .04], .34);
  }
  // Twee heilige bibliotheken (Bannalai) op het westelijke voorplein
  for (const sy of [-.78, .78]) {
    box(mesh, -1.70, sy, .22, .12, 0, .24, .46);
    peak(mesh, -1.70, sy, .14, .24, .32, .48, .40);
  }

  // 2. Derde (buitenste) bas-reliëf galerij
  angkorGallery(mesh, 2.08, 1.68, .02, .28, .12, .54);

  // 3. Tweede (middelste) verhoogde galerij + Preah Poan kruishof aan de westzijde
  box(mesh, 0, 0, 1.38, 1.16, .02, .26, .46);
  angkorGallery(mesh, 1.34, 1.12, .26, .52, .10, .62);
  // Kruisvormige kloosterhof (Preah Poan) tussen westelijke buiten- en middengalerij
  box(mesh, -1.70, 0, .36, .16, .04, .28, .54);
  box(mesh, -1.70, 0, .14, .36, .04, .28, .54);

  // 4. Eerste (hoogste) Bakan-terras + 4 steile kardinale trappen
  box(mesh, 0, 0, .78, .78, .26, .74, .70);
  path(mesh, rectangle(0, 0, .72, .72, .74), .76);
  // Axiale Bakan-kruisgalerijen
  box(mesh, 0, 0, .72, .12, .74, .98, .52);
  box(mesh, 0, 0, .12, .72, .74, .98, .52);
  for (const [nx, ny] of SIDE) {
    angkorStair(mesh, nx, ny, .74, 1.06, .26, .74, .11, 5 + depth, .64);
  }

  // 5. De beroemde Quincunx van 5 Berg-Meru Lotus-Prasat torens (of N omringende toppen via symOverride!)
  angkorPrasat(mesh, 0, 0, .74, .30, 1.92, mainTiers, .86);
  const satCount = order >= 3 ? Math.min(8, order) : 4;
  for (let i = 0; i < satCount; i++) {
    const a = (i / satCount) * TAU + PI / 4;
    const r = satCount === 4 ? 0.62 * Math.SQRT2 : 0.70;
    const sx = satCount === 4 ? Math.sign(Math.cos(a)) * 0.62 : Math.cos(a) * r;
    const sy = satCount === 4 ? Math.sign(Math.sin(a)) * 0.62 : Math.sin(a) * r;
    angkorPrasat(mesh, sx, sy, .74, .19, 1.24, subTiers, .72);
  }

  return prepare([pack(mesh)], 0, 2.88);
}

const ANGKOR_CACHE = new Map();
function getAngkorScene(order, depth) {
  const key = `${order}:${depth}`;
  if (!ANGKOR_CACHE.has(key)) ANGKOR_CACHE.set(key, makeAngkorScene(order, depth));
  return ANGKOR_CACHE.get(key);
}

const VASTU = makeVastuScenes();
const KANDARIYA = makeKandariyaScenes();
const DRAVIDA = makeDravidaScenes();
const HOYSALA = makeHoysalaScenes();
const WELLS = [7, 10, 13, 14, 15].map(makeWell);
const MERU = makeMeruScenes();

function harmonicWeight(angle, p, q, phase) {
  return 1 + .095 * Math.sin(p * angle - phase) + .055 * Math.cos(q * angle + .73 * phase);
}
function modelZ(z, center, halfHeight, vertical, bend, breath) {
  const dz = z - center, top = (z - center + halfHeight) / (2 * halfHeight);
  return (dz + bend * dz * (1 - Math.abs(dz) / halfHeight)) * vertical + breath * top * top;
}
function drawScene(projector, scene, scale, vertical, bend, breath, phase, p, q, viewZ) {
  const relief = 1 - smoothstep(.88, .995, viewZ);
  const plan = .28 + .72 * smoothstep(.45, .98, viewZ);
  const ceiling = .48 + .36 * (1 - smoothstep(0, .90, viewZ)) + .30 * (1 - smoothstep(-.8, .15, viewZ));
  const { center, halfHeight } = scene;
  for (const mesh of scene.parts) {
    for (let i = 0; i < mesh.length; i += STRIDE) {
      const group = mesh[i + 8];
      let weight = mesh[i + 6];
      if (group === PLAN) weight *= plan;
      if (group === RELIEF) weight *= relief;
      if (group === CEILING) weight *= ceiling;
      if (weight <= 1e-4) continue;
      const za = modelZ(mesh[i + 2], center, halfHeight, vertical, bend, breath);
      const zb = modelZ(mesh[i + 5], center, halfHeight, vertical, bend, breath);
      weight *= harmonicWeight(mesh[i + 7], p, q, phase);
      projector.seg3(mesh[i] * scale, mesh[i + 1] * scale, za * scale,
        mesh[i + 3] * scale, mesh[i + 4] * scale, zb * scale, weight);
    }
  }
}

// Clip de virtuele trapneuzen tegen het geprojecteerde watervlak.
const BASIN_SCREEN = new Float64Array(8);
function screenPoint(projector, x, y, z) {
  const view = projector.toView(x, y, z);
  return projector.projView(view[0], view[1], view[2]);
}
function insideBasin(x, y, winding) {
  const s = BASIN_SCREEN;
  for (let edge = 0; edge < 8; edge += 2) {
    const next = (edge + 2) % 8;
    const ex = s[next] - s[edge], ey = s[next + 1] - s[edge + 1];
    if (winding * (ex * (y - s[edge + 1]) - ey * (x - s[edge])) < 1e-9) return false;
  }
  return true;
}
function reflectionEnd(projector, x, y, z, dx, dy, outside, inside, winding) {
  for (let i = 0; i < 16; i++) {
    const mid = (outside + inside) / 2;
    const [px, py] = screenPoint(projector, x + dx * mid, y + dy * mid, z);
    if (insideBasin(px, py, winding)) inside = mid;
    else outside = mid;
  }
  return inside;
}
function drawWellWater(projector, scene, scale, vertical, order, time, p, q, viewZ) {
  const z = (BASIN_Z - scene.center) * vertical * scale;
  const sides = order ? 3 + Math.round((order - 3) * 13 / 29) : 8;
  for (let k = 1; k <= 8; k++) {
    const pulse = .8 + .2 * Math.sin(time * 1.7 - k * .65);
    projector.ringXY(0, 0, z, .04 * k * scale, (.21 + .12 * pulse) * harmonicWeight(k, p, q, time), sides);
  }
  const fade = smoothstep(.02, .38, viewZ);
  if (fade <= 1e-4) return;
  for (let i = 0; i < 4; i++) {
    const [x, y] = screenPoint(projector, BASIN_CORNERS[i][0] * scale, BASIN_CORNERS[i][1] * scale, z);
    BASIN_SCREEN[i * 2] = x;
    BASIN_SCREEN[i * 2 + 1] = y;
  }
  const s = BASIN_SCREEN;
  const winding = Math.sign((s[2] - s[0]) * (s[5] - s[1]) - (s[3] - s[1]) * (s[4] - s[0]));
  if (!winding) return;
  const mesh = scene.reflection;
  for (let i = 0; i < mesh.length; i += STRIDE) {
    const x = mesh[i] * scale, y = mesh[i + 1] * scale;
    const dz = (mesh[i + 2] - scene.center) * vertical * scale;
    const dx = mesh[i + 3] * scale - x, dy = mesh[i + 4] * scale - y;
    const [ax, ay] = screenPoint(projector, x, y, dz);
    const [bx, by] = screenPoint(projector, x + dx, y + dy, dz);
    let lo = 0, hi = 1;
    for (let edge = 0; edge < 8; edge += 2) {
      const next = (edge + 2) % 8;
      const ex = s[next] - s[edge], ey = s[next + 1] - s[edge + 1];
      const a = winding * (ex * (ay - s[edge + 1]) - ey * (ax - s[edge]));
      const b = winding * (ex * (by - s[edge + 1]) - ey * (bx - s[edge]));
      if (a < 0 && b < 0) { hi = -1; break; }
      if (a < 0) lo = Math.max(lo, a / (a - b));
      if (b < 0) hi = Math.min(hi, a / (a - b));
    }
    if (lo >= hi) continue;
    // Zoek de eindpunten opnieuw op de oorspronkelijke 3D-lijn. Kromming en
    // perspectief kunnen de eerste, lineaire schermschatting verschuiven.
    let u = 0, v = 1;
    if (lo > 0 || hi < 1) {
      const mid = (lo + hi) / 2;
      const [px, py] = screenPoint(projector, x + dx * mid, y + dy * mid, dz);
      if (!insideBasin(px, py, winding)) continue;
      if (lo > 0) u = reflectionEnd(projector, x, y, dz, dx, dy, 0, mid, winding);
      if (hi < 1) v = reflectionEnd(projector, x, y, dz, dx, dy, 1, mid, winding);
    }
    const weight = mesh[i + 6] * fade * harmonicWeight(mesh[i + 7], p, q, time);
    projector.seg3(x + dx * u, y + dy * u, dz, x + dx * v, y + dy * v, dz, weight);
  }
}
const MERU_CAMERA = {};
function meruCamera(cam, viewZ) {
  const flat = smoothstep(.985, 1, viewZ);
  if (flat === 0) return cam;
  MERU_CAMERA.yaw = cam.yaw;
  MERU_CAMERA.pitch = cam.pitch;
  MERU_CAMERA.roll = cam.roll;
  MERU_CAMERA.zoom = cam.zoom;
  MERU_CAMERA.persp = (cam.persp ?? CAM_DEFAULTS.persp) * (1 - flat);
  MERU_CAMERA.relief = cam.relief;
  MERU_CAMERA.hyperPlane = cam.hyperPlane;
  return MERU_CAMERA;
}

export function bouwTempel(id, t, buf, cam = CAM_DEFAULTS, math = MATH_DEFAULTS, opts = {}) {
  const depth = clamp(Math.round(math.recursion ?? 3), 1, 5) - 1;
  const order = math.symOverride >= 3 ? clamp(Math.round(math.symOverride), 3, 32) : 0;
  let scene;
  switch (id) {
    case 'vastu': scene = VASTU[order][depth]; break;
    case 'kandariya': scene = KANDARIYA[order][depth]; break;
    case 'brihadeeswarar': scene = DRAVIDA[order][depth]; break;
    case 'hoysala': scene = HOYSALA[starIndex(order)][depth]; break;
    case 'chandbaori': scene = WELLS[depth]; break;
    case 'mahameru': scene = MERU[order][depth]; break;
    case 'angkor': scene = getAngkorScene(order, depth); break;
    default: break;
  }
  const viewZ = Math.cos(cam.pitch || 0) * Math.cos(cam.yaw || 0);
  const projector = makeProjector3D(buf, id === 'mahameru' ? meruCamera(cam, viewZ) : cam, math, opts);
  if (scene) {
    const time = t * (math.primeClock ?? 1);
    const phi = clamp(math.phi ?? PHI_CONST, 1.05, 2.618) / PHI_CONST;
    const vertical = phi ** .58;
    const bend = id === 'vastu' || id === 'kandariya' ? .22 * (phi - 1) : 0;
    const breath = id === 'mahameru' ? .035 * Math.sin(TAU * time / 6.4) : 0;
    const scale = .918 / (scene.radius * Math.max(1, vertical * (1 + Math.abs(bend)))
      + (id === 'mahameru' ? .035 : 0));
    const p = math.harmonicP ?? 3, q = math.harmonicQ ?? 5;
    drawScene(projector, scene, scale, vertical, bend, breath, time * .85, p, q, viewZ);
    if (id === 'chandbaori') drawWellWater(projector, scene, scale, vertical, order, time, p, q, viewZ);
    if (id === 'mahameru') projector.dot3(0, 0, (scene.halfHeight * vertical + breath) * scale, .014, .90);
    if (id === 'angkor') projector.dot3(0, 0, (scene.halfHeight * vertical) * scale, .016, .95);
  }
  projector.commit();
}

const VASTU_OUTER = .61, VASTU_INNER = VASTU_OUTER * 7 / 9;
const VASTU_PERIPHERY = [VASTU_INNER, .55, VASTU_OUTER].map(a => rectangle(0, 0, a, a, 0));
const VASTU_RING_GRID = SIDE.flatMap(([nx, ny]) => Array.from({ length: 8 }, (_, i) => {
  const u = VASTU_OUTER * (2 * (i + 1) / 9 - 1);
  return [local(0, 0, nx, ny, u, VASTU_INNER, 0), local(0, 0, nx, ny, u, VASTU_OUTER, 0)];
}));
const PERIPHERY_DIRECTIONS = Array.from({ length: 33 }, (_, n) => n >= 3 ? orbit(n) : null);
const STAR_PERIPHERY = STAR_PLANS.map(plan => plan && [
  liftLoop(plan, 0, 0, -.046, .77),
  liftLoop(plan, 0, 0, .046, .91),
]);

export function bouwTempelPeriferie(soort, t, buf, cam = CAM_DEFAULTS, math = MATH_DEFAULTS, opts = {}) {
  const projector = makeProjector3D(buf, cam, math, opts);
  const order = math.symOverride >= 3 ? clamp(Math.round(math.symOverride), 3, 32) : 0;
  const phase = t * (math.primeClock ?? 1) * .85;
  const p = math.harmonicP ?? 3, q = math.harmonicQ ?? 5;
  const height = .048 * clamp((math.phi ?? PHI_CONST) / PHI_CONST, .65, 1.62);
  if (soort === 'vastu-ring') {
    projector.poly3(VASTU_PERIPHERY[0], .38);
    projector.poly3(VASTU_PERIPHERY[1], .27);
    projector.poly3(VASTU_PERIPHERY[2], .47);
    for (const [a, b] of VASTU_RING_GRID) projector.seg3(a[0], a[1], a[2], b[0], b[1], b[2], .24);
    projector.ringXY(0, 0, -height, .875, .30, 64);
    projector.ringBasis(0, 0, 0, .912, 0, height, 0, .912, 0, .29, 64);
    const directions = PERIPHERY_DIRECTIONS[order || 8];
    for (let i = 0; i < directions.length; i++) {
      const [x, y] = directions[i], angle = TAU * i / directions.length;
      const r = .55 / Math.max(Math.abs(x), Math.abs(y));
      const w = harmonicWeight(angle, p, q, phase);
      projector.seg3(r * x, r * y, 0, .875 * x, .875 * y, -height, .32 * w);
      projector.dot3(.875 * x, .875 * y, -height, .010, .54 * w);
    }
  } else if (soort === 'hoysala-ster') {
    const rings = STAR_PERIPHERY[starIndex(order)];
    const [inner, outer] = rings;
    projector.poly3(inner, .32);
    projector.poly3(outer, .55);
    for (let i = 0; i < outer.length; i += 2) {
      const a = inner[i], b = outer[i], angle = TAU * i / outer.length;
      const w = harmonicWeight(angle, p, q, phase);
      projector.seg3(a[0], a[1], a[2], b[0], b[1], b[2], .34 * w);
      projector.dot3(b[0], b[1], b[2], .008, .47 * w);
    }
  } else if (soort === 'angkor-ring') {
    // Kosmische gracht, dubbele galerij-omwalling en westelijke Naga-processieweg met open kern
    projector.poly3(rectangle(0, 0, .94, .82, -height), .44);
    projector.poly3(rectangle(0, 0, .84, .73, -height * .5), .36);
    projector.poly3(rectangle(0, 0, .68, .59, 0), .52);
    projector.poly3(rectangle(0, 0, .62, .54, height * .4), .40);
    // Westelijke processieweg
    projector.seg3(-.94, -.07, -height * .5, -.68, -.07, 0, .68);
    projector.seg3(-.94, .07, -height * .5, -.68, .07, 0, .68);
    // 4 kardinale Gopura-accenten + 4 hoektorens
    for (const [nx, ny] of SIDE) {
      const gx = nx * .68, gy = ny * .59;
      const w = harmonicWeight(Math.atan2(gy, gx), p, q, phase);
      projector.dot3(gx, gy, height, .016, .74 * w);
    }
    for (const sx of [-1, 1]) {
      for (const sy of [-1, 1]) {
        const w = harmonicWeight(Math.atan2(sy, sx), p, q, phase);
        projector.dot3(sx * .68, sy * .59, height * .8, .013, .62 * w);
        projector.seg3(sx * .68, sy * .59, 0, sx * .84, sy * .73, -height * .5, .28 * w);
      }
    }
  }
  projector.commit();
}
