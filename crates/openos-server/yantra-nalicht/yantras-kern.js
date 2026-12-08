// Alle 24 levende hoogdimensionale 2D-yantras (geextraheerd uit yantras_24_live.html)
// Met ondersteuning voor dual-channel superpositie, rotatie, schaal, synaptische koppeling en latent morphing.
  const PI = Math.PI;
  const TAU = 2 * PI;
  const PHI = (1 + Math.sqrt(5)) * 0.5;
  const SQRT2 = Math.sqrt(2);
  const SQRT3 = Math.sqrt(3);
  const PRIMES = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];

  function uClock(idx1, t) {
    return 0.20 * Math.sqrt(PRIMES[idx1 - 1]) * t;
  }
  function sm(a, b, x) {
    const u = Math.max(0, Math.min(1, (x - a) / (b - a)));
    return u * u * (3 - 2 * u);
  }
  function gcd(a, b) {
    a = Math.abs(a); b = Math.abs(b);
    while (b) { const r = a % b; a = b; b = r; }
    return a;
  }

  // Reusable primitive buffers (zero per-frame GC churn!)
  export const MAX_SEGS = 12000;
export const MAX_CIRS = 8000;
let _targetSeg = new Float32Array(MAX_SEGS * 5);
let _targetCir = new Float32Array(MAX_CIRS * 4);
let segCount = 0;
let cirCount = 0;
let _rotC = 1, _rotS = 0, _scale = 1, _wMul = 1;

