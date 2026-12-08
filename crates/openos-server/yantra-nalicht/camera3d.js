// 3D / 4D / ∞D Camera, Niet-Euclidische Ruimtekromming, Wiskundige Basiseenheden & Projectie-Engine
// Backward-compatible met bestaande 5-float segBuf & 4-float cirBuf: schrijft optionele
// diepte-arrays (buf.segDepth [z1,z2] en buf.cirDepth [z]) voor echte WebGL2 DoF en sfeerperspectief.

import { MAX_SEGS, MAX_CIRS } from './yantras-kern.js';

export const PI = Math.PI;
export const TAU = Math.PI * 2;
export const PHI_CONST = (1 + Math.sqrt(5)) * 0.5;
export const GOLDEN_ANGLE_DEG = 137.50776405003785;

// Fundamentele wiskundige basiseenheden (allemaal live aanpasbaar via schuifjes!)
export const MATH_DEFAULTS = {
  symOverride: 0,           // 0 = volg wereld, 3..32 = eigen symmetrie-orde N
  phi: PHI_CONST,           // Verhoudingsconstante (1.05..2.618: √2, φ, √3, 2, e)
  curvature: 0.0,           // Ruimtekromming κ (-1.5 = Hyperbolisch H³, 0 = Euclidisch R³, +1.5 = Sferisch S³)
  dimAlpha: 1.0,            // Dimensie-/spectraalverval exponent α (0.35..2.4)
  harmonicP: 3,             // Harmonische winding/eigenmodus p (1..13)
  harmonicQ: 5,             // Harmonische winding/eigenmodus q (1..17)
  recursion: 3,             // Fractale recursie- en etagediepte k (1..5)
  goldenAngle: GOLDEN_ANGLE_DEG, // Phyllotaxis divergentiehoek ψ (110°..160°)
  primeClock: 1.0,          // Priemklok-vermenigvuldiger ωp (0.2..2.4)
};

// Camera-standaard (ruststand = frontale/top-down Mandala voor 100% compatibiliteit met klassieke 2D yantra's)
export const CAM_DEFAULTS = {
  yaw: 0,                   // Horizontale draaiing (radialen)
  pitch: 0,                 // Verticale kanteling (radialen; 0 = frontaal/Mandala, 0.62 = iso, 1.48 = tempel-top)
  roll: 0,                  // As-rotatie
  zoom: 1.0,                // 0.45 .. 2.8
  persp: 0.55,              // 0 = zuiver orthografisch, 1 = dramatisch groothoekperspectief
  relief: 1.0,              // 0 .. 2.0 diepte-extrusie van 3D-vormen
  dof: 0.28,                // 0 .. 1.0 optische scherptediepte
  focusZ: 0.45,             // 0 .. 1.0 focusvlak in genormaliseerde diepte
  orbitSpeed: 0.0,          // 0 .. 1.0 automatische 3D-baan
  hyperW: 0.0,              // 0 .. 1.0 4D/∞D hypervlak-rotatiesnelheid of -hoek
  hyperPlane: 'xw',         // 'xw' | 'yw' | 'zw'
  dimFlow: false,           // Automatisch door hogere dimensievlakken stromen
};

// Benoemde camerastandpunten voor 3D-tempels, goden en ∞D-ruimtes
export const CAM_PRESETS = {
  mandala:    { yaw: 0.0,   pitch: 0.0,   roll: 0, zoom: 1.0,  persp: 0.12 },
  tempel:     { yaw: 0.0,   pitch: 1.42,  roll: 0, zoom: 1.04, persp: 0.68 },
  iso:        { yaw: 0.68,  pitch: 0.92,  roll: 0, zoom: 1.02, persp: 0.62 },
  kathedraal: { yaw: 0.35,  pitch: -0.98, roll: 0, zoom: 1.15, persp: 0.82 },
  schuin:     { yaw: 0.52,  pitch: 0.52,  roll: 0, zoom: 1.0,  persp: 0.55 },
  reset:      { yaw: 0.0,   pitch: 0.0,   roll: 0, zoom: 1.0,  persp: 0.55, orbitSpeed: 0.0 },
};

