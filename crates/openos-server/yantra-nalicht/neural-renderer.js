// WebGL2 3D-Diepte HDR Nalicht + SIREN Neurale Interferentie + Multi-Pass Bloom + P7 Fosfor-Spoor
// + Lichtsmidse Creatieve Shader-Engine (Zwaartekrachtlens, Conforme Inversie, Caleidoscoop,
// Dunfilm-Prisma, Cymatische Resonantie, Vloeibaar Goud Caustics, AgX Filmic Tonemapping).
// 100% achterwaarts compatibel met sefirot/sefirot-app.js en klassieke 2D-buffers.

import { MAX_SEGS, MAX_CIRS } from './yantras-kern.js';

function compile(gl, type, src) {
  const s = gl.createShader(type);
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(s) || 'Shader compile error';
    gl.deleteShader(s);
    throw new Error(log);
  }
  return s;
}

function makeProg(gl, vs, fs) {
  const p = gl.createProgram();
  const s1 = compile(gl, gl.VERTEX_SHADER, vs);
  const s2 = compile(gl, gl.FRAGMENT_SHADER, fs);
  gl.attachShader(p, s1);
  gl.attachShader(p, s2);
  gl.linkProgram(p);
  gl.deleteShader(s1);
  gl.deleteShader(s2);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(p) || 'Program link error';
    gl.deleteProgram(p);
    throw new Error(log);
  }
  return p;
}

// =========================================================================
// 1. PRIMITIVE SHADERS (3D Diepte + Energie-behoudende Optische DoF)
// =========================================================================
const SEG_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec2 aQuad;
layout(location = 1) in vec4 aSeg;
layout(location = 2) in float aW;
layout(location = 3) in vec2 aDepth;
uniform vec2 uRes;
uniform vec2 uCenter;
uniform float uScale;
uniform float uPad;
out vec2 vP;
out vec2 vA;
out vec2 vB;
out float vW;
out vec2 vDepth;
out vec2 vWorld;
void main() {
  vec2 A = vec2(uCenter.x + aSeg.x * uScale, uCenter.y + aSeg.y * uScale);
  vec2 B = vec2(uCenter.x + aSeg.z * uScale, uCenter.y + aSeg.w * uScale);
  vec2 d = B - A;
  float len = length(d);
  vec2 dir = len > 1e-4 ? d / len : vec2(1.0, 0.0);
  vec2 perp = vec2(-dir.y, dir.x);
  vec2 pos = mix(A, B, aQuad.x) + dir * ((aQuad.x * 2.0 - 1.0) * uPad) + perp * (aQuad.y * uPad);
  vP = pos; vA = A; vB = B; vW = aW; vDepth = aDepth;
  vWorld = (pos - uCenter) / max(uScale, 1.0);
  vec2 ndc = (pos / uRes) * 2.0 - 1.0;
  gl_Position = vec4(ndc, 0.0, 1.0);
}`;

const SEG_FS = `#version 300 es
precision highp float;
in vec2 vP;
in vec2 vA;
in vec2 vB;
in float vW;
in vec2 vDepth;
in vec2 vWorld;
uniform float uS1;
uniform float uS2;
uniform float uDofPx;
uniform float uFocusZ;
uniform float uPad2;
uniform float uHdrScale;
uniform vec4 uChannel;
uniform float uRevealR;
uniform float uSharpMix;
out vec4 fragColor;
void main() {
  vec2 ab = vB - vA;
  float l2 = dot(ab, ab);
  float t = l2 > 1e-6 ? clamp(dot(vP - vA, ab) / l2, 0.0, 1.0) : 0.0;
  vec2 e = (vP - vA) - t * ab;
  float d2 = dot(e, e);
  if (d2 > uPad2) discard;
  float r = length(vWorld);
  float mask = 1.0 - smoothstep(uRevealR - 0.16, uRevealR + 0.04, r);
  if (mask <= 0.001) discard;

  // Per-fragment geïnterpoleerde 3D-diepte + energie-behoudende scherptediepte (DoF) + 1/12 subpixel-integratie
  float vz = mix(vDepth.x, vDepth.y, t);
  float defocus = uDofPx * abs(vz - uFocusZ);
  float s1Sq = uS1 * uS1 + defocus * defocus + 0.083333;
  float s2Sq = uS2 * uS2 + defocus * defocus * 1.55 + 0.083333;
  float peak1 = uS1 / sqrt(s1Sq);
  float peak2 = uS2 / sqrt(s2Sq);

  float k = mix(0.93, 0.985, uSharpMix) * peak1 * exp(-d2 / (2.0 * s1Sq))
          + mix(0.07, 0.015, uSharpMix) * peak2 * exp(-d2 / (2.0 * s2Sq));
  // Diepte-sfeerperspectief: voorgrond iets stralender, verre achtergrond subtiel zachter
  float depthAtten = mix(1.12, 0.72, clamp(vz, 0.0, 1.0));
  float val = vW * k * uHdrScale * mask * depthAtten;
  fragColor = uChannel * val;
}`;

const CIR_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec2 aQuad;
layout(location = 1) in vec4 aCir;
layout(location = 2) in float aDepth;
uniform vec2 uRes;
uniform vec2 uCenter;
uniform float uScale;
uniform float uPad;
out vec2 vP;
out vec2 vC;
out float vR;
out float vW;
out float vDepth;
out vec2 vWorld;
void main() {
  vec2 C = vec2(uCenter.x + aCir.x * uScale, uCenter.y + aCir.y * uScale);
  float R = aCir.z * uScale;
  vec2 pos = C + aQuad * (R + uPad);
  vP = pos; vC = C; vR = R; vW = aCir.w; vDepth = aDepth;
  vWorld = (pos - uCenter) / max(uScale, 1.0);
  vec2 ndc = (pos / uRes) * 2.0 - 1.0;
  gl_Position = vec4(ndc, 0.0, 1.0);
}`;

const CIR_FS = `#version 300 es
precision highp float;
in vec2 vP;
in vec2 vC;
in float vR;
in float vW;
in float vDepth;
in vec2 vWorld;
uniform float uS1;
uniform float uS2;
uniform float uDofPx;
uniform float uFocusZ;
uniform float uPad2;
uniform float uHdrScale;
uniform vec4 uChannel;
uniform float uRevealR;
uniform float uSharpMix;
out vec4 fragColor;
void main() {
  float d = abs(length(vP - vC) - vR);
  float d2 = d * d;
  if (d2 > uPad2) discard;
  float r = length(vWorld);
  float mask = 1.0 - smoothstep(uRevealR - 0.16, uRevealR + 0.04, r);
  if (mask <= 0.001) discard;

  float defocus = uDofPx * abs(vDepth - uFocusZ);
  float s1Sq = uS1 * uS1 + defocus * defocus + 0.083333;
  float s2Sq = uS2 * uS2 + defocus * defocus * 1.55 + 0.083333;
  float peak1 = uS1 / sqrt(s1Sq);
  float peak2 = uS2 / sqrt(s2Sq);

  float k = mix(0.93, 0.985, uSharpMix) * peak1 * exp(-d2 / (2.0 * s1Sq))
          + mix(0.07, 0.015, uSharpMix) * peak2 * exp(-d2 / (2.0 * s2Sq));
  float depthAtten = mix(1.12, 0.72, clamp(vDepth, 0.0, 1.0));
  float val = vW * k * uHdrScale * mask * depthAtten;
  fragColor = uChannel * val;
}`;

const FULL_VS = `#version 300 es
precision highp float;
out vec2 vUv;
void main() {
  vec2 p = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
  vUv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}`;

