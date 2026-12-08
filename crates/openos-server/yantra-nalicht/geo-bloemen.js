// Hogere-Dimensionale Bloemen (4D / 5D / 6D / ∞D Botanische Heilige Geometrie)
// 1. 4D Clifford-Lotus (S¹×S¹ ⊂ S³: binnenstebuiten bloeiende 4D-lotus)
// 2. Hyper-Orchidee (Zygomorfe Enneper negatieve-kromming labellum in C²)
// 3. Calabi-Yau Roos (Holomorfe Fermat-bladen z₁ⁿ + z₂ⁿ = 1 in C²)
// 4. 4D Zonnebloem · Parastichy (Hypersferische Vogel-phyllotaxis met 8/13/21 Fibonacci-spiralen)
// 5. Hyperbolische Passiebloem (5D Passiflora: 10 tepalen, 48 corona-filamenten, 5 meeldraden, 3 stempels)
// 6. ∞D Kristal-Dahlia (Spectraal vervallende priemklok-dahlia met negatieve krommingsplooien)

import { PI, TAU, PHI_CONST, makeProjector3D } from './camera3d.js';

export const BLOEMEN_LIJST = [
  { id: 'lotus4d',    naam: '4D Clifford-Lotus',      kort: 'Bloeit binnenstebuiten op de 4D Clifford-torus in S³' },
  { id: 'orchidee',   naam: 'Hyper-Orchidee C²',      kort: 'Zygomorfe Enneper negatieve-kromming bladen en spiegelkolom' },
  { id: 'roos-cy',    naam: 'Calabi-Yau Roos',        kort: '6D holomorfe rozenbladen uit z₁ⁿ + z₂ⁿ = 1 in complexe ruimte' },
  { id: 'zonnebloem', naam: '4D Zonnebloem',          kort: 'Hypersferische phyllotaxis met 8/13/21 Fibonacci-parastichy' },
  { id: 'passie',     naam: '5D Passiebloem',         kort: 'Passiflora: 10 tepalen, 48 hyperbolische corona-draden en stamper' },
  { id: 'dahlia-inf', naam: '∞D Kristal-Dahlia',      kort: 'Oneindig-dimensionale spectrale dahlia met priemklok-plooien' },
];

const PRIMES = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];

// Stereografische projectie van 4D-punt (x, y, z, w) na twee isokliene 4D-vlakrotaties
function rotProj4D(x, y, z, w, aXW, aYZ, d4 = 2.65) {
  const c1 = Math.cos(aXW), s1 = Math.sin(aXW);
  const c2 = Math.cos(aYZ), s2 = Math.sin(aYZ);
  const rx = x * c1 - w * s1;
  const rw = x * s1 + w * c1;
  const ry = y * c2 - z * s2;
  const rz = y * s2 + z * c2;
  const denom = Math.max(0.45, d4 - rw);
  const k = d4 / denom;
  return [rx * k, ry * k, rz * k];
}

// Complexe macht (r * e^(i*theta))^(p)
function cPow(re, im, p) {
  const r = Math.hypot(re, im);
  if (r < 1e-9) return [0, 0];
  const th = Math.atan2(im, re);
  const rp = Math.pow(r, p);
  return [rp * Math.cos(th * p), rp * Math.sin(th * p)];
}