// Zorg dat een buffer altijd optionele dieptekanale heeft (zero GC na eerste aanroep)
export function ensureDepthBuffers(buf) {
  if (!buf.segDepth || buf.segDepth.length < MAX_SEGS * 2) {
    buf.segDepth = new Float32Array(MAX_SEGS * 2);
  }
  if (!buf.cirDepth || buf.cirDepth.length < MAX_CIRS) {
    buf.cirDepth = new Float32Array(MAX_CIRS);
  }
  buf.hasDepth = true;
  return buf;
}

export function clearBuffer(buf) {
  buf.segCount = 0;
  buf.cirCount = 0;
  buf.hasDepth = false;
  buf.verloren = 0;
}

// 3x3 rotatiematrix: ondersteunt zowel Y-up (frontale 2D/bol-modellen) als Z-up draaitafel (3D tempels & bloemen)!
export function buildCamMatrix(yaw, pitch, roll = 0, turntable = 'y') {
  const cy = Math.cos(yaw), sy = Math.sin(yaw);
  const cx = Math.cos(pitch), sx = Math.sin(pitch);
  const cz = Math.cos(roll), sz = Math.sin(roll);
  if (turntable === 'z') {
    // Z-up draaitafel: R = Rz(roll) * Rx(-pitch) * Rz(yaw)
    // Bij pitch = 0: zuiver bovenaanzicht (Mandala). Bij pitch > 0: +z (tempelspits!) rijst RECHT OMHOOG naar +y!
    const a00 = cy,  a01 = -sy, a02 = 0;
    const a10 = cx * sy, a11 = cx * cy, a12 = sx;
    const a20 = -sx * sy, a21 = -sx * cy, a22 = cx;
    return [
      cz * a00 - sz * a10,  cz * a01 - sz * a11,  cz * a02 - sz * a12,
      sz * a00 + cz * a10,  sz * a01 + cz * a11,  sz * a02 + cz * a12,
      a20,                  a21,                  a22,
    ];
  }
  // Y-up draaitafel: R = Rz(roll) * Rx(pitch) * Ry(yaw)
  return [
    cz * cy - sz * sx * sy,   -sz * cx,   cz * sy + sz * sx * cy,
    sz * cy + cz * sx * sy,    cz * cx,   sz * sy - cz * sx * cy,
    -cx * sy,                  sx,        cx * cy,
  ];
}

// Niet-Euclidische ruimtekromming op een 3D-punt (x, y, z):
// κ < 0: Hyperbolische Poincaré-bol contractie (H³: r -> tanh(|κ|r)/|κ| met geodetische randverdichting)
// κ > 0: Sferische stereografische projectie vanuit S³ (r -> 2*atan(κr)/κ + z-kromming)
export function applyCurvature(x, y, z, kappa) {
  if (Math.abs(kappa) < 1e-4) return [x, y, z];
  const r2 = x * x + y * y + z * z;
  const r = Math.sqrt(r2);
  if (r < 1e-6) return [x, y, z];
  if (kappa < 0) {
    const k = -kappa;
    const scale = Math.tanh(k * r) / (k * r);
    // Hyperbolische dieptetrechter: rand buigt zacht naar voren zoals een hyperbolisch zadel
    const saddle = 0.14 * k * (x * x - y * y) / (1 + r2);
    return [x * scale * 1.18, y * scale * 1.18, (z * scale + saddle) * 1.12];
  } else {
    const k = kappa;
    // Sferische bolkromming: projecteert Euclidische ruimte op een gekromde 3-sfeer
    const denom = 1 + 0.36 * k * r2;
    const domeZ = (z - 0.28 * k * (x * x + y * y)) / denom;
    const s = (1 + 0.22 * k) / Math.sqrt(denom);
    return [x * s, y * s, domeZ];
  }
}