// =========================================================================
// 2. HDR SCÈNE-SHADER (SIREN + 4 Kanalen + Lichtsmidse + Horizon)
// =========================================================================
const SCENE_FS = `#version 300 es
precision highp float;
precision highp int;
in vec2 vUv;
uniform sampler2D uAccum;
uniform sampler2D uPaint;
uniform highp usampler2D uMap;
uniform sampler2D uThangka;
uniform vec2 uRes;
uniform vec2 uPaintCover;
uniform vec2 uThangkaCover;
uniform float uExposure;
uniform float uInvHdr;
uniform float uTime;
uniform float uSymOrder;
uniform float uNeuralAmt;
uniform float uNeuralSeed;
uniform float uPaintReveal;
uniform float uPaintStrength;
uniform float uThangkaReveal;
uniform float uThangkaStrength;
uniform float uThangkaEdgeFire;
uniform float uThangkaPeriphery;
uniform float uHorizonMode;     // 0=normaal, 1=nakshatra (27 maanhuizen), 2=tempelhorizon
uniform float uHorizonGain;
uniform vec2 uParallax;
uniform float uRestDisk;
uniform float uRestRadius;
uniform float uBinduGlow;
uniform vec3 uBaseCol;
uniform vec3 uColA;
uniform vec3 uColB;
uniform vec3 uColS;
uniform vec3 uColP;
uniform vec3 uColCross;
// Lichtsmidse creatieve shader-factoren (0 = exacte identiteit!)
uniform float uVortexAmt;
uniform float uInversionAmt;
uniform float uKaleidoFold;
uniform float uGravityLens;
uniform float uDispersion;
uniform float uIridescence;
uniform float uCymaticAmt;
uniform float uCymaticMode;
uniform float uCausticsAmt;
uniform float uFieldWarp;       // Extra vloeiende veldmodulatie uit eigenschappen-menger
out vec4 fragColor;

const float PI = 3.14159265359;
const float TAU = 6.28318530718;

float sigmoid(float x) { return 1.0 / (1.0 + exp(-clamp(x, -12.0, 12.0))); }
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

float thangkaEdge(vec2 uv, vec2 px) {
  float tl = luma(texture(uThangka, uv + vec2(-px.x, -px.y)).rgb);
  float tc = luma(texture(uThangka, uv + vec2(  0.0, -px.y)).rgb);
  float tr = luma(texture(uThangka, uv + vec2( px.x, -px.y)).rgb);
  float ml = luma(texture(uThangka, uv + vec2(-px.x,   0.0)).rgb);
  float mr = luma(texture(uThangka, uv + vec2( px.x,   0.0)).rgb);
  float bl = luma(texture(uThangka, uv + vec2(-px.x,  px.y)).rgb);
  float bc = luma(texture(uThangka, uv + vec2(  0.0,  px.y)).rgb);
  float br = luma(texture(uThangka, uv + vec2( px.x,  px.y)).rgb);
  float gx = -tl - 2.0 * ml - bl + tr + 2.0 * mr + br;
  float gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
  return clamp(length(vec2(gx, gy)) * 1.35, 0.0, 1.0);
}

// 3-laags SIREN neuraal netwerk (8 -> 8 -> 2)
vec2 evalSiren(vec4 x0, vec4 x1, float seed, float t) {
  float s = seed * TAU;
  mat4 W1a = mat4(
     0.82, -0.45,  0.64,  0.28,
    -0.38,  0.79,  0.52, -0.41,
     0.61,  0.57, -0.74,  0.33,
     0.29, -0.63,  0.48,  0.71
  );
  mat4 W1b = mat4(
     0.54,  0.37, -0.62,  0.44,
    -0.49,  0.68,  0.31, -0.55,
     0.41, -0.52,  0.73,  0.26,
    -0.66,  0.24,  0.47,  0.58
  );
  mat4 W1c = mat4(
    -0.57,  0.64,  0.39, -0.48,
     0.72, -0.31,  0.56,  0.29,
     0.35,  0.59, -0.61,  0.47,
    -0.44, -0.53,  0.68,  0.36
  );
  mat4 W1d = mat4(
     0.63, -0.41,  0.49, -0.35,
     0.34,  0.67, -0.52,  0.42,
    -0.58,  0.46,  0.38,  0.61,
     0.47,  0.33, -0.64,  0.51
  );
  vec4 ph1 = vec4(0.3, 1.1, 2.2, 3.4) + s + vec4(0.18, -0.14, 0.22, -0.19) * t;
  vec4 ph2 = vec4(0.8, 1.9, 2.9, 4.1) - s * 0.7 + vec4(-0.15, 0.21, -0.17, 0.13) * t;
  vec4 h1a = sin(3.1 * (W1a * x0 + W1b * x1) + ph1);
  vec4 h1b = sin(3.1 * (W1c * x0 + W1d * x1) + ph2);

  mat4 W2a = mat4(
     0.62, -0.48,  0.37,  0.51,
     0.44,  0.59, -0.53, -0.32,
    -0.55,  0.36,  0.64,  0.29,
     0.31, -0.61,  0.42,  0.57
  );
  mat4 W2b = mat4(
    -0.41,  0.56,  0.49, -0.38,
     0.58, -0.34,  0.46,  0.52,
     0.47,  0.51, -0.59,  0.33,
    -0.52, -0.44,  0.39,  0.61
  );
  vec4 h2a = sin(1.45 * (W2a * h1a + W2b * h1b) + vec4(0.2, -0.4, 0.6, -0.2));
  vec4 h2b = sin(1.45 * (W2b * h1a - W2a * h1b) + vec4(-0.3, 0.5, -0.5, 0.4));

  float m = dot(h2a, vec4(0.45, -0.35, 0.52, 0.28)) + dot(h2b, vec4(0.31, 0.44, -0.29, 0.37));
  float phi = dot(h2a, vec4(-0.38, 0.54, 0.27, -0.49)) + dot(h2b, vec4(0.51, -0.33, 0.46, 0.29));
  return vec2(m, phi);
}

// Vaste UV-keten voor Lichtsmidse: vortex -> conforme inversie -> caleidoscoop -> zwaartekrachtlens
vec2 warpCoord(vec2 p, out float lensRing) {
  lensRing = 0.0;
  vec2 q = p;

  // 1. Vortex / Kwantum-torsie UV-werveling
  if (uVortexAmt > 0.001) {
    float r2 = dot(q, q);
    float ang = uVortexAmt * 1.15 * exp(-r2 * 0.95) * (0.65 + 0.35 * sin(uTime * 0.55));
    float c = cos(ang), s = sin(ang);
    q = mat2(c, -s, s, c) * q;
  }

  // 2. Conforme cirkel-inversie (binnen wordt buiten: z -> r_inv^2 / conj(z))
  if (uInversionAmt > 0.001) {
    float r2 = dot(q, q);
    float invR2 = 0.46;
    vec2 qInv = vec2(q.x, -q.y) * (invR2 / max(r2, 0.045));
    // Zachte grens zodat de buitenrand vloeiend blijft
    float lim = length(qInv);
    if (lim > 1.85) qInv *= 1.85 / lim;
    q = mix(q, qInv, uInversionAmt);
  }

  // 3. Caleidoscoop / Dihedrale spiegeling (N spiegelsectoren)
  if (uKaleidoFold >= 1.5) {
    float n = floor(uKaleidoFold + 0.5);
    float sector = TAU / n;
    float a = atan(q.y, q.x) + PI;
    float m = mod(a, sector);
    if (m > sector * 0.5) m = sector - m;
    float r = length(q);
    q = vec2(cos(m), sin(m)) * r;
  }

  // 4. Relativistische Zwaartekrachtlens / Einstein-Ring (beta = theta - theta_E^2 / theta)
  if (uGravityLens > 0.001) {
    float r2 = dot(q, q);
    float r = sqrt(r2);
    float rE = 0.36 + 0.24 * uGravityLens;
    float eps2 = 0.0045;
    float deflect = (uGravityLens * rE * rE) / (r2 + eps2);
    // Zachte uitloop naar de buitenrand
    float falloff = smoothstep(1.9, 0.15, r);
    q = q * (1.0 - min(deflect * falloff, 1.85));
    // Gloeiring precies op de Einstein-straal
    float dE = abs(r - rE * sqrt(max(uGravityLens, 0.05)));
    lensRing = exp(-dE * dE * 320.0) * uGravityLens;
  }

  return q;
}

// Dunnefilm-interferentiekleur (zeepbel / olie op water: 2 n d cos(theta) = m lambda)
vec3 thinFilmSpectrum(float thickness, float energy) {
  vec3 phase = thickness * vec3(1.0, 1.12, 1.34) + energy * 1.4;
  vec3 spec = 0.5 + 0.5 * cos(TAU * phase + vec3(0.0, 2.094, 4.188));
  return mix(vec3(1.0), spec * 1.35 + 0.15, 0.82);
}

// Analytische Vloeibaar Goud Caustics (drie overlappende golfvelden)
float evalCaustics(vec2 p, float t) {
  vec2 q = p * 3.2;
  float c = 0.0;
  for (int i = 0; i < 3; i++) {
    float a = float(i) * 2.0943951 + t * 0.08;
    mat2 R = mat2(cos(a), -sin(a), sin(a), cos(a));
    vec2 g = R * q;
    float w = sin(g.x + sin(g.y * 1.18 + t * 0.65) + t * 0.42)
            + cos(g.y + cos(g.x * 1.12 - t * 0.55) - t * 0.36);
    c += 1.0 / (0.14 + w * w * 2.4);
  }
  return clamp((c - 1.2) * 0.26, 0.0, 2.2);
}

// Nakshatra · 27 Maanhuizen: vlijmscherp fwidth-astrolabium + fonkelende puntsterren met 4-punts diffractie
vec3 evalNakshatraHorizon(vec2 p, float r, float theta, float t) {
  float periph = smoothstep(0.45, 0.82, r);
  float aNorm = mod((theta + PI) / TAU, 1.0);
  float sectorF = aNorm * 27.0;
  float sector = floor(sectorF);
  float fracA = fract(sectorF);

  // Vlijmscherpe 1px astrolabium-ringen
  float fwR = max(fwidth(r), 0.0018);
  float ring1 = 1.0 - smoothstep(0.0, fwR * 1.45, abs(r - 0.88));
  float ring2 = 1.0 - smoothstep(0.0, fwR * 1.45, abs(r - 1.06));
  float ring3 = 1.0 - smoothstep(0.0, fwR * 1.35, abs(r - 1.24));

  // Fijne 27-delige graadstreepjes tussen de ringen
  float tickDist = abs(fracA - 0.5) * (TAU * r / 27.0);
  float fwT = max(fwidth(tickDist), 0.0018);
  float tickLine = (1.0 - smoothstep(0.0, fwT * 1.35, tickDist)) * step(0.88, r) * step(r, 1.06);

  // 27 fonkelende maanhuis-sterren met haarscherpe puntkern & delicate kruis-diffractie
  float h1 = fract(sin(sector * 127.1 + 31.7) * 43758.5453);
  float h2 = fract(sin(sector * 269.5 + 18.3) * 43758.5453);
  float starA = (sector + 0.22 + 0.56 * h1) / 27.0 * TAU - PI;
  float starR = 0.78 + 0.40 * h2;
  vec2 dS = p - vec2(cos(starA), sin(starA)) * starR;
  float d2 = dot(dS, dS);
  float twinkle = 0.72 + 0.28 * sin(t * 1.6 + sector * 2.1);
  float starCore = exp(-d2 * 36000.0) * 1.25 + exp(-d2 * 3800.0) * 0.22;
  float starCross = (exp(-abs(dS.x) * 260.0) * exp(-abs(dS.y) * 32.0) + exp(-abs(dS.y) * 260.0) * exp(-abs(dS.x) * 32.0)) * 0.35;

  // Subtiele diepe kosmische nachtnevel
  float neb = exp(-pow((r - 0.96) * 2.4, 2.0)) * 0.032;
  vec3 brass = vec3(0.46, 0.62, 0.92);
  vec3 starCol = mix(vec3(0.98, 0.90, 0.72), vec3(0.76, 0.88, 1.0), h1);
  vec3 col = brass * (ring1 * 0.16 + ring2 * 0.12 + ring3 * 0.06 + tickLine * 0.14 + neb)
           + starCol * (starCore + starCross) * twinkle;
  return col * periph;
}

// Tempelhorizon · subtiele schemergloed + vlijmscherpe 8-richtingen Ashtadikpala kompasringen
vec3 evalTempelHorizon(vec2 p, float r, float theta, float t) {
  float periph = smoothstep(0.48, 0.88, r);
  float fwR = max(fwidth(r), 0.0018);

  // Twee verfijnde architectonische horizon-kompasringen
  float ring1 = 1.0 - smoothstep(0.0, fwR * 1.45, abs(r - 0.92));
  float ring2 = 1.0 - smoothstep(0.0, fwR * 1.40, abs(r - 1.12));

  // 8 Ashtadikpala richtingsstreepjes + fijne 32-voudige verdeling
  float a8 = fract(((theta + PI) / TAU) * 8.0);
  float d8 = abs(a8 - 0.5) * (TAU * r / 8.0);
  float fw8 = max(fwidth(d8), 0.0018);
  float tick8 = (1.0 - smoothstep(0.0, fw8 * 1.35, d8)) * step(0.86, r) * step(r, 1.18);

  float a32 = fract(((theta + PI) / TAU) * 32.0);
  float d32 = abs(a32 - 0.5) * (TAU * r / 32.0);
  float tick32 = (1.0 - smoothstep(0.0, max(fwidth(d32), 0.0018) * 1.35, d32)) * step(0.92, r) * step(r, 1.02);

  // Zeer zachte, rijke avondschemering aan de horizon (geen dikke vage band)
  float aura = exp(-pow((r - 0.86) * 2.2, 2.0)) * 0.048 * (0.88 + 0.12 * sin(t * 0.5));
  vec3 gold = vec3(0.90, 0.64, 0.30);
  vec3 dusk = vec3(0.30, 0.16, 0.36);
  vec3 col = gold * (ring1 * 0.16 + ring2 * 0.10 + tick8 * 0.20 + tick32 * 0.09)
           + mix(dusk, gold * 0.45, 0.32) * aura;
  return col * periph;
}

void main() {
  vec2 aspect = vec2(uRes.x / max(uRes.y, 1.0), 1.0);
  vec2 p = (vUv - 0.5) * aspect * 2.0;
  float rOrig = length(p);
  float thetaOrig = atan(p.y, p.x);

  float lensRing = 0.0;
  vec2 q = warpCoord(p, lensRing);
  vec2 sampleUv = (q / (aspect * 2.0)) + 0.5;
  float inBounds = step(0.0, sampleUv.x) * step(sampleUv.x, 1.0) * step(0.0, sampleUv.y) * step(sampleUv.y, 1.0);

  // Optionele spectrale prisma-dispersie (Cauchy radiale R/G/B offset)
  vec4 acc;
  vec3 dispBoost = vec3(1.0);
  if (uDispersion > 0.001) {
    vec2 radDir = (rOrig > 1e-4 ? p / rOrig : vec2(1.0, 0.0)) / aspect;
    float dOff = uDispersion * 0.0085 * (0.35 + 0.65 * clamp(rOrig, 0.0, 1.4));
    vec4 accR = texture(uAccum, clamp(sampleUv + radDir * dOff, 0.001, 0.999));
    vec4 accG = texture(uAccum, clamp(sampleUv, 0.001, 0.999));
    vec4 accB = texture(uAccum, clamp(sampleUv - radDir * dOff, 0.001, 0.999));
    acc = (accR + accG + accB) * (1.0 / 3.0) * uInvHdr * uExposure * inBounds;
    // Bereken spectrale kleursplitsing per kanaal
    float eR = (accR.r + accR.g + accR.b + accR.a) * uInvHdr * uExposure;
    float eG = (accG.r + accG.g + accG.b + accG.a) * uInvHdr * uExposure;
    float eB = (accB.r + accB.g + accB.b + accB.a) * uInvHdr * uExposure;
    dispBoost = vec3(0.75 + 0.55 * (eR / max(eG + 0.08, 0.08)), 1.0, 0.75 + 0.55 * (eB / max(eG + 0.08, 0.08)));
  } else {
    acc = texture(uAccum, clamp(sampleUv, 0.001, 0.999)) * uInvHdr * uExposure * inBounds;
  }

  float EA = max(acc.r, 0.0);
  float EB = max(acc.g, 0.0);
  float ES = max(acc.b, 0.0);
  float EP = max(acc.a, 0.0); // 4e onafhankelijke kanaal (Periferie / Secundaire laag!)

  float r = length(q);
  float theta = atan(q.y, q.x);

  // Coincidentie-energie tussen hoofdkanalen A en B (plus kruising met Periferie als B leeg is)
  float crossE = sqrt(EA * EB) + 0.45 * sqrt(EA * EP);
  float sumE = EA + EB + EP * 0.75;

  vec2 nn = vec2(0.0);
  if (uNeuralAmt > 0.002) {
    float aLog = log(1.0 + EA * 1.6);
    float bLog = log(1.0 + (EB + EP * 0.6) * 1.6);
    float bal = (EA - (EB + EP * 0.6)) / (sumE + 0.06);
    vec4 x0 = vec4(aLog, bLog, sqrt(aLog * bLog), bal);
    vec4 x1 = vec4(cos(uSymOrder * theta), sin(uSymOrder * theta), log(0.16 + r), cos(uTime * 0.45 + uFieldWarp));
    nn = evalSiren(x0, x1, uNeuralSeed, uTime);
  }

  float modGain = mix(1.0, 0.64 + 0.54 * sigmoid(nn.x), uNeuralAmt);
  float crossFire = crossE * (1.35 + 1.85 * sigmoid(nn.x + 0.35)) * (0.42 + 0.58 * uNeuralAmt);

  // Haarscherpe fwidth-geantialiasde SIREN isolijnen
  float isoEnergy = 0.0;
  if (uNeuralAmt > 0.002) {
    float isoField = 8.5 * r + 0.48 * nn.y;
    float isoWave = abs(sin(isoField));
    float fw = max(fwidth(isoField), 0.002);
    float isoLine = 1.0 - smoothstep(0.0, fw * 1.55, isoWave);
    float isoMask = smoothstep(0.04, 0.34, crossE * 1.6 + ES * 0.85 + sumE * 0.16) * uNeuralAmt;
    isoEnergy = isoLine * isoMask * 0.92;
  }

  // Cymatische Staande-Golf Resonantie (Chladni knooplijnen: cos(m*pi*x)cos(n*pi*y) - cos(n*pi*x)cos(m*pi*y) = 0)
  float cymaticEnergy = 0.0;
  if (uCymaticAmt > 0.001) {
    float m = floor(uCymaticMode + 0.5);
    float n = m + 2.0 + mod(m, 3.0);
    vec2 cp = q * 0.92;
    float ch = cos(m * PI * cp.x) * cos(n * PI * cp.y) - cos(n * PI * cp.x) * cos(m * PI * cp.y);
    float ch2 = cos(n * PI * cp.x * 0.707 - m * PI * cp.y * 0.707);
    float field = mix(ch, ch * 0.7 + ch2 * 0.3, 0.35 + 0.25 * sin(uTime * 0.4));
    float fwC = max(fwidth(field), 0.004);
    float nodal = 1.0 - smoothstep(0.0, fwC * 2.0, abs(field));
    float env = smoothstep(1.45, 0.18, r) * (0.28 + 0.95 * smoothstep(0.02, 0.42, sumE + ES));
    cymaticEnergy = nodal * env * uCymaticAmt * 1.25;
  }

  // Nalicht-fysica per kanaal (4 kanalen + kruisvuur + cymatica)
  vec3 cA = 1.0 - exp(-uColA * (EA * modGain));
  vec3 cB = 1.0 - exp(-uColB * (EB * modGain));
  vec3 cS = 1.0 - exp(-uColS * (ES * 1.18));
  vec3 cP = 1.0 - exp(-uColP * (EP * (0.85 + 0.35 * modGain)));
  vec3 cX = 1.0 - exp(-uColCross * (crossFire + isoEnergy + cymaticEnergy));

  // Combineer lineaire kanaal-radiantie (rijke verzadigde juweelkleuren + subtiele HDR-overshoot voor bloom)
  vec3 screenMix = 1.0 - (1.0 - cA) * (1.0 - cB) * (1.0 - cS) * (1.0 - cP) * (1.0 - cX);
  float hotCore = max(0.0, (crossFire + ES * 0.50 + EA * 0.14 + EB * 0.14 + cymaticEnergy) - 1.25);
  vec3 geomLin = screenMix + uColCross * hotCore * 0.24;

  // Prisma / Dunfilm-iridescentie & spectrale dispersie
  if (uDispersion > 0.001) {
    geomLin *= mix(vec3(1.0), dispBoost, clamp(uDispersion * 0.85, 0.0, 0.95));
  }
  if (uIridescence > 0.001) {
    float thick = r * 1.35 + 0.18 * sin(uTime * 0.35 + theta * 2.0);
    vec3 film = thinFilmSpectrum(thick, sumE + ES);
    geomLin = mix(geomLin, geomLin * film, uIridescence * 0.82);
  }

  // Einstein-ring accretiegloed bij zwaartekrachtlens
  if (lensRing > 0.001) {
    float ringEnergy = 0.28 + 0.85 * clamp(sumE + ES, 0.0, 1.5);
    geomLin += mix(uColCross, vec3(0.68, 0.86, 1.0), 0.32) * lensRing * ringEnergy * 1.35;
  }

  // Vloeibaar Goud Caustics
  if (uCausticsAmt > 0.001) {
    float caust = evalCaustics(q, uTime);
    float cMask = smoothstep(1.6, 0.15, r) * (0.24 + 0.76 * clamp(sumE + ES + 0.15, 0.0, 1.2));
    vec3 caustCol = mix(uColA * 1.15, vec3(1.0, 0.82, 0.36), 0.65);
    geomLin += caustCol * caust * cMask * uCausticsAmt * 0.58;
  }

  // Subtiele Bindu-kern lichtpuls
  float bindu = exp(-rOrig * rOrig * 180.0) * uBinduGlow * 1.15 + exp(-rOrig * rOrig * 24.0) * uBinduGlow * 0.22;
  vec3 lin = uBaseCol + (1.0 - uBaseCol) * geomLin + uColCross * bindu;

  // Laag 3 · Procedurele Horizons (Nakshatra 27 Maanhuizen / Tempelhorizon)
  if (uHorizonGain > 0.001 && uHorizonMode > 0.5) {
    if (uHorizonMode < 1.5) {
      lin += evalNakshatraHorizon(p, rOrig, thetaOrig, uTime) * uHorizonGain;
    } else {
      lin += evalTempelHorizon(p, rOrig, thetaOrig, uTime) * uHorizonGain;
    }
  }

  // Laag 3 · Licht-wordt-Verf (Piet's schilderij + 16-bit groeikaart)
  if (uPaintReveal > 0.001 && uPaintStrength > 0.001) {
    vec2 pq = (vec2(vUv.x, 1.0 - vUv.y) - 0.5 + uParallax * vec2(1.0, -1.0)) * uPaintCover + 0.5;
    pq = clamp(pq, vec2(0.001), vec2(0.999));
    float arrival = float(texture(uMap, pq).r) / 65535.0;
    float grain = fract(sin(dot(floor(pq * vec2(textureSize(uMap, 0))), vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    float lightBias = clamp((sumE + crossFire + ES) * 0.16, 0.0, 0.24);
    float edge = arrival - lightBias + grain * 0.003;
    float reveal = smoothstep(edge - 0.018, edge + 0.018, uPaintReveal);
    if (uPaintReveal >= 0.995) reveal = 1.0;
    float wet = 4.0 * reveal * (1.0 - reveal);
    vec3 paintCol = texture(uPaint, pq).rgb;
    vec3 paintLin = pow(max(paintCol, 0.0), vec3(2.2)) * (1.0 - 0.22 * wet);
    vec3 rimGlow = uColCross * wet * 0.42;
    float pPeriph = mix(1.0, smoothstep(0.24, 0.96, rOrig), uThangkaPeriphery);
    float pMix = reveal * uPaintStrength * pPeriph;
    lin = mix(lin, paintLin * 0.88 + lin * 0.42, pMix) + rimGlow * uPaintStrength * pPeriph;
  }

  // Laag 3 · Tibetaanse Thangka-fusie met Sobel bladgoud-lichtaders
  if (uThangkaReveal > 0.001 && uThangkaStrength > 0.001) {
    vec2 tq = (vec2(vUv.x, 1.0 - vUv.y) - 0.5 + uParallax * vec2(1.0, -1.0)) * uThangkaCover + 0.5;
    tq = clamp(tq, vec2(0.001), vec2(0.999));
    vec3 tSrgb = texture(uThangka, tq).rgb;
    vec3 tLin = pow(max(tSrgb, 0.0), vec3(2.2));
    vec2 texPx = 1.0 / max(vec2(textureSize(uThangka, 0)), vec2(1.0));
    float edge = thangkaEdge(tq, texPx);
    float yEnergy = clamp(sumE * 0.65 + crossFire * 1.1 + ES * 0.75 + isoEnergy * 0.9, 0.0, 2.2);
    float wave = rOrig * 0.58 - edge * 0.22 - yEnergy * 0.16 - nn.y * 0.04;
    float pigmentReveal = smoothstep(wave - 0.24, wave + 0.22, uThangkaReveal * 1.38 - 0.16);
    float goldLineReveal = smoothstep(wave - 0.35, wave + 0.18, uThangkaReveal * 1.55);
    float periphMask = mix(1.0, smoothstep(0.24, 0.96, rOrig), uThangkaPeriphery);
    vec3 fireTint = mix(vec3(0.96, 0.34, 0.06), vec3(1.0, 0.84, 0.42), clamp(yEnergy * 0.7 + 0.25 * sin(nn.y * 2.0), 0.0, 1.0));
    float edgeGlow = edge * goldLineReveal * (0.22 + 0.92 * yEnergy) * uThangkaEdgeFire * periphMask;
    vec3 fusedThangka = tLin * (0.72 + 0.38 * clamp(yEnergy, 0.0, 1.0)) + fireTint * edgeGlow;
    float tMix = pigmentReveal * uThangkaStrength * periphMask;
    lin = mix(lin, fusedThangka * 0.78 + lin * 0.58, tMix) + fireTint * edgeGlow * (1.0 - tMix * 0.45) * 0.55;
  }

  // Zacht radiaal museumvignet
  float vig = 1.0 - smoothstep(0.74, 1.66, rOrig) * 0.40;
  lin *= vig;

  // Fluwelen rustzone achter het logo
  if (uRestDisk > 0.001) {
    vec2 dp = (vUv - vec2(0.5, 0.48)) * uRes;
    float rx = uRestRadius * 1.15;
    float ry = uRestRadius * 0.92;
    float dr = length(vec2(dp.x / max(rx, 1.0), dp.y / max(ry, 1.0)));
    float rest = (1.0 - smoothstep(0.42, 1.0, dr)) * uRestDisk;
    lin = mix(lin, uBaseCol * 0.85, rest);
  }

  fragColor = vec4(max(lin, vec3(0.0)), 1.0);
}`;