// =========================================================================
// 1. 4D CLIFFORD-LOTUS (Bloeit continu binnenstebuiten door S³!)
// =========================================================================
function bouwLotus4D(t, P, math) {
  const phiRatio = (math.phi || PHI_CONST) / PHI_CONST;
  const baseN = math.symOverride >= 3 ? Math.min(20, math.symOverride) : 12;
  const tiers = Math.max(2, Math.min(5, math.recursion || 3));
  const aXW = t * 0.24;
  const aYZ = 0.35 + 0.18 * Math.sin(t * 0.19);
  const hp = math.harmonicP || 3;

  // 4D Clifford-torus bloemkroon: elk blad leeft in S³ met (theta1, theta2)
  for (let tier = 0; tier < tiers; tier++) {
    const nPetals = Math.max(5, Math.round(baseN * (0.65 + 0.22 * tier)));
    const etaBase = 0.42 + (tier / Math.max(1, tiers)) * 0.58;
    const petalLen = (0.34 + 0.15 * tier) * Math.min(1.35, Math.max(0.7, phiRatio));
    const phaseOff = tier * (PI / nPetals) + t * 0.06 * (tier % 2 === 0 ? 1 : -1);
    const steps = 16;

    for (let i = 0; i < nPetals; i++) {
      const ang0 = (i / nPetals) * TAU + phaseOff;
      const wBlade = (0.54 - tier * 0.06) * (0.85 + 0.15 * Math.sin(t * 1.1 + i * hp * 0.3));
      const leftPts = [];
      const rightPts = [];
      const spinePts = [];

      for (let sIdx = 0; sIdx <= steps; sIdx++) {
        const s = sIdx / steps;
        const arch = Math.sin(s * PI);
        // Negatieve kromming aan de bladrand (zachte 4D golf)
        const ruffle = 0.09 * Math.sin(s * PI * hp + t * 0.8 + i) * s;
        const eta = etaBase + s * petalLen;
        const spread = (0.24 / Math.sqrt(nPetals / 8)) * Math.pow(arch, 0.78) * (1 + 0.15 * ruffle);

        // 3 punten over het blad: linkerrand, nerf, rechterrand in 4D
        const mkPt = (dAng, dW) => {
          const th1 = ang0 + dAng;
          const th2 = s * PI * 0.85 + tier * 0.65 + dW + t * 0.18;
          const r1 = 0.56 * Math.sin(eta);
          const r2 = 0.56 * Math.cos(eta);
          const x4 = r1 * Math.cos(th1);
          const y4 = r1 * Math.sin(th1);
          const z4 = r2 * Math.cos(th2) + 0.24 * Math.sin(s * PI) - 0.14;
          const w4 = r2 * Math.sin(th2) + ruffle * 0.4;
          return rotProj4D(x4, y4, z4, w4, aXW, aYZ, 2.7);
        };

        leftPts.push(mkPt(-spread, 0.08 * arch));
        rightPts.push(mkPt(spread, 0.08 * arch));
        if (sIdx % 2 === 0) spinePts.push(mkPt(0, -0.04 * arch));
      }

      P.poly3(leftPts, wBlade, false);
      P.poly3(rightPts, wBlade, false);
      P.poly3(spinePts, wBlade * 0.52, false);
    }
  }

  // Gouden-hoek 4D meeldraad-kern (Bindu + kroon van 55 stuifmeeldraden)
  const gRad = ((math.goldenAngle || 137.508) * PI) / 180;
  for (let k = 0; k < 55; k++) {
    const f = (k + 0.5) / 55;
    const r = 0.24 * Math.sqrt(f);
    const a = k * gRad + t * 0.12;
    const pBase = rotProj4D(r * 0.5 * Math.cos(a), r * 0.5 * Math.sin(a), -0.05, 0.1 * Math.cos(f * PI), aXW, aYZ, 2.7);
    const pTip = rotProj4D(r * Math.cos(a), r * Math.sin(a), 0.16 + 0.12 * (1 - f), 0.22 * Math.sin(f * PI + t * 0.4), aXW, aYZ, 2.7);
    P.seg3(pBase[0], pBase[1], pBase[2], pTip[0], pTip[1], pTip[2], 0.34);
    P.dot3(pTip[0], pTip[1], pTip[2], 0.011, 0.78);
  }
  P.dot3(0, 0, 0.04, 0.024, 1.0);
}

