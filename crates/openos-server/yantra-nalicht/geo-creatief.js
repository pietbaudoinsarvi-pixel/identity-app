// Lichtsmidse Geometrische Transformaties & Vrije Grootheden-Kruisbestuiving
// Werkt op elke geprojecteerde buffer (2D én 3D met dieptekanaal):
// 1. Fractale Gouden Echo's (zelfgelijkvormige schaal- en rotatie-echo's op basis van echoSchaal / φ)
// 2. Geodetische 3D-Morph tussen twee willekeurige grootheden (met diepte-interpolatie!)
// 3. 4D Clifford-Duoprisma tussen twee willekeurige buffers (ook 3D tempels × goden × oneindigheid!)
// 4. Harmonie-Modulatie (verweeft de ritmiek van vorm B rechtstreeks in de fase van vorm A)

import { MAX_SEGS, MAX_CIRS } from './yantras-kern.js';
import { ensureDepthBuffers, TAU, PHI_CONST } from './camera3d.js';

// Voeg fractale zelfgelijkvormige echo's toe aan een buffer (met behoud van diepte en budget!)
export function pasFractaleEchosToe(buf, { count = 0, scaleStep = 1 / PHI_CONST, twistRad = 0.26, fade = 0.68 } = {}) {
  const nEcho = Math.max(0, Math.min(6, Math.floor(count)));
  if (nEcho === 0 || (buf.segCount === 0 && buf.cirCount === 0)) return;
  ensureDepthBuffers(buf);

  const origSeg = buf.segCount;
  const origCir = buf.cirCount;
  const seg = buf.segBuf;
  const cir = buf.cirBuf;
  const segD = buf.segDepth;
  const cirD = buf.cirDepth;

  // Bereken veilige stride per echo zodat we NOOIT boven MAX_SEGS / MAX_CIRS komen
  const availSeg = Math.max(0, MAX_SEGS - origSeg);
  const availCir = Math.max(0, MAX_CIRS - origCir);
  const budgetPerEchoSeg = Math.floor(availSeg / nEcho);
  const budgetPerEchoCir = Math.floor(availCir / nEcho);
  if (budgetPerEchoSeg < 16 && budgetPerEchoCir < 8) return;

  const strideSeg = Math.max(1, Math.ceil(origSeg / Math.max(1, budgetPerEchoSeg)));
  const strideCir = Math.max(1, Math.ceil(origCir / Math.max(1, budgetPerEchoCir)));

  let sc = origSeg;
  let cc = origCir;

  for (let e = 1; e <= nEcho; e++) {
    const s = Math.pow(scaleStep, e);
    const wMul = Math.pow(fade, e);
    const ang = e * twistRad;
    const ca = Math.cos(ang), sa = Math.sin(ang);
    const zShift = Math.min(0.35, e * 0.06);

    for (let i = 0; i < origSeg && sc < MAX_SEGS; i += strideSeg) {
      const src = i * 5;
      const dst = sc * 5;
      const x1 = seg[src], y1 = seg[src + 1], x2 = seg[src + 2], y2 = seg[src + 3];
      seg[dst]     = (x1 * ca - y1 * sa) * s;
      seg[dst + 1] = (x1 * sa + y1 * ca) * s;
      seg[dst + 2] = (x2 * ca - y2 * sa) * s;
      seg[dst + 3] = (x2 * sa + y2 * ca) * s;
      seg[dst + 4] = seg[src + 4] * wMul;
      const dSrc = i * 2, dDst = sc * 2;
      segD[dDst]     = Math.min(1, segD[dSrc] + zShift);
      segD[dDst + 1] = Math.min(1, segD[dSrc + 1] + zShift);
      sc++;
    }

    for (let i = 0; i < origCir && cc < MAX_CIRS; i += strideCir) {
      const src = i * 4;
      const dst = cc * 4;
      const cx = cir[src], cy = cir[src + 1];
      cir[dst]     = (cx * ca - cy * sa) * s;
      cir[dst + 1] = (cx * sa + cy * ca) * s;
      cir[dst + 2] = Math.max(0.002, cir[src + 2] * s);
      cir[dst + 3] = cir[src + 3] * wMul;
      cirD[cc] = Math.min(1, cirD[i] + zShift);
      cc++;
    }
  }

  buf.segCount = sc;
  buf.cirCount = cc;
}