// =========================================================================
// 3. P7 FOSFOR-NALICHT PING-PONG SHADER (Temporeel lichtspoor)
// =========================================================================
const HIST_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uPrevHist;
uniform sampler2D uScene;
uniform float uDecay;
uniform float uPhosphorP7;
out vec4 fragColor;
void main() {
  vec3 prev = texture(uPrevHist, vUv).rgb * uDecay;
  // P7 dual-decay fosfor: koel-blauw verdwijnt sneller dan warm geelgroen nalicht
  if (uPhosphorP7 > 0.5) {
    prev *= vec3(0.985, 1.0, 0.84);
    float lum = dot(prev, vec3(0.2126, 0.7152, 0.0722));
    prev = mix(prev, vec3(0.62, 0.96, 0.24) * lum, 0.06);
  }
  vec3 cur = texture(uScene, vUv).rgb;
  // max() zorgt ervoor dat stilstaande lijnen niet opstapelen, terwijl draaiende lijnen zijdezachte sporen tekenen!
  vec3 nextH = min(max(prev, cur), vec3(4.0));
  fragColor = vec4(nextH, 1.0);
}`;

// =========================================================================
// 4. MULTI-PASS HDR BLOOM SHADERS (Bright-pass + Separabele 9-tap Gauss)
// =========================================================================
const BRIGHT_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uScene;
uniform float uThreshold;
uniform float uKnee;
out vec4 fragColor;
void main() {
  vec3 c = texture(uScene, vUv).rgb;
  float y = dot(c, vec3(0.2126, 0.7152, 0.0722));
  float soft = clamp(y - uThreshold + uKnee, 0.0, 2.0 * uKnee);
  float contrib = max(y - uThreshold, (soft * soft) / max(4.0 * uKnee, 1e-4));
  vec3 outC = c * (contrib / max(y, 1e-4));
  fragColor = vec4(min(outC, vec3(6.0)), 1.0);
}`;

