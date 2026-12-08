// Vier legendarische instanties van mystieke geometrie op 60fps (WebGL2 HDR segBuf/cirBuf):
// 1. De 64 Hexagrammen van de I Tjing als 6D Binaire Hyperkubus (Q6, Shao Yong 1060)
// 2. De Exacte Sri Yantra / Meru Chakra (9 driehoeken -> 43 driehoeken + lotussen + Bhupura)
// 3. Perzische Shamsa & Girih Quasi-Kristalkoepel (Isfahan, 15e eeuw)
// 4. Indra's Net (Avatamsaka Sutra, 3e eeuw: hyperbolisch juwelen-hologram)

const TAU = Math.PI * 2;
const PHI = (1 + Math.sqrt(5)) * 0.5;

function makePusher(buf, { rot = 0, scale = 1, weight = 1, append = false } = {}) {
  let sc = append ? buf.segCount : 0;
  let cc = append ? buf.cirCount : 0;
  const seg = buf.segBuf;
  const cir = buf.cirBuf;
  const cr = Math.cos(rot), sr = Math.sin(rot);
  const pushSeg = (x1, y1, x2, y2, w) => {
    if (sc >= 12000) return;
    if (!Number.isFinite(x1) || !Number.isFinite(y1) || !Number.isFinite(x2) || !Number.isFinite(y2)) return;
    const o = sc * 5;
    seg[o]     = (x1 * cr - y1 * sr) * scale;
    seg[o + 1] = (x1 * sr + y1 * cr) * scale;
    seg[o + 2] = (x2 * cr - y2 * sr) * scale;
    seg[o + 3] = (x2 * sr + y2 * cr) * scale;
    seg[o + 4] = w * weight;
    sc++;
  };
  const pushCir = (cx, cy, r, w) => {
    if (cc >= 8000 || r <= 0 || !Number.isFinite(r) || !Number.isFinite(cx) || !Number.isFinite(cy)) return;
    const o = cc * 4;
    cir[o]     = (cx * cr - cy * sr) * scale;
    cir[o + 1] = (cx * sr + cy * cr) * scale;
    cir[o + 2] = r * scale;
    cir[o + 3] = w * weight;
    cc++;
  };
  const commit = () => { buf.segCount = sc; buf.cirCount = cc; };
  return { pushSeg, pushCir, commit };
}