export function maakBuffer() {
  return { segBuf: new Float32Array(MAX_SEGS * 5), cirBuf: new Float32Array(MAX_CIRS * 4), segCount: 0, cirCount: 0 };
}
function resetPrims() { segCount = 0; cirCount = 0; }
function addSeg(x1, y1, x2, y2, w) {
  if (segCount >= MAX_SEGS) return;
  if (!Number.isFinite(x1) || !Number.isFinite(y1) || !Number.isFinite(x2) || !Number.isFinite(y2)) return;
  const rx1 = (x1 * _rotC - y1 * _rotS) * _scale;
  const ry1 = (x1 * _rotS + y1 * _rotC) * _scale;
  const rx2 = (x2 * _rotC - y2 * _rotS) * _scale;
  const ry2 = (x2 * _rotS + y2 * _rotC) * _scale;
  const i = segCount * 5;
  _targetSeg[i] = rx1; _targetSeg[i + 1] = ry1; _targetSeg[i + 2] = rx2; _targetSeg[i + 3] = ry2; _targetSeg[i + 4] = w * _wMul;
  segCount++;
}
function addCir(cx, cy, r, w) {
  if (cirCount >= MAX_CIRS || r <= 0 || !Number.isFinite(r) || !Number.isFinite(cx) || !Number.isFinite(cy)) return;
  if (r > 5.5) {
    const dist = Math.hypot(cx, cy);
    if (Math.abs(dist - r) > 1.8) return;
    const nx = cx / dist, ny = cy / dist;
    const d = dist - r;
    const px = d * nx, py = d * ny;
    const tx = -ny, ty = nx;
    addSeg(px - 2.2 * tx, py - 2.2 * ty, px + 2.2 * tx, py + 2.2 * ty, w);
    return;
  }
  const rcx = (cx * _rotC - cy * _rotS) * _scale;
  const rcy = (cx * _rotS + cy * _rotC) * _scale;
  const i = cirCount * 4;
  _targetCir[i] = rcx; _targetCir[i + 1] = rcy; _targetCir[i + 2] = r * _scale; _targetCir[i + 3] = w * _wMul;
  cirCount++;
}

  function clipLineBox(a, b, c, lim) {
    const pts = [];
    if (Math.abs(b) > 1e-12) {
      for (const x of [-lim, lim]) {
        const y = -(a * x + c) / b;
        if (y >= -lim - 1e-7 && y <= lim + 1e-7) pts.push([x, Math.max(-lim, Math.min(lim, y))]);
      }
    }
    if (Math.abs(a) > 1e-12) {
      for (const y of [-lim, lim]) {
        const x = -(b * y + c) / a;
        if (x >= -lim - 1e-7 && x <= lim + 1e-7) pts.push([Math.max(-lim, Math.min(lim, x)), y]);
      }
    }
    const uniq = [];
    for (const p of pts) {
      if (!uniq.some(q => Math.hypot(q[0] - p[0], q[1] - p[1]) < 1e-5)) uniq.push(p);
    }
    return uniq.length >= 2 ? [uniq[0][0], uniq[0][1], uniq[1][0], uniq[1][1]] : null;
  }

  // Quaternion helpers
  function qMul(a, b) {
    return [
      a[0]*b[0] - a[1]*b[1] - a[2]*b[2] - a[3]*b[3],
      a[0]*b[1] + a[1]*b[0] + a[2]*b[3] - a[3]*b[2],
      a[0]*b[2] - a[1]*b[3] + a[2]*b[0] + a[3]*b[1],
      a[0]*b[3] + a[1]*b[2] - a[2]*b[1] + a[3]*b[0]
    ];
  }
  function qExp(ax, ay, az, ang) {
    const s = Math.sin(ang), c = Math.cos(ang);
    return [c, ax * s, ay * s, az * s];
  }
  const INV_SQRT18 = 1 / Math.sqrt(18);
  function projD(q) {
    return [
      0.96 * (q[0] + 2 * q[1] + 2 * q[2]) / 3,
      0.96 * (2 * q[0] - 2 * q[1] + q[2] + 3 * q[3]) * INV_SQRT18
    ];
  }

  // =========================================================================
  // PRECOMPUTATIONS (lazy-cached on first use for instant page load!)
  // =========================================================================

  // #2 Nadering analytic P(x)
  const KEPLER_K = 0.1149420448532962;
  const NADERING_COS3 = new Float64Array(64);
  for (let k = 0; k < 64; k++) NADERING_COS3[k] = Math.cos(PI / (3 + k));
  const NADERING_PSI = new Float64Array(66);
  NADERING_PSI[2] = PI / 2 + PI / 3; // clockwise variant aligned with upright triangle P3 at pi/2
  NADERING_PSI[3] = PI / 2;
  for (let n = 4; n < 66; n++) NADERING_PSI[n] = NADERING_PSI[n - 1] - PI / (n - 1);

  function naderingP(x) {
    let prod = 1.0;
    for (let k = 0; k < 64; k++) {
      prod *= NADERING_COS3[k] / Math.cos(PI / (x + k));
    }
    return prod * Math.exp((PI * PI * 0.5) * (1 / (x + 63.5) - 1 / 66.5));
  }

  // #4 Alspiegel generators (8 kissing rings at 2a*(u,v))
  const ALS_A = 0.255;
  const ALS_GENS = [];
  for (let u = -1; u <= 1; u++) {
    for (let v = -1; v <= 1; v++) {
      if (u === 0 && v === 0) continue;
      ALS_GENS.push({ cx: 2 * u, cy: 2 * v, c2: 4 * (u * u + v * v), q: 4 * (u * u + v * v) - 1 });
    }
  }
  function invertIntCircle(c, g) {
    const b2 = c.q - 2 * (g.cx * c.vx + g.cy * c.vy) + g.c2 * c.b;
    const vx2 = c.vx + g.cx * (b2 - c.b);
    const vy2 = c.vy + g.cy * (b2 - c.b);
    const q2 = g.c2 * b2 + 2 * (g.cx * (c.vx - c.b * g.cx) + g.cy * (c.vy - c.b * g.cy)) + c.b;
    return { b: b2, vx: vx2, vy: vy2, q: q2 };
  }

  // #8 Parelsnede lazy 3D Soddy sphere cache
  let soddyCache = null;
  function getSoddySpheres() {
    if (soddyCache) return soddyCache;
    const start = [
      [-1, 0, 0, 0, 1],
      [2, 0, 0, 1, 0],
      [2, 0, 0, -1, 0],
      [3, 2, 0, 0, 1],
      [3, 1, 1, 0, 1]
    ];
    const cmp = (a, b) => a[0]-b[0] || a[1]-b[1] || a[2]-b[2] || a[3]-b[3] || a[4]-b[4];
    const qKey = q => q.map(s => s.join(',')).join('|');
    const sKey = s => s.join(',');
    const visitedQ = new Set();
    const visitedS = new Set();
    const spheres = [];
    const queue = [];

    start.sort(cmp);
    visitedQ.add(qKey(start));
    for (const s of start) { visitedS.add(sKey(s)); spheres.push(s); }
    queue.push(start);

    const MAX_B = 115;
    let head = 0;
    while (head < queue.length) {
      const quint = queue[head++];
      const sum = [0, 0, 0, 0, 0];
      for (let j = 0; j < 5; j++) for (let k = 0; k < 5; k++) sum[k] += quint[j][k];
      for (let i = 0; i < 5; i++) {
        const ns = [
          sum[0] - 2 * quint[i][0],
          sum[1] - 2 * quint[i][1],
          sum[2] - 2 * quint[i][2],
          sum[3] - 2 * quint[i][3],
          sum[4] - 2 * quint[i][4]
        ];
        if (ns[0] >= quint[i][0] && ns[0] <= MAX_B) {
          const nq = quint.slice();
          nq[i] = ns;
          nq.sort(cmp);
          const kq = qKey(nq);
          if (!visitedQ.has(kq)) {
            visitedQ.add(kq);
            const ks = sKey(ns);
            if (!visitedS.has(ks)) { visitedS.add(ks); spheres.push(ns); }
            queue.push(nq);
          }
        }
      }
    }
    const packed = new Float32Array(spheres.length * 5);
    for (let i = 0; i < spheres.length; i++) {
      const s = spheres[i];
      packed[i*5] = s[0];
      packed[i*5+1] = s[1];
      packed[i*5+2] = SQRT3 * s[2];
      packed[i*5+3] = s[3];
      packed[i*5+4] = s[4];
    }
    soddyCache = packed;
    return soddyCache;
  }

  // #13 Guldendrift lazy {5,4} geodesic cache
  let guldenCache = null;
  function getGuldenGeodesics() {
    if (guldenCache) return guldenCache;
    const sphi = Math.sqrt(PHI);
    const rDiag2 = Math.sqrt(5) - 2;
    const cDiag = Math.sqrt(2 / PHI) * Math.cos(PI / 4);
    function refl(m, zx, zy) {
      if (m === 0) return [zx, -zy];
      if (m === 1) return [-zx, zy];
      if (m === 2) {
        const dx = zx - sphi, dy = zy, s = (1 / PHI) / (dx*dx + dy*dy);
        return [sphi + dx * s, dy * s];
      }
      if (m === 3) {
        const dx = zx, dy = zy - sphi, s = (1 / PHI) / (dx*dx + dy*dy);
        return [dx * s, sphi + dy * s];
      }
      const dx = zx - cDiag, dy = zy - cDiag, s = rDiag2 / (dx*dx + dy*dy);
      return [cDiag + dx * s, cDiag + dy * s];
    }
    const normPair = (a, b) => {
      a = ((a % TAU) + TAU) % TAU;
      b = ((b % TAU) + TAU) % TAU;
      return a <= b ? [a, b] : [b, a];
    };
    const geodRad = (a, b) => {
      let diff = Math.abs(b - a);
      if (diff > PI) diff = TAU - diff;
      const d = 0.5 * diff;
      return Math.abs(PI * 0.5 - d) < 1e-6 ? 1e9 : Math.tan(d);
    };
    const kOf = (a, b) => Math.round(a * 1e5) + '_' + Math.round(b * 1e5);
    const thAx = Math.acos(1 / sphi);
    const thD = Math.acos(Math.sqrt(PHI * 0.5));
    const seeds = [
      normPair(0, PI),
      normPair(PI * 0.5, 1.5 * PI),
      normPair(-thAx, thAx),
      normPair(PI * 0.5 - thAx, PI * 0.5 + thAx),
      normPair(PI * 0.25 - thD, PI * 0.25 + thD)
    ];
    const seen = new Set();
    const out = [];
    const queue = [];
    for (const s of seeds) {
      const k = kOf(s[0], s[1]);
      if (!seen.has(k)) { seen.add(k); out.push(s); queue.push(s); }
    }
    let head = 0;
    while (head < queue.length) {
      const [a, b] = queue[head++];
      const zax = Math.cos(a), zay = Math.sin(a), zbx = Math.cos(b), zby = Math.sin(b);
      for (let m = 0; m < 5; m++) {
        const [a2x, a2y] = refl(m, zax, zay);
        const [b2x, b2y] = refl(m, zbx, zby);
        const p = normPair(Math.atan2(a2y, a2x), Math.atan2(b2y, b2x));
        if (geodRad(p[0], p[1]) >= 0.005) {
          const k = kOf(p[0], p[1]);
          if (!seen.has(k)) { seen.add(k); out.push(p); queue.push(p); }
        }
      }
    }
    guldenCache = out;
    return guldenCache;
  }

  // #15 E8 Dertigkroon lazy cache
  let e8Cache = null;
  function getE8() {
    if (e8Cache) return e8Cache;
    const roots = [];
    for (let i = 0; i < 8; i++) {
      for (let j = i + 1; j < 8; j++) {
        for (const si of [-1, 1]) for (const sj of [-1, 1]) {
          const v = [0,0,0,0,0,0,0,0]; v[i] = si; v[j] = sj; roots.push(v);
        }
      }
    }
    for (let mask = 0; mask < 256; mask++) {
      let bits = 0; for (let i = 0; i < 8; i++) if ((mask >> i) & 1) bits++;
      if (bits % 2 === 0) {
        const v = new Array(8);
        for (let i = 0; i < 8; i++) v[i] = ((mask >> i) & 1) ? -0.5 : 0.5;
        roots.push(v);
      }
    }
    const b = [
      [0.5,-0.5,-0.5,-0.5,-0.5,-0.5,-0.5,0.5],
      [1,1,0,0,0,0,0,0],
      [-1,1,0,0,0,0,0,0],
      [0,-1,1,0,0,0,0,0],
      [0,0,-1,1,0,0,0,0],
      [0,0,0,-1,1,0,0,0],
      [0,0,0,0,-1,1,0,0],
      [0,0,0,0,0,-1,1,0]
    ];
    const dot8 = (x, y) => x[0]*y[0]+x[1]*y[1]+x[2]*y[2]+x[3]*y[3]+x[4]*y[4]+x[5]*y[5]+x[6]*y[6]+x[7]*y[7];
    const applyC = x => {
      const y = x.slice();
      for (let r = 7; r >= 0; r--) {
        const d = dot8(y, b[r]);
        for (let i = 0; i < 8; i++) y[i] -= d * b[r][i];
      }
      return y;
    };
    const dirs = [];
    let cur = b[0].slice();
    for (let k = 0; k < 30; k++) { dirs.push(cur); cur = applyC(cur); }
    const edges = [];
    for (let i = 0; i < 240; i++) {
      for (let j = i + 1; j < 240; j++) {
        let n2 = 0;
        const diff = new Array(8);
        for (let k = 0; k < 8; k++) { diff[k] = roots[i][k] - roots[j][k]; n2 += diff[k]*diff[k]; }
        if (Math.abs(n2 - 2) < 1e-6) {
          for (let d = 0; d < 30; d++) {
            let ok = true;
            for (let k = 0; k < 8; k++) if (Math.abs(diff[k] - dirs[d][k]) > 1e-6) { ok = false; break; }
            if (ok) { edges.push(i, j); break; }
          }
        }
      }
    }
    const ms = [1, 7, 11, 13];
    const planes = [];
    for (const m of ms) {
      const alpha = TAU * m / 30;
      let am = null;
      for (let ei = 0; ei < 8; ei++) {
        const v = [0,0,0,0,0,0,0,0]; v[ei] = 1;
        const sum = [0,0,0,0,0,0,0,0];
        let ck = v;
        for (let k = 0; k < 30; k++) {
          const w = Math.cos(k * alpha) / 15;
          for (let c = 0; c < 8; c++) sum[c] += w * ck[c];
          ck = applyC(ck);
        }
        const norm = Math.sqrt(dot8(sum, sum));
        if (norm > 1e-9) { am = sum.map(z => z / norm); break; }
      }
      const cam = applyC(am);
      const s = Math.sin(alpha), c = Math.cos(alpha);
      const bm = cam.map((val, i) => (val - c * am[i]) / s);
      planes.push([am, bm]);
    }
    // Precompute z_m for all 240 roots -> 4*2 floats per root
    const zTable = new Float32Array(240 * 8);
    for (let i = 0; i < 240; i++) {
      for (let j = 0; j < 4; j++) {
        zTable[i*8 + j*2] = dot8(roots[i], planes[j][0]);
        zTable[i*8 + j*2 + 1] = dot8(roots[i], planes[j][1]);
      }
    }
    e8Cache = { zTable, edges: new Uint16Array(edges) };
    return e8Cache;
  }

  // #16 H4 600-cell lazy cache
  let h4Cache = null;
  function getH4() {
    if (h4Cache) return h4Cache;
    const invPhi = 1 / PHI;
    const verts = [];
    for (let i = 0; i < 4; i++) for (const s of [-1, 1]) { const q = [0,0,0,0]; q[i] = s; verts.push(q); }
    for (let m = 0; m < 16; m++) verts.push([ (m&1)?-0.5:0.5, (m&2)?-0.5:0.5, (m&4)?-0.5:0.5, (m&8)?-0.5:0.5 ]);
    const evenPerms = [
      [0,1,2,3],[0,2,3,1],[0,3,1,2],[1,0,3,2],[1,2,0,3],[1,3,2,0],
      [2,0,1,3],[2,1,3,0],[2,3,0,1],[3,0,2,1],[3,1,0,2],[3,2,1,0]
    ];
    const vals = [PHI*0.5, 0.5, invPhi*0.5, 0];
    for (const p of evenPerms) {
      for (let m = 0; m < 8; m++) {
        const q = [0,0,0,0]; let bit = 0;
        for (let pos = 0; pos < 4; pos++) {
          const v = vals[p[pos]];
          if (v !== 0) { q[pos] = ((m >> bit) & 1) ? -v : v; bit++; }
        }
        verts.push(q);
      }
    }
    const edges = [];
    const target = PHI * 0.5;
    for (let i = 0; i < 120; i++) for (let j = i + 1; j < 120; j++) {
      const dot = verts[i][0]*verts[j][0]+verts[i][1]*verts[j][1]+verts[i][2]*verts[j][2]+verts[i][3]*verts[j][3];
      if (Math.abs(dot - target) < 1e-9) edges.push(i, j);
    }
    h4Cache = { verts, edges: new Uint16Array(edges) };
    return h4Cache;
  }

  // #17 F4 24-cell + dual lazy cache
  let f4Cache = null;
  function getF4() {
    if (f4Cache) return f4Cache;
    const A = [], B = [];
    for (let i = 0; i < 4; i++) for (const s of [-1, 1]) { const q = [0,0,0,0]; q[i] = s; A.push(q); }
    for (let m = 0; m < 16; m++) A.push([(m&1)?-0.5:0.5, (m&2)?-0.5:0.5, (m&4)?-0.5:0.5, (m&8)?-0.5:0.5]);
    const s2 = 1 / SQRT2;
    for (let i = 0; i < 4; i++) for (let j = i + 1; j < 4; j++) {
      for (const si of [-s2, s2]) for (const sj of [-s2, s2]) {
        const q = [0,0,0,0]; q[i] = si; q[j] = sj; B.push(q);
      }
    }
    const dot4 = (x, y) => x[0]*y[0]+x[1]*y[1]+x[2]*y[2]+x[3]*y[3];
    const edgesA = [], edgesB = [], rays = [];
    for (let i = 0; i < 24; i++) for (let j = i + 1; j < 24; j++) {
      if (Math.abs(dot4(A[i], A[j]) - 0.5) < 1e-9) edgesA.push(i, j);
      if (Math.abs(dot4(B[i], B[j]) - 0.5) < 1e-9) edgesB.push(i, j);
    }
    for (let i = 0; i < 24; i++) for (let j = i + 1; j < 24; j++) {
      if (Math.abs(dot4(A[i], A[j]) - 0.5) < 1e-9) {
        for (let k = j + 1; k < 24; k++) {
          if (Math.abs(dot4(A[i], A[k]) - 0.5) < 1e-9 && Math.abs(dot4(A[j], A[k]) - 0.5) < 1e-9) {
            rays.push([(A[i][0]+A[j][0]+A[k][0])/3, (A[i][1]+A[j][1]+A[k][1])/3, (A[i][2]+A[j][2]+A[k][2])/3, (A[i][3]+A[j][3]+A[k][3])/3]);
          }
        }
      }
    }
    f4Cache = { A, B, edgesA, edgesB, rays };
    return f4Cache;
  }

  // #10 Einderkeer normals
  const EINDER_NORMALS = (() => {
    const ip = 1 / PHI, list = [];
    list.push([[1,0,0], 1.0], [[0,1,0], 1.0], [[0,0,1], 1.0]);
    for (const s1 of [-1, 1]) for (const s2 of [-1, 1]) {
      list.push([[1, s1*ip, s2*PHI], 1.0], [[s2*PHI, 1, s1*ip], 1.0], [[s1*ip, s2*PHI, 1], 1.0]);
    }
    list.push([[1,1,1], 0.6], [[1,1,-1], 0.6], [[1,-1,1], 0.6], [[-1,1,1], 0.6]);
    for (const s of [-1, 1]) {
      list.push([[s*ip, 0, PHI], 0.6], [[PHI, s*ip, 0], 0.6], [[0, PHI, s*ip], 0.6]);
      list.push([[0, s, PHI], 0.8], [[PHI, 0, s], 0.8], [[s, PHI, 0], 0.8]);
    }
    const d = Math.hypot(1, PHI);
    const B = [[1,0,0], [0, PHI/d, -1/d], [0, 1/d, PHI/d]];
    return list.map(([n, w]) => {
      const nl = Math.hypot(n[0], n[1], n[2]);
      const u = [n[0]/nl, n[1]/nl, n[2]/nl];
      return [
        B[0][0]*u[0]+B[0][1]*u[1]+B[0][2]*u[2],
        B[1][0]*u[0]+B[1][1]*u[1]+B[1][2]*u[2],
        B[2][0]*u[0]+B[2][1]*u[1]+B[2][2]*u[2],
        w
      ];
    });
  })();

  // #24 Jacobi 4x4 symmetric eigenvalues
  const H4_MAT = new Float64Array(16);
  const H4_VALS = new Float64Array(4);
  function eigvals4x4() {
    for (let iter = 0; iter < 18; iter++) {
      let p = 0, q = 1, maxV = 0;
      for (let i = 0; i < 4; i++) for (let j = i + 1; j < 4; j++) {
        const av = Math.abs(H4_MAT[i*4+j]);
        if (av > maxV) { maxV = av; p = i; q = j; }
      }
      if (maxV < 1e-11) break;
      const app = H4_MAT[p*4+p], aqq = H4_MAT[q*4+q], apq = H4_MAT[p*4+q];
      const tau = (aqq - app) / (2 * apq);
      const t = tau >= 0 ? 1 / (tau + Math.sqrt(1 + tau*tau)) : -1 / (-tau + Math.sqrt(1 + tau*tau));
      const c = 1 / Math.sqrt(1 + t*t), s = t * c;
      for (let r = 0; r < 4; r++) {
        if (r !== p && r !== q) {
          const arp = H4_MAT[r*4+p], arq = H4_MAT[r*4+q];
          H4_MAT[r*4+p] = H4_MAT[p*4+r] = c * arp - s * arq;
          H4_MAT[r*4+q] = H4_MAT[q*4+r] = s * arp + c * arq;
        }
      }
      H4_MAT[p*4+p] = app - t * apq;
      H4_MAT[q*4+q] = aqq + t * apq;
      H4_MAT[p*4+q] = H4_MAT[q*4+p] = 0;
    }
    H4_VALS[0] = H4_MAT[0]; H4_VALS[1] = H4_MAT[5]; H4_VALS[2] = H4_MAT[10]; H4_VALS[3] = H4_MAT[15];
    // Insertion sort 4 items
    for (let i = 1; i < 4; i++) {
      const v = H4_VALS[i]; let j = i - 1;
      while (j >= 0 && H4_VALS[j] > v) { H4_VALS[j+1] = H4_VALS[j]; j--; }
      H4_VALS[j+1] = v;
    }
  }

  // Interactive λ drag state for #14 Drakenroos
  let drakenManual = false;
  let drakenLambda = { x: Math.cos(PI / 9), y: Math.sin(PI / 9) };

  // =========================================================================
  // ALL 24 YANTRAS
  // =========================================================================
  const YANTRAS = [
    {
      id: 1, name: 'Keerwater', dim: 'T⁴ ⊂ ℝ⁸', author: 'Astra & Fable', group: 'Oer-vier',
      desc: '180 kaarsrechte, starre draden van exact gelijke lengte. Vier irrationele fasen op een 4-torus in ℝ⁸ laten de gebogen negenpuntige lichtster splitsen en vloeien terwijl geen enkele draad ooit buigt.',
      build(t) {
        const b = Math.pow(Math.sin(PI * t / 20), 2);
        const u3 = 0.20 * Math.sqrt(2) * t;
        const u5 = 0.20 * Math.sqrt(3) * t;
        const u7 = 0.20 * Math.sqrt(5) * t;
        const u9 = 0.20 * Math.sqrt(7) * t;
        const a3 = 0.27 * Math.sin(u3), a5 = 0.15 * Math.sin(u5), a7 = 0.11 * Math.sin(u7), a9 = 0.42 * Math.cos(u9);
        const ms = [3, 5, 7, 9], as = [a3, a5, a7, a9], us = [u3, u5, u7, u9];
        function evalG(th) {
          // Original plate h0(th) = 1 + cos^3(3*(th - pi/2))/39
          const t0 = th - PI * 0.5;
          const u0 = Math.cos(3 * t0);
          const g0 = (u0 * u0 * u0) / 39;
          const dg0 = -9 * u0 * u0 * Math.sin(3 * t0) / 39;
          let g1 = 0, dg1 = 0;
          for (let k = 0; k < 4; k++) {
            const m = ms[k], c = as[k] / (1 - m * m), ph = m * th + us[k];
            g1 += c * Math.cos(ph);
            dg1 -= c * m * Math.sin(ph);
          }
          return [(1 - b) * g0 + b * g1, (1 - b) * dg0 + b * dg1];
        }
        const dx = evalG(0)[0], dy = evalG(PI * 0.5)[0];
        const sc = 0.94;
        for (let j = 0; j < 180; j++) {
          const th = PI * j / 180 + PI * 0.5;
          const [g, dg] = evalG(th);
          const nx = Math.cos(th), ny = Math.sin(th), vx = -ny, vy = nx;
          const ax = ((g + 1) * nx + dg * vx - dx) * sc;
          const ay = ((g + 1) * ny + dg * vy - dy) * sc;
          const bx = ((g - 1) * nx + dg * vx - dx) * sc;
          const by = ((g - 1) * ny + dg * vy - dy) * sc;
          addSeg(ax, ay, bx, by, 0.72);
        }
      }
    },
    {
      id: 2, name: 'Nadering', dim: 'Continuüm ∞D', author: 'Fable & Astra', group: 'Oer-vier',
      desc: 'Het aantal zijden wordt een reëel getal via de analytische Gamma-wet P(x+1) = cos(π/x)·P(x). Niets draait: elke veelhoek groeit een nieuwe hoek op de gouden draad en zakt naar binnen rond de onaangeraakte Kepler-Bouwkamp-pupil.',
      build(t) {
        const sc = 0.94;
        const tau = ((t / 8) % 1 + 1) % 1;
        // Fixed inner golden iris glow + Kepler-Bouwkamp boundary K
        addCir(0, 0, KEPLER_K * sc, 1.35);
        addCir(0, 0, (KEPLER_K + 0.004) * sc, 0.75);
        addCir(0, 0, (KEPLER_K + 0.009) * sc, 0.45);
        for (let j = 2; j <= 58; j++) {
          const x = j + tau;
          const rIn = naderingP(x + 1);
          const rOut = rIn / Math.cos(PI / x);
          const w = sm(2, 3, x) * (1 - sm(56, 58, x));
          if (w < 1e-4) continue;
          const psi = NADERING_PSI[j];
          const verts = new Array(j + 1);
          for (let i = 0; i < j; i++) {
            const thI = psi - PI * tau / x - TAU * i / x;
            const ang = thI - PI / x;
            verts[i] = [rOut * Math.cos(ang) * sc, rOut * Math.sin(ang) * sc];
          }
          const rNew = rIn / Math.cos(PI * tau / x);
          verts[j] = [rNew * Math.cos(psi) * sc, rNew * Math.sin(psi) * sc];
          const wEdge = w * Math.min(1.0, (rOut - rIn) * 60.0);
          for (let i = 0; i <= j; i++) {
            const a = verts[i], b = verts[(i + 1) % (j + 1)];
            // Clip giant outer j=2 polygon to viewport [-1.4, 1.4]
            if (Math.max(Math.abs(a[0]), Math.abs(a[1]), Math.abs(b[0]), Math.abs(b[1])) > 1.8) {
              const seg = clipLineBox(a[1] - b[1], b[0] - a[0], a[0]*b[1] - a[1]*b[0], 1.25);
              if (seg) addSeg(seg[0], seg[1], seg[2], seg[3], wEdge);
            } else {
              addSeg(a[0], a[1], b[0], b[1], wEdge);
            }
          }
          // Accent thread segment from V_j to first tangency point
          if (j >= 3) {
            const th0 = psi - PI * tau / x;
            const tx = rIn * Math.cos(th0) * sc, ty = rIn * Math.sin(th0) * sc;
            addSeg(verts[j][0], verts[j][1], tx, ty, wEdge * 0.9);
          }
        }
      }
    },
    {
      id: 3, name: 'Zeventij', dim: '5D in ℤ⁷', author: 'Fable & Astra', group: 'Oer-vier',
      desc: '2D-snede door het 7D-rooster ℤ⁷ met een 5-dimensionale fasongolf door de interne ruimte. Het enige 7-voudige midden opent tot een zevenhoek terwijl lijnen elkaar inhalen en elke 16 seconden exact in één punt terugkeren.',
      build(t) {
        const d = 0.92 / 12;
        const bound = 0.92;
        const sigma = t / 16;
        const s2 = Math.pow(Math.sin(PI * sigma), 2);
        const e = [], u = [], gam = [];
        for (let k = 0; k < 7; k++) {
          const th = k * PI / 7;
          e.push([Math.cos(th), Math.sin(th)]);
          u.push([-Math.sin(th), Math.cos(th)]);
          const th2 = 2 * PI * k / 7;
          gam.push(sigma + 0.35 * s2 * (Math.cos(2 * th2 + TAU * t / 21) + Math.cos(3 * th2 - TAU * t / 34)));
        }
        for (let k = 0; k < 7; k++) {
          const [ex, ey] = e[k], [ux, uy] = u[k];
          const shift = gam[k];
          const mCenter = Math.round(-shift);
          for (let dm = -13; dm <= 13; dm++) {
            const m = mCenter + dm;
            const off = (m + shift) * d;
            if (Math.abs(off) > bound + 1e-6) continue;
            const p0x = off * ex, p0y = off * ey;
            let tMin = -1e6, tMax = 1e6;
            for (let j = 0; j < 7; j++) {
              if (j === k) continue;
              const a = ux * e[j][0] + uy * e[j][1];
              const b = p0x * e[j][0] + p0y * e[j][1];
              if (Math.abs(a) > 1e-12) {
                const t1 = (-bound - b) / a, t2 = (bound - b) / a;
                tMin = Math.max(tMin, Math.min(t1, t2));
                tMax = Math.min(tMax, Math.max(t1, t2));
              }
            }
            if (tMax > tMin + 1e-6) {
              const dist0 = Math.abs(m + shift);
              const w = 0.72 + 0.65 * Math.exp(-dist0 * dist0 * 12.0);
              addSeg(p0x + tMin * ux, p0y + tMin * uy, p0x + tMax * ux, p0y + tMax * uy, w);
            }
          }
        }
      }
    },
    {
      id: 4, name: 'Alspiegel', dim: 'ℍ³ Loxodroom', author: 'Fable & Astra', group: 'Oer-vier',
      desc: 'Acht kussende cirkelspiegels onder een hyperbolische schroefstroom I_c∘I_a in ℍ³. Een spiegel zwelt tot rechte lijn terwijl de hele buitenwereld met nul kruisingen door een horizonpunt naar de overzijde stroomt.',
      build(t) {
        // Two opposite non-kissing mirrors: (-2, 0) and (+2, 0) in unit a=1 coords
        // D = 4, r_a = r_c = 1 => xi- = -sqrt(3), xi+ = +sqrt(3), kappa = 2*acosh(7)
        const xi = SQRT3;
        const kappa = 2 * Math.acosh(7);
        const tau = ((t / 20) % 1 + 1) % 1;
        const mag = Math.exp(-tau * kappa);
        const ang = -tau * TAU;
        const muR = mag * Math.cos(ang), muI = mag * Math.sin(ang);
        // M(z) = (A*z + B) / (C*z + D)
        // A = xi*(1 + mu), B = 3*(1 - mu), C = 1 - mu, D = xi*(1 + mu)  (since xi+ = xi, xi- = -xi)
        const Ar = xi * (1 + muR), Ai = xi * muI;
        const Br = 3 * (1 - muR), Bi = -3 * muI;
        const Cr = 1 - muR, Ci = -muI;
        const Dr = Ar, Di = Ai;
        // Pole zInf = -D/C
        const c2 = Cr * Cr + Ci * Ci;
        const hasPole = c2 > 1e-12;
        const zInfX = hasPole ? -(Dr * Cr + Di * Ci) / c2 : 1e9;
        const zInfY = hasPole ? -(Di * Cr - Dr * Ci) / c2 : 0;

        function mobiusZ(zx, zy) {
          if (!hasPole) return [zx, zy];
          const nr = Ar * zx - Ai * zy + Br;
          const ni = Ar * zy + Ai * zx + Bi;
          const dr = Cr * zx - Ci * zy + Dr;
          const di = Cr * zy + Ci * zx + Di;
          const dn = dr * dr + di * di;
          return [(nr * dr + ni * di) / dn, (ni * dr - nr * di) / dn];
        }
        function mapCircle(px, py, r) {
          if (!hasPole) return [px * ALS_A, py * ALS_A, r * ALS_A];
          const dx = zInfX - px, dy = zInfY - py;
          const d2 = dx * dx + dy * dy;
          if (Math.abs(d2 - r * r) < 1e-6) {
            const [q1x, q1y] = mobiusZ(px + r, py);
            return [q1x * ALS_A, q1y * ALS_A, 999];
          }
          const k = (r * r) / d2;
          const [cx, cy] = mobiusZ(px + dx * k, py + dy * k);
          const [bx, by] = mobiusZ(px + r, py);
          const nr = Math.hypot(bx - cx, by - cy);
          return [cx * ALS_A, cy * ALS_A, nr * ALS_A];
        }
        function containsPole(px, py, r) {
          return hasPole && Math.hypot(zInfX - px, zInfY - py) < r * 1.02;
        }

        // BFS in rest coordinates, pruning on mapped image radius r'
        const rMin = 0.0055;
        const queue = [];
        for (let k = 0; k < 8; k++) {
          const g = ALS_GENS[k];
          const c0 = { b: 1, vx: g.cx, vy: g.cy, q: g.q };
          const [mx, my, mr] = mapCircle(g.cx, g.cy, 1.0);
          addCir(mx, my, mr, 0.92);
          for (let j = 0; j < 8; j++) {
            if (j === k) continue;
            const c1 = invertIntCircle(c0, ALS_GENS[j]);
            const sup1 = { b: 1, vx: ALS_GENS[j].cx, vy: ALS_GENS[j].cy, q: ALS_GENS[j].q };
            const px = c1.vx / c1.b, py = c1.vy / c1.b, rr = 1 / c1.b;
            const [cx, cy, cr] = mapCircle(px, py, rr);
            const [, , sr] = mapCircle(ALS_GENS[j].cx, ALS_GENS[j].cy, 1.0);
            const ratio = sr > 1e-6 && sr < 50 ? Math.min(0.99, cr / sr) : (1 / c1.b);
            const w = Math.pow(Math.min(1, cr / ALS_A), 0.25) * (1 - ratio);
            if (cr >= rMin || containsPole(px, py, rr)) {
              if (cr >= rMin && Math.hypot(cx, cy) - cr < 1.6) addCir(cx, cy, cr, w * 0.92);
              queue.push({ c: c1, sup: sup1, first: j, depth: 1 });
            }
          }
        }
        let head = 0;
        while (head < queue.length && cirCount < 2400) {
          const item = queue[head++];
          if (item.depth > 14) continue;
          for (let j0 = 0; j0 < 8; j0++) {
            if (j0 === item.first) continue;
            const nc = invertIntCircle(item.c, ALS_GENS[j0]);
            if (nc.b <= 0 || nc.b > 4000) continue;
            const px = nc.vx / nc.b, py = nc.vy / nc.b, rr = 1 / nc.b;
            const inPole = containsPole(px, py, rr);
            const [cx, cy, cr] = mapCircle(px, py, rr);
            if (cr < rMin && !inPole) continue;
            const nsup = invertIntCircle(item.sup, ALS_GENS[j0]);
            if (cr >= rMin && Math.hypot(cx, cy) - cr < 1.55) {
              const ratio = Math.min(0.99, nsup.b / nc.b);
              const w = Math.pow(Math.min(1, cr / ALS_A), 0.25) * (1 - ratio);
              addCir(cx, cy, cr, w * 0.92);
            }
            if (cr >= rMin * 1.4 || inPole) {
              queue.push({ c: nc, sup: nsup, first: j0, depth: item.depth + 1 });
            }
          }
        }
      }
    },
    {
      id: 5, name: 'Vezelkrans', dim: '4D Hopf S³', author: 'Claude Fable', group: 'Fables 10',
      desc: '192 exacte Hopf-vezels op S³ ⊂ ℂ² als zuivere cirkels onder complexe perspectief. Een isokliene 4D-rotatie zonder as keert alle zes kransen vloeiend binnenstebuiten.',
      build(t) {
        const beta = TAU * t / 24;
        const chi = TAU * t / (24 * PHI * PHI);
        const cb = Math.cos(beta * 0.5), sb = Math.sin(beta * 0.5);
        const cm = Math.cos(-chi), smc = Math.sin(-chi);
        const cp = Math.cos(chi), spc = Math.sin(chi);
        // i * e^{-i*chi} * sb = (-smc + i*cm) * sb
        const m1r = -smc * sb, m1i = cm * sb;
        // i * e^{+i*chi} * sb = (-spc + i*cp) * sb
        const m2r = -spc * sb, m2i = cp * sb;
        for (let j = 1; j <= 6; j++) {
          const eta = (PI * 0.5) * j / 7;
          const ce = Math.cos(eta), se = Math.sin(eta);
          const dir = (j % 2 === 0) ? 1 : -1;
          for (let n = 0; n < 32; n++) {
            const a = TAU * n / 32 + dir * TAU * t / 40;
            const u2r = se * Math.cos(a), u2i = se * Math.sin(a);
            const u1pr = cb * ce + (m1r * u2r - m1i * u2i);
            const u1pi = (m1r * u2i + m1i * u2r);
            const u2pr = m2r * ce + cb * u2r;
            const u2pi = m2i * ce + cb * u2i;
            const den = 2 - (u2pr * u2pr + u2pi * u2pi);
            const cx = (u1pr * u2pr + u1pi * u2pi) / den;
            const cy = (u1pi * u2pr - u1pr * u2pi) / den;
            const r = SQRT2 * Math.hypot(u1pr, u1pi) / den;
            addCir(cx * 0.94, cy * 0.94, r * 0.94, 0.34);
          }
        }
      }
    },
    {
      id: 6, name: 'Elfvoud', dim: '11D Fason', author: 'Claude Fable', group: 'Fables 10',
      desc: 'Duale ruitbetegeling van een 2D-snede door ℤ¹¹, bewegend door vier 8D-fasonvlakken tegelijk. Niets draait: overal klappen zeshoeken van drie ruiten lokaal en polyritmisch om.',
      build(t) {
        const rho = 3.0;
        const om = [0.20, 0.23, 0.17, 0.26], ph = [0.3, 1.1, 2.0, 4.0];
        const amp = Math.pow(Math.sin(PI * t / 60), 2) * 0.25;
        const th = new Float64Array(11), ex = new Float64Array(11), ey = new Float64Array(11), gam = new Float64Array(11);
        for (let i = 0; i < 11; i++) {
          th[i] = TAU * i / 11;
          ex[i] = Math.cos(th[i]); ey[i] = Math.sin(th[i]);
          let s = 0;
          for (let q = 0; q < 4; q++) s += Math.cos((q + 2) * th[i] + om[q] * t + ph[q]);
          gam[i] = 0.5 + amp * s;
        }
        const us = [];
        for (let i = 0; i < 11; i++) {
          const mMin = Math.floor(-rho - gam[i]), mMax = Math.ceil(rho - gam[i]);
          for (let m = mMin; m <= mMax; m++) {
            const d = m + gam[i];
            if (Math.abs(d) >= rho) continue;
            const uLim = Math.sqrt(rho * rho - d * d);
            us.length = 0;
            for (let j = 0; j < 11; j++) {
              if (j === i) continue;
              const sji = Math.sin(th[j] - th[i]), cji = Math.cos(th[j] - th[i]);
              const mpMin = Math.floor(-rho - gam[j]), mpMax = Math.ceil(rho - gam[j]);
              for (let mp = mpMin; mp <= mpMax; mp++) {
                const dj = mp + gam[j];
                if (Math.abs(dj) >= rho + 0.01) continue;
                const u = (dj - d * cji) / sji;
                if (Math.abs(u) <= uLim) us.push(u);
              }
            }
            us.sort((a, b) => a - b);
            for (let k = 0; k < us.length - 1; k++) {
              const l = us[k + 1] - us[k];
              if (l < 1e-5) continue;
              const um = 0.5 * (us[k] + us[k + 1]);
              const x = d * ex[i] - um * ey[i];
              const y = d * ey[i] + um * ex[i];
              const w = sm(0, 0.012, l) * (1 - sm(0.8 * rho, rho, Math.hypot(x, y)));
              if (w < 1e-3) continue;
              let vx = 0, vy = 0;
              for (let j = 0; j < 11; j++) {
                const kj = (j === i) ? m : Math.ceil(ex[j] * x + ey[j] * y - gam[j]);
                vx += kj * ex[j]; vy += kj * ey[j];
              }
              addSeg(vx / 19.5, vy / 19.5, (vx + ex[i]) / 19.5, (vy + ey[i]) / 19.5, w * 0.78);
            }
          }
        }
      }
    },
    {
      id: 7, name: 'Breukenbron', dim: 'PSL(2,ℤ)', author: 'Claude Fable', group: 'Fables 10',
      desc: 'Alle Ford-cirkels van breuken p/q op de Poincaré-schijf onder een continue modulaire scheefstroom. Uit één punt onderaan wellen kussende cirkels op en elke breuk wordt vloeiend zijn buur.',
      build(t) {
        const tau = ((t / 12) % 1 + 1) % 1;
        const lim = 1100;
        const qMax = Math.floor(Math.sqrt(lim));
        const sc = 0.94;
        // q = 0, p = 1
        addCir(0, -0.5 * sc, 0.5 * sc, 0.92);
        for (let q = 1; q <= qMax; q++) {
          const rem = Math.sqrt(lim - q * q);
          const pMin = Math.ceil(-rem - tau * q);
          const pMax = Math.floor(rem - tau * q);
          for (let p = pMin; p <= pMax; p++) {
            if (gcd(p, q) !== 1) continue;
            const P = p + tau * q;
            const r2 = P * P + q * q;
            if (r2 > lim) continue;
            const rho = 1 / (1 + r2);
            const th = -PI * 0.5 - 2 * Math.atan2(q, P);
            const w = sm(1 / 1101, 1 / 550, rho) * 0.88;
            addCir((1 - rho) * Math.cos(th) * sc, (1 - rho) * Math.sin(th) * sc, rho * sc, w);
          }
        }
      }
    },
    {
      id: 8, name: 'Parelsnede', dim: 'ℝ⁴˒¹ / ℍ³', author: 'Claude Fable', group: 'Fables 10',
      desc: 'Een 2D-snede door de gehele 3D-bolpakking van Soddy die door de hyperbolische ruimte ℍ³ glijdt. Parels ontstaan uit het niets als lichtpunt, groeien, kussen hun buren en verdwijnen weer zonder overlap.',
      build(t) {
        const sp = getSoddySpheres();
        const ax = 0.11 * t, ay = 0.11 * PHI * t;
        const sax = Math.sin(ax), cax = Math.cos(ax);
        const say = Math.sin(ay), cay = Math.cos(ay);
        const shyp = 0.4 * Math.sin(TAU * t / 37);
        const sh = Math.sinh(shyp), ch = Math.cosh(shyp);
        const sc = 0.94;
        for (let i = 0; i < sp.length; i += 5) {
          const b = sp[i], x0 = sp[i+1], y0 = sp[i+2], z0 = sp[i+3], bh = sp[i+4];
          const x1 = cay * x0 + say * z0;
          const z1 = -say * x0 + cay * z0;
          const vy = cax * y0 - sax * z1;
          const vz = sax * y0 + cax * z1;
          const T = 0.5 * (b + bh), W = 0.5 * (bh - b);
          const zp = ch * vz + sh * T;
          if (Math.abs(zp) >= 1) continue;
          const bp = sh * vz + ch * T - W;
          const abp = Math.abs(bp);
          if (abp < 1e-6) continue;
          const r = Math.sqrt(1 - zp * zp) / abp;
          if (r < 0.009) continue;
          const w = sm(0.009, 0.018, r) * 0.88;
          addCir((x1 / bp) * sc, (vy / bp) * sc, r * sc, w);
        }
      }
    },
    {
      id: 9, name: 'Vijfwortel', dim: 'ℂ² Calabi-Yau', author: 'Claude Fable', group: 'Fables 10',
      desc: 'De complexe Fermat-kwintiek z₁⁵ + z₂⁵ = 1 in 25 holomorfe bladen in ℝ⁴. Onder U(2)-fasedraaiing schuiven alle 25 haakse glasbladen door elkaar zonder te scheuren en wisselen elke 14 seconden exact van plaats.',
      build(t) {
        const delta = (TAU / 5) * t / 14;
        const chi = PI * 0.25 + 0.3 * Math.sin(TAU * t / 45);
        const cChi = Math.cos(chi), sChi = Math.sin(chi);
        const edr = sChi * Math.cos(delta), edi = sChi * Math.sin(delta);
        const omR = [], omI = [];
        for (let k = 0; k < 5; k++) { omR.push(Math.cos(TAU * k / 5)); omI.push(Math.sin(TAU * k / 5)); }
        function evalPt(k1, k2, xi, th) {
          const sh = Math.sinh(xi), ch = Math.cosh(xi), st = Math.sin(th), ct = Math.cos(th);
          const cr = ch * ct, ci = sh * st;
          const sr = sh * ct, si = ch * st;
          // (-i * sinh) = (si, -sr)
          const r1 = Math.pow(Math.hypot(cr, ci), 0.4), a1 = Math.atan2(ci, cr) * 0.4;
          const r2 = Math.pow(Math.hypot(si, -sr), 0.4), a2 = Math.atan2(-sr, si) * 0.4;
          const p1r = r1 * Math.cos(a1), p1i = r1 * Math.sin(a1);
          const p2r = r2 * Math.cos(a2), p2i = r2 * Math.sin(a2);
          const z1r = omR[k1]*p1r - omI[k1]*p1i, z1i = omR[k1]*p1i + omI[k1]*p1r;
          const z2r = omR[k2]*p2r - omI[k2]*p2i, z2i = omR[k2]*p2i + omI[k2]*p2r;
          return [
            0.64 * (cChi * z1r + edr * z2r - edi * z2i),
            0.64 * (cChi * z1i + edr * z2i + edi * z2r)
          ];
        }
        const xis = [-1, -0.5, 0, 0.5, 1];
        for (let k1 = 0; k1 < 5; k1++) {
          for (let k2 = 0; k2 < 5; k2++) {
            for (let j = 0; j < 4; j++) {
              const th = (PI * 0.5) * (j + 0.5) / 4;
              let prev = evalPt(k1, k2, -1, th);
              for (let m = 1; m <= 10; m++) {
                const cur = evalPt(k1, k2, -1 + 2 * m / 10, th);
                addSeg(prev[0], prev[1], cur[0], cur[1], 0.34);
                prev = cur;
              }
            }
            for (const xi of xis) {
              let prev = evalPt(k1, k2, xi, 0);
              for (let m = 1; m <= 7; m++) {
                const th = (PI * 0.25) * (1 - Math.cos(PI * m / 7));
                const cur = evalPt(k1, k2, xi, th);
                addSeg(prev[0], prev[1], cur[0], cur[1], 0.34);
                prev = cur;
              }
            }
          }
        }
      }
    },
    {
      id: 10, name: 'Einderkeer', dim: 'ℝP² Projectief', author: 'Claude Fable', group: 'Fables 10',
      desc: 'De 31 grootcirkels van de icosaëder als rechte lijnen in het projectieve vlak ℝP². Lijnen zwaaien over de oneindige horizon weg en keren aan de tegenoverliggende zijde omgekeerd terug terwijl alle 5- en 3-sterren exact sluiten.',
      build(t) {
        const beta = PI * t / 30;
        const sb = Math.sin(beta), cb = Math.cos(beta);
        for (let i = 0; i < EINDER_NORMALS.length; i++) {
          const [vx, vy, vz, w] = EINDER_NORMALS[i];
          const mx = vx;
          const my = cb * vy - sb * vz;
          const mz = sb * vy + cb * vz;
          const seg = clipLineBox(mx, my, 0.55 * mz, 0.96);
          if (seg) addSeg(seg[0], seg[1], seg[2], seg[3], w * 1.05);
        }
      }
    },
    {
      id: 11, name: 'Krulval', dim: '∞D Torus', author: 'Claude Fable', group: 'Fables 10',
      desc: 'Een kwadratische Gauss-som als keten van 2.048 segmenten: elk segment draait met snelheid (k+½)², een rechte lijn op een oneindig-dimensionale torus. Eén rechte straal rolt op tot een waterval van Euler-tempels.',
      build(t) {
        const N = 1024;
        const tOff = t + 14.0;
        const u = 9.44 * 0.5 * (1 - Math.cos(TAU * tOff / 120));
        const alpha = (Math.exp(u) - 1) / (N * N);
        const xs = new Float64Array(N + 1), ys = new Float64Array(N + 1);
        let rMax = 1e-9;
        for (let k = 0; k < N; k++) {
          const kf = k + 0.5;
          const ang = PI * alpha * kf * kf;
          xs[k + 1] = xs[k] + Math.cos(ang);
          ys[k + 1] = ys[k] + Math.sin(ang);
          const r = Math.hypot(xs[k + 1], ys[k + 1]);
          if (r > rMax) rMax = r;
        }
        const s = 0.94 / rMax;
        for (let k = 0; k < N; k++) {
          const w = (1 - 0.5 * (k / N) * (k / N)) * 0.85;
          const ax = xs[k] * s, ay = ys[k] * s, bx = xs[k+1] * s, by = ys[k+1] * s;
          addSeg(ax, ay, bx, by, w);
          addSeg(-ax, -ay, -bx, -by, w);
        }
      }
    },
    {
      id: 12, name: 'Twaalfadem', dim: '8D ℂ⁴', author: 'Claude Fable', group: 'Fables 10',
      desc: 'De 8-dimensionale veralgemeende kruispolytoop β₄¹²: vier twaalfhoeken in vier loodrechte vlakken met 864 snaren. De ringen ademen irrationeel door elkaar met exact behoud van Σ|A_j|² = 1.',
      build(t) {
        const s25 = Math.sqrt(0.4);
        const a0 = [0.8, 0.5, 0.3, Math.sqrt(0.02)];
        const om = [0.1 * SQRT2, -0.1 * SQRT3, 0.1 * Math.sqrt(5), -0.1 * Math.sqrt(7)];
        const tmpR = [0,0,0,0], tmpI = [0,0,0,0];
        for (let l = 0; l < 4; l++) {
          let s = 0;
          for (let j = 0; j < 4; j++) s += s25 * Math.sin(PI * (j + 1) * (l + 1) / 5) * a0[j];
          tmpR[l] = s * Math.cos(om[l] * t);
          tmpI[l] = s * Math.sin(om[l] * t);
        }
        const rx = [], ry = [];
        const sc = 1.15;
        for (let j = 0; j < 4; j++) {
          let ar = 0, ai = 0;
          for (let l = 0; l < 4; l++) {
            const q = s25 * Math.sin(PI * (j + 1) * (l + 1) / 5);
            ar += q * tmpR[l]; ai += q * tmpI[l];
          }
          const rjX = new Float64Array(12), rjY = new Float64Array(12);
          for (let k = 0; k < 12; k++) {
            const c = Math.cos(TAU * k / 12), s = Math.sin(TAU * k / 12);
            rjX[k] = (ar * c - ai * s) * sc;
            rjY[k] = (ar * s + ai * c) * sc;
          }
          rx.push(rjX); ry.push(rjY);
        }
        for (let j = 0; j < 4; j++) {
          for (let jp = j + 1; jp < 4; jp++) {
            for (let k = 0; k < 12; k++) {
              for (let kp = 0; kp < 12; kp++) {
                addSeg(rx[j][k], ry[j][k], rx[jp][kp], ry[jp][kp], 0.28);
              }
            }
          }
        }
      }
    },
    {
      id: 13, name: 'Guldendrift', dim: 'ℍ² {5,4}', author: 'Claude Fable', group: 'Fables 10',
      desc: 'Hyperbolische betegeling van rechthoekige vijfhoeken met exacte gulden-snede-ribbe cosh ℓ = φ. Vijfhoeken zwellen eindeloos uit het linker randpunt, passeren het midden en lossen rechts op in oneindige fijnte.',
      build(t) {
        const geods = getGuldenGeodesics();
        const ell = Math.acosh(PHI);
        let sv = ((ell * t / 9) % ell + ell) % ell;
        if (sv >= 0.5 * ell) sv -= ell;
        const u = Math.tanh(sv * 0.5);
        const sc = 0.94;
        function drift(ang) {
          const zx = Math.cos(ang), zy = Math.sin(ang);
          const nr = zx + u, ni = zy;
          const dr = 1 + u * zx, di = u * zy;
          return Math.atan2(ni * dr - nr * di, nr * dr + ni * di);
        }
        for (let i = 0; i < geods.length; i++) {
          const a2 = drift(geods[i][0]), b2 = drift(geods[i][1]);
          let diff = ((b2 - a2) % TAU + TAU) % TAU;
          let delta, mu;
          if (diff <= PI) { delta = 0.5 * diff; mu = a2 + delta; }
          else { diff = TAU - diff; delta = 0.5 * diff; mu = b2 + delta; }
          if (Math.abs(PI * 0.5 - delta) < 1e-4) {
            addSeg(Math.cos(a2) * sc, Math.sin(a2) * sc, Math.cos(b2) * sc, Math.sin(b2) * sc, 0.85);
            continue;
          }
          const r = Math.tan(delta);
          const w = sm(0.008, 0.016, r) * 0.85;
          if (w < 1e-3) continue;
          const cd = 1 / Math.cos(delta);
          const cx = Math.cos(mu) * cd, cy = Math.sin(mu) * cd;
          const span = PI - 2 * delta;
          const nSeg = Math.max(3, Math.min(24, Math.ceil(r * span / 0.04)));
          const psi0 = mu + PI - (PI * 0.5 - delta);
          const psi1 = mu + PI + (PI * 0.5 - delta);
          let px = (cx + r * Math.cos(psi0)) * sc, py = (cy + r * Math.sin(psi0)) * sc;
          for (let k = 1; k <= nSeg; k++) {
            const psi = psi0 + (psi1 - psi0) * k / nSeg;
            const nx = (cx + r * Math.cos(psi)) * sc, ny = (cy + r * Math.sin(psi)) * sc;
            addSeg(px, py, nx, ny, w);
            px = nx; py = ny;
          }
        }
      }
    },
    {
      id: 14, name: 'Drakenroos', dim: '9D → ∞D', author: 'Claude Fable', group: 'Fables 10',
      desc: 'Schaduw van de 9-dimensionale hyperkubus onder e_k ↦ λ^k (2.304 ribben). Eén complex getal λ vouwt dezelfde 18-voudige roos zonder scheur om tot een tweelingdraak of een rechthoekig raster. Sleep zelf over het doek!',
      interactive: true,
      build(t) {
        let lr, li, rho;
        if (drakenManual) {
          lr = drakenLambda.x; li = drakenLambda.y;
          rho = Math.min(0.99, Math.hypot(lr, li));
        } else {
          rho = 0.8536 + 0.1464 * Math.cos(TAU * t / 34);
          const th = PI / 9 + (7 * PI / 36) * (1 - Math.cos(TAU * t / 55));
          lr = rho * Math.cos(th); li = rho * Math.sin(th);
        }
        const pr = new Float64Array(9), pi = new Float64Array(9);
        pr[0] = 1; pi[0] = 0;
        for (let k = 1; k < 9; k++) {
          pr[k] = pr[k - 1] * lr - pi[k - 1] * li;
          pi[k] = pr[k - 1] * li + pi[k - 1] * lr;
        }
        const vx = new Float64Array(512), vy = new Float64Array(512);
        let rMax = 1e-9;
        for (let m = 0; m < 512; m++) {
          let x = 0, y = 0;
          for (let k = 0; k < 9; k++) {
            const s = ((m >> k) & 1) ? 1 : -1;
            x += s * pr[k]; y += s * pi[k];
          }
          vx[m] = x; vy[m] = y;
          const r = Math.hypot(x, y);
          if (r > rMax) rMax = r;
        }
        const sc = 0.94 / rMax;
        for (let k = 0; k < 9; k++) {
          const wk = 0.38 * Math.pow(Math.max(0.05, rho), 0.5 * k);
          const bit = 1 << k;
          for (let m = 0; m < 512; m++) {
            if ((m & bit) === 0) {
              const m2 = m | bit;
              addSeg(vx[m] * sc, vy[m] * sc, vx[m2] * sc, vy[m2] * sc, wk);
            }
          }
        }
      }
    },
    {
      id: 15, name: 'Dertigkroon', dim: '8D E₈', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'Het 8-dimensionale E₈ Gosset-wortelsysteem (240 wortels, 840 kanten). Op t = 0 exact het 30-voudige Coxetervlak; daarna kantelt het orthogonale kijkvlak door alle vier eigen-vlakken van ℝ⁸ tegelijk.',
      build(t) {
        const { zTable, edges } = getE8();
        const u = [uClock(1, t), uClock(2, t), uClock(3, t), uClock(4, t)];
        const d = [1, 0.38 * Math.sin(u[1]), 0.32 * Math.sin(u[2]), 0.26 * Math.sin(u[3])];
        const dNorm = Math.hypot(d[0], d[1], d[2], d[3]);
        const sc = 0.96 / (SQRT2 * dNorm);
        const cu = u.map(Math.cos), su = u.map(Math.sin);
        const px = new Float32Array(240), py = new Float32Array(240);
        for (let i = 0; i < 240; i++) {
          let rx = 0, ry = 0;
          const base = i * 8;
          for (let j = 0; j < 4; j++) {
            const zr = zTable[base + j * 2], zi = zTable[base + j * 2 + 1];
            rx += d[j] * (cu[j] * zr - su[j] * zi);
            ry += d[j] * (su[j] * zr + cu[j] * zi);
          }
          px[i] = rx * sc; py[i] = ry * sc;
        }
        for (let e = 0; e < edges.length; e += 2) {
          const i = edges[e], j = edges[e + 1];
          addSeg(px[i], py[i], px[j], py[j], 0.32);
        }
      }
    },
    {
      id: 16, name: 'Binnengewelf', dim: '4D H₄', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'De 4-dimensionale 600-cel (120 eenheidsquaternionen, 720 kanten) onder dubbele linker- en rechter-isokliene SO(4)-rotatie. De hele kathedraal vouwt zich continu binnenstebuiten zonder ooit te vervormen in 4D.',
      build(t) {
        const { verts, edges } = getH4();
        const s2 = 1 / SQRT2;
        const ql = qExp(s2, 0, s2, uClock(1, t));
        const qr = qExp(0, 1, 0, uClock(2, t));
        const px = new Float32Array(120), py = new Float32Array(120);
        for (let i = 0; i < 120; i++) {
          const p = projD(qMul(qMul(ql, verts[i]), qr));
          px[i] = p[0]; py[i] = p[1];
        }
        for (let e = 0; e < edges.length; e += 2) {
          const i = edges[e], j = edges[e + 1];
          addSeg(px[i], py[i], px[j], py[j], 0.36);
        }
      }
    },
    {
      id: 17, name: 'Wisselhart', dim: '4D F₄', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'De zelf-duale 4D 24-cel (helder) met zijn exacte duaal (zacht) en 96 driehoeksstralen. Elke 10 seconden voert linksvermenigvuldiging met (1+i)/√2 een exacte plaatswisseling uit tussen beide.',
      build(t) {
        const { A, B, edgesA, edgesB, rays } = getF4();
        const ql = qExp(1, 0, 0, PI * t / 40);
        const qr = qExp(0, 1, 0, 0.38 * Math.sin(PI * t / 10));
        const pa = A.map(q => projD(qMul(qMul(ql, q), qr)));
        const pb = B.map(q => projD(qMul(qMul(ql, q), qr)));
        for (let e = 0; e < edgesA.length; e += 2) {
          const a = pa[edgesA[e]], b = pa[edgesA[e + 1]];
          addSeg(a[0], a[1], b[0], b[1], 0.70);
        }
        for (let e = 0; e < edgesB.length; e += 2) {
          const a = pb[edgesB[e]], b = pb[edgesB[e + 1]];
          addSeg(a[0], a[1], b[0], b[1], 0.30);
        }
        for (let r = 0; r < rays.length; r++) {
          const p = projD(qMul(qMul(ql, rays[r]), qr));
          addSeg(0, 0, p[0], p[1], 0.16);
        }
      }
    },
    {
      id: 18, name: 'Vouwvleugel', dim: '6D D₆', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'Vijftien open gouden vierkanten in de 15 coördinaatvlakken van ℝ⁶ onder drie gelijktijdige onafhankelijke vlakrotaties. Een ruit vouwt bijna tot één streep dicht terwijl zijn vier hoeken in 6D op vaste afstand blijven.',
      build(t) {
        const ang = [uClock(1, t) + 0.2, uClock(2, t) + 0.7, uClock(3, t) + 1.1];
        const ca = ang.map(Math.cos), sa = ang.map(Math.sin);
        const s3 = 1 / SQRT3, s14 = 1 / Math.sqrt(14), s2 = 1 / SQRT2;
        const signs = [[1,1],[-1,1],[-1,-1],[1,-1]];
        function rp(v) {
          const y0 = ca[0]*v[0] - sa[0]*v[1], y1 = sa[0]*v[0] + ca[0]*v[1];
          const y2 = ca[1]*v[2] - sa[1]*v[3], y3 = sa[1]*v[2] + ca[1]*v[3];
          const y4 = ca[2]*v[4] - sa[2]*v[5], y5 = sa[2]*v[4] + ca[2]*v[5];
          return [0.96 * (y0 + y2 + y4) * s3, 0.96 * (y1 + 2 * y3 - 3 * y5) * s14];
        }
        for (let i = 0; i < 6; i++) {
          for (let j = i + 1; j < 6; j++) {
            const pts = signs.map(([si, sj]) => {
              const v = [0,0,0,0,0,0]; v[i] = si * s2; v[j] = sj * s2;
              return rp(v);
            });
            for (let k = 0; k < 4; k++) {
              const a = pts[k], b = pts[(k + 1) & 3];
              addSeg(a[0], a[1], b[0], b[1], 0.78);
            }
          }
        }
      }
    },
    {
      id: 19, name: 'Twaalfslag', dim: '24D SO(24)', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'De 48 hoekpunten van de 24-dimensionale orthoplex in twaalf onderling loodrechte roterende vlakken. Twaalf irrationele priemklokken laten heldere lichtknopen elkaar langs een ongetekende cirkel inhalen.',
      build(t) {
        const vx = new Float64Array(48), vy = new Float64Array(48);
        for (let j = 0; j < 12; j++) {
          const u = uClock(j + 1, t);
          for (let a = 0; a < 4; a++) {
            const ang = PI * j / 24 + PI * a * 0.5 + u;
            vx[j * 4 + a] = 0.94 * Math.cos(ang);
            vy[j * 4 + a] = 0.94 * Math.sin(ang);
          }
        }
        const specs = [[1, 0, 0.36], [3, 1, 0.52], [5, 2, 0.76]];
        for (let j = 0; j < 12; j++) {
          for (let a = 0; a < 4; a++) {
            const i0 = j * 4 + a;
            for (const [dj, da, w] of specs) {
              const i1 = ((j + dj) % 12) * 4 + ((a + da) & 3);
              addSeg(vx[i0], vy[i0], vx[i1], vy[i1], w);
            }
          }
        }
      }
    },
    {
      id: 20, name: 'Scheefslot', dim: 'Poncelet T⁴', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: '24 zevenpuntige Poncelet-lichtketens tussen een ongetekende cirkel en een excentrische binnen-ellips. Een 4-fasige golf laat alle stralen rond het ooglid glijden terwijl elke keten na exact zeven sprongen sluit.',
      build(t) {
        const a = 0.53, s1a2 = Math.sqrt(1 - a * a);
        const u1 = uClock(1, t), u2 = uClock(2, t), u3 = uClock(3, t), u4 = uClock(4, t);
        function mapF(ang) {
          const x = Math.cos(ang), y = Math.sin(ang), den = 1 + a * x;
          return [0.95 * (x + a) / den, 0.95 * s1a2 * y / den];
        }
        for (let r = 0; r < 24; r++) {
          const sr = TAU * r / 24;
          const beta = 0.23 * t + (sr + 0.48 * Math.sin(sr + u1) + 0.22 * Math.sin(2 * sr + u2) + 0.10 * Math.sin(3 * sr + u3) + 0.04 * Math.sin(4 * sr + u4)) / 7;
          const pts = [];
          for (let k = 0; k < 7; k++) pts.push(mapF(beta + 4 * PI * k / 7));
          for (let k = 0; k < 7; k++) {
            const p0 = pts[k], p1 = pts[(k + 1) % 7];
            addSeg(p0[0], p0[1], p1[0], p1[1], 0.52);
          }
        }
      }
    },
    {
      id: 21, name: 'Splijtoog', dim: 'Topologie T⁴', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: '360 rechte koorden P(θ) → P(k(t)·θ) waarvan de orde continu door 2, 3, 4, 5, 6, 7 en terug glijdt. Zonder dat één draad breekt splijten nieuwe gouden lichtbladen vloeiend uit het midden.',
      build(t) {
        const k = 4.5 - 2.5 * Math.cos(0.30 * (t + 5.0));
        const cu = [Math.cos(uClock(1, t)), Math.cos(uClock(2, t)), Math.cos(uClock(3, t)), Math.cos(uClock(4, t))];
        for (let j = 0; j < 360; j++) {
          const s = -PI + TAU * (j + 0.5) / 360;
          const th = s
            + 0.13 * Math.sin(s) * cu[0]
            + 0.065 * Math.sin(2 * s) * cu[1]
            + (0.13 / 3) * Math.sin(3 * s) * cu[2]
            + 0.0325 * Math.sin(4 * s) * cu[3];
          addSeg(0.94 * Math.cos(th), 0.94 * Math.sin(th), 0.94 * Math.cos(k * th), 0.94 * Math.sin(k * th), 0.56);
        }
      }
    },
    {
      id: 22, name: 'Zesadem', dim: 'T⁶ in 12D', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'Een gesloten Fibonacci-geodeet (1,2,3,5,8,13) op de vlakke 6-torus in ℝ¹² met zes onvergelijkbare tijdklokken en een fijn koordenweefsel. De lijn blijft altijd gesloten terwijl de lussen eeuwig van plaats wisselen.',
      build(t) {
        const m = [1, 2, 3, 5, 8, 13];
        const a = [9/30, 7/30, 5/30, 4/30, 3/30, 2/30];
        const u = [uClock(1, t), uClock(2, t), uClock(3, t), uClock(4, t), uClock(5, t), uClock(6, t)];
        const xs = new Float64Array(384), ys = new Float64Array(384);
        let rMax = 0.01;
        for (let j = 0; j < 384; j++) {
          const s = TAU * j / 384;
          let x = 0, y = 0;
          for (let l = 0; l < 6; l++) {
            const ph = m[l] * s + u[l] + 0.41 * (l + 1);
            x += a[l] * Math.cos(ph);
            y += a[l] * Math.sin(ph);
          }
          xs[j] = x; ys[j] = y;
          const r = Math.hypot(x, y);
          if (r > rMax) rMax = r;
        }
        const sc = Math.min(1.22, 0.94 / rMax);
        for (let j = 0; j < 384; j++) {
          const j1 = (j + 1) % 384, j2 = (j + 29) % 384;
          addSeg(xs[j]*sc, ys[j]*sc, xs[j1]*sc, ys[j1]*sc, 0.90);
          addSeg(xs[j]*sc, ys[j]*sc, xs[j2]*sc, ys[j2]*sc, 0.28);
        }
      }
    },
    {
      id: 23, name: 'Spookweef', dim: '4D S³ Tori', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'Twee families gouden hoepels op twee gescheiden Clifford-tori in S³ (η = π/7 en η = π/3). In 4D raken ze elkaar nooit aan; in 2D glijden de bundels als twee spookgolven dwars door elkaar.',
      build(t) {
        const s2 = 1 / SQRT2;
        const ql = qExp(s2, 0, s2, uClock(2, t));
        const qr = qExp(0, 1, 0, uClock(3, t));
        const ceA = Math.cos(PI / 7), seA = Math.sin(PI / 7);
        const ceB = Math.cos(PI / 3), seB = Math.sin(PI / 3);
        const N = 64;
        const ptsA = new Array(N), ptsB = new Array(N);
        for (let r = 0; r < 12; r++) {
          const betaA = TAU * r / 12, cbA = Math.cos(betaA), sbA = Math.sin(betaA);
          const alphaB = TAU * (r + 0.5) / 12, caB = Math.cos(alphaB), saB = Math.sin(alphaB);
          for (let k = 0; k < N; k++) {
            const s = TAU * k / N, cs = Math.cos(s), ss = Math.sin(s);
            ptsA[k] = projD(qMul(qMul(ql, [ceA*cs, ceA*ss, seA*cbA, seA*sbA]), qr));
            ptsB[k] = projD(qMul(qMul(ql, [ceB*caB, ceB*saB, seB*cs, seB*ss]), qr));
          }
          for (let k = 0; k < N; k++) {
            const kn = (k + 1) % N;
            addSeg(ptsA[k][0], ptsA[k][1], ptsA[kn][0], ptsA[kn][1], 0.55);
            addSeg(ptsB[k][0], ptsB[k][1], ptsB[kn][0], ptsB[kn][1], 0.40);
          }
        }
      }
    },
    {
      id: 24, name: 'Kloofzang', dim: '10D Spectraal', author: 'Codex Astra', group: 'Astra\'s 10',
      desc: 'Vier gekoppelde eigenwaarden van een 10-dimensionale reële symmetrische 4×4-matrix over vijf koppelsterkten. Waar twee tonen elkaar bijna kruisen, wijken de gouden nerven uit elkaar met een fijne waaier.',
      build(t) {
        const m = [2, 3, 5, 7];
        const gs = [0, 0.25, 0.5, 0.75, 1.0];
        const pairs = [[0,1,5],[0,2,6],[0,3,7],[1,2,8],[1,3,9],[2,3,10]];
        const u = new Float64Array(11);
        for (let i = 1; i <= 10; i++) u[i] = uClock(i, t);
        const N = 96;
        const rx = [new Float64Array(N), new Float64Array(N), new Float64Array(N), new Float64Array(N)];
        const ry = [new Float64Array(N), new Float64Array(N), new Float64Array(N), new Float64Array(N)];
        for (const g of gs) {
          const w = 0.24 + 0.48 * g;
          for (let k = 0; k < N; k++) {
            const s = TAU * k / N, cs = Math.cos(s), ss = Math.sin(s);
            for (let j = 0; j < 4; j++) H4_MAT[j*4+j] = 0.55 * Math.cos(m[j] * s + u[j + 1]);
            for (const [a, b, l] of pairs) {
              const v = g * (0.07 + 0.04 * Math.cos((a + b + 3) * s + u[l]));
              H4_MAT[a*4+b] = H4_MAT[b*4+a] = v;
            }
            eigvals4x4();
            for (let h = 0; h < 4; h++) {
              const rad = 0.57 + 0.40 * H4_VALS[h];
              rx[h][k] = rad * cs; ry[h][k] = rad * ss;
            }
          }
          for (let h = 0; h < 4; h++) {
            for (let k = 0; k < N; k++) {
              const kn = (k + 1) % N;
              addSeg(rx[h][k], ry[h][k], rx[h][kn], ry[h][kn], w);
            }
          }
        }
      }
    }
  ];