// 4D/∞D hypervlak-rotatie op een 3D-punt met virtuele 4e coördinaat w
export function applyHyperRot(x, y, z, w, angle, plane = 'xw') {
  if (Math.abs(angle) < 1e-5) return [x, y, z, w];
  const c = Math.cos(angle), s = Math.sin(angle);
  if (plane === 'yw') {
    return [x, y * c - w * s, z, y * s + w * c];
  }
  if (plane === 'zw') {
    return [x, y, z * c - w * s, z * s + w * c];
  }
  return [x * c - w * s, y, z, x * s + w * c];
}

// SU(2) / Beltrami spiraaltorsie (Dirac 720°-riemtruc over hoogte/straal!)
export function applyTorsion(x, y, z, torsionRad) {
  if (Math.abs(torsionRad) < 1e-5) return [x, y, z];
  const r = Math.hypot(x, y);
  // Koppel torsie zowel aan Z-hoogte als aan radiale schil zodat platte én 3D-vormen prachtig meevlechten
  const ang = torsionRad * (0.45 * z + 0.38 * r);
  const c = Math.cos(ang), s = Math.sin(ang);
  return [x * c - y * s, x * s + y * c, z];
}

// Clip een 2D-segment op een veilige guard-rechthoek [-lim, lim] (Liang-Barsky)
function clipGuard2D(x1, y1, z1, x2, y2, z2, lim) {
  let t0 = 0, t1 = 1;
  const dx = x2 - x1, dy = y2 - y1;
  const p = [-dx, dx, -dy, dy];
  const q = [x1 + lim, lim - x1, y1 + lim, lim - y1];
  for (let i = 0; i < 4; i++) {
    if (Math.abs(p[i]) < 1e-12) {
      if (q[i] < 0) return null;
    } else {
      const r = q[i] / p[i];
      if (p[i] < 0) {
        if (r > t1) return null;
        if (r > t0) t0 = r;
      } else {
        if (r < t0) return null;
        if (r < t1) t1 = r;
      }
    }
  }
  return [
    x1 + t0 * dx, y1 + t0 * dy, z1 + t0 * (z2 - z1),
    x1 + t1 * dx, y1 + t1 * dy, z1 + t1 * (z2 - z1),
  ];
}