// =========================================================================
// 1. I TJING · 64 HEXAGRAMMEN & 6D BINAIRE HYPERKUBUS Q6 (Shao Yong, 1060)
// =========================================================================
export function bouwITjingQ6(t, buf, opts = {}) {
  const { includeCube = true, ringOnly = false } = opts;
  const { pushSeg, pushCir, commit } = makePusher(buf, opts);

  // 1a. Buitenste en binnenste hemelringen rond de 64 hexagrammen
  const rIn = ringOnly ? 0.74 : 0.70;
  const rOut = ringOnly ? 0.96 : 0.94;
  pushCir(0, 0, rIn - 0.025, 0.34);
  pushCir(0, 0, rOut + 0.025, 0.42);
  pushCir(0, 0, rIn - 0.055, 0.16);

  // Welk hexagram pulseert als het actieve orakel-punt
  const activeHex = Math.floor((t * 1.4) % 64);

  // Alle 64 binaire hexagrammen in Shao Yong's cirkelvolgorde (0..63, Gray-achtig binair)
  const slowRot = t * 0.035;
  for (let h = 0; h < 64; h++) {
    // Shao Yong schikking: linkerhelft 0..31 stijgend, rechterhelft 63..32 spiegelend
    const bin = h < 32 ? h : (95 - h);
    const theta = (h / 64) * TAU + slowRot;
    const ct = Math.cos(theta), st = Math.sin(theta);
    const tx = -st, ty = ct; // tangent
    const isActief = h === activeHex || ((h + 32) % 64) === activeHex;
    const wave = 0.5 + 0.5 * Math.sin(theta * 4 - t * 1.6);
    const baseW = isActief ? 0.88 : (0.28 + 0.18 * wave);
    const halfSpan = 0.024;
    const gap = 0.0055;

    for (let bit = 0; bit < 6; bit++) {
      const r = rIn + (bit / 5) * (rOut - rIn);
      const cx = ct * r, cy = st * r;
      const isYang = ((bin >> bit) & 1) === 1;
      if (isYang) {
        pushSeg(cx - tx * halfSpan, cy - ty * halfSpan, cx + tx * halfSpan, cy + ty * halfSpan, baseW);
      } else {
        pushSeg(cx - tx * halfSpan, cy - ty * halfSpan, cx - tx * gap, cy - ty * gap, baseW * 0.92);
        pushSeg(cx + tx * gap, cy + ty * gap, cx + tx * halfSpan, cy + ty * halfSpan, baseW * 0.92);
      }
    }
    // Elke 8e positie (de 8 Trigrammen / Bagua): fijne radiale merklijn
    if (h % 8 === 0) {
      pushSeg(ct * (rIn - 0.055), st * (rIn - 0.055), ct * (rIn - 0.02), st * (rIn - 0.02), 0.52);
    }
  }

  // 1b. De echte 6D binaire hyperkubus Q6 (64 hoekpunten, 192 kanten van Hamming-afstand 1)
  if (includeCube && !ringOnly) {
    const a1 = t * 0.17, a2 = t * 0.11, a3 = t * 0.07;
    const c1 = Math.cos(a1), s1 = Math.sin(a1);
    const c2 = Math.cos(a2), s2 = Math.sin(a2);
    const c3 = Math.cos(a3), s3 = Math.sin(a3);

    // 6 basisvectoren op de 12-voudige Petrie-projectie met drie gekoppelde 6D-vlakrotaties
    const bx = new Float64Array(6);
    const by = new Float64Array(6);
    for (let k = 0; k < 6; k++) {
      const ang = (k / 6) * Math.PI + (k % 2 === 0 ? a1 * 0.45 : -a2 * 0.35);
      bx[k] = Math.cos(ang);
      by[k] = Math.sin(ang);
    }
    // Roteer paren (0,3), (1,4), (2,5) in 6D
    const px = new Float64Array(64);
    const py = new Float64Array(64);
    const depth = new Float64Array(64);
    const cubeScale = 0.21;
    for (let v = 0; v < 64; v++) {
      const d = [
        ((v >> 0) & 1) ? 1 : -1,
        ((v >> 1) & 1) ? 1 : -1,
        ((v >> 2) & 1) ? 1 : -1,
        ((v >> 3) & 1) ? 1 : -1,
        ((v >> 4) & 1) ? 1 : -1,
        ((v >> 5) & 1) ? 1 : -1,
      ];
      // 3 onafhankelijke 2D-rotaties in R^6
      const r0 = d[0] * c1 - d[3] * s1, r3 = d[0] * s1 + d[3] * c1;
      const r1 = d[1] * c2 - d[4] * s2, r4 = d[1] * s2 + d[4] * c2;
      const r2 = d[2] * c3 - d[5] * s3, r5 = d[2] * s3 + d[5] * c3;
      const rotV = [r0, r1, r2, r3, r4, r5];
      let x = 0, y = 0;
      for (let k = 0; k < 6; k++) { x += rotV[k] * bx[k]; y += rotV[k] * by[k]; }
      px[v] = x * cubeScale;
      py[v] = y * cubeScale;
      depth[v] = (r3 + r4 + r5) / 3;
    }
    // 192 kanten (elke v verbindt met v ^ (1<<bit) voor bit=0..5)
    for (let v = 0; v < 64; v++) {
      for (let bit = 0; bit < 6; bit++) {
        if ((v & (1 << bit)) !== 0) continue;
        const u = v | (1 << bit);
        const lum = 0.55 + 0.45 * (1 / (1 + Math.abs(depth[v] + depth[u])));
        pushSeg(px[v], py[v], px[u], py[u], 0.28 * lum);
      }
      if (v === activeHex || v === (63 - activeHex)) {
        pushCir(px[v], py[v], 0.022, 0.92);
      }
    }
  }

  commit();
}

// =========================================================================
// 2. EXACTE SRI YANTRA / MERU CHAKRA (9 in elkaar grijpende driehoeken -> 43!)
//    Gebaseerd op de klassieke numeriek gesloten Huet/Kulaichev coördinaten
// =========================================================================
// 9 driehoeken: [apexY, baseY, halfBaseX], op de eenheidscirkel r = 0.62
const SRI_TRIANGLES = [
  // 5 Shakti-driehoeken (punt omlaag)
  [-0.985,  0.540, 0.841],
  [-0.785,  0.755, 0.655],
  [-0.515,  0.355, 0.635],
  [-0.295,  0.195, 0.415],
  [-0.145,  0.075, 0.215],
  // 4 Shiva-driehoeken (punt omhoog)
  [ 0.985, -0.535, 0.845],
  [ 0.720, -0.765, 0.644],
  [ 0.440, -0.355, 0.560],
  [ 0.225, -0.185, 0.340],
];