const BLUR_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uTex;
uniform vec2 uDir;
out vec4 fragColor;
void main() {
  vec3 sum = texture(uTex, vUv).rgb * 0.227027;
  sum += texture(uTex, vUv + uDir * 1.384615).rgb * 0.316216;
  sum += texture(uTex, vUv - uDir * 1.384615).rgb * 0.316216;
  sum += texture(uTex, vUv + uDir * 3.230769).rgb * 0.070270;
  sum += texture(uTex, vUv - uDir * 3.230769).rgb * 0.070270;
  fragColor = vec4(sum, 1.0);
}`;

// =========================================================================
// 5. FINALE COMPOSITOR (Scène + Fosforspoor + Dual-Scale Bloom + AgX + sRGB + IGN Dither)
// =========================================================================
const FINAL_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uScene;
uniform sampler2D uHist;
uniform sampler2D uBloomHalf;
uniform sampler2D uBloomQuarter;
uniform float uPhosphorAmt;
uniform float uPhosphorP7;
uniform float uBloomAmt;
uniform float uMasterFade;
out vec4 fragColor;

// AgX-geïnspireerde filmische tonemapper: behoudt rijke juweelkleuren en rolt felle kernen vloeiend naar witgoud
vec3 agxTonemap(vec3 col) {
  // Inset-matrix (verzacht primaire tintverschuiving in hoge luminantie)
  const mat3 agxIn = mat3(
    0.84247906, 0.04232824, 0.04237565,
    0.07843360, 0.87846864, 0.07843360,
    0.07922375, 0.07916613, 0.87914297
  );
  const mat3 agxOut = mat3(
     1.19687900, -0.05289685, -0.05297163,
    -0.09802088,  1.15190313, -0.09804345,
    -0.09902975, -0.09896118,  1.15107367
  );
  vec3 x = max(agxIn * col, vec3(0.0));
  // Vloeiende filmische S-curve zonder harde clip
  vec3 mapped = x / (1.0 + x * 0.34);
  vec3 outC = max(agxOut * mapped, vec3(0.0));
  // Subtiele lichte desaturatie bij extreme HDR-pieken voor gloeiend witgoud
  float peak = max(outC.r, max(outC.g, outC.b));
  float roll = smoothstep(1.15, 2.4, peak);
  return mix(outC, vec3(dot(outC, vec3(0.28, 0.56, 0.16))), roll * 0.16);
}

void main() {
  vec3 scene = texture(uScene, vUv).rgb;
  vec3 lin = scene;

  // Fosfor-nalicht spoor (alleen de nagloeiende staart bovenop het directe beeld)
  if (uPhosphorAmt > 0.001) {
    vec3 hist = texture(uHist, vUv).rgb;
    vec3 trail = max(hist - scene, vec3(0.0));
    if (uPhosphorP7 > 0.5) {
      float lum = dot(trail, vec3(0.2126, 0.7152, 0.0722));
      trail = mix(trail, vec3(0.68, 0.98, 0.28) * lum * 1.15, 0.55);
    }
    lin += trail * uPhosphorAmt * 1.12;
  }

  // Optische multi-scale HDR Bloom (half + kwart resolutie)
  if (uBloomAmt > 0.001) {
    vec3 bH = texture(uBloomHalf, vUv).rgb;
    vec3 bQ = texture(uBloomQuarter, vUv).rgb;
    lin += (bH * 0.24 + bQ * 0.16) * uBloomAmt;
  }

  lin = agxTonemap(lin) * uMasterFade;

  // Exacte sRGB transfer + Interleaved Gradient Noise dithering tegen 8-bit kleurbanding
  vec3 srgb = mix(12.92 * lin, 1.055 * pow(max(lin, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, lin));
  float ign = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
  srgb += (ign - 0.5) / 255.0;
  fragColor = vec4(clamp(srgb, 0.0, 1.0), 1.0);
}`;