// =========================================================================
// 2. HYPER-ORCHIDEE (Zygomorfe Enneper Negatieve-Kromming Bloem in C²)
// =========================================================================
function bouwOrchidee(t, P, math) {
  const phiRatio = (math.phi || PHI_CONST) / PHI_CONST;
  const hp = math.harmonicP || 3;
  const hq = math.harmonicQ || 5;
  const aXW = 0.32 * Math.sin(t * 0.22);
  const aYZ = 0.22 * Math.cos(t * 0.18);

  // Helper voor gekromd bloemblad met negatieve Gaussian randplooiing in 4D
  const drawOrchidPetal = (baseAng, len, width, tiltZ, ruffleAmp, wCol, phaseW) => {
    const cA = Math.cos(baseAng), sA = Math.sin(baseAng);
    const uSteps = 18;
    const vLines = [-1, -0.5, 0, 0.5, 1];
    const grid = [];

    for (let vi = 0; vi < vLines.length; vi++) {
      const vn = vLines[vi];
      const curve = [];
      for (let ui = 0; ui <= uSteps; ui++) {
        const u = ui / uSteps;
        const env = Math.sin(Math.pow(u, 0.72) * PI);
        const lx = u * len * phiRatio;
        const ly = vn * width * env * (1 + 0.18 * Math.sin(u * PI * 2));
        // Hyperbolische zadelkromming + randplooiing
        const ruffle = ruffleAmp * vn * vn * Math.sin(u * PI * (hp + 1) + t * 0.9) * u;
        const lz = tiltZ * u * u + 0.16 * (u * u - ly * ly * 2.2) + ruffle;
        const x4 = (lx * cA - ly * sA) * 0.78;
        const y4 = (lx * sA + ly * cA) * 0.78;
        const z4 = lz * 0.78;
        const w4 = 0.28 * Math.sin(u * PI + phaseW + t * 0.35) * (0.4 + 0.6 * Math.abs(vn));
        curve.push(rotProj4D(x4, y4, z4, w4, aXW, aYZ, 2.75));
      }
      grid.push(curve);
      P.poly3(curve, Math.abs(vn) === 1 ? wCol : wCol * 0.52, false);
    }
    // Dwarsnerven voor architectonische doorschijnendheid
    for (let ui = 3; ui < uSteps; ui += 3) {
      const rib = [];
      for (let vi = 0; vi < vLines.length; vi++) rib.push(grid[vi][ui]);
      P.poly3(rib, wCol * 0.34, false);
    }
  };

  // 3 Kelkbladen (Sepalen op 90°, 210°, 330°)
  for (let i = 0; i < 3; i++) {
    const a = PI / 2 + (i * TAU) / 3;
    drawOrchidPetal(a, 0.86, 0.22, -0.18, 0.05, 0.58, i * 1.1);
  }
  // 2 Brede zij-kroonbladen (vleugels op 28° en 152°)
  drawOrchidPetal(0.46, 0.80, 0.34, 0.10, 0.09, 0.72, 0.6);
  drawOrchidPetal(PI - 0.46, 0.80, 0.34, 0.10, 0.09, 0.72, -0.6);

  // Centrale flamboyante Labellum (Enneper minimaaloppervlak met hyperbolische trompetplooien!)
  const nU = 14, nV = 14;
  const rMax = 0.88;
  const pts = [];
  for (let iu = 0; iu <= nU; iu++) {
    const row = [];
    const u = -rMax + (2 * rMax * iu) / nU;
    for (let iv = 0; iv <= nV; iv++) {
      const v = -rMax + (2 * rMax * iv) / nV;
      const ex = (u - (u * u * u) / 3 + u * v * v) * 0.32;
      const ey = (v - (v * v * v) / 3 + v * u * u) * 0.32 - 0.32;
      const ez = (u * u - v * v) * 0.24 + 0.18;
      const ew = 0.24 * Math.sin((u * u + v * v) * hq * 0.5 + t * 0.5);
      row.push(rotProj4D(ex, ey, ez, ew, aXW * 1.4, aYZ, 2.7));
    }
    pts.push(row);
  }
  for (let iu = 0; iu <= nU; iu += 2) P.poly3(pts[iu], 0.48, false);
  for (let iv = 0; iv <= nV; iv += 2) {
    const col = [];
    for (let iu = 0; iu <= nU; iu++) col.push(pts[iu][iv]);
    P.poly3(col, 0.42, false);
  }

  // Gynostemium (centrale 4D stuifmeelzuil) + 4D spiegel-halo
  for (let k = 0; k < 12; k++) {
    const a = (k / 12) * TAU + t * 0.2;
    const p1 = rotProj4D(0.06 * Math.cos(a), 0.06 * Math.sin(a), 0.02, 0, aXW, aYZ);
    const p2 = rotProj4D(0.14 * Math.cos(a), 0.14 * Math.sin(a) + 0.08, 0.30, 0.18 * Math.sin(a), aXW, aYZ);
    P.seg3(p1[0], p1[1], p1[2], p2[0], p2[1], p2[2], 0.62);
    P.dot3(p2[0], p2[1], p2[2], 0.012, 0.85);
  }
  P.dot3(0, 0.04, 0.18, 0.026, 1.0);
}