// Maak een snelle, zero-GC 3D-projector die rechtstreeks in een Nalicht-buffer schrijft
export function makeProjector3D(buf, cam, math, opts = {}) {
  const {
    scale = 1.0,
    weight = 1.0,
    append = false,
    maxSegs = MAX_SEGS,
    maxCirs = MAX_CIRS,
    zOffset = 0.0,
    extraTorsionRad = 0.0,
    hyperAngle = 0.0,
    hyperPlane = cam.hyperPlane || 'xw',
    focalDist = 2.85,
    guardLim = 3.2,
    useRelief = true,
  } = opts;

  ensureDepthBuffers(buf);
  let sc = append ? buf.segCount : 0;
  let cc = append ? buf.cirCount : 0;
  let verloren = append ? (buf.verloren || 0) : 0;
  const seg = buf.segBuf;
  const cir = buf.cirBuf;
  const segD = buf.segDepth;
  const cirD = buf.cirDepth;

  const mat = buildCamMatrix(cam.yaw || 0, cam.pitch || 0, cam.roll || 0, cam.turntable || 'y');
  const m0 = mat[0], m1 = mat[1], m2 = mat[2];
  const m3 = mat[3], m4 = mat[4], m5 = mat[5];
  const m6 = mat[6], m7 = mat[7], m8 = mat[8];

  const zoom = cam.zoom || 1.0;
  const persp = Math.max(0, Math.min(1, cam.persp ?? 0.55));
  const relief = useRelief ? (cam.relief ?? 1.0) : 1.0;
  const kappa = math?.curvature || 0.0;
  const totalTorsion = extraTorsionRad;
  const nearZ = -focalDist + 0.35; // veilige near-plane zodat (focalDist + z) >= 0.35

  // Transformeer één wereldpunt (wx, wy, wz) -> [vx, vy, vz] in kijkruimte
  function toView(wx, wy, wz) {
    let x = wx * scale;
    let y = wy * scale;
    let z = wz * scale * relief + zOffset;

    if (Math.abs(totalTorsion) > 1e-5) {
      const r = Math.hypot(x, y);
      const ang = totalTorsion * (0.45 * z + 0.38 * r);
      const ct = Math.cos(ang), st = Math.sin(ang);
      const tx = x * ct - y * st;
      const ty = x * st + y * ct;
      x = tx; y = ty;
    }

    if (Math.abs(hyperAngle) > 1e-5) {
      // Virtuele 4e dimensie uit gekoppelde radiale/hoogte-norm voor echte binnenstebuiten-omkering
      const w0 = 0.55 * (x * x + y * y + z * z - 0.65);
      const [hx, hy, hz, hw] = applyHyperRot(x, y, z, w0, hyperAngle, hyperPlane);
      const wPersp = 1 / Math.max(0.42, 1.35 - 0.32 * hw);
      x = hx * wPersp;
      y = hy * wPersp;
      z = hz * wPersp;
    }

    if (Math.abs(kappa) > 1e-4) {
      const [kx, ky, kz] = applyCurvature(x, y, z, kappa);
      x = kx; y = ky; z = kz;
    }

    const vx = m0 * x + m1 * y + m2 * z;
    const vy = m3 * x + m4 * y + m5 * z;
    const vz = m6 * x + m7 * y + m8 * z;
    return [vx, vy, vz];
  }

  // Projecteer kijkruimtepunt [vx, vy, vz] -> [sx, sy, zNorm, pFactor]
  function projView(vx, vy, vz) {
    const denom = focalDist - vz;
    const rawP = focalDist / Math.max(0.35, denom);
    const pFactor = (1 - persp) + persp * rawP;
    const sx = vx * pFactor * zoom;
    const sy = vy * pFactor * zoom;
    // Genormaliseerde diepte: 0 = heel dichtbij (voorgrond), 0.5 = midden, 1.0 = ver weg (achtergrond)
    const zNorm = Math.max(0, Math.min(1, 0.5 - vz * 0.32));
    return [sx, sy, zNorm, pFactor];
  }

  function seg3(x1, y1, z1, x2, y2, z2, w = 0.5) {
    if (sc >= maxSegs) { verloren++; return; }
    if (!Number.isFinite(x1) || !Number.isFinite(y1) || !Number.isFinite(z1) ||
        !Number.isFinite(x2) || !Number.isFinite(y2) || !Number.isFinite(z2) ||
        !Number.isFinite(w) || w <= 1e-4) return;

    let [ax, ay, az] = toView(x1, y1, z1);
    let [bx, by, bz] = toView(x2, y2, z2);

    // Near-plane clipping in kijkruimte (camera kijkt vanaf +focalDist richting 0; te dichtbij is vz > focalDist - 0.35)
    const maxV = focalDist - 0.35;
    if (az > maxV && bz > maxV) return;
    if (az > maxV) {
      const t = (maxV - az) / (bz - az);
      ax += t * (bx - ax); ay += t * (by - ay); az = maxV;
    } else if (bz > maxV) {
      const t = (maxV - bz) / (az - bz);
      bx += t * (ax - bx); by += t * (ay - by); bz = maxV;
    }

    const [sx1, sy1, zn1, pf1] = projView(ax, ay, az);
    const [sx2, sy2, zn2, pf2] = projView(bx, by, bz);

    const clipped = clipGuard2D(sx1, sy1, zn1, sx2, sy2, zn2, guardLim);
    if (!clipped) return;

    // Energie-behoud bij sterke perspectief-verkorting: voorkomt uitbijten van verre dichte clusters
    const avgZ = 0.5 * (clipped[2] + clipped[5]);
    const depthFade = 0.42 + 0.68 * (1 - avgZ);
    const pfClamp = Math.min(1.45, Math.max(0.45, 0.5 * (pf1 + pf2)));
    const finalW = w * weight * depthFade * (0.72 + 0.28 * pfClamp);

    const o = sc * 5;
    seg[o]     = clipped[0];
    seg[o + 1] = clipped[1];
    seg[o + 2] = clipped[3];
    seg[o + 3] = clipped[4];
    seg[o + 4] = finalW;

    const d = sc * 2;
    segD[d]     = clipped[2];
    segD[d + 1] = clipped[5];
    sc++;
  }

  // Gesloten of open 3D-polylijn
  function poly3(pts, w = 0.5, closed = true) {
    const n = pts.length;
    if (n < 2) return;
    for (let i = 0; i < n - 1; i++) {
      const a = pts[i], b = pts[i + 1];
      seg3(a[0], a[1], a[2], b[0], b[1], b[2], w);
    }
    if (closed && n > 2) {
      const a = pts[n - 1], b = pts[0];
      seg3(a[0], a[1], a[2], b[0], b[1], b[2], w);
    }
  }

  // Horizontale 3D-cirkel in het XY-vlak op hoogte cz (of getesselleerd in 3D zodat kantelen echte ellipsen geeft!)
  function ringXY(cx, cy, cz, r, w = 0.45, steps = 48, phase = 0) {
    if (r <= 1e-4) return;
    let px = cx + Math.cos(phase) * r;
    let py = cy + Math.sin(phase) * r;
    for (let i = 1; i <= steps; i++) {
      const a = phase + (i / steps) * TAU;
      const nx = cx + Math.cos(a) * r;
      const ny = cy + Math.sin(a) * r;
      seg3(px, py, cz, nx, ny, cz, w);
      px = nx; py = ny;
    }
  }

  // Willekeurig georiënteerde 3D-cirkel via centrum C en twee loodrechte straalvectoren U en V
  function ringBasis(cx, cy, cz, ux, uy, uz, vx, vy, vz, w = 0.45, steps = 40, phase = 0) {
    let c0 = Math.cos(phase), s0 = Math.sin(phase);
    let px = cx + ux * c0 + vx * s0;
    let py = cy + uy * c0 + vy * s0;
    let pz = cz + uz * c0 + vz * s0;
    for (let i = 1; i <= steps; i++) {
      const a = phase + (i / steps) * TAU;
      const ca = Math.cos(a), sa = Math.sin(a);
      const nx = cx + ux * ca + vx * sa;
      const ny = cy + uy * ca + vy * sa;
      const nz = cz + uz * ca + vz * sa;
      seg3(px, py, pz, nx, ny, nz, w);
      px = nx; py = ny; pz = nz;
    }
  }

  // 3D lichtknooppunt (Bindu / juweel / ster) als geprojecteerde cirkel met diepte
  function dot3(x, y, z, r = 0.018, w = 0.8) {
    if (cc >= maxCirs) { verloren++; return; }
    if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z) || !Number.isFinite(r) || r <= 0) return;
    const [vx, vy, vz] = toView(x, y, z);
    if (vz > focalDist - 0.35) return;
    const [sx, sy, zn, pf] = projView(vx, vy, vz);
    if (Math.abs(sx) > guardLim || Math.abs(sy) > guardLim) return;
    const sr = Math.max(0.002, Math.min(0.45, r * scale * pf * zoom));
    const depthFade = 0.45 + 0.65 * (1 - zn);
    const o = cc * 4;
    cir[o] = sx; cir[o + 1] = sy; cir[o + 2] = sr; cir[o + 3] = w * weight * depthFade;
    cirD[cc] = zn;
    cc++;
  }

  function commit() {
    buf.segCount = sc;
    buf.cirCount = cc;
    buf.verloren = verloren;
  }

  return { seg3, poly3, ringXY, ringBasis, dot3, commit, toView, projView };
}