export { YANTRAS };

export function bouwYantra(id, t, buf, { rot = 0, scale = 1, weight = 1, append = false } = {}) {
  const y = YANTRAS[Math.max(0, Math.min(YANTRAS.length - 1, id - 1))];
  _targetSeg = buf.segBuf;
  _targetCir = buf.cirBuf;
  segCount = append ? buf.segCount : 0;
  cirCount = append ? buf.cirCount : 0;
  _rotC = Math.cos(rot);
  _rotS = Math.sin(rot);
  _scale = scale;
  _wMul = weight;
  y.build(t);
  buf.segCount = segCount;
  buf.cirCount = cirCount;
  return y;
}

// Koppelt dominante knooppunten van Yantra A en Yantra B in een 3e synaptisch/tensor kanaal:
// vormt hogerdimensionale kruisbruggen tussen nabije punten uit beide dimensies + complexe fase-projectie.
export function bouwSynapsen(bufA, bufB, outBuf, { maxBruggen = 260, minDist = 0.04, maxDist = 0.28, weight = 0.24, twist = 0 } = {}) {
  outBuf.segCount = 0;
  outBuf.cirCount = 0;
  const ptsA = [];
  const ptsB = [];
  const stepA = Math.max(1, Math.floor(bufA.segCount / 90));
  for (let i = 0; i < bufA.segCount && ptsA.length < 110; i += stepA) {
    const o = i * 5;
    ptsA.push(bufA.segBuf[o], bufA.segBuf[o + 1], bufA.segBuf[o + 4]);
  }
  const stepCA = Math.max(1, Math.floor(bufA.cirCount / 40));
  for (let i = 0; i < bufA.cirCount && ptsA.length < 150; i += stepCA) {
    const o = i * 4;
    ptsA.push(bufA.cirBuf[o], bufA.cirBuf[o + 1], bufA.cirBuf[o + 3]);
  }
  const stepB = Math.max(1, Math.floor(bufB.segCount / 90));
  for (let i = 0; i < bufB.segCount && ptsB.length < 110; i += stepB) {
    const o = i * 5;
    ptsB.push(bufB.segBuf[o], bufB.segBuf[o + 1], bufB.segBuf[o + 4]);
  }
  const stepCB = Math.max(1, Math.floor(bufB.cirCount / 40));
  for (let i = 0; i < bufB.cirCount && ptsB.length < 150; i += stepCB) {
    const o = i * 4;
    ptsB.push(bufB.cirBuf[o], bufB.cirBuf[o + 1], bufB.cirBuf[o + 3]);
  }
  const minD2 = minDist * minDist;
  const maxD2 = maxDist * maxDist;
  const seg = outBuf.segBuf;
  const cir = outBuf.cirBuf;
  let sc = 0, cc = 0;
  const cT = Math.cos(twist), sT = Math.sin(twist);
  for (let i = 0; i < ptsA.length && sc < maxBruggen; i += 3) {
    const ax = ptsA[i], ay = ptsA[i + 1];
    let bestJ = -1, bestD2 = maxD2;
    for (let j = 0; j < ptsB.length; j += 3) {
      const dx = ptsB[j] - ax, dy = ptsB[j + 1] - ay;
      const d2 = dx * dx + dy * dy;
      if (d2 > minD2 && d2 < bestD2) { bestD2 = d2; bestJ = j; }
    }
    if (bestJ >= 0) {
      const bx = ptsB[bestJ], by = ptsB[bestJ + 1];
      const prox = 1 - Math.sqrt(bestD2) / maxDist;
      const w = weight * (0.35 + 0.65 * prox);
      const o = sc * 5;
      seg[o] = ax * cT - ay * sT;
      seg[o + 1] = ax * sT + ay * cT;
      seg[o + 2] = bx * cT - by * sT;
      seg[o + 3] = bx * sT + by * cT;
      seg[o + 4] = w;
      sc++;
      if (cc < 64 && prox > 0.58) {
        const mx = 0.5 * (seg[o] + seg[o + 2]);
        const my = 0.5 * (seg[o + 1] + seg[o + 3]);
        const co = cc * 4;
        cir[co] = mx; cir[co + 1] = my; cir[co + 2] = 0.008 + 0.016 * prox; cir[co + 3] = w * 1.4;
        cc++;
      }
    }
  }
  outBuf.segCount = sc;
  outBuf.cirCount = cc;
}