export function maakNeuralRenderer(canvas) {
  const gl = canvas.getContext('webgl2', {
    antialias: false,
    alpha: false,
    depth: false,
    stencil: false,
    preserveDrawingBuffer: false,
    powerPreference: 'high-performance',
  });
  if (!gl) return null;

  const extFloat = gl.getExtension('EXT_color_buffer_float');
  const extHalf = gl.getExtension('EXT_color_buffer_half_float');
  const extLinear = gl.getExtension('OES_texture_float_linear') || gl.getExtension('OES_texture_half_float_linear');
  let useFloat = Boolean(extFloat || extHalf);
  let fboInternal = useFloat ? gl.RGBA16F : gl.RGBA8;
  let fboType = useFloat ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE;
  let hdrScale = useFloat ? 1.0 : 0.06;
  const filterLinear = (!useFloat || extLinear || gl.RGBA16F) ? gl.LINEAR : gl.NEAREST;

  const segProg = makeProg(gl, SEG_VS, SEG_FS);
  const cirProg = makeProg(gl, CIR_VS, CIR_FS);
  const sceneProg = makeProg(gl, FULL_VS, SCENE_FS);
  const histProg = makeProg(gl, FULL_VS, HIST_FS);
  const brightProg = makeProg(gl, FULL_VS, BRIGHT_FS);
  const blurProg = makeProg(gl, FULL_VS, BLUR_FS);
  const finalProg = makeProg(gl, FULL_VS, FINAL_FS);

  // Quad & Instance buffers (inclusief optionele 3D-diepte VBO's!)
  const segQuadVBO = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, segQuadVBO);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, -1, 1, -1, 0, 1, 1, 1]), gl.STATIC_DRAW);

  const cirQuadVBO = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, cirQuadVBO);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

  const segInstVBO = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, segInstVBO);
  gl.bufferData(gl.ARRAY_BUFFER, MAX_SEGS * 5 * 4, gl.DYNAMIC_DRAW);

  const segDepthVBO = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, segDepthVBO);
  const flatSegDepth = new Float32Array(MAX_SEGS * 2);
  flatSegDepth.fill(0.45);
  gl.bufferData(gl.ARRAY_BUFFER, flatSegDepth, gl.DYNAMIC_DRAW);

  const cirInstVBO = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, cirInstVBO);
  gl.bufferData(gl.ARRAY_BUFFER, MAX_CIRS * 4 * 4, gl.DYNAMIC_DRAW);

  const cirDepthVBO = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, cirDepthVBO);
  const flatCirDepth = new Float32Array(MAX_CIRS);
  flatCirDepth.fill(0.45);
  gl.bufferData(gl.ARRAY_BUFFER, flatCirDepth, gl.DYNAMIC_DRAW);

  const segVAO = gl.createVertexArray();
  gl.bindVertexArray(segVAO);
  gl.bindBuffer(gl.ARRAY_BUFFER, segQuadVBO);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.bindBuffer(gl.ARRAY_BUFFER, segInstVBO);
  gl.enableVertexAttribArray(1);
  gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 20, 0);
  gl.vertexAttribDivisor(1, 1);
  gl.enableVertexAttribArray(2);
  gl.vertexAttribPointer(2, 1, gl.FLOAT, false, 20, 16);
  gl.vertexAttribDivisor(2, 1);
  gl.bindBuffer(gl.ARRAY_BUFFER, segDepthVBO);
  gl.enableVertexAttribArray(3);
  gl.vertexAttribPointer(3, 2, gl.FLOAT, false, 8, 0);
  gl.vertexAttribDivisor(3, 1);

  const cirVAO = gl.createVertexArray();
  gl.bindVertexArray(cirVAO);
  gl.bindBuffer(gl.ARRAY_BUFFER, cirQuadVBO);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.bindBuffer(gl.ARRAY_BUFFER, cirInstVBO);
  gl.enableVertexAttribArray(1);
  gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 16, 0);
  gl.vertexAttribDivisor(1, 1);
  gl.bindBuffer(gl.ARRAY_BUFFER, cirDepthVBO);
  gl.enableVertexAttribArray(2);
  gl.vertexAttribPointer(2, 1, gl.FLOAT, false, 4, 0);
  gl.vertexAttribDivisor(2, 1);

  const emptyVAO = gl.createVertexArray();

  // Standaard 1x1 dummy textures
  function makeDummyTex(isInt = false) {
    const t = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, isInt ? gl.NEAREST : gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, isInt ? gl.NEAREST : gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    if (isInt) {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16UI, 1, 1, 0, gl.RED_INTEGER, gl.UNSIGNED_SHORT, new Uint16Array([65535]));
    } else {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 255]));
    }
    return t;
  }

  const paintTex = makeDummyTex(false);
  const mapTex = makeDummyTex(true);
  const thangkaTex = makeDummyTex(false);

  let paintAspect = 16 / 9;
  let paintReady = false;
  let thangkaAspect = 16 / 9;
  let thangkaReady = false;
  let thangkaKey = '';

  function uploadPainting(img, mapData, mapW, mapH) {
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, paintTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, mapTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16UI, mapW, mapH, 0, gl.RED_INTEGER, gl.UNSIGNED_SHORT, mapData);
    paintAspect = (img.naturalWidth || 1280) / (img.naturalHeight || 720);
    paintReady = true;
  }

  function uploadThangka(key, img) {
    if (thangkaKey === key && thangkaReady) return;
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, thangkaTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    thangkaAspect = (img.naturalWidth || 1600) / (img.naturalHeight || 900);
    thangkaKey = key;
    thangkaReady = true;
  }

  // FBO-fabriek met strikte cleanup & RGBA8-terugval
  function createTarget(tw, th, linear = true) {
    const tex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, fboInternal, tw, th, 0, gl.RGBA, fboType, null);
    const f = linear ? filterLinear : gl.NEAREST;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, f);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, f);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    if (useFloat && gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      useFloat = false;
      fboInternal = gl.RGBA8;
      fboType = gl.UNSIGNED_BYTE;
      hdrScale = 0.06;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, fboInternal, tw, th, 0, gl.RGBA, fboType, null);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    }
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.bindTexture(gl.TEXTURE_2D, null);
    return { fbo, tex, w: tw, h: th };
  }

  function destroyTarget(t) {
    if (!t) return;
    gl.deleteTexture(t.tex);
    gl.deleteFramebuffer(t.fbo);
  }

  let accumTgt = null, sceneTgt = null;
  let histTgt = [null, null], histIdx = 0, histClearPending = true;
  let bloomH1 = null, bloomH2 = null, bloomQ1 = null, bloomQ2 = null;
  let fboW = 0, fboH = 0;

  function ensureFBOs(tw, th) {
    if (accumTgt && fboW === tw && fboH === th) return;
    destroyTarget(accumTgt);
    destroyTarget(sceneTgt);
    destroyTarget(histTgt[0]);
    destroyTarget(histTgt[1]);
    destroyTarget(bloomH1);
    destroyTarget(bloomH2);
    destroyTarget(bloomQ1);
    destroyTarget(bloomQ2);

    fboW = tw; fboH = th;
    const hw = Math.max(1, tw >> 1), hh = Math.max(1, th >> 1);
    const qw = Math.max(1, tw >> 2), qh = Math.max(1, th >> 2);

    accumTgt = createTarget(tw, th, true);
    sceneTgt = createTarget(tw, th, true);
    histTgt = [createTarget(hw, hh, true), createTarget(hw, hh, true)];
    bloomH1 = createTarget(hw, hh, true);
    bloomH2 = createTarget(hw, hh, true);
    bloomQ1 = createTarget(qw, qh, true);
    bloomQ2 = createTarget(qw, qh, true);
    histClearPending = true;
  }

  function clearHistoryNow() {
    if (!histTgt[0] || !histTgt[1]) return;
    gl.disable(gl.BLEND);
    for (const h of histTgt) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, h.fbo);
      gl.viewport(0, 0, h.w, h.h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    histClearPending = false;
  }

  function resetHistory() {
    histClearPending = true;
  }

  const getU = (prog, names) => Object.fromEntries(names.map(n => [n, gl.getUniformLocation(prog, n)]));
  const uSeg = getU(segProg, ['uRes', 'uCenter', 'uScale', 'uPad', 'uS1', 'uS2', 'uDofPx', 'uFocusZ', 'uPad2', 'uHdrScale', 'uChannel', 'uRevealR', 'uSharpMix']);
  const uCir = getU(cirProg, ['uRes', 'uCenter', 'uScale', 'uPad', 'uS1', 'uS2', 'uDofPx', 'uFocusZ', 'uPad2', 'uHdrScale', 'uChannel', 'uRevealR', 'uSharpMix']);
  const uScene = getU(sceneProg, [
    'uAccum', 'uPaint', 'uMap', 'uThangka', 'uRes', 'uPaintCover', 'uThangkaCover', 'uExposure', 'uInvHdr', 'uTime',
    'uSymOrder', 'uNeuralAmt', 'uNeuralSeed', 'uPaintReveal', 'uPaintStrength',
    'uThangkaReveal', 'uThangkaStrength', 'uThangkaEdgeFire', 'uThangkaPeriphery',
    'uHorizonMode', 'uHorizonGain', 'uParallax', 'uRestDisk', 'uRestRadius', 'uBinduGlow',
    'uBaseCol', 'uColA', 'uColB', 'uColS', 'uColP', 'uColCross',
    'uVortexAmt', 'uInversionAmt', 'uKaleidoFold', 'uGravityLens', 'uDispersion', 'uIridescence',
    'uCymaticAmt', 'uCymaticMode', 'uCausticsAmt', 'uFieldWarp',
  ]);
  const uHist = getU(histProg, ['uPrevHist', 'uScene', 'uDecay', 'uPhosphorP7']);
  const uBright = getU(brightProg, ['uScene', 'uThreshold', 'uKnee']);
  const uBlur = getU(blurProg, ['uTex', 'uDir']);
  const uFinal = getU(finalProg, ['uScene', 'uHist', 'uBloomHalf', 'uBloomQuarter', 'uPhosphorAmt', 'uPhosphorP7', 'uBloomAmt', 'uMasterFade']);

  let dpr = 1, w = 1, h = 1;
  let qualityTier = 'helder'; // 'zuinig' | 'helder' | 'maximaal'
  let activeDof = 0.28;
  let activeFocusZ = 0.45;
  let contextLost = false;

  canvas.addEventListener('webglcontextlost', ev => {
    ev.preventDefault();
    contextLost = true;
  });
  canvas.addEventListener('webglcontextrestored', () => {
    contextLost = false;
    histClearPending = true;
  });

  function setQuality(tier) {
    qualityTier = tier || 'helder';
  }

  function resize() {
    if (contextLost) return;
    const cssW = Math.max(1, canvas.clientWidth || window.innerWidth);
    const cssH = Math.max(1, canvas.clientHeight || window.innerHeight);
    const isMobile = cssW <= 780;
    const tierCap = qualityTier === 'maximaal' ? (isMobile ? 1.75 : 2.0)
                  : qualityTier === 'zuinig' ? 1.0
                  : (isMobile ? 1.35 : 1.65);
    const pixelBudget = qualityTier === 'maximaal' ? 4_600_000 : qualityTier === 'zuinig' ? 1_400_000 : 2_900_000;
    const budgetDpr = Math.sqrt(pixelBudget / Math.max(cssW * cssH, 1));
    dpr = Math.max(0.75, Math.min(window.devicePixelRatio || 1, tierCap, budgetDpr));
    w = Math.max(1, Math.floor(cssW * dpr));
    h = Math.max(1, Math.floor(cssH * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    ensureFBOs(w, h);
  }

  function beginAccum(opts = {}) {
    if (contextLost) return;
    resize();
    activeDof = opts.dof ?? 0.28;
    activeFocusZ = opts.focusZ ?? 0.45;
    // Ontbind alle samplers vóór accumulatie (voorkomt ooit GL_INVALID_OPERATION feedback loops)
    for (let u = 0; u < 5; u++) {
      gl.activeTexture(gl.TEXTURE0 + u);
      gl.bindTexture(gl.TEXTURE_2D, null);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, accumTgt.fbo);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
  }

  function drawLayer(buf, channel, { scaleMul = 0.48, revealR = 2.5, sharpMix = 0.0, centerXShift = 0, centerYShift = 0, dofMul = 1.0 } = {}) {
    if (contextLost || !buf || (buf.segCount === 0 && buf.cirCount === 0)) return;
    const cx = w * (0.5 + centerXShift);
    const cy = h * (0.5 + centerYShift);
    const scale = Math.min(w, h) * scaleMul;
    const s1 = (0.56 - 0.11 * sharpMix) * dpr;
    const s2 = (1.85 - 0.55 * sharpMix) * dpr;
    const dofPx = activeDof * dofMul * 2.1 * dpr;
    const pad = Math.min(26 * dpr, (7.4 - 2.0 * sharpMix) * dpr + dofPx * 2.2);
    const chA = channel.length >= 4 ? channel[3] : 0.0;

    if (buf.segCount > 0) {
      gl.useProgram(segProg);
      gl.bindVertexArray(segVAO);
      gl.bindBuffer(gl.ARRAY_BUFFER, segInstVBO);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, buf.segBuf.subarray(0, buf.segCount * 5));
      gl.bindBuffer(gl.ARRAY_BUFFER, segDepthVBO);
      if (buf.hasDepth && buf.segDepth) {
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, buf.segDepth.subarray(0, buf.segCount * 2));
      } else {
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, flatSegDepth.subarray(0, buf.segCount * 2));
      }
      gl.uniform2f(uSeg.uRes, w, h);
      gl.uniform2f(uSeg.uCenter, cx, cy);
      gl.uniform1f(uSeg.uScale, scale);
      gl.uniform1f(uSeg.uPad, pad);
      gl.uniform1f(uSeg.uS1, s1);
      gl.uniform1f(uSeg.uS2, s2);
      gl.uniform1f(uSeg.uDofPx, dofPx);
      gl.uniform1f(uSeg.uFocusZ, activeFocusZ);
      gl.uniform1f(uSeg.uPad2, pad * pad);
      gl.uniform1f(uSeg.uHdrScale, hdrScale);
      gl.uniform4f(uSeg.uChannel, channel[0], channel[1], channel[2], chA);
      gl.uniform1f(uSeg.uRevealR, revealR);
      gl.uniform1f(uSeg.uSharpMix, sharpMix);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, buf.segCount);
    }

    if (buf.cirCount > 0) {
      gl.useProgram(cirProg);
      gl.bindVertexArray(cirVAO);
      gl.bindBuffer(gl.ARRAY_BUFFER, cirInstVBO);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, buf.cirBuf.subarray(0, buf.cirCount * 4));
      gl.bindBuffer(gl.ARRAY_BUFFER, cirDepthVBO);
      if (buf.hasDepth && buf.cirDepth) {
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, buf.cirDepth.subarray(0, buf.cirCount));
      } else {
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, flatCirDepth.subarray(0, buf.cirCount));
      }
      gl.uniform2f(uCir.uRes, w, h);
      gl.uniform2f(uCir.uCenter, cx, cy);
      gl.uniform1f(uCir.uScale, scale);
      gl.uniform1f(uCir.uPad, pad);
      gl.uniform1f(uCir.uS1, s1);
      gl.uniform1f(uCir.uS2, s2);
      gl.uniform1f(uCir.uDofPx, dofPx);
      gl.uniform1f(uCir.uFocusZ, activeFocusZ);
      gl.uniform1f(uCir.uPad2, pad * pad);
      gl.uniform1f(uCir.uHdrScale, hdrScale);
      gl.uniform4f(uCir.uChannel, channel[0], channel[1], channel[2], chA);
      gl.uniform1f(uCir.uRevealR, revealR);
      gl.uniform1f(uCir.uSharpMix, sharpMix);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, buf.cirCount);
    }
  }

  function composite(opts = {}) {
    if (contextLost || !accumTgt || !sceneTgt) return;
    gl.disable(gl.BLEND);
    gl.bindVertexArray(emptyVAO);

    // -----------------------------------------------------------------
    // PASS 1: HDR Scène-samenstelling (SIREN + 4 kanalen + Lichtsmidse + Horizon) -> sceneTgt
    // -----------------------------------------------------------------
    gl.bindFramebuffer(gl.FRAMEBUFFER, sceneTgt.fbo);
    gl.viewport(0, 0, w, h);
    gl.useProgram(sceneProg);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, accumTgt.tex);
    gl.uniform1i(uScene.uAccum, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, paintTex);
    gl.uniform1i(uScene.uPaint, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, mapTex);
    gl.uniform1i(uScene.uMap, 2);

    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, thangkaTex);
    gl.uniform1i(uScene.uThangka, 3);

    const ratio = w / Math.max(h, 1);
    const activeThangka = thangkaReady && (!opts.expectedThangkaKey || thangkaKey === opts.expectedThangkaKey);
    gl.uniform2f(uScene.uRes, w, h);
    gl.uniform2f(uScene.uPaintCover, Math.min(1, ratio / paintAspect), Math.min(1, paintAspect / ratio));
    gl.uniform2f(uScene.uThangkaCover, Math.min(1, ratio / thangkaAspect), Math.min(1, thangkaAspect / ratio));
    gl.uniform1f(uScene.uExposure, opts.exposure ?? 1.0);
    gl.uniform1f(uScene.uInvHdr, 1.0 / hdrScale);
    gl.uniform1f(uScene.uTime, opts.time ?? 0);
    gl.uniform1f(uScene.uSymOrder, opts.symOrder ?? 7);
    gl.uniform1f(uScene.uNeuralAmt, opts.neuralAmt ?? 0.85);
    gl.uniform1f(uScene.uNeuralSeed, opts.neuralSeed ?? 0.37);
    gl.uniform1f(uScene.uPaintReveal, paintReady ? (opts.paintReveal ?? 0) : 0);
    gl.uniform1f(uScene.uPaintStrength, paintReady ? (opts.paintStrength ?? 0) : 0);
    gl.uniform1f(uScene.uThangkaReveal, activeThangka ? (opts.thangkaReveal ?? 0) : 0);
    gl.uniform1f(uScene.uThangkaStrength, activeThangka ? (opts.thangkaStrength ?? 0) : 0);
    gl.uniform1f(uScene.uThangkaEdgeFire, activeThangka ? (opts.thangkaEdgeFire ?? 0) : 0);
    gl.uniform1f(uScene.uThangkaPeriphery, opts.thangkaPeriphery ?? 0);
    gl.uniform1f(uScene.uHorizonMode, opts.horizonMode ?? 0);
    gl.uniform1f(uScene.uHorizonGain, opts.horizonGain ?? 0);
    const plx = opts.parallax || [0, 0];
    gl.uniform2f(uScene.uParallax, plx[0], plx[1]);
    gl.uniform1f(uScene.uRestDisk, opts.restDisk ?? 0);
    gl.uniform1f(uScene.uRestRadius, (opts.restRadiusCss ?? 200) * dpr);
    gl.uniform1f(uScene.uBinduGlow, opts.binduGlow ?? 0);

    const bc = opts.baseCol || [0.00182, 0.00212, 0.00304];
    const ca = opts.colA || [0.60, 0.28, 0.08];
    const cb = opts.colB || [0.16, 0.44, 0.62];
    const cs = opts.colS || [0.55, 0.46, 0.28];
    const cp = opts.colP || cb;
    const cx = opts.colCross || [0.95, 0.86, 0.62];
    gl.uniform3f(uScene.uBaseCol, bc[0], bc[1], bc[2]);
    gl.uniform3f(uScene.uColA, ca[0], ca[1], ca[2]);
    gl.uniform3f(uScene.uColB, cb[0], cb[1], cb[2]);
    gl.uniform3f(uScene.uColS, cs[0], cs[1], cs[2]);
    gl.uniform3f(uScene.uColP, cp[0], cp[1], cp[2]);
    gl.uniform3f(uScene.uColCross, cx[0], cx[1], cx[2]);

    gl.uniform1f(uScene.uVortexAmt, opts.vortexAmt ?? 0);
    gl.uniform1f(uScene.uInversionAmt, opts.inversionAmt ?? 0);
    gl.uniform1f(uScene.uKaleidoFold, opts.kaleidoFold ?? 0);
    gl.uniform1f(uScene.uGravityLens, opts.gravityLens ?? 0);
    gl.uniform1f(uScene.uDispersion, opts.dispersion ?? 0);
    gl.uniform1f(uScene.uIridescence, opts.iridescence ?? 0);
    gl.uniform1f(uScene.uCymaticAmt, opts.cymaticAmt ?? 0);
    gl.uniform1f(uScene.uCymaticMode, opts.cymaticMode ?? 5);
    gl.uniform1f(uScene.uCausticsAmt, opts.causticsAmt ?? 0);
    gl.uniform1f(uScene.uFieldWarp, opts.fieldWarp ?? 0);

    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // -----------------------------------------------------------------
    // PASS 2: P7 Fosfor-Nalicht Historie (ping-pong op ½ resolutie, alleen als actief)
    // -----------------------------------------------------------------
    const phosphorAmt = useFloat ? (opts.phosphorAmt ?? 0) : 0;
    const phosphorP7 = opts.phosphorP7 ? 1.0 : 0.0;
    if (phosphorAmt > 0.002) {
      if (histClearPending) clearHistoryNow();
      const dt = Math.max(0, Math.min(opts.dt ?? 0.016, 0.25));
      if (dt > 1e-5) {
        const prev = histTgt[histIdx];
        const next = histTgt[1 - histIdx];
        const halfLife = 0.28 + phosphorAmt * 1.95;
        const decay = Math.pow(0.5, dt / halfLife);
        gl.bindFramebuffer(gl.FRAMEBUFFER, next.fbo);
        gl.viewport(0, 0, next.w, next.h);
        gl.useProgram(histProg);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, prev.tex);
        gl.uniform1i(uHist.uPrevHist, 0);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, sceneTgt.tex);
        gl.uniform1i(uHist.uScene, 1);
        gl.uniform1f(uHist.uDecay, decay);
        gl.uniform1f(uHist.uPhosphorP7, phosphorP7);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        histIdx = 1 - histIdx;
      }
    } else if (!histClearPending) {
      histClearPending = true;
    }

    // -----------------------------------------------------------------
    // PASS 3: Multi-Scale HDR Bloom (Half + Quarter Separabele Gauss)
    // -----------------------------------------------------------------
    const bloomAmt = (useFloat && qualityTier !== 'zuinig') ? (opts.bloomAmt ?? 0.52) : 0;
    if (bloomAmt > 0.002) {
      // 3a. Soft-knee bright pass -> bloomH1
      gl.bindFramebuffer(gl.FRAMEBUFFER, bloomH1.fbo);
      gl.viewport(0, 0, bloomH1.w, bloomH1.h);
      gl.useProgram(brightProg);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, sceneTgt.tex);
      gl.uniform1i(uBright.uScene, 0);
      gl.uniform1f(uBright.uThreshold, 0.62);
      gl.uniform1f(uBright.uKnee, 0.38);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      // 3b. Half-res Blur H -> bloomH2, Blur V -> bloomH1
      gl.useProgram(blurProg);
      gl.uniform1i(uBlur.uTex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, bloomH2.fbo);
      gl.viewport(0, 0, bloomH2.w, bloomH2.h);
      gl.bindTexture(gl.TEXTURE_2D, bloomH1.tex);
      gl.uniform2f(uBlur.uDir, 1.35 / bloomH1.w, 0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, bloomH1.fbo);
      gl.viewport(0, 0, bloomH1.w, bloomH1.h);
      gl.bindTexture(gl.TEXTURE_2D, bloomH2.tex);
      gl.uniform2f(uBlur.uDir, 0, 1.35 / bloomH1.h);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      // 3c. Quarter-res Blur H -> bloomQ2, Blur V -> bloomQ1
      gl.bindFramebuffer(gl.FRAMEBUFFER, bloomQ2.fbo);
      gl.viewport(0, 0, bloomQ2.w, bloomQ2.h);
      gl.bindTexture(gl.TEXTURE_2D, bloomH1.tex);
      gl.uniform2f(uBlur.uDir, 1.85 / bloomQ2.w, 0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, bloomQ1.fbo);
      gl.viewport(0, 0, bloomQ1.w, bloomQ1.h);
      gl.bindTexture(gl.TEXTURE_2D, bloomQ2.tex);
      gl.uniform2f(uBlur.uDir, 0, 1.85 / bloomQ1.h);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    // -----------------------------------------------------------------
    // PASS 4: Finale Compositor -> Scherm (AgX + sRGB + IGN Dither)
    // -----------------------------------------------------------------
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, w, h);
    gl.useProgram(finalProg);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, sceneTgt.tex);
    gl.uniform1i(uFinal.uScene, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, histTgt[histIdx].tex);
    gl.uniform1i(uFinal.uHist, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, bloomH1.tex);
    gl.uniform1i(uFinal.uBloomHalf, 2);

    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, bloomQ1.tex);
    gl.uniform1i(uFinal.uBloomQuarter, 3);

    gl.uniform1f(uFinal.uPhosphorAmt, phosphorAmt);
    gl.uniform1f(uFinal.uPhosphorP7, phosphorP7);
    gl.uniform1f(uFinal.uBloomAmt, bloomAmt);
    gl.uniform1f(uFinal.uMasterFade, opts.masterFade ?? 1.0);

    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // Ontbind na finale pas
    for (let u = 0; u < 4; u++) {
      gl.activeTexture(gl.TEXTURE0 + u);
      gl.bindTexture(gl.TEXTURE_2D, null);
    }
  }

  function destroy() {
    destroyTarget(accumTgt);
    destroyTarget(sceneTgt);
    destroyTarget(histTgt[0]);
    destroyTarget(histTgt[1]);
    destroyTarget(bloomH1);
    destroyTarget(bloomH2);
    destroyTarget(bloomQ1);
    destroyTarget(bloomQ2);
    gl.deleteTexture(paintTex);
    gl.deleteTexture(mapTex);
    gl.deleteTexture(thangkaTex);
    gl.deleteBuffer(segQuadVBO);
    gl.deleteBuffer(cirQuadVBO);
    gl.deleteBuffer(segInstVBO);
    gl.deleteBuffer(segDepthVBO);
    gl.deleteBuffer(cirInstVBO);
    gl.deleteBuffer(cirDepthVBO);
    gl.deleteVertexArray(segVAO);
    gl.deleteVertexArray(cirVAO);
    gl.deleteVertexArray(emptyVAO);
    gl.deleteProgram(segProg);
    gl.deleteProgram(cirProg);
    gl.deleteProgram(sceneProg);
    gl.deleteProgram(histProg);
    gl.deleteProgram(brightProg);
    gl.deleteProgram(blurProg);
    gl.deleteProgram(finalProg);
    const ext = gl.getExtension('WEBGL_lose_context');
    if (ext) ext.loseContext();
  }

  return {
    gl,
    get useFloat() { return useFloat; },
    get thangkaKey() { return thangkaKey; },
    get thangkaReady() { return thangkaReady; },
    get paintReady() { return paintReady; },
    setQuality,
    resetHistory,
    resize,
    beginAccum,
    drawLayer,
    composite,
    uploadPainting,
    uploadThangka,
    destroy,
  };
}