// 3D Geodetische Morph tussen twee willekeurige geprojecteerde buffers (A <-> B) met diepte-interpolatie
export function morphBuffers3D(bufA, bufB, u, outBuf, { swirlAmp = 0.28 } = {}) {
  ensureDepthBuffers(outBuf);
  const s = u * u * (3 - 2 * u);
  const inv = 1 - s;
  const swirl = Math.sin(s * Math.PI) * swirlAmp;
  const cSw = Math.cos(swirl), sSw = Math.sin(swirl);

  const nSeg = Math.min(MAX_SEGS, Math.max(bufA.segCount, bufB.segCount));
  const oS = outBuf.segBuf, aS = bufA.segBuf, bS = bufB.segBuf;
  const oD = outBuf.segDepth, aD = bufA.segDepth, bD = bufB.segDepth;
  const hasDA = Boolean(bufA.hasDepth && aD);
  const hasDB = Boolean(bufB.hasDepth && bD);

  let sc = 0;
  for (let i = 0; i < nSeg; i++) {
    const iaIdx = bufA.segCount > 0 ? (i % bufA.segCount) : -1;
    const ibIdx = bufB.segCount > 0 ? (i % bufB.segCount) : -1;
    const ia = iaIdx >= 0 ? iaIdx * 5 : -1;
    const ib = ibIdx >= 0 ? ibIdx * 5 : -1;
    const ax1 = ia >= 0 ? aS[ia] : 0, ay1 = ia >= 0 ? aS[ia + 1] : 0;
    const ax2 = ia >= 0 ? aS[ia + 2] : 0, ay2 = ia >= 0 ? aS[ia + 3] : 0;
    const aw = ia >= 0 ? aS[ia + 4] : 0;
    const bx1 = ib >= 0 ? bS[ib] : 0, by1 = ib >= 0 ? bS[ib + 1] : 0;
    const bx2 = ib >= 0 ? bS[ib + 2] : 0, by2 = ib >= 0 ? bS[ib + 3] : 0;
    const bw = ib >= 0 ? bS[ib + 4] : 0;

    const x1 = ax1 * inv + bx1 * s, y1 = ay1 * inv + by1 * s;
    const x2 = ax2 * inv + bx2 * s, y2 = ay2 * inv + by2 * s;
    const o = sc * 5;
    oS[o]     = x1 * cSw - y1 * sSw;
    oS[o + 1] = x1 * sSw + y1 * cSw;
    oS[o + 2] = x2 * cSw - y2 * sSw;
    oS[o + 3] = x2 * sSw + y2 * cSw;
    oS[o + 4] = aw * inv + bw * s;

    const az1 = (hasDA && iaIdx >= 0) ? aD[iaIdx * 2] : 0.45;
    const az2 = (hasDA && iaIdx >= 0) ? aD[iaIdx * 2 + 1] : 0.45;
    const bz1 = (hasDB && ibIdx >= 0) ? bD[ibIdx * 2] : 0.45;
    const bz2 = (hasDB && ibIdx >= 0) ? bD[ibIdx * 2 + 1] : 0.45;
    oD[sc * 2]     = az1 * inv + bz1 * s;
    oD[sc * 2 + 1] = az2 * inv + bz2 * s;
    sc++;
  }
  outBuf.segCount = sc;

  const nCir = Math.min(MAX_CIRS, Math.max(bufA.cirCount, bufB.cirCount));
  const oC = outBuf.cirBuf, aC = bufA.cirBuf, bC = bufB.cirBuf;
  const oCD = outBuf.cirDepth, aCD = bufA.cirDepth, bCD = bufB.cirDepth;
  let cc = 0;
  for (let i = 0; i < nCir; i++) {
    const iaIdx = bufA.cirCount > 0 ? (i % bufA.cirCount) : -1;
    const ibIdx = bufB.cirCount > 0 ? (i % bufB.cirCount) : -1;
    const ia = iaIdx >= 0 ? iaIdx * 4 : -1;
    const ib = ibIdx >= 0 ? ibIdx * 4 : -1;
    const ax = ia >= 0 ? aC[ia] : 0, ay = ia >= 0 ? aC[ia + 1] : 0, ar = ia >= 0 ? aC[ia + 2] : 0.002, aw = ia >= 0 ? aC[ia + 3] : 0;
    const bx = ib >= 0 ? bC[ib] : 0, by = ib >= 0 ? bC[ib + 1] : 0, br = ib >= 0 ? bC[ib + 2] : 0.002, bw = ib >= 0 ? bC[ib + 3] : 0;
    const cx = ax * inv + bx * s, cy = ay * inv + by * s;
    const o = cc * 4;
    oC[o]     = cx * cSw - cy * sSw;
    oC[o + 1] = cx * sSw + cy * cSw;
    oC[o + 2] = Math.max(0.002, ar * inv + br * s);
    oC[o + 3] = aw * inv + bw * s;
    const az = (hasDA && iaIdx >= 0 && aCD) ? aCD[iaIdx] : 0.45;
    const bz = (hasDB && ibIdx >= 0 && bCD) ? bCD[ibIdx] : 0.45;
    oCD[cc] = az * inv + bz * s;
    cc++;
  }
  outBuf.cirCount = cc;
}