// 4D Duoprisma / Clifford-product projectie van twee yantra-contouren in C^2 = R^4:
// P_jk = (p_j, q_k) geroteerd met isokliene Clifford-rotatie naar een nieuw 4D/8D weefsel.
export function bouwDuoprisma(bufA, bufB, outBuf, { tau = 0.78, nA = 20, nB = 16, weight = 0.16, scale = 0.92 } = {}) {
  outBuf.segCount = 0;
  outBuf.cirCount = 0;
  const samplePts = (buf, targetN) => {
    const pts = [];
    if (buf.segCount > 0) {
      const step = Math.max(1, Math.floor(buf.segCount / targetN));
      for (let i = 0; i < buf.segCount && pts.length < targetN; i += step) {
        const o = i * 5;
        pts.push([0.5 * (buf.segBuf[o] + buf.segBuf[o + 2]), 0.5 * (buf.segBuf[o + 1] + buf.segBuf[o + 3])]);
      }
    }
    if (pts.length < targetN && buf.cirCount > 0) {
      const step = Math.max(1, Math.floor(buf.cirCount / Math.max(1, targetN - pts.length)));
      for (let i = 0; i < buf.cirCount && pts.length < targetN; i += step) {
        const o = i * 4;
        const ang = (i * 2.399963) % (Math.PI * 2);
        pts.push([buf.cirBuf[o] + Math.cos(ang) * buf.cirBuf[o + 2], buf.cirBuf[o + 1] + Math.sin(ang) * buf.cirBuf[o + 2]]);
      }
    }
    pts.sort((a, b) => Math.atan2(a[1], a[0]) - Math.atan2(b[1], b[0]));
    return pts;
  };
  const A = samplePts(bufA, nA);
  const B = samplePts(bufB, nB);
  if (A.length < 3 || B.length < 3) return;
  const ct = Math.cos(tau), st = Math.sin(tau);
  const seg = outBuf.segBuf;
  const cir = outBuf.cirBuf;
  let sc = 0, cc = 0;
  const proj = (p, q) => {
    const x = (ct * p[0] + st * q[0]) * scale;
    const y = (ct * p[1] + st * q[1]) * scale;
    const depth = Math.hypot(ct * q[0] - st * p[0], ct * q[1] - st * p[1]);
    return [x, y, depth];
  };
  // Ribben langs contour A voor elke 2e laag van B, en langs B voor elke 2e laag van A
  const strideB = Math.max(1, Math.floor(B.length / 8));
  for (let k = 0; k < B.length; k += strideB) {
    for (let j = 0; j < A.length && sc < MAX_SEGS; j++) {
      const p1 = proj(A[j], B[k]);
      const p2 = proj(A[(j + 1) % A.length], B[k]);
      const d = 0.5 * (p1[2] + p2[2]);
      const w = weight * (0.45 + 0.55 / (1 + d * 1.4));
      const o = sc * 5;
      seg[o] = p1[0]; seg[o + 1] = p1[1]; seg[o + 2] = p2[0]; seg[o + 3] = p2[1]; seg[o + 4] = w;
      sc++;
    }
  }
  const strideA = Math.max(1, Math.floor(A.length / 8));
  for (let j = 0; j < A.length; j += strideA) {
    for (let k = 0; k < B.length && sc < MAX_SEGS; k++) {
      const p1 = proj(A[j], B[k]);
      const p2 = proj(A[j], B[(k + 1) % B.length]);
      const d = 0.5 * (p1[2] + p2[2]);
      const w = weight * (0.45 + 0.55 / (1 + d * 1.4));
      const o = sc * 5;
      seg[o] = p1[0]; seg[o + 1] = p1[1]; seg[o + 2] = p2[0]; seg[o + 3] = p2[1]; seg[o + 4] = w;
      sc++;
      if (cc < 72 && d < 0.42 && k % 2 === 0) {
        const co = cc * 4;
        cir[co] = p1[0]; cir[co + 1] = p1[1]; cir[co + 2] = 0.007 + 0.011 * (1 - d); cir[co + 3] = w * 1.9;
        cc++;
      }
    }
  }
  outBuf.segCount = sc;
  outBuf.cirCount = cc;
}