// Tilt bestaande 2D-buffers (24 Yantra's, Sefirot, I Tjing, Sri Yantra, Girih, Indra's Net)
// naar echte 3D-ruimte zodat OOK zij meedraaien, krommen (κ), torderen en DoF krijgen!
export function lift2DBufferTo3D(srcBuf, dstBuf, cam, math, opts = {}) {
  const {
    zPlane = 0.0,
    domeLift = 0.0,
    scale = 1.0,
    weight = 1.0,
    append = false,
    extraTorsionRad = 0.0,
    hyperAngle = 0.0,
    radialInnerMask = 0.0, // >0: onderdrukt segmenten binnen deze straal (open kern voor Periferie!)
  } = opts;

  const isFlatIdentity =
    Math.abs(cam.yaw || 0) < 1e-4 &&
    Math.abs(cam.pitch || 0) < 1e-4 &&
    Math.abs(cam.roll || 0) < 1e-4 &&
    Math.abs((cam.zoom || 1) - 1) < 1e-4 &&
    Math.abs(math?.curvature || 0) < 1e-4 &&
    Math.abs(extraTorsionRad) < 1e-5 &&
    Math.abs(hyperAngle) < 1e-5 &&
    Math.abs(domeLift) < 1e-4 &&
    radialInnerMask <= 0 &&
    !append &&
    scale === 1.0 &&
    weight === 1.0;

  if (isFlatIdentity) {
    // Supersnel copy-pad in vlakke ruststand met uniforme laagdiepte
    ensureDepthBuffers(dstBuf);
    dstBuf.segBuf.set(srcBuf.segBuf.subarray(0, srcBuf.segCount * 5));
    dstBuf.cirBuf.set(srcBuf.cirBuf.subarray(0, srcBuf.cirCount * 4));
    dstBuf.segCount = srcBuf.segCount;
    dstBuf.cirCount = srcBuf.cirCount;
    const zn = Math.max(0, Math.min(1, 0.5 - zPlane * 0.32));
    dstBuf.segDepth.fill(zn, 0, srcBuf.segCount * 2);
    dstBuf.cirDepth.fill(zn, 0, srcBuf.cirCount);
    return;
  }

  const P = makeProjector3D(dstBuf, cam, math, {
    scale,
    weight,
    append,
    zOffset: zPlane,
    extraTorsionRad,
    hyperAngle,
    hyperPlane: cam.hyperPlane || 'xw',
  });

  const s = srcBuf.segBuf;
  for (let i = 0; i < srcBuf.segCount; i++) {
    const o = i * 5;
    const x1 = s[o], y1 = s[o + 1], x2 = s[o + 2], y2 = s[o + 3];
    let w = s[o + 4];
    if (radialInnerMask > 0) {
      const mr = Math.hypot(0.5 * (x1 + x2), 0.5 * (y1 + y2));
      if (mr < radialInnerMask * 0.72) continue;
      if (mr < radialInnerMask) {
        const u = (mr - radialInnerMask * 0.72) / (radialInnerMask * 0.28);
        w *= u * u * (3 - 2 * u);
      }
    }
    const z1 = domeLift * (1 - Math.min(1.5, x1 * x1 + y1 * y1));
    const z2 = domeLift * (1 - Math.min(1.5, x2 * x2 + y2 * y2));
    P.seg3(x1, y1, z1, x2, y2, z2, w);
  }

  const c = srcBuf.cirBuf;
  const tilted = Math.abs(cam.pitch || 0) > 0.08 || Math.abs(cam.yaw || 0) > 0.08 ||
                 Math.abs(math?.curvature || 0) > 0.04 || Math.abs(extraTorsionRad) > 0.04 || Math.abs(hyperAngle) > 0.04;
  for (let i = 0; i < srcBuf.cirCount; i++) {
    const o = i * 4;
    const cx = c[o], cy = c[o + 1], r = c[o + 2];
    let w = c[o + 3];
    if (radialInnerMask > 0) {
      const cr = Math.hypot(cx, cy) + r * 0.5;
      if (cr < radialInnerMask * 0.75) continue;
    }
    const cz = domeLift * (1 - Math.min(1.5, cx * cx + cy * cy));
    if (tilted && r > 0.045) {
      const steps = Math.max(18, Math.min(56, Math.round(r * 52)));
      P.ringXY(cx, cy, cz, r, w * 0.86, steps);
    } else {
      P.dot3(cx, cy, cz, r, w);
    }
  }

  P.commit();
}