// =========================================================================
// 3. CALABI-YAU ROOS (6D Holomorfe Fermat-bladen: z₁ⁿ + z₂ⁿ = 1 in C²)
// =========================================================================
function bouwCalabiYauRoos(t, P, math) {
  const n = math.symOverride >= 3 ? Math.min(9, Math.max(3, Math.round(math.symOverride / 2) + 2)) : Math.min(7, Math.max(3, (math.harmonicP || 5)));
  const alpha = 0.42 + 0.38 * Math.sin(t * 0.21); // mengt het 4e complexe kanaal in zichtbare 3D
  const aXW = t * 0.22;
  const aYZ = t * 0.15 + 0.4;
  const scaleCY = 0.50 * ((math.phi || PHI_CONST) / PHI_CONST);
  const xiSteps = 8;
  const etaSteps = 10;
  const rec = Math.max(1, Math.min(5, math.recursion || 3));
  const maxSheets = Math.min(n * n, rec * 6 + 4);

  let sheetCount = 0;
  for (let k1 = 0; k1 < n && sheetCount < maxSheets; k1++) {
    for (let k2 = 0; k2 < n && sheetCount < maxSheets; k2++) {
      sheetCount++;
      const ph1 = (TAU * k1) / n;
      const ph2 = (TAU * k2) / n;
      const c1 = Math.cos(ph1), s1 = Math.sin(ph1);
      const c2 = Math.cos(ph2), s2 = Math.sin(ph2);
      const wSheet = 0.44 + 0.18 * Math.sin(t * 0.9 + k1 * 0.8 - k2 * 0.6);

      const grid = [];
      for (let i = 0; i <= xiSteps; i++) {
        const xi = -0.82 + (1.64 * i) / xiSteps;
        const row = [];
        for (let j = 0; j <= etaSteps; j++) {
          const eta = (PI * 0.5 * j) / etaSteps;
          // cosh(xi + i*eta) = cosh(xi)cos(eta) + i sinh(xi)sin(eta)
          const chRe = Math.cosh(xi) * Math.cos(eta);
          const chIm = Math.sinh(xi) * Math.sin(eta);
          const shRe = Math.sinh(xi) * Math.cos(eta);
          const shIm = Math.cosh(xi) * Math.sin(eta);

          const [u1, v1] = cPow(chRe, chIm, 2 / n);
          const [u2, v2] = cPow(shRe, shIm, 2 / n);
          // Vermenigvuldig met n-de eenheidswortels
          const z1r = u1 * c1 - v1 * s1;
          const z1i = u1 * s1 + v1 * c1;
          const z2r = u2 * c2 - v2 * s2;
          const z2i = u2 * s2 + v2 * c2;

          // Projectie van C² -> R⁴ -> 3D rozenblad
          const x4 = z1r * scaleCY;
          const y4 = z2r * scaleCY;
          const z4 = (Math.cos(alpha) * z1i + Math.sin(alpha) * z2i) * scaleCY;
          const w4 = (-Math.sin(alpha) * z1i + Math.cos(alpha) * z2i) * scaleCY;
          row.push(rotProj4D(x4, y4, z4, w4, aXW, aYZ, 3.0));
        }
        grid.push(row);
      }

      // Teken randen en holomorfe ribben van elk Calabi-Yau rozenblad
      for (let i = 0; i <= xiSteps; i += 2) {
        const edgeBoost = (i === 0 || i === xiSteps) ? 1.25 : 0.72;
        P.poly3(grid[i], wSheet * edgeBoost, false);
      }
      for (let j = 0; j <= etaSteps; j += 2) {
        const col = [];
        for (let i = 0; i <= xiSteps; i++) col.push(grid[i][j]);
        const edgeBoost = (j === 0 || j === etaSteps) ? 1.25 : 0.65;
        P.poly3(col, wSheet * edgeBoost, false);
      }
    }
  }
  P.dot3(0, 0, 0, 0.022, 0.95);
}