// Harmonie-Modulatie: gebruikt de energieverdeling en straal-harmonischen van bufB om bufA live te boetseren!
export function moduleerBufferMetHarmonie(bufA, bufB, mixAmt, t, outBuf, { harmonicP = 3, harmonicQ = 5 } = {}) {
  ensureDepthBuffers(outBuf);
  const m = Math.max(0, Math.min(1, mixAmt));
  if (m < 1e-4 || bufB.segCount === 0) {
    outBuf.segBuf.set(bufA.segBuf.subarray(0, bufA.segCount * 5));
    outBuf.cirBuf.set(bufA.cirBuf.subarray(0, bufA.cirCount * 4));
    outBuf.segCount = bufA.segCount;
    outBuf.cirCount = bufA.cirCount;
    if (bufA.hasDepth && bufA.segDepth) {
      outBuf.segDepth.set(bufA.segDepth.subarray(0, bufA.segCount * 2));
      outBuf.cirDepth.set(bufA.cirDepth.subarray(0, bufA.cirCount));
    }
    return;
  }

  // Extraheer een 32-bins radiaal spectrum uit bufB
  const bins = new Float32Array(32);
  const bS = bufB.segBuf;
  const stepB = Math.max(1, Math.floor(bufB.segCount / 160));
  for (let i = 0; i < bufB.segCount; i += stepB) {
    const o = i * 5;
    const mx = 0.5 * (bS[o] + bS[o + 2]);
    const my = 0.5 * (bS[o + 1] + bS[o + 3]);
    const ang = Math.atan2(my, mx);
    const bin = ((Math.floor(((ang + Math.PI) / TAU) * 32) % 32) + 32) % 32;
    bins[bin] += Math.hypot(mx, my) * (0.4 + Math.min(1.5, bS[o + 4]));
  }
  let maxB = 1e-4;
  for (let i = 0; i < 32; i++) if (bins[i] > maxB) maxB = bins[i];
  for (let i = 0; i < 32; i++) bins[i] /= maxB;

  const sampleMod = (x, y) => {
    const r = Math.hypot(x, y);
    const a = Math.atan2(y, x);
    const fBin = (((a + Math.PI) / TAU) * 32) % 32;
    const i0 = (Math.floor(fBin) + 32) % 32;
    const i1 = (i0 + 1) % 32;
    const fr = fBin - Math.floor(fBin);
    const env = bins[i0] * (1 - fr) + bins[i1] * fr;
    const wave = 1 + m * 0.28 * (env - 0.5) + m * 0.14 * Math.sin(harmonicP * a + harmonicQ * r * 2.5 - t * 1.1);
    const dAng = m * 0.24 * (env - 0.45) * Math.cos(harmonicQ * r - t * 0.7);
    const c = Math.cos(dAng), s = Math.sin(dAng);
    return [(x * c - y * s) * wave, (x * s + y * c) * wave, 0.75 + 0.55 * env];
  };

  const aS = bufA.segBuf, oS = outBuf.segBuf;
  const aD = bufA.segDepth, oD = outBuf.segDepth;
  for (let i = 0; i < bufA.segCount; i++) {
    const o = i * 5;
    const [nx1, ny1, e1] = sampleMod(aS[o], aS[o + 1]);
    const [nx2, ny2, e2] = sampleMod(aS[o + 2], aS[o + 3]);
    oS[o] = nx1; oS[o + 1] = ny1; oS[o + 2] = nx2; oS[o + 3] = ny2;
    oS[o + 4] = aS[o + 4] * (1 - m * 0.3 + m * 0.35 * (e1 + e2));
    if (bufA.hasDepth && aD) {
      oD[i * 2] = aD[i * 2];
      oD[i * 2 + 1] = aD[i * 2 + 1];
    } else {
      oD[i * 2] = 0.45;
      oD[i * 2 + 1] = 0.45;
    }
  }
  outBuf.segCount = bufA.segCount;

  const aC = bufA.cirBuf, oC = outBuf.cirBuf;
  const aCD = bufA.cirDepth, oCD = outBuf.cirDepth;
  for (let i = 0; i < bufA.cirCount; i++) {
    const o = i * 4;
    const [nx, ny, e] = sampleMod(aC[o], aC[o + 1]);
    oC[o] = nx; oC[o + 1] = ny; oC[o + 2] = aC[o + 2] * (0.85 + 0.3 * e); oC[o + 3] = aC[o + 3];
    oCD[i] = (bufA.hasDepth && aCD) ? aCD[i] : 0.45;
  }
  outBuf.cirCount = bufA.cirCount;
}