export function bouwSriYantra(t, buf, opts = {}) {
  const { includeBhupura = true, peripheryMode = false } = opts;
  const { pushSeg, pushCir, commit } = makePusher(buf, opts);

  // Ademende 3D Meru-piramide lift (elke schaal schuift zacht in Z-diepte)
  const breath = 0.025 * Math.sin(t * 0.95);
  const innerScale = peripheryMode ? 0.74 : 0.56;

  // 2a. De 9 in elkaar grijpende Shiva/Shakti driehoeken (kern van de Sri Chakra)
  SRI_TRIANGLES.forEach(([ay, by, bx], idx) => {
    const isShiva = idx >= 5;
    // Subtiele Meru-etage verschuiving per laag (geeft levend 3D/4D piramide-gevoel)
    const layer = idx % 5;
    const zScale = innerScale * (1 + breath * (1 - layer * 0.16));
    const microRot = 0.012 * Math.sin(t * 0.6 + idx * 0.7) * (isShiva ? 1 : -1);
    const cm = Math.cos(microRot), sm = Math.sin(microRot);
    const xform = (x, y) => [
      (x * cm - y * sm) * zScale,
      (x * sm + y * cm) * zScale,
    ];
    const pA = xform(0, ay);
    const pL = xform(-bx, by);
    const pR = xform(bx, by);
    const w = peripheryMode ? 0.20 : (0.58 + 0.14 * Math.sin(t * 1.4 + idx));
    pushSeg(pA[0], pA[1], pL[0], pL[1], w);
    pushSeg(pL[0], pL[1], pR[0], pR[1], w);
    pushSeg(pR[0], pR[1], pA[0], pA[1], w);
  });

  // Centrale Bindu (alleen vol in losse modus; in periferie subtiel)
  if (!peripheryMode) {
    pushCir(0, 0, 0.018 + 0.004 * Math.sin(t * 2.5), 1.0);
    pushCir(0, 0, 0.042, 0.45);
  }

  // 2b. Drie Mekhala-ringen rond de 9 driehoeken
  const rC0 = innerScale * 1.02;
  const rL8 = innerScale * 1.22;
  const rL16 = innerScale * 1.44;
  pushCir(0, 0, rC0, 0.52);
  pushCir(0, 0, rL8, 0.46);
  pushCir(0, 0, rL16, 0.52);

  // 2c. 8-bladige (Ashtadala) en 16-bladige (Shodashadala) Lotus-bogen
  const drawLotus = (count, rBase, rTip, w, phase) => {
    for (let i = 0; i < count; i++) {
      const a0 = (i / count) * TAU + phase;
      const a1 = ((i + 0.5) / count) * TAU + phase;
      const a2 = ((i + 1) / count) * TAU + phase;
      const midR = (rBase + rTip) * 0.52;
      const p0x = Math.cos(a0) * rBase, p0y = Math.sin(a0) * rBase;
      const m1x = Math.cos(a0 + (a1 - a0) * 0.45) * midR, m1y = Math.sin(a0 + (a1 - a0) * 0.45) * midR;
      const tipX = Math.cos(a1) * rTip, tipY = Math.sin(a1) * rTip;
      const m2x = Math.cos(a2 - (a2 - a1) * 0.45) * midR, m2y = Math.sin(a2 - (a2 - a1) * 0.45) * midR;
      const p2x = Math.cos(a2) * rBase, p2y = Math.sin(a2) * rBase;
      pushSeg(p0x, p0y, m1x, m1y, w);
      pushSeg(m1x, m1y, tipX, tipY, w * 1.15);
      pushSeg(tipX, tipY, m2x, m2y, w * 1.15);
      pushSeg(m2x, m2y, p2x, p2y, w);
    }
  };
  drawLotus(8, rC0, rL8, 0.42, t * 0.04);
  drawLotus(16, rL8, rL16, 0.38, -t * 0.03);

  // 2d. De Bhupura (4-poorts heilige aarde-omwalling met 3 concentrische muren)
  if (includeBhupura) {
    const drawGateSquare = (s, gW, gOut, w) => {
      // 4 zijden met een uitstekende T-poort in het midden van elke zijde
      const dirs = [
        [0, 1, 1, 0],   // boven
        [1, 0, 0, -1],  // rechts
        [0, -1, -1, 0], // onder
        [-1, 0, 0, 1],  // links
      ];
      const neck = gW * 0.52;
      for (const [nx, ny, tx, ty] of dirs) {
        const pt = (along, out) => [tx * along + nx * out, ty * along + ny * out];
        const pts = [
          pt(-s, s),
          pt(-neck, s),
          pt(-neck, s + gOut * 0.45),
          pt(-gW, s + gOut * 0.45),
          pt(-gW, s + gOut),
          pt(gW, s + gOut),
          pt(gW, s + gOut * 0.45),
          pt(neck, s + gOut * 0.45),
          pt(neck, s),
          pt(s, s),
        ];
        for (let i = 0; i < pts.length - 1; i++) {
          pushSeg(pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1], w);
        }
      }
    };
    const sOuter = peripheryMode ? 0.90 : 0.85;
    drawGateSquare(sOuter, 0.14, 0.095, 0.50);
    drawGateSquare(sOuter - 0.042, 0.125, 0.082, 0.36);
    drawGateSquare(sOuter - 0.082, 0.11, 0.070, 0.28);
  }

  commit();
}