// Vloeiende geodetische latent-morph tussen twee yantra-buffers (seg & cirkel).
export function morphYantras(bufA, bufB, u, outBuf) {
  const s = u * u * (3 - 2 * u);
  const inv = 1 - s;
  const swirl = Math.sin(s * Math.PI) * 0.35;
  const cSw = Math.cos(swirl), sSw = Math.sin(swirl);
  const nSeg = Math.min(MAX_SEGS, Math.max(bufA.segCount, bufB.segCount));
  const oS = outBuf.segBuf, aS = bufA.segBuf, bS = bufB.segBuf;
  let sc = 0;
  for (let i = 0; i < nSeg; i++) {
    const ia = bufA.segCount > 0 ? (i % bufA.segCount) * 5 : -1;
    const ib = bufB.segCount > 0 ? (i % bufB.segCount) * 5 : -1;
    const ax1 = ia >= 0 ? aS[ia] : 0, ay1 = ia >= 0 ? aS[ia + 1] : 0;
    const ax2 = ia >= 0 ? aS[ia + 2] : 0, ay2 = ia >= 0 ? aS[ia + 3] : 0;
    const aw = ia >= 0 ? aS[ia + 4] : 0;
    const bx1 = ib >= 0 ? bS[ib] : 0, by1 = ib >= 0 ? bS[ib + 1] : 0;
    const bx2 = ib >= 0 ? bS[ib + 2] : 0, by2 = ib >= 0 ? bS[ib + 3] : 0;
    const bw = ib >= 0 ? bS[ib + 4] : 0;
    const x1 = ax1 * inv + bx1 * s, y1 = ay1 * inv + by1 * s;
    const x2 = ax2 * inv + bx2 * s, y2 = ay2 * inv + by2 * s;
    const o = sc * 5;
    oS[o] = x1 * cSw - y1 * sSw; oS[o + 1] = x1 * sSw + y1 * cSw;
    oS[o + 2] = x2 * cSw - y2 * sSw; oS[o + 3] = x2 * sSw + y2 * cSw;
    oS[o + 4] = aw * inv + bw * s;
    sc++;
  }
  outBuf.segCount = sc;
  const nCir = Math.min(MAX_CIRS, Math.max(bufA.cirCount, bufB.cirCount));
  const oC = outBuf.cirBuf, aC = bufA.cirBuf, bC = bufB.cirBuf;
  let cc = 0;
  for (let i = 0; i < nCir; i++) {
    const ia = bufA.cirCount > 0 ? (i % bufA.cirCount) * 4 : -1;
    const ib = bufB.cirCount > 0 ? (i % bufB.cirCount) * 4 : -1;
    const ax = ia >= 0 ? aC[ia] : 0, ay = ia >= 0 ? aC[ia + 1] : 0, ar = ia >= 0 ? aC[ia + 2] : 0.002, aw = ia >= 0 ? aC[ia + 3] : 0;
    const bx = ib >= 0 ? bC[ib] : 0, by = ib >= 0 ? bC[ib + 1] : 0, br = ib >= 0 ? bC[ib + 2] : 0.002, bw = ib >= 0 ? bC[ib + 3] : 0;
    const cx = ax * inv + bx * s, cy = ay * inv + by * s;
    const o = cc * 4;
    oC[o] = cx * cSw - cy * sSw; oC[o + 1] = cx * sSw + cy * cSw;
    oC[o + 2] = Math.max(0.002, ar * inv + br * s);
    oC[o + 3] = aw * inv + bw * s;
    cc++;
  }
  outBuf.cirCount = cc;
}