// 2D-Geometrische Klankkristal (Chladni-aantrekking op de lijn-eindpunten zelf!)
export function pasChladniVormToe(buf, amt, mode = 5, t = 0) {
  if (amt < 0.002 || buf.segCount === 0) return;
  const m = Math.max(1, Math.round(mode));
  const n = m + 2 + (m % 3);
  const pi = Math.PI;
  const pull = amt * 0.14;
  const seg = buf.segBuf;

  const shift = (x, y) => {
    const f = Math.cos(m * pi * x) * Math.cos(n * pi * y) - Math.cos(n * pi * x) * Math.cos(m * pi * y);
    const fx = -m * pi * Math.sin(m * pi * x) * Math.cos(n * pi * y) + n * pi * Math.sin(n * pi * x) * Math.cos(m * pi * y);
    const fy = -n * pi * Math.cos(m * pi * x) * Math.sin(n * pi * y) + m * pi * Math.cos(n * pi * x) * Math.sin(m * pi * y);
    const g2 = fx * fx + fy * fy + 1.5;
    const step = (f / g2) * pull * (0.85 + 0.15 * Math.sin(t * 1.4));
    return [x - fx * step, y - fy * step];
  };

  for (let i = 0; i < buf.segCount; i++) {
    const o = i * 5;
    const [x1, y1] = shift(seg[o], seg[o + 1]);
    const [x2, y2] = shift(seg[o + 2], seg[o + 3]);
    seg[o] = x1; seg[o + 1] = y1; seg[o + 2] = x2; seg[o + 3] = y2;
  }
}

// Bewegingswetten van verschillende grootheden (vrije eigenschappen-menger!)
export const BEWEGINGSWETTEN = [
  { id: 'wereld',        naam: 'Volg wereld',          kort: 'Eigen tempo en ademhaling van de actieve wereld' },
  { id: 'shiva-tandava', naam: 'Shiva · Tandava',      kort: 'Vijfvoudige kosmische danspuls met draaiende versnelling' },
  { id: 'kali-kerr',     naam: 'Kali · Kerr-vortex',   kort: 'Versnellende zwaartekracht-tijdspiraal naar het centrum' },
  { id: 'hilbert-priem', naam: 'Hilbert · Priemklok',  kort: 'Incommensurabele √p golven die nooit precies herhalen' },
  { id: 'brahma-4d',     naam: 'Brahma · 4D-ontvouwing', kort: 'Zachte continue 4D-hyperrotatie door het XW-vlak' },
  { id: 'saraswati-golf',naam: 'Saraswati · Trilling', kort: 'Harmonische snaar-ademhaling op staande boventonen' },
  { id: 'stilte-mauna',  naam: 'Dakshinamurti · Stilte', kort: 'Bijna volledig vertraagde contemplatieve ademhaling (0.18×)' },
  { id: 'surya-baan',    naam: 'Surya · Zonnebaan',    kort: 'Statige 3D-camera omloopbaan rond het heiligdom' },
];

export function pasBewegingswetToe(wetId, t, baseCam) {
  const out = {
    tMod: t,
    extraYaw: 0,
    extraPitch: 0,
    extraHyperW: 0,
    extraTorsion: 0,
    fieldWarp: 0,
  };
  if (!wetId || wetId === 'wereld') return out;
  if (wetId === 'shiva-tandava') {
    out.tMod = t * 1.28 + 0.22 * Math.sin(t * 1.4);
    out.extraYaw = 0.25 * Math.sin(t * 0.55);
    out.extraTorsion = 0.45 * Math.sin(t * 0.85);
    out.fieldWarp = Math.sin(t * 1.1) * 0.8;
  } else if (wetId === 'kali-kerr') {
    out.tMod = t * 1.45;
    out.extraTorsion = 0.85 + 0.55 * Math.sin(t * 0.7);
    out.extraHyperW = t * 0.28;
    out.fieldWarp = t * 0.45;
  } else if (wetId === 'hilbert-priem') {
    out.tMod = t + 0.16 * Math.sin(t * Math.SQRT2) + 0.11 * Math.cos(t * Math.sqrt(3));
    out.extraYaw = 0.18 * Math.sin(t * 0.31 * Math.SQRT2);
    out.extraPitch = 0.14 * Math.cos(t * 0.27 * Math.sqrt(5));
    out.extraHyperW = 0.45 * Math.sin(t * 0.23 * Math.sqrt(7));
  } else if (wetId === 'brahma-4d') {
    out.extraHyperW = t * 0.36;
    out.extraYaw = t * 0.14;
  } else if (wetId === 'saraswati-golf') {
    out.tMod = t * 0.92 + 0.12 * Math.sin(t * 2.2);
    out.extraPitch = 0.16 * Math.sin(t * 0.72);
    out.fieldWarp = Math.cos(t * 1.6) * 0.6;
  } else if (wetId === 'stilte-mauna') {
    out.tMod = t * 0.18;
  } else if (wetId === 'surya-baan') {
    out.extraYaw = t * 0.34;
    out.extraPitch = 0.12 * Math.sin(t * 0.4);
  }
  return out;
}