// =========================================================================
// 3. PERZISCHE SHAMSA & GIRIH QUASI-KRISTALKOEPEL (Isfahan, 15e eeuw)
//    10-voudige en 20-voudige quasi-kristallijne koepel-projectie (Lotfollah / Shah)
// =========================================================================
export function bouwGirihKoepel(t, buf, opts = {}) {
  const { peripheryMode = false } = opts;
  const { pushSeg, pushCir, commit } = makePusher(buf, opts);

  const folds = 10;
  const domeSpin = t * 0.032;
  const breath = 1 + 0.03 * Math.sin(t * 0.8);

  // Koepel-projectie (geeft de karakteristieke Perzische koepel-kromming naar de rand!)
  const domePt = (r, ang) => {
    const rk = (2 / Math.PI) * Math.atan(r * 1.48) * 1.08 * breath;
    return [Math.cos(ang) * rk, Math.sin(ang) * rk];
  };

  // Concentrische Girih-sterlagen (op gulden-snede verhoudingen phi^k)
  const rings = [0.16, 0.28, 0.45, 0.72, 1.15, 1.85];
  rings.forEach((rVal, ri) => {
    if (peripheryMode && ri < 2) return;
    const n = ri >= 2 ? 20 : 10;
    const phase = domeSpin * (ri % 2 === 0 ? 1 : -0.65) + (ri * Math.PI) / n;
    const rNext = rings[ri + 1] || rVal * 1.45;
    const rMid = (rVal + rNext) * 0.5;
    const shimmer = 0.5 + 0.5 * Math.sin(t * 1.2 - ri * 0.8);
    const w = (0.34 + 0.22 * shimmer) * (1 - ri * 0.07) * (peripheryMode ? 0.82 : 1.0);

    // Ster-polygonen en strik-patronen (Girih decagon + bowtie + kite)
    for (let i = 0; i < n; i++) {
      const a0 = (i / n) * TAU + phase;
      const a1 = ((i + 1) / n) * TAU + phase;
      const a2 = ((i + 2) / n) * TAU + phase;
      const aHalf = ((i + 0.5) / n) * TAU + phase;
      const aStep3 = ((i + 3) / n) * TAU + phase;

      const pIn = domePt(rVal, a0);
      const pInNext = domePt(rVal, a1);
      const pMid = domePt(rMid, aHalf);
      const pOut = domePt(rNext, a0);
      const pOutNext = domePt(rNext, a1);
      const pStar = domePt(rVal * PHI * 0.78, a2);

      // Ruit- en ster-ribben van de Girih-tegel
      pushSeg(pIn[0], pIn[1], pMid[0], pMid[1], w * 1.15);
      pushSeg(pMid[0], pMid[1], pInNext[0], pInNext[1], w * 1.15);
      pushSeg(pMid[0], pMid[1], pOut[0], pOut[1], w);
      pushSeg(pMid[0], pMid[1], pOutNext[0], pOutNext[1], w);
      pushSeg(pIn[0], pIn[1], pStar[0], pStar[1], w * 0.65);

      // Verweven secundaire quasi-kristal koorden (5-voudige Penrose-hoeken 72° / 36°)
      if (ri >= 1 && ri <= 4) {
        const pCross = domePt(rMid * 1.06, aStep3);
        pushSeg(pIn[0], pIn[1], pCross[0], pCross[1], w * 0.42);
      }
    }

    // Fijne koepel-ring rond elke Shamsa-etage
    const [rx, ry] = domePt(rVal, 0);
    pushCir(0, 0, Math.hypot(rx, ry), 0.22 * (1 - ri * 0.08));
  });

  // Centrale 10-puntige Gouden Shamsa (zonnerozet in de top van de koepel)
  if (!peripheryMode) {
    for (let i = 0; i < folds; i++) {
      const a0 = (i / folds) * TAU + domeSpin * 1.5;
      const a3 = ((i + 3) / folds) * TAU + domeSpin * 1.5;
      const p0 = domePt(0.16, a0);
      const p3 = domePt(0.16, a3);
      pushSeg(p0[0], p0[1], p3[0], p3[1], 0.62);
    }
  }

  commit();
}