// =========================================================================
// 4. 4D ZONNEBLOEM · HYPERSFERISCHE PARASTICHY (Fibonacci 8 / 13 / 21)
// =========================================================================
function bouwZonnebloem4D(t, P, math) {
  const gRad = ((math.goldenAngle || 137.507764) * PI) / 180;
  const phiRatio = (math.phi || PHI_CONST) / PHI_CONST;
  const N = 160 + (math.recursion || 3) * 24;
  const aXW = t * 0.20;
  const aYZ = 0.25 * Math.sin(t * 0.16);
  const pts = [];

  for (let k = 0; k < N; k++) {
    const f = (k + 0.5) / N;
    const r = 0.64 * Math.sqrt(f);
    const th = k * gRad + t * 0.05;
    // Lift de zonnebloemschijf op een 4D hypersferische koepel
    const domeZ = 0.28 * Math.cos(f * PI * 0.72) - 0.06;
    const w4 = 0.42 * Math.sin(f * PI + t * 0.35) * Math.pow(f, 0.5);
    const p3 = rotProj4D(r * Math.cos(th), r * Math.sin(th), domeZ, w4, aXW, aYZ, 2.8);
    pts.push(p3);
    if (k % 2 === 0) P.dot3(p3[0], p3[1], p3[2], 0.009 + 0.006 * (1 - f), 0.58 + 0.35 * (1 - f));
  }

  // Fibonacci Parastichy spiralen (8, 13 en 21 verbindingen!)
  const fibSteps = [
    { step: 8,  w: 0.46 },
    { step: 13, w: 0.56 },
    { step: 21, w: 0.36 },
  ];
  for (const { step, w } of fibSteps) {
    for (let k = 0; k + step < N; k++) {
      const a = pts[k], b = pts[k + step];
      const pulse = 0.72 + 0.28 * Math.sin(t * 1.4 - (k / N) * 8.0);
      P.seg3(a[0], a[1], a[2], b[0], b[1], b[2], w * pulse);
    }
  }

  // Dubbele krans van 21 + 34 gouden straalbloemen langs de 4D-rand
  const rayCount = math.symOverride >= 3 ? math.min(42, math.symOverride * 2) : 34;
  for (let i = 0; i < rayCount; i++) {
    const ang = (i / rayCount) * TAU + t * 0.03;
    const isOuter = i % 2 === 0;
    const r0 = 0.58;
    const r1 = (isOuter ? 0.96 : 0.86) * Math.min(1.25, Math.max(0.75, phiRatio));
    const halfSpread = (PI / rayCount) * 0.82;
    const left = [], right = [];
    for (let sIdx = 0; sIdx <= 8; sIdx++) {
      const s = sIdx / 8;
      const rr = r0 + (r1 - r0) * s;
      const bw = halfSpread * Math.sin(s * PI);
      const zCurl = -0.14 - 0.14 * s * s + (isOuter ? -0.04 : 0.04);
      const w4 = 0.25 * Math.sin(s * PI + (isOuter ? 0.4 : -0.4));
      left.push(rotProj4D(rr * Math.cos(ang - bw), rr * Math.sin(ang - bw), zCurl, w4, aXW, aYZ, 2.8));
      right.push(rotProj4D(rr * Math.cos(ang + bw), rr * Math.sin(ang + bw), zCurl, w4, aXW, aYZ, 2.8));
    }
    P.poly3(left, isOuter ? 0.62 : 0.46, false);
    P.poly3(right, isOuter ? 0.62 : 0.46, false);
  }
}