// =========================================================================
// 4. INDRA'S NET (Avatamsaka Sutra, 3e eeuw: Het Oer-Hologram)
//    Hyperbolisch spiegelnet van geslepen juwelen die elkaar in resonantie weerspiegelen
// =========================================================================
export function bouwIndrasNet(t, buf, opts = {}) {
  const { peripheryMode = false } = opts;
  const { pushSeg, pushCir, commit } = makePusher(buf, opts);

  // Bouw een hyperbolische ringstructuur van knooppunten (juwelen) op de Poincaré-schijf
  const rings = [
    { r: 0.00, n: 1,  speed: 0.0 },
    { r: 0.26, n: 7,  speed: 0.07 },
    { r: 0.52, n: 14, speed: -0.05 },
    { r: 0.76, n: 21, speed: 0.035 },
    { r: 0.94, n: 28, speed: -0.022 },
  ];

  const layers = rings.map((ring, li) => {
    const pts = [];
    for (let i = 0; i < ring.n; i++) {
      const ang = (i / ring.n) * TAU + t * ring.speed + li * 0.22;
      // Subtiele hyperbolische ademhaling per juweel
      const r = ring.r * (1 + 0.025 * Math.sin(t * 1.1 - li * 0.9 + i * 0.4));
      pts.push([Math.cos(ang) * r, Math.sin(ang) * r, ang, r]);
    }
    return pts;
  });

  // Teken hyperbolische draden tussen elk juweel en zijn buren (zelfde ring + aangrenzende ringen)
  const waveRadius = (t * 0.42) % 1.35;
  const drawJewel = (x, y, rNode, pulse) => {
    // Geslepen juweel: buitenste spiegelcirkel + binnenste ster-reflectie
    pushCir(x, y, rNode, 0.42 + 0.52 * pulse);
    pushCir(x, y, rNode * 0.45, 0.35 + 0.45 * pulse);
    const s = rNode * (1.25 + 0.55 * pulse);
    pushSeg(x - s, y, x + s, y, 0.24 + 0.38 * pulse);
    pushSeg(x, y - s, x, y + s, 0.24 + 0.38 * pulse);
  };

  for (let li = peripheryMode ? 2 : 0; li < layers.length; li++) {
    const layer = layers[li];
    const rFactor = 1 - li * 0.16;
    for (let i = 0; i < layer.length; i++) {
      const [x, y, , r] = layer[i];
      // Weerspiegelingsgolf die van het centrale juweel naar alle andere juwelen straalt
      const distWave = Math.abs(r - waveRadius);
      const pulse = Math.exp(-distWave * distWave * 28.0);
      const jewelR = (li === 0 ? 0.036 : 0.026 * rFactor) * (1 + 0.18 * pulse);
      drawJewel(x, y, jewelR, pulse);

      // Verbindingen langs de eigen ring
      if (layer.length > 1) {
        const [nx, ny] = layer[(i + 1) % layer.length];
        pushSeg(x, y, nx, ny, 0.22 + 0.26 * pulse);
      }

      // Verbindingen naar de volgende ring (elke knoop straalt naar 2-3 juwelen)
      if (li + 1 < layers.length) {
        const next = layers[li + 1];
        const ratio = next.length / layer.length;
        const baseJ = Math.round(i * ratio);
        for (const off of [-1, 0, 1]) {
          const j = ((baseJ + off) % next.length + next.length) % next.length;
          const [tx, ty] = next[j];
          const w = (off === 0 ? 0.30 : 0.16) * (0.65 + 0.75 * pulse);
          pushSeg(x, y, tx, ty, w);
        }
      }
    }
  }

  // Horizonring van het oneindige net
  pushCir(0, 0, 0.97, 0.28);
  commit();
}

export const LEGENDARISCH_LIJST = [
  { id: 'itjing', naam: 'I Tjing · 64 Hexagrammen (Q6)', kort: '6D binaire hyperkubus & Shao Yong cirkel', build: bouwITjingQ6 },
  { id: 'sriyantra', naam: 'Sri Yantra · Meru Chakra', kort: '9 driehoeken (43-voud) + lotussen + Bhupura', build: bouwSriYantra },
  { id: 'girih', naam: 'Isfahan · Girih-Koepel', kort: '10/20-voudige Perzische quasi-kristalkoepel', build: bouwGirihKoepel },
  { id: 'indrasnet', naam: "Indra's Net · Juwelen-Hologram", kort: 'Hyperbolisch spiegelnet van oneindige reflecties', build: bouwIndrasNet },
];