// =========================================================================
// 5. HYPERBOLISCHE PASSIEBLOEM (5D Passiflora: tepalen, 48 corona-draden, meeldraden)
// =========================================================================
function bouwPassiebloem(t, P, math) {
  const nTepals = math.symOverride >= 3 ? Math.min(20, math.symOverride) : 10;
  const nCorona = Math.max(24, nTepals * 5);
  const hp = math.harmonicP || 3;
  const hq = math.harmonicQ || 5;
  const aXW = t * 0.22;
  const aYZ = 0.30 * Math.sin(t * 0.17);

  // 1. 10 stervormige Tepalen (5 kelkbladen + 5 kroonbladen op twee hoogtes)
  for (let i = 0; i < nTepals; i++) {
    const ang = (i / nTepals) * TAU + t * 0.025;
    const isPetal = i % 2 === 1;
    const r0 = 0.24, r1 = isPetal ? 0.90 : 0.95;
    const zBase = isPetal ? -0.08 : -0.15;
    const halfA = (PI / nTepals) * (isPetal ? 0.68 : 0.56);
    const L = [], R = [], M = [];
    for (let sIdx = 0; sIdx <= 10; sIdx++) {
      const s = sIdx / 10;
      const rr = r0 + (r1 - r0) * s;
      const bw = halfA * Math.sin(Math.pow(s, 0.78) * PI);
      const zz = zBase - 0.14 * s * s + 0.04 * Math.sin(s * PI);
      const w4 = 0.22 * Math.sin(s * PI + (isPetal ? 0.5 : -0.5) + t * 0.3);
      L.push(rotProj4D(rr * Math.cos(ang - bw), rr * Math.sin(ang - bw), zz, w4, aXW, aYZ, 2.8));
      R.push(rotProj4D(rr * Math.cos(ang + bw), rr * Math.sin(ang + bw), zz, w4, aXW, aYZ, 2.8));
      if (sIdx % 2 === 0) M.push(rotProj4D(rr * Math.cos(ang), rr * Math.sin(ang), zz + 0.02, w4, aXW, aYZ, 2.8));
    }
    P.poly3(L, 0.58, false);
    P.poly3(R, 0.58, false);
    P.poly3(M, 0.30, false);
  }

  // 2. Beroemde Passiflora Corona: 48-60 hyperbolisch golvende stralenfilamenten!
  for (let i = 0; i < nCorona; i++) {
    const ang = (i / nCorona) * TAU - t * 0.04;
    const wave = 0.5 + 0.5 * Math.sin(ang * hq - t * 1.4);
    const pts = [];
    for (let sIdx = 0; sIdx <= 12; sIdx++) {
      const s = sIdx / 12;
      const rr = 0.18 + 0.58 * s;
      const twist = 0.11 * Math.sin(s * PI * hp + t * 1.1 + i * 0.4) * s;
      const zz = 0.02 + 0.12 * Math.sin(s * PI * 1.2) - 0.16 * s * s;
      // 5e dimensie modulatie gevouwen in w4
      const w4 = 0.34 * Math.sin(s * PI * 2 + ang * 2 - t * 0.45);
      pts.push(rotProj4D(rr * Math.cos(ang + twist), rr * Math.sin(ang + twist), zz, w4, aXW, aYZ, 2.75));
    }
    P.poly3(pts, 0.36 + 0.28 * wave, false);
    const tip = pts[pts.length - 1];
    P.dot3(tip[0], tip[1], tip[2], 0.008, 0.65 + 0.3 * wave);
  }

  // 3. Concentrische corona-ringen
  P.ringXY(0, 0, 0.02, 0.22, 0.56, 48);
  P.ringXY(0, 0, 0.04, 0.42, 0.42, 56);

  // 4. Centrale Androgynofoor-zuil + 5 meeldraden + 3 oprijzende stempels
  P.seg3(0, 0, -0.14, 0, 0, 0.34, 0.78);
  for (let k = 0; k < 5; k++) {
    const a = (k / 5) * TAU + t * 0.08;
    const arm = [];
    for (let s = 0; s <= 8; s++) {
      const u = s / 8;
      arm.push([0.32 * u * Math.cos(a), 0.32 * u * Math.sin(a), 0.24 + 0.08 * Math.sin(u * PI) - 0.06 * u * u]);
    }
    P.poly3(arm, 0.68, false);
    const tip = arm[arm.length - 1];
    P.dot3(tip[0], tip[1], tip[2], 0.020, 0.92);
  }
  for (let k = 0; k < 3; k++) {
    const a = (k / 3) * TAU - t * 0.06 + PI / 6;
    const st = [];
    for (let s = 0; s <= 8; s++) {
      const u = s / 8;
      st.push([0.24 * u * Math.cos(a), 0.24 * u * Math.sin(a), 0.34 + 0.20 * Math.sin(u * PI * 0.72)]);
    }
    P.poly3(st, 0.76, false);
    const tip = st[st.length - 1];
    P.dot3(tip[0], tip[1], tip[2], 0.024, 1.0);
  }
}

// =========================================================================
// 6. ∞D KRISTAL-DAHLIA (Spectrale priemklok-bloesem met 1/n^α schaling)
// =========================================================================
function bouwDahliaInf(t, P, math) {
  const alpha = Math.max(0.35, Math.min(2.2, math.dimAlpha || 1.0));
  const gRad = ((math.goldenAngle || 137.507764) * PI) / 180;
  const tiers = Math.max(2, Math.min(5, math.recursion || 3));
  const hp = math.harmonicP || 3;
  const totalFlorets = 36 + tiers * 18;
  const aXW = t * 0.19;
  const aYZ = t * 0.13;

  // Elke buisvormige Dahlia-bloemblad-krul heeft zijn eigen priemwortel-eigenfrequentie in ∞D!
  for (let k = 0; k < totalFlorets; k++) {
    const f = (k + 1) / totalFlorets;
    const specScale = Math.pow(f, 0.52 / Math.sqrt(alpha));
    const ang = k * gRad + t * 0.04 * Math.sqrt(PRIMES[k % PRIMES.length]) * 0.12;
    const r0 = 0.08 + 0.42 * specScale;
    const len = (0.18 + 0.34 * specScale) * ((math.phi || PHI_CONST) / PHI_CONST);
    const zBase = 0.34 * (1 - specScale) - 0.14;
    const tubeW = 0.045 + 0.055 * specScale;
    const freq = Math.sqrt(PRIMES[k % PRIMES.length]);
    const breath = 0.08 * Math.sin(t * 0.42 * freq + k * 0.5);

    const upper = [], lower = [];
    const steps = 10;
    for (let sIdx = 0; sIdx <= steps; sIdx++) {
      const s = sIdx / steps;
      const arch = Math.sin(s * PI);
      const rr = r0 + len * s;
      const roll = tubeW * Math.pow(arch, 0.72) * (1 + 0.25 * Math.cos(s * PI * hp));
      const zz = zBase + (0.16 * (1 - f) - 0.22 * f) * s * s + 0.08 * arch + breath * s;
      // 4D/∞D projectie-as uit priem-harmonische fase
      const w4 = 0.36 * Math.sin(s * PI + t * 0.18 * freq + k * 0.3) * Math.pow(1 / (1 + (k % 8)), alpha * 0.5);

      const cA = Math.cos(ang), sA = Math.sin(ang);
      const tx = -sA, ty = cA;
      upper.push(rotProj4D(rr * cA + tx * roll, rr * sA + ty * roll, zz + 0.03 * arch, w4, aXW, aYZ, 2.85));
      lower.push(rotProj4D(rr * cA - tx * roll, rr * sA - ty * roll, zz - 0.03 * arch, -w4 * 0.6, aXW, aYZ, 2.85));
    }
    const wLine = 0.44 + 0.36 * (1 - f);
    P.poly3(upper, wLine, false);
    P.poly3(lower, wLine * 0.85, false);
    // Verbinding op de krultop van het buisblad
    const tipU = upper[steps], tipL = lower[steps];
    P.seg3(tipU[0], tipU[1], tipU[2], tipL[0], tipL[1], tipL[2], wLine * 1.1);
  }

  // Stralende ∞D kroon-bindu in het hart
  P.dot3(0, 0, 0.22, 0.025, 1.0);
  P.ringXY(0, 0, 0.18, 0.09, 0.64, 32);
}

// =========================================================================
// DISPATCHER
// =========================================================================
export function bouwBloem(id, t, buf, cam, math, opts = {}) {
  const P = makeProjector3D(buf, cam, math, opts);
  const tEff = t * (math?.primeClock || 1.0);
  switch (id) {
    case 'lotus4d':    bouwLotus4D(tEff, P, math); break;
    case 'orchidee':   bouwOrchidee(tEff, P, math); break;
    case 'roos-cy':    bouwCalabiYauRoos(tEff, P, math); break;
    case 'zonnebloem': bouwZonnebloem4D(tEff, P, math); break;
    case 'passie':     bouwPassiebloem(tEff, P, math); break;
    case 'dahlia-inf': bouwDahliaInf(tEff, P, math); break;
    default:           bouwLotus4D(tEff, P, math); break;
  }
  P.commit();
}
