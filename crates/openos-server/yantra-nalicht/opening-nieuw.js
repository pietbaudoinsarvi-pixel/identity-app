// Yantra Nalicht · 3D Tempels, ∞D Ruimtes, Vedantische Goden, Sefirot & Lichtsmidse Engine
// Universele 4-laags architectuur:
// - Laag 0 (Kern):       Etz Chaim Sefirot (10 Sefirot + Da'at, 22 Paden, Bliksem) of Bindu — werkt in ELKE categorie!
// - Laag 1 (Hoofdvorm):  45 werelden (Bron, 6 3D Tempels, 3 ∞D Ruimtes, 14 Goden, 8 Lichtsmidse) + Vrije Grootheden-Menger & 24×24 Yantras
// - Laag 2 (Periferie):  Legendarische ringen (I Tjing Q6, Sri Yantra, Girih, Indra's Net, Alle 4) & 3D Tempelplattegronden — eigen kanaal!
// - Laag 3 (Horizon):    Tibetaanse Thangka's, Licht-wordt-Verf, Nakshatra (27 maanhuizen) & Tempelhorizon — werkt in ELKE categorie!

import { YANTRAS, maakBuffer, bouwYantra, bouwSynapsen, bouwDuoprisma, morphYantras } from './yantras-kern.js';
import { CATEGORIEEN, VERSIES, PALETTEN, KOSMOS_PAREN, kiesKosmosPaar, vindVersie } from './versies.js';
import { SEFIROT, BLIKSEM_VOLGORDE, vindSefira, bouwSefiraBoom } from './sefirot-data.js';
import { bouwITjingQ6, bouwSriYantra, bouwGirihKoepel, bouwIndrasNet } from './legendarisch.js';
import { maakNeuralRenderer } from './neural-renderer.js';
import { startAmbientBridge } from './ambient-bridge.js';
import {
  MATH_DEFAULTS, CAM_DEFAULTS, CAM_PRESETS,
  clearBuffer, ensureDepthBuffers, makeProjector3D, lift2DBufferTo3D,
} from './camera3d.js';
import {
  pasFractaleEchosToe, morphBuffers3D, moduleerBufferMetHarmonie,
  pasChladniVormToe, BEWEGINGSWETTEN, pasBewegingswetToe,
} from './geo-creatief.js';
import { TEMPEL_LIJST, bouwTempel, bouwTempelPeriferie } from './geo-tempels.js';
import { DIMENSIE_LIJST, bouwDimensie } from './geo-dimensies.js';
import { GODEN_LIJST, bouwGod } from './geo-goden.js';
import { BLOEMEN_LIJST, bouwBloem } from './geo-bloemen.js';

const params = new URLSearchParams(location.search);
const ambientBridge = startAmbientBridge(params);
const isStudio = params.get('studio') === '1' || window.parent === window;
const reduced = params.get('beweging') === 'uit' || matchMedia('(prefers-reduced-motion: reduce)').matches;
const skipStorage = params.get('opslag') === 'uit';

const PREF_KEY = 'identity:opening-versie';
const HOLO_KEY = 'identity:opening-hologram';
const ROT_KEY = 'identity:opening-rotatie';
const KOSMOS_ROT_KEY = 'identity:opening-kosmos-rot';

// Same-origin host-bridge voor Identity web/opening.js en Tauri
if (!window.__TAURI_INTERNALS__) {
  if (params.get('start') === '1' || isStudio || window.parent === window) {
    window.__identityOpeningStart = true;
  }
  window.__TAURI_INTERNALS__ = {
    invoke: async function (naam, payload) {
      if (!window.parent || window.parent === window) return;
      const type = {
        opening_beeld: 'identity-opening-beeld',
        opening_klaar: 'identity-opening-klaar',
        opening_fout: 'identity-opening-fout',
        opening_studio: 'identity-opening-studio',
      }[naam];
      if (!type) return;
      const doel = location.origin && location.origin !== 'null' ? location.origin : '*';
      window.parent.postMessage({ type, payload }, doel);
    },
  };
}

const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
const smooth = v => { v = clamp(v); return v * v * (3 - 2 * v); };
const easeOutCubic = v => 1 - Math.pow(1 - clamp(v), 3);
const easeInOutCubic = v => v < 0.5 ? 4 * v * v * v : 1 - Math.pow(-2 * v + 2, 3) / 2;

// =========================================================================
// STATE: Lagen (v2 recept+override), Camera 3D, Wiskunde, Menger & Smidse FX
// =========================================================================
const HOLO_DEFAULTS = {
  schemaVersion: 2,
  kern: 'preset',          // 'preset' | 'uit' | 'bindu' | sefira-id
  bliksem: false,
  periferie: 'preset',     // 'preset' | 'uit' | 'itjing' | 'sriyantra' | 'girih' | 'indrasnet' | 'alle4' | 'vastu-ring' | 'hoysala-ster'
  horizon: 'preset',       // 'preset' | 'uit' | 'naraka' | 'vajra' | 'schilderij' | 'nakshatra' | 'tempelhorizon'
  wSefirot: null,          // null = volg recept van wereld
  wYantra: null,
  wPerif: null,
  wHorizon: null,
  parallax: 0.65,
  tempo: 1.0,
  toonLogo: false,         // In Studio standaard schoon op de geometrie; voor klassieke opening aan via versie/URL
};

const FX_DEFAULTS = {
  nalicht: 0,
  fosforP7: false,
  zwaarte: 0,
  dispersie: 0,
  iridescentie: 0,
  caustics: 0,
  klank: 0,
  toon: 5,
  inversie: 0,
  caleidoscoop: 0,
  torsie: 0,
  vortex: 0,
  echos: 0,
  echoSchaal: 0.618,
  gloed: 0.58,
  kwaliteit: 'helder',
};

const MIXER_DEFAULTS = {
  secondForm: 'geen',      // 'geen' | world-id | 'yantra-1'..'yantra-24'
  mixMode: 'superpositie', // 'superpositie' | 'morph' | 'duoprisma' | 'harmonie'
  mixWeight: 0.50,
  paletteSource: 'wereld', // 'wereld' | palet-key
  motionLaw: 'wereld',     // 'wereld' | bewegingswet-id
  fieldSource: 'wereld',   // 'wereld' | world-id
};

function leesHoloInstellingen() {
  const cfg = { ...HOLO_DEFAULTS, toonLogo: !isStudio };
  if (!skipStorage) {
    try {
      const raw = localStorage.getItem(HOLO_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed && parsed.schemaVersion >= 2) {
          Object.assign(cfg, parsed);
        } else if (parsed) {
          // Veilige v1-migratie: neem alleen algemene instellingen over zonder andere presets te vervuilen
          if (typeof parsed.parallax === 'number') cfg.parallax = parsed.parallax;
          if (typeof parsed.tempo === 'number') cfg.tempo = parsed.tempo;
          if (typeof parsed.toonLogo === 'boolean') cfg.toonLogo = parsed.toonLogo;
          if (typeof parsed.bliksem === 'boolean') cfg.bliksem = parsed.bliksem;
        }
      }
    } catch {}
  }
  if (params.get('sefira')) cfg.kern = params.get('sefira');
  if (params.get('periferie')) cfg.periferie = params.get('periferie');
  if (params.get('horizon')) cfg.horizon = params.get('horizon');
  if (params.get('bliksem') === '1') cfg.bliksem = true;
  if (params.get('logo') === '0') cfg.toonLogo = false;
  if (params.get('logo') === '1') cfg.toonLogo = true;
  return cfg;
}

function bewaarHoloInstellingen(cfg) {
  if (skipStorage) return;
  try {
    localStorage.setItem(HOLO_KEY, JSON.stringify({
      ...cfg,
      schemaVersion: 2,
      // Behoud platte v1-velden voor achterwaartse compatibiliteit
      sefira: cfg.kern === 'preset' ? 'tiferet' : cfg.kern,
    }));
  } catch {}
}

function leesVoorkeur() {
  if (skipStorage) return 'hologram';
  try { return localStorage.getItem(PREF_KEY) || 'hologram'; } catch { return 'hologram'; }
}
function bewaarVoorkeur(val) {
  if (skipStorage) return;
  try { localStorage.setItem(PREF_KEY, val); } catch {}
}
function volgendeRotatie(lengte, key = ROT_KEY) {
  try {
    const n = Number(localStorage.getItem(key) || '0');
    localStorage.setItem(key, String((n + 1) % 10000));
    return n % lengte;
  } catch {
    return Math.floor(Math.random() * lengte);
  }
}

let gekozenPref = params.get('versie') || leesVoorkeur();
if (gekozenPref === 'origineel' && !isStudio) {
  location.replace('origineel.html' + location.search);
}

function resolveStartVersie(pref) {
  if (pref === 'rouleer') {
    const lijst = VERSIES.map(v => v.id);
    return vindVersie(lijst[volgendeRotatie(lijst.length, ROT_KEY)]);
  }
  return vindVersie(pref);
}

let holo = leesHoloInstellingen();
let cam = { ...CAM_DEFAULTS };
let math = { ...MATH_DEFAULTS };
let fx = { ...FX_DEFAULTS };
let mixer = { ...MIXER_DEFAULTS };
let actieveVersie = resolveStartVersie(gekozenPref);
let actieveCat = actieveVersie.cat || 'bron';
let renderedCat = '';
let actieveTab = 'wereld';
let lockLayers = false;
let kosmosIdx = volgendeRotatie(KOSMOS_PAREN.length, KOSMOS_ROT_KEY);
let customA = null;
let customB = null;
let customNeural = null;

// Mengtafel mute/solo + 600ms aanlichten per laag
const layerMute = { kern: false, hoofd: false, perif: false, horizon: false };
let layerSolo = null; // null | 'kern' | 'hoofd' | 'perif' | 'horizon'
let highlightLayer = null;
let highlightUntil = 0;

function triggerLayerHighlight(layerName) {
  highlightLayer = layerName;
  highlightUntil = performance.now() + 620;
}

function layerEffGain(layerName) {
  if (layerMute[layerName]) return 0;
  if (layerSolo && layerSolo !== layerName) return 0;
  if (highlightLayer && performance.now() < highlightUntil && highlightLayer !== layerName) {
    return 0.34;
  }
  return 1.0;
}

// =========================================================================
// CAMERA TRANSITIE + 3D INTERACTIE (Slepen op #opstart, pinch/scroll zoom)
// =========================================================================
let camTween = null;
function startCamTween(target, durMs = 820) {
  if (reduced || durMs <= 0) {
    Object.assign(cam, target);
    camTween = null;
    updateSpaceUI();
    requestRender();
    return;
  }
  const from = {
    yaw: cam.yaw, pitch: cam.pitch, roll: cam.roll,
    zoom: cam.zoom, persp: cam.persp,
    orbitSpeed: cam.orbitSpeed,
  };
  const to = {
    yaw: target.yaw ?? cam.yaw,
    pitch: target.pitch ?? cam.pitch,
    roll: target.roll ?? cam.roll,
    zoom: target.zoom ?? cam.zoom,
    persp: target.persp ?? cam.persp,
    orbitSpeed: target.orbitSpeed ?? cam.orbitSpeed,
  };
  camTween = { from, to, start: performance.now(), dur: durMs };
  requestRender();
}

function stepCamTween(now) {
  if (!camTween) return;
  const u = clamp((now - camTween.start) / camTween.dur);
  const s = easeInOutCubic(u);
  cam.yaw = camTween.from.yaw + (camTween.to.yaw - camTween.from.yaw) * s;
  cam.pitch = camTween.from.pitch + (camTween.to.pitch - camTween.from.pitch) * s;
  cam.roll = camTween.from.roll + (camTween.to.roll - camTween.from.roll) * s;
  cam.zoom = camTween.from.zoom + (camTween.to.zoom - camTween.from.zoom) * s;
  cam.persp = camTween.from.persp + (camTween.to.persp - camTween.from.persp) * s;
  cam.orbitSpeed = camTween.from.orbitSpeed + (camTween.to.orbitSpeed - camTween.from.orbitSpeed) * s;
  if (u >= 1) camTween = null;
}

// Muis-parallax + 3D orbit drag state
let pointerTargetX = 0, pointerTargetY = 0;
let parallaxX = 0, parallaxY = 0;
let dragActive = false;
let dragMoved = false;
let dragStartX = 0, dragStartY = 0;
let dragStartYaw = 0, dragStartPitch = 0;
let dragVelYaw = 0, dragVelPitch = 0;
let lastDragX = 0, lastDragY = 0;
let activePointers = new Map();
let pinchStartDist = 0, pinchStartZoom = 1;

// DOM-elementen
const stage = document.getElementById('opstart');
const canvas = document.getElementById('glcanvas');
const brandEl = document.querySelector('.brand');
const eyeSvg = document.querySelector('.logo-eye');
const outerArc = eyeSvg.querySelector('.eye-outer');
const innerArc = eyeSvg.querySelector('.eye-inner');
const irisRing = eyeSvg.querySelector('.iris-ring');
const irisTicks = eyeSvg.querySelector('.iris-ticks');
const eyeI = eyeSvg.querySelector('.eye-i');
const eyeBindu = eyeSvg.querySelector('.eye-bindu');
const poles = eyeSvg.querySelectorAll('.eye-pole');
const wordEl = document.querySelector('.word');
const eSat = document.querySelector('.e-sat');
const eChit = document.querySelector('.e-chit');
const eAnanda = document.querySelector('.e-ananda');
const tagEl = document.getElementById('meta-tag');
const studioToggle = document.getElementById('studio-toggle');
const studioPanel = document.getElementById('studio-panel');
const studioClose = document.getElementById('studio-close');
const studioBackdrop = document.getElementById('studio-backdrop');
const isCompactViewport = () => window.innerWidth <= 780;

const prepStroke = el => {
  if (!el || typeof el.getTotalLength !== 'function') return 0;
  const len = el.getTotalLength();
  el.style.strokeDasharray = `${len}`;
  el.style.strokeDashoffset = `${len}`;
  return len;
};
const lenOuter = prepStroke(outerArc);
const lenInner = prepStroke(innerArc);
const lenIris = prepStroke(irisRing);

// WebGL2 Renderer + herbruikbare buffers (zero GC per frame)
let renderer = null;
try {
  renderer = maakNeuralRenderer(canvas);
} catch (err) {
  console.error('WebGL2 renderer init mislukt:', err);
}
const bufA = maakBuffer();
const bufB = maakBuffer();
const bufC = maakBuffer();
const bufSyn = maakBuffer();
const bufDuo = maakBuffer();
const bufMorph = maakBuffer();
const bufTree = maakBuffer();
const bufPerif = maakBuffer();
const bufTmp2D = maakBuffer();
const bufMixB = maakBuffer();
const bufMixOut = maakBuffer();

// =========================================================================
// ASSET LOADERS (Race-free met generatienummer & retry bij fout!)
// =========================================================================
let paintingLoaded = false;
let paintingPromise = null;
function laadSchilderij() {
  if (!renderer || paintingLoaded) return Promise.resolve(paintingLoaded);
  if (paintingPromise) return paintingPromise;
  paintingPromise = (async () => {
    try {
      const img = new Image();
      img.src = 'schilderij-1280.webp';
      const [mapRes] = await Promise.all([fetch('groeikaart.r16'), img.decode()]);
      if (!mapRes.ok) throw new Error('HTTP ' + mapRes.status);
      const raw = await mapRes.arrayBuffer();
      if (raw.byteLength !== 1672 * 941 * 2) throw new Error('Onjuiste groeikaartlengte');
      renderer.uploadPainting(img, new Uint16Array(raw), 1672, 941);
      paintingLoaded = true;
      requestRender();
      return true;
    } catch {
      paintingPromise = null; // Maak retry mogelijk!
      return false;
    }
  })();
  return paintingPromise;
}

const thangkaCache = new Map();
const thangkaPending = new Map();
let gewensteThangka = null;
let thangkaGen = 0;

function laadThangka(bestand) {
  if (!renderer) return Promise.resolve(false);
  thangkaGen++;
  const myGen = thangkaGen;
  gewensteThangka = bestand || null;
  if (!bestand) return Promise.resolve(false);
  if (thangkaCache.has(bestand)) {
    renderer.uploadThangka(bestand, thangkaCache.get(bestand));
    requestRender();
    return Promise.resolve(true);
  }
  if (!thangkaPending.has(bestand)) {
    const p = (async () => {
      try {
        const img = new Image();
        img.src = bestand;
        await img.decode();
        thangkaCache.set(bestand, img);
        return img;
      } catch {
        return null;
      } finally {
        thangkaPending.delete(bestand);
      }
    })();
    thangkaPending.set(bestand, p);
  }
  return thangkaPending.get(bestand).then(img => {
    if (img && gewensteThangka === bestand && myGen === thangkaGen) {
      renderer.uploadThangka(bestand, img);
      requestRender();
      return true;
    }
    return false;
  });
}

// =========================================================================
// RECEPT + OVERRIDE RESOLVER (Kern, Periferie, Horizon werken OVERAL!)
// =========================================================================
function resolveEffectiveLayers(v) {
  const rec = v.recept || { kern: 'uit', periferie: 'uit', horizon: 'uit', wKern: 0.95, wHoofd: 1.0, wPerif: 0.85, wHorizon: 0.72 };
  const kern = holo.kern === 'preset' ? rec.kern : holo.kern;
  const periferie = holo.periferie === 'preset' ? rec.periferie : holo.periferie;
  const horizon = holo.horizon === 'preset' ? rec.horizon : holo.horizon;

  const wKern = (holo.wSefirot !== null ? holo.wSefirot : (rec.wKern ?? 0.95)) * layerEffGain('kern');
  const wHoofd = (holo.wYantra !== null ? holo.wYantra : (rec.wHoofd ?? 1.0)) * layerEffGain('hoofd');
  const wPerif = (holo.wPerif !== null ? holo.wPerif : (rec.wPerif ?? 0.85)) * layerEffGain('perif');
  const wHorizon = (holo.wHorizon !== null ? holo.wHorizon : (rec.wHorizon ?? 0.72)) * layerEffGain('horizon');

  return { kern, periferie, horizon, wKern, wHoofd, wPerif, wHorizon, rec };
}

function bepaalHorizonBestand(horizonVal) {
  if (horizonVal === 'naraka') return 'tibet_naraka_tijger.webp';
  if (horizonVal === 'vajra') return 'tibet_mandala_vuur.webp';
  return null;
}

function pasPaletToe(paletBron) {
  const pal = typeof paletBron === 'string'
    ? (PALETTEN[paletBron] || PALETTEN['goud-kobalt'])
    : paletBron;
  const accent = pal.logoAccent || pal.accent || '#f5d68f';
  const eCols = pal.eColors || ['#fffaf0', accent, '#78d4ff'];
  document.documentElement.style.setProperty('--accent', accent);
  document.documentElement.style.setProperty('--e-sat', eCols[0]);
  document.documentElement.style.setProperty('--e-chit', eCols[1]);
  document.documentElement.style.setProperty('--e-ananda', eCols[2]);
  return pal;
}

function resolvePalette(v, t) {
  // 1. Eigenschappen-menger palet-override heeft altijd voorrang!
  if (mixer.paletteSource && mixer.paletteSource !== 'wereld') {
    if (mixer.paletteSource.startsWith('sefira:')) {
      const s = vindSefira(mixer.paletteSource.slice(7));
      return {
        ...s.palet,
        colP: s.palet.colB,
        logoAccent: s.palet.accent,
        eColors: ['#fffaf0', s.palet.accent, '#78d4ff'],
      };
    }
    return PALETTEN[mixer.paletteSource] || PALETTEN['goud-kobalt'];
  }
  // 2. Kosmos24 paar-palet
  if (v.id === 'kosmos24' && !customA && !customB) {
    return PALETTEN[kiesKosmosPaar(kosmosIdx).palet] || PALETTEN['goud-kobalt'];
  }
  // 3. Hologram / Sefirot palet volgt de actieve Sefira
  const eff = resolveEffectiveLayers(v);
  if ((v.id === 'hologram' || v.id === 'sefirot') && eff.kern !== 'uit' && eff.kern !== 'bindu') {
    const s = actieveSefiraOpTijd(eff.kern, t);
    return {
      ...s.palet,
      colS: v.id === 'hologram' ? [1.0, 0.89, 0.58] : s.palet.colS,
      colP: s.palet.colB,
      logoAccent: s.palet.accent,
      eColors: ['#fffaf0', s.palet.accent, '#78d4ff'],
    };
  }
  return PALETTEN[v.palet] || PALETTEN['goud-kobalt'];
}

let actiefPalet = pasPaletToe(actieveVersie.palet);
let studioOpen = isStudio && !isCompactViewport();
let paused = false;
let elapsed = 0;
let lastNow = 0;
let lastDt = 0.016;
let doneSent = false;
let beeldSent = false;
let raf = 0;
let loopRunning = false;
let holdLoop = isStudio;
let singleFrameMode = false;

const metrics = (window.opstartMeting = {
  versie: actieveVersie.id,
  mode: renderer ? 'webgl2-neural-3d' : 'fallback',
  useFloat: renderer?.useFloat ?? false,
  phase: 'loading',
  done: false,
  phases: [],
});

function setPhase(name) {
  if (metrics.phase === name) return;
  metrics.phase = name;
  stage.dataset.phase = name;
  metrics.phases.push({ name, at: Math.round(elapsed * 1000) });
}

function actieveSefiraOpTijd(kernId, t) {
  if (holo.bliksem) {
    const idx = Math.floor((t * 0.46) % BLIKSEM_VOLGORDE.length);
    return vindSefira(BLIKSEM_VOLGORDE[idx]);
  }
  return vindSefira(kernId || 'tiferet');
}

const PERIF_LABELS = {
  itjing: 'I TJING Q6',
  sriyantra: 'SRI YANTRA',
  girih: 'GIRIH-KOEPEL',
  indrasnet: "INDRA'S NET",
  alle4: 'ALLE 4 LEGENDARISCH',
  'vastu-ring': 'VASTU 9×9',
  'hoysala-ster': 'HOYSALA STER',
  'angkor-ring': 'ANGKOR WAT',
  uit: 'GEEN PERIFERIE',
};

const HORIZON_LABELS = {
  naraka: 'NARAKA & TIJGER',
  vajra: 'VAJRA MANDALA',
  schilderij: 'LICHT WORDT VERF',
  nakshatra: 'NAKSHATRA 27',
  tempelhorizon: 'TEMPELHORIZON',
  uit: 'NACHTVELD',
};

function bouwMetaTag(versie, t = 0) {
  const eff = resolveEffectiveLayers(versie);
  const extras = [];
  if (holo.kern !== 'preset' && eff.kern !== 'uit') {
    extras.push(eff.kern === 'bindu' ? 'BINDU' : actieveSefiraOpTijd(eff.kern, t).naam.toUpperCase());
  }
  if (holo.periferie !== 'preset' && eff.periferie !== 'uit') {
    extras.push(PERIF_LABELS[eff.periferie] || eff.periferie.toUpperCase());
  }
  if (holo.horizon !== 'preset' && eff.horizon !== 'uit') {
    extras.push(HORIZON_LABELS[eff.horizon] || eff.horizon.toUpperCase());
  }
  if (mixer.secondForm !== 'geen') {
    extras.push('× ' + labelVoorVorm(mixer.secondForm).toUpperCase());
  }
  let baseTag = versie.tag;
  if (customA && customB) {
    const ya = YANTRAS[customA - 1], yb = YANTRAS[customB - 1];
    baseTag = `VRIJE FUSIE · ${ya.name.toUpperCase()} × ${yb.name.toUpperCase()}`;
  } else if (versie.id === 'hologram' || versie.id === 'sefirot') {
    const s = eff.kern !== 'uit' && eff.kern !== 'bindu' ? actieveSefiraOpTijd(eff.kern, t) : vindSefira('tiferet');
    baseTag = versie.id === 'hologram'
      ? `HOLOGRAM · ${s.nummer} ${s.naam.toUpperCase()} · ${PERIF_LABELS[eff.periferie] || 'PERIFERIE'} · ${HORIZON_LABELS[eff.horizon] || 'HORIZON'}`
      : `ETZ CHAIM · ${s.nummer} ${s.naam.toUpperCase()} (${s.hebreeuws}) · ${s.betekenis.toUpperCase()}`;
  } else if (versie.id === 'kosmos24') {
    const paar = kiesKosmosPaar(kosmosIdx);
    baseTag = `KOSMOS 24 · ${paar.naam.toUpperCase()} · #${paar.a} × #${paar.b}`;
  }
  return extras.length ? `${baseTag} · ${extras.join(' · ')}` : baseTag;
}

function labelVoorVorm(vormId) {
  if (vormId.startsWith('yantra-')) {
    const id = Number(vormId.slice(7));
    return YANTRAS[id - 1]?.name || vormId;
  }
  const v = VERSIES.find(x => x.id === vormId);
  return v ? v.naam : vormId;
}

function syncHorizonAssets(v) {
  const eff = resolveEffectiveLayers(v);
  const thangkaBestand = bepaalHorizonBestand(eff.horizon);
  if (thangkaBestand) laadThangka(thangkaBestand);
  else gewensteThangka = null;
  if (eff.horizon === 'schilderij') laadSchilderij();
}

function configureerVersie(versie, { reset = true, applyWorldDefaults = true } = {}) {
  actieveVersie = versie;
  actieveCat = versie.cat || 'bron';
  metrics.versie = versie.id;
  stage.dataset.versie = versie.id;

  const catObj = CATEGORIEEN.find(c => c.id === actieveCat) || CATEGORIEEN[0];
  document.documentElement.style.setProperty('--cat-accent', catObj.accent);

  if (applyWorldDefaults) {
    // Pas wereld-eigen camera toe (Mandala voor klassiek 2D, Iso/Tempel voor 3D!)
    if (versie.camStart) {
      startCamTween(versie.camStart, reset ? 680 : 420);
    } else if (!versie.kind) {
      startCamTween({ yaw: 0, pitch: 0, roll: 0, zoom: 1.0, persp: 0.25, orbitSpeed: 0 }, reset ? 560 : 350);
    }
    // Pas wereld-eigen Lichtsmidse FX toe (of terug op 0 voor niet-Lichtsmidse werelden)
    if (versie.fx) {
      fx = { ...FX_DEFAULTS, ...versie.fx, kwaliteit: fx.kwaliteit };
    } else {
      fx = { ...FX_DEFAULTS, kwaliteit: fx.kwaliteit };
    }
    // Pas optionele wereld-eigen mixer toe (bijv. Pūrṇam totaalsynthese!)
    if (versie.mixerStart) {
      mixer = { ...MIXER_DEFAULTS, ...versie.mixerStart };
    } else {
      mixer = { ...MIXER_DEFAULTS };
    }
    // Reset individuele laag-gewichten naar recept van de wereld; tenzij Vergrendel aan staat volgen ook de keuzes de nieuwe wereld
    if (!lockLayers) {
      holo.kern = 'preset';
      holo.periferie = 'preset';
      holo.horizon = 'preset';
      holo.bliksem = false;
    }
    holo.wSefirot = null;
    holo.wYantra = null;
    holo.wPerif = null;
    holo.wHorizon = null;
  }

  actiefPalet = pasPaletToe(resolvePalette(versie, reset ? 0 : elapsed));
  tagEl.textContent = bouwMetaTag(versie, reset ? 0 : elapsed);
  syncHorizonAssets(versie);
  renderer?.resetHistory();

  if (reset) {
    elapsed = 0;
    doneSent = false;
    metrics.done = false;
    metrics.phases = [];
  }
  updateStudioUI();
  ensureLoopRunning();
  requestRender();
}

// =========================================================================
// UNIVERSELE GEOMETRIE-DISPATCHER (bouwt ELKE vorm in een buffer!)
// =========================================================================
function bouwVormInBuffer(vormId, simT, outBuf, activeCam, activeMath, opts = {}) {
  const { weight = 1.0, scale = 0.96, extraTorsionRad = 0, hyperAngle = 0 } = opts;
  clearBuffer(outBuf);

  // 1. Direct 24 Yantra's
  if (vormId.startsWith('yantra-')) {
    const id = Number(vormId.slice(7));
    clearBuffer(bufTmp2D);
    bouwYantra(id, simT * 0.85, bufTmp2D, { rot: simT * 0.04, scale, weight });
    lift2DBufferTo3D(bufTmp2D, outBuf, activeCam, activeMath, { zPlane: 0, extraTorsionRad, hyperAngle });
    return;
  }

  // 2. Zoek in VERSIES
  const v = VERSIES.find(x => x.id === vormId);
  if (!v) return;

  if (v.kind === 'tempel') {
    bouwTempel(v.geoId, simT, outBuf, activeCam, activeMath, { scale, weight, extraTorsionRad, hyperAngle });
    return;
  }
  if (v.kind === 'dimensie') {
    bouwDimensie(v.geoId, simT, outBuf, activeCam, activeMath, { scale, weight, extraTorsionRad, hyperAngle });
    return;
  }
  if (v.kind === 'god') {
    bouwGod(v.geoId, simT, outBuf, activeCam, activeMath, { scale, weight, extraTorsionRad, hyperAngle });
    return;
  }
  if (v.kind === 'bloem') {
    bouwBloem(v.geoId, simT, outBuf, activeCam, activeMath, { scale, weight, extraTorsionRad, hyperAngle });
    return;
  }
  if (v.id === 'itjing' || v.id === 'sriyantra' || v.id === 'girih' || v.id === 'indrasnet') {
    clearBuffer(bufTmp2D);
    bouwLegendarischeLaag2D(v.id, simT * 0.92, bufTmp2D, { peripheryMode: false, weight });
    lift2DBufferTo3D(bufTmp2D, outBuf, activeCam, activeMath, { zPlane: 0, domeLift: 0.14, extraTorsionRad, hyperAngle });
    return;
  }

  // Fallback: Yantra A van de wereld
  clearBuffer(bufTmp2D);
  bouwYantra(v.yantraA || 1, simT * 0.85, bufTmp2D, { rot: simT * 0.04, scale, weight });
  lift2DBufferTo3D(bufTmp2D, outBuf, activeCam, activeMath, { zPlane: 0, extraTorsionRad, hyperAngle });
}

function bouwLegendarischeLaag2D(soort, simT, outBuf, { peripheryMode = false, weight = 1.0 } = {}) {
  outBuf.segCount = 0;
  outBuf.cirCount = 0;
  if (soort === 'uit') return;
  if (soort === 'itjing') {
    bouwITjingQ6(simT, outBuf, { scale: peripheryMode ? 1.02 : 0.98, weight, ringOnly: peripheryMode, includeCube: !peripheryMode });
  } else if (soort === 'sriyantra') {
    bouwSriYantra(simT, outBuf, { scale: peripheryMode ? 1.00 : 0.96, weight, peripheryMode, includeBhupura: true });
  } else if (soort === 'girih') {
    bouwGirihKoepel(simT, outBuf, { scale: peripheryMode ? 1.02 : 0.98, weight, peripheryMode });
  } else if (soort === 'indrasnet') {
    bouwIndrasNet(simT, outBuf, { scale: peripheryMode ? 1.02 : 0.98, weight, peripheryMode });
  } else if (soort === 'alle4') {
    bouwITjingQ6(simT * 0.9, outBuf, { scale: 1.04, weight: weight * 0.44, ringOnly: true, includeCube: false, append: false });
    bouwSriYantra(simT * 0.85, outBuf, { scale: 0.94, weight: weight * 0.36, peripheryMode: true, includeBhupura: true, append: true });
    bouwGirihKoepel(simT * 0.78, outBuf, { scale: 1.00, weight: weight * 0.34, peripheryMode: true, append: true });
    bouwIndrasNet(simT * 0.82, outBuf, { scale: 0.98, weight: weight * 0.36, peripheryMode: true, append: true });
  }
}

function renderLogo(t, duur) {
  if (!holo.toonLogo) {
    brandEl.style.opacity = '0';
    tagEl.style.opacity = String(smooth((t - 0.35) / 0.75) * 0.84);
    return;
  }
  const eyeStart = duur * 0.44;
  const eyeProg = smooth((t - eyeStart) / 1.35);
  const irisProg = smooth((t - (eyeStart + 0.45)) / 0.95);
  const iProg = smooth((t - (eyeStart + 0.85)) / 0.72);
  const wordProg = smooth((t - (eyeStart + 1.25)) / 0.85);
  const satProg = smooth((t - (eyeStart + 1.35)) / 0.45);
  const chitProg = smooth((t - (eyeStart + 1.52)) / 0.45);
  const anandaProg = smooth((t - (eyeStart + 1.70)) / 0.48);
  const tagProg = smooth((t - (eyeStart + 1.95)) / 0.65);

  brandEl.style.opacity = eyeProg > 0.001 ? '1' : '0';
  outerArc.style.strokeDashoffset = String(lenOuter * (1 - easeOutCubic(eyeProg)));
  outerArc.style.opacity = String(clamp(eyeProg * 1.4));
  innerArc.style.strokeDashoffset = String(lenInner * (1 - easeOutCubic(clamp((eyeProg - 0.12) / 0.88))));
  innerArc.style.opacity = String(0.45 * clamp((eyeProg - 0.12) * 1.6));
  poles.forEach(p => { p.style.opacity = String(clamp((eyeProg - 0.55) / 0.45)); });
  irisRing.style.strokeDashoffset = String(lenIris * (1 - easeOutCubic(irisProg)));
  irisRing.style.opacity = String(0.82 * irisProg);
  irisTicks.style.opacity = String(0.55 * clamp((irisProg - 0.25) / 0.75));
  irisTicks.style.transform = `rotate(${(1 - irisProg) * -18}deg)`;
  eyeI.style.opacity = String(iProg);
  eyeI.style.transform = `scale(${0.86 + 0.14 * easeOutCubic(iProg)})`;
  eyeBindu.style.opacity = String(0.85 * iProg + 0.15 * Math.sin(t * 3.2) * iProg);

  const lift = (1 - easeOutCubic(eyeProg)) * 10;
  const plxShiftX = -parallaxX * holo.parallax * 7;
  const plxShiftY = -parallaxY * holo.parallax * 5;
  eyeSvg.style.transform = `translate(${plxShiftX.toFixed(2)}px, ${(lift + plxShiftY).toFixed(2)}px)`;
  wordEl.style.opacity = String(wordProg);
  wordEl.style.transform = `translate(${(plxShiftX * 0.7).toFixed(2)}px, ${(((1 - easeOutCubic(wordProg)) * 12) + plxShiftY * 0.7).toFixed(2)}px)`;
  eSat.style.opacity = String(satProg);
  eChit.style.opacity = String(chitProg);
  eAnanda.style.opacity = String(anandaProg);
  tagEl.style.opacity = String(tagProg * 0.78);
}

// =========================================================================
// HOOFD-RENDERLUS (1 UNIVERSELE PIPELINE VOOR ALLE 5 CATEGORIEËN & 4 LAGEN!)
// =========================================================================
let laatsteSefiraId = '';

function tekenFrame(t, dt = 0.016) {
  const v = actieveVersie;
  const duur = v.duur;
  const u = clamp(t / duur);

  if (u < 0.22) setPhase('bindu');
  else if (u < 0.50) setPhase('fusie');
  else if (u < 0.74) setPhase('synthese');
  else if (u < 0.96) setPhase('hold');
  else setPhase('done');

  // Zachte ademhaling + parallax (bevroren tijdens 3D-slepen)
  if (!dragActive) {
    const breathX = Math.sin(t * 0.34) * 0.20;
    const breathY = Math.cos(t * 0.26) * 0.16;
    parallaxX += ((pointerTargetX + breathX) - parallaxX) * 0.08;
    parallaxY += ((pointerTargetY + breathY) - parallaxY) * 0.08;
    // Traagheid na 3D-sleep uitdempen
    if (Math.abs(dragVelYaw) > 1e-4 || Math.abs(dragVelPitch) > 1e-4) {
      cam.yaw += dragVelYaw;
      cam.pitch = clamp(cam.pitch + dragVelPitch, -1.52, 1.52);
      dragVelYaw *= 0.90;
      dragVelPitch *= 0.90;
    }
  }

  // Bewegingswet uit de eigenschappen-menger
  const eff = resolveEffectiveLayers(v);
  const baseSimT = t * 0.85 * holo.tempo * (math.primeClock || 1.0);
  const motion = pasBewegingswetToe(mixer.motionLaw, baseSimT, cam);
  const simT = motion.tMod;

  // Effectieve 3D-camera voor dit frame (Z-up draaitafel voor 3D tempels, bloemen & Z-up goden; Y-up voor frontale/bol-vormen!)
  const Z_UP_GODS = new Set(['shakti', 'kali', 'brahma', 'lakshmi', 'durga', 'vishnu', 'saraswati', 'ganesha', 'surya']);
  const turntable = (v.kind === 'tempel' || v.kind === 'bloem' || (v.kind === 'god' && Z_UP_GODS.has(v.geoId))) ? 'z' : 'y';
  const orbitYaw = (!reduced && cam.orbitSpeed > 0.001) ? t * cam.orbitSpeed * 0.42 : 0;
  const activeCam = {
    ...cam,
    turntable,
    yaw: cam.yaw + orbitYaw + motion.extraYaw,
    pitch: clamp(cam.pitch + motion.extraPitch, -1.55, 1.55),
    hyperPlane: cam.dimFlow ? (['xw', 'yw', 'zw'][Math.floor(t * 0.18) % 3]) : cam.hyperPlane,
  };
  const extraTorsionRad = (fx.torsie * Math.PI / 180) + motion.extraTorsion;
  const hyperAngle = (cam.hyperW > 0.001 ? t * cam.hyperW * 0.72 : 0) + motion.extraHyperW;

  // Live Sefira + Palet + Veld-Resonantie
  const activeSefira = (eff.kern !== 'uit' && eff.kern !== 'bindu') ? actieveSefiraOpTijd(eff.kern, t) : null;
  if (activeSefira && activeSefira.id !== laatsteSefiraId) {
    laatsteSefiraId = activeSefira.id;
    actiefPalet = pasPaletToe(resolvePalette(v, t));
    tagEl.textContent = bouwMetaTag(v, t);
  }

  const fieldVersie = (mixer.fieldSource && mixer.fieldSource !== 'wereld')
    ? (VERSIES.find(x => x.id === mixer.fieldSource) || v)
    : v;

  let symOrder = math.symOverride >= 3 ? math.symOverride : fieldVersie.symOrder;
  let neuralSeed = fieldVersie.neuralSeed;
  let neuralAmt = customNeural !== null ? customNeural : v.neuralAmt;
  let sharpMix = v.sharpMix;

  if ((v.id === 'hologram' || v.id === 'sefirot') && activeSefira && mixer.fieldSource === 'wereld') {
    if (math.symOverride < 3) symOrder = activeSefira.symOrder;
    neuralSeed = activeSefira.neuralSeed;
    sharpMix = activeSefira.sharpMix;
  }

  let idA = customA || v.yantraA || 1;
  let idB = customB || v.yantraB || 12;
  if (v.id === 'kosmos24' && !customA && !customB) {
    const paar = kiesKosmosPaar(kosmosIdx);
    idA = paar.a;
    idB = paar.b;
    if (math.symOverride < 3 && mixer.fieldSource === 'wereld') symOrder = paar.sym;
    neuralSeed = v.neuralSeed + kosmosIdx * 0.07;
  }

  // Ruime revealR zodat 3D-tempels, ingezoomde vormen en 16:9 breedbeeld NOOIT worden afgeknipt!
  const revealA = (isStudio && t > 1.8) ? 3.4 : (0.12 + 3.25 * easeOutCubic(clamp(t / 2.0)));
  const revealB = (isStudio && t > 2.2) ? 3.4 : (0.08 + 3.25 * easeOutCubic(clamp((t - 0.55) / 2.1)));
  const weightA = isStudio ? Math.max(0.65, smooth(t / 0.55)) : smooth(t / 0.70);
  const weightB = isStudio ? Math.max(0.55, smooth((t - 0.25) / 0.75)) : smooth((t - 0.55) / 1.0);

  clearBuffer(bufA);
  clearBuffer(bufB);
  clearBuffer(bufC);
  clearBuffer(bufSyn);
  clearBuffer(bufDuo);
  clearBuffer(bufTree);
  clearBuffer(bufPerif);
  clearBuffer(bufMixB);

  let exposure = 0.92;
  const binduGlow = smooth(t / 0.55) * (1 - smooth((t - 1.2) / 1.4));

  // =========================================================================
  // LAAG 0 · KERN (Werkt in ELKE categorie & versie!)
  // =========================================================================
  if (eff.wKern > 0.01 && eff.kern !== 'uit') {
    if (eff.kern === 'bindu') {
      const P = makeProjector3D(bufTree, activeCam, math, { weight: eff.wKern, extraTorsionRad, hyperAngle });
      P.dot3(0, 0, 0, 0.028 + 0.006 * Math.sin(simT * 2.4), 1.15);
      P.ringXY(0, 0, 0, 0.075, 0.52, 40);
      P.ringXY(0, 0, 0, 0.145, 0.26, 48);
      P.commit();
    } else if (activeSefira) {
      const bliksemVoortgang = holo.bliksem ? ((t * 0.46) % BLIKSEM_VOLGORDE.length) / (BLIKSEM_VOLGORDE.length - 1) : 0.0;
      clearBuffer(bufTmp2D);
      bouwSefiraBoom(activeSefira.id, simT * 0.9, bufTmp2D, {
        bliksemVoortgang,
        scale: 0.89,
        weight: 0.98 * eff.wKern * weightA,
      });
      lift2DBufferTo3D(bufTmp2D, bufTree, activeCam, math, {
        zPlane: 0.34,
        extraTorsionRad: extraTorsionRad * 0.5,
        hyperAngle: hyperAngle * 0.5,
      });
    }
  }

  // =========================================================================
  // LAAG 1 · HOOFDVORM (Alle 5 categorieën + 24×24 Yantra's + 3D Projectie)
  // =========================================================================
  const wH = eff.wHoofd;
  if (wH > 0.01) {
    if (customA && customB) {
      // Vrije 24×24 Yantra-combinatie (behoudt nu OOK Kern, Periferie, Horizon, 3D en Smidse!)
      clearBuffer(bufTmp2D);
      bouwYantra(customA, simT * 0.85, bufTmp2D, { rot: simT * 0.045, scale: 0.98, weight: 0.78 * wH * weightA });
      lift2DBufferTo3D(bufTmp2D, bufA, activeCam, math, { zPlane: 0.04, extraTorsionRad, hyperAngle });

      clearBuffer(bufTmp2D);
      bouwYantra(customB, simT * 0.82, bufTmp2D, { rot: -simT * 0.04, scale: 0.94, weight: 0.74 * wH * weightB });
      lift2DBufferTo3D(bufTmp2D, bufB, activeCam, math, { zPlane: -0.06, extraTorsionRad, hyperAngle });

      bouwDuoprisma(bufA, bufB, bufDuo, { tau: 0.45 + simT * 0.17, nA: 15, nB: 12, weight: 0.08 * wH * weightB });
      bouwSynapsen(bufA, bufB, bufSyn, { maxBruggen: 90, maxDist: 0.22, weight: 0.14 * wH * weightB });
    } else if (v.kind === 'tempel' || v.kind === 'dimensie' || v.kind === 'god' || v.kind === 'bloem') {
      // Echte 3D Tempels, ∞D Ruimtes & Vedantische Goden (en Lichtsmidse 3D-basis)
      bouwVormInBuffer(v.id, simT, bufA, activeCam, math, {
        scale: 0.98,
        weight: 0.96 * wH * weightA,
        extraTorsionRad,
        hyperAngle,
      });
      // Subtiele ondersteunende 2D-resonantie op B voor bloemen/goden/∞D (niet achter dichte 3D-tempels, zodat architectuur vlijmscherp blijft!)
      if (v.kind !== 'tempel' && v.yantraA && mixer.secondForm === 'geen') {
        clearBuffer(bufTmp2D);
        bouwYantra(v.yantraA, simT * 0.55, bufTmp2D, { rot: -simT * 0.025, scale: 0.90, weight: 0.16 * wH * weightB });
        lift2DBufferTo3D(bufTmp2D, bufB, activeCam, math, { zPlane: -0.26, extraTorsionRad, hyperAngle });
      }
      exposure = v.kind === 'tempel' ? 1.02 : 0.96;
    } else if (v.id === 'hologram' || v.id === 'sefirot') {
      const s = activeSefira || vindSefira('tiferet');
      clearBuffer(bufTmp2D);
      bouwYantra(s.yantraA, simT * 0.78, bufTmp2D, { rot: simT * 0.035, scale: 0.96, weight: 0.64 * wH * weightA });
      lift2DBufferTo3D(bufTmp2D, bufA, activeCam, math, { zPlane: 0.04, extraTorsionRad, hyperAngle });

      clearBuffer(bufTmp2D);
      bouwYantra(s.yantraB, simT * 0.72, bufTmp2D, { rot: -simT * 0.03, scale: 0.90, weight: 0.54 * wH * weightB });
      lift2DBufferTo3D(bufTmp2D, bufB, activeCam, math, { zPlane: -0.08, extraTorsionRad, hyperAngle });

      bouwDuoprisma(bufA, bufB, bufDuo, { tau: 0.40 + simT * 0.14, nA: 14, nB: 10, weight: 0.065 * wH * weightB });
      exposure = 0.88;
    } else if (v.id === 'itjing' || v.id === 'sriyantra' || v.id === 'girih' || v.id === 'indrasnet') {
      clearBuffer(bufTmp2D);
      bouwLegendarischeLaag2D(v.id, simT * 0.95, bufTmp2D, { peripheryMode: false, weight: 0.92 * wH * weightA });
      lift2DBufferTo3D(bufTmp2D, bufA, activeCam, math, { zPlane: 0.05, domeLift: 0.16, extraTorsionRad, hyperAngle });

      clearBuffer(bufTmp2D);
      bouwYantra(v.yantraA, simT * 0.62, bufTmp2D, { rot: -simT * 0.025, scale: 0.88, weight: 0.46 * wH * weightB });
      lift2DBufferTo3D(bufTmp2D, bufB, activeCam, math, { zPlane: -0.10, extraTorsionRad, hyperAngle });

      bouwSynapsen(bufA, bufB, bufSyn, { maxBruggen: 80, maxDist: 0.19, weight: 0.12 * wH * weightB });
      exposure = 0.90;
    } else if (v.id === 'hypertorus') {
      const seq = v.morphSeq;
      const segLen = 2.05;
      const idxFloat = (simT * 0.82) / segLen;
      const i0 = Math.floor(idxFloat) % seq.length;
      const i1 = (i0 + 1) % seq.length;
      const frac = idxFloat - Math.floor(idxFloat);
      bouwYantra(seq[i0], simT, bufC, { rot: simT * 0.06, scale: 0.98, weight: 0.56 * wH * weightA });
      bouwYantra(seq[i1], simT + 0.4, bufMorph, { rot: -simT * 0.05, scale: 0.98, weight: 0.56 * wH * weightA });
      morphYantras(bufC, bufMorph, smooth(clamp((frac - 0.25) / 0.55)), bufTmp2D);
      lift2DBufferTo3D(bufTmp2D, bufA, activeCam, math, { zPlane: 0.05, extraTorsionRad, hyperAngle });

      clearBuffer(bufTmp2D);
      bouwYantra(idB, simT * 0.9, bufTmp2D, { rot: -simT * 0.08, scale: 0.92, weight: 0.64 * wH * weightB });
      lift2DBufferTo3D(bufTmp2D, bufB, activeCam, math, { zPlane: -0.08, extraTorsionRad, hyperAngle });
      bouwDuoprisma(bufA, bufB, bufDuo, { tau: 0.55 + simT * 0.22, nA: 15, nB: 12, weight: 0.07 * wH * weightB });
      exposure = 0.80;
    } else {
      // Alle overige Neurale Yantra-Fusies & Tibetaanse voorgrond-yantras (Oogwording, Kathedraal, Alchemie, Architectuur, Kosmos24, Naraka, Vajra)
      clearBuffer(bufTmp2D);
      bouwYantra(idA, simT * 0.84, bufTmp2D, { rot: simT * 0.04, scale: 1.02, weight: 0.74 * wH * weightA });
      lift2DBufferTo3D(bufTmp2D, bufA, activeCam, math, { zPlane: 0.05, extraTorsionRad, hyperAngle });

      clearBuffer(bufTmp2D);
      const mixC = v.yantraC ? smooth((t - 2.3) / 1.5) : 0;
      bouwYantra(idB, simT * 0.76, bufTmp2D, { rot: -simT * 0.035, scale: 0.94, weight: (1 - mixC * 0.42) * 0.68 * wH * weightB });
      if (v.yantraC && mixC > 0.02) {
        bouwYantra(v.yantraC, simT * 0.80, bufTmp2D, { rot: simT * 0.03, scale: 0.96, weight: mixC * 0.58 * wH, append: true });
      }
      lift2DBufferTo3D(bufTmp2D, bufB, activeCam, math, { zPlane: -0.08, extraTorsionRad, hyperAngle });

      if (v.id !== 'alchemie' && v.id !== 'architectuur') {
        bouwDuoprisma(bufA, bufB, bufDuo, { tau: 0.40 + simT * 0.16, nA: 15, nB: 12, weight: 0.08 * wH * weightB });
      }
      bouwSynapsen(bufA, bufB, bufSyn, { maxBruggen: 92, maxDist: 0.21, weight: 0.14 * wH * weightB });
      exposure = v.id === 'alchemie' ? 0.94 : 0.88;
    }

    // -----------------------------------------------------------------
    // VRIJE GROOTHEDEN-MENGER: Kruis Hoofdvorm A met Tweede Grootheid B!
    // -----------------------------------------------------------------
    if (mixer.secondForm && mixer.secondForm !== 'geen' && mixer.mixWeight > 0.01) {
      const mw = mixer.mixWeight;
      bouwVormInBuffer(mixer.secondForm, simT * 0.94, bufMixB, activeCam, math, {
        scale: 0.96,
        weight: 0.92 * wH * weightB,
        extraTorsionRad: -extraTorsionRad * 0.7,
        hyperAngle,
      });

      if (mixer.mixMode === 'superpositie') {
        // Meng in B-kanaal + subtiele synapsen tussen A en B
        clearBuffer(bufB);
        ensureDepthBuffers(bufB);
        bufB.segBuf.set(bufMixB.segBuf.subarray(0, bufMixB.segCount * 5));
        for (let i = 0; i < bufMixB.segCount; i++) bufB.segBuf[i * 5 + 4] *= mw;
        bufB.segDepth.set(bufMixB.segDepth.subarray(0, bufMixB.segCount * 2));
        bufB.segCount = bufMixB.segCount;
        bufB.cirBuf.set(bufMixB.cirBuf.subarray(0, bufMixB.cirCount * 4));
        for (let i = 0; i < bufMixB.cirCount; i++) bufB.cirBuf[i * 4 + 3] *= mw;
        bufB.cirDepth.set(bufMixB.cirDepth.subarray(0, bufMixB.cirCount));
        bufB.cirCount = bufMixB.cirCount;
        bouwSynapsen(bufA, bufB, bufSyn, { maxBruggen: 75, maxDist: 0.22, weight: 0.14 * mw * wH });
      } else if (mixer.mixMode === 'morph') {
        morphBuffers3D(bufA, bufMixB, mw, bufMixOut);
        bufA.segBuf.set(bufMixOut.segBuf.subarray(0, bufMixOut.segCount * 5));
        bufA.segDepth.set(bufMixOut.segDepth.subarray(0, bufMixOut.segCount * 2));
        bufA.segCount = bufMixOut.segCount;
        bufA.cirBuf.set(bufMixOut.cirBuf.subarray(0, bufMixOut.cirCount * 4));
        bufA.cirDepth.set(bufMixOut.cirDepth.subarray(0, bufMixOut.cirCount));
        bufA.cirCount = bufMixOut.cirCount;
      } else if (mixer.mixMode === 'duoprisma') {
        bouwDuoprisma(bufA, bufMixB, bufDuo, { tau: 0.35 + simT * 0.18, nA: 18, nB: 14, weight: 0.12 * mw * wH });
        // Toon ook zachte omtrek van B
        bufB.segBuf.set(bufMixB.segBuf.subarray(0, bufMixB.segCount * 5));
        for (let i = 0; i < bufMixB.segCount; i++) bufB.segBuf[i * 5 + 4] *= mw * 0.55;
        bufB.segDepth.set(bufMixB.segDepth.subarray(0, bufMixB.segCount * 2));
        bufB.segCount = bufMixB.segCount;
        bufB.hasDepth = true;
      } else if (mixer.mixMode === 'harmonie') {
        moduleerBufferMetHarmonie(bufA, bufMixB, mw, simT, bufMixOut, {
          harmonicP: math.harmonicP,
          harmonicQ: math.harmonicQ,
        });
        bufA.segBuf.set(bufMixOut.segBuf.subarray(0, bufMixOut.segCount * 5));
        bufA.segDepth.set(bufMixOut.segDepth.subarray(0, bufMixOut.segCount * 2));
        bufA.segCount = bufMixOut.segCount;
        bufA.cirBuf.set(bufMixOut.cirBuf.subarray(0, bufMixOut.cirCount * 4));
        bufA.cirDepth.set(bufMixOut.cirDepth.subarray(0, bufMixOut.cirCount));
        bufA.cirCount = bufMixOut.cirCount;
      }
    }

    // Geometrische Lichtsmidse-bewerkingen op Hoofdvorm (Klankkristal Chladni + Fractale Echo's!)
    if (fx.klank > 0.002) {
      pasChladniVormToe(bufA, fx.klank, fx.toon, simT);
      pasChladniVormToe(bufB, fx.klank * 0.7, fx.toon, simT);
    }
    if (fx.echos > 0) {
      pasFractaleEchosToe(bufA, { count: fx.echos, scaleStep: fx.echoSchaal, twistRad: 0.24 + 0.06 * Math.sin(simT * 0.3) });
    }
  }

  // =========================================================================
  // LAAG 2 · PERIFERIE (Werkt in ELKE categorie & op eigen 4e kanaal A!)
  // =========================================================================
  if (eff.wPerif > 0.01 && eff.periferie !== 'uit') {
    if (eff.periferie === 'vastu-ring' || eff.periferie === 'hoysala-ster' || eff.periferie === 'angkor-ring') {
      bouwTempelPeriferie(eff.periferie, simT * 0.85, bufPerif, activeCam, math, {
        scale: 1.04,
        weight: 0.72 * eff.wPerif * weightB,
        zOffset: -0.34,
        extraTorsionRad: extraTorsionRad * 0.4,
      });
    } else {
      clearBuffer(bufTmp2D);
      bouwLegendarischeLaag2D(eff.periferie, simT * 0.85, bufTmp2D, {
        peripheryMode: true,
        weight: 0.72 * eff.wPerif * weightB,
      });
      lift2DBufferTo3D(bufTmp2D, bufPerif, activeCam, math, {
        zPlane: -0.34,
        radialInnerMask: 0.36, // Houdt de kern zuiver open zodat Laag 0 & Laag 1 altijd leesbaar blijven!
        extraTorsionRad: extraTorsionRad * 0.35,
      });
    }
  }

  // =========================================================================
  // LAAG 3 · BUITENSTE HORIZON (Werkt in ELKE categorie & versie!)
  // =========================================================================
  let paintReveal = 0, paintStrength = 0;
  let thangkaReveal = 0, thangkaStrength = 0, thangkaEdgeFire = 0;
  let horizonMode = 0, horizonGain = 0;
  const thangkaPeriphery = (eff.kern !== 'uit' || v.id === 'hologram' || holo.horizon !== 'preset') ? 0.82 : 0.0;
  const expectedThangkaKey = bepaalHorizonBestand(eff.horizon);

  if (eff.wHorizon > 0.01 && eff.horizon !== 'uit') {
    const revFast = isStudio ? Math.max(0.88, smooth((t - 0.15) / 1.4)) : smooth((t - 0.8) / 2.6);
    if (eff.horizon === 'naraka' || eff.horizon === 'vajra') {
      thangkaReveal = revFast;
      thangkaStrength = 0.92 * eff.wHorizon * revFast;
      thangkaEdgeFire = 1.15 * eff.wHorizon;
      exposure *= (1 - 0.10 * clamp(thangkaStrength, 0, 1));
    } else if (eff.horizon === 'schilderij') {
      paintReveal = isStudio ? Math.max(0.92, smooth((t - 0.2) / 1.6)) : smooth((t - 1.2) / 2.6);
      paintStrength = 0.90 * eff.wHorizon * paintReveal;
      exposure *= (1 - 0.10 * clamp(paintStrength, 0, 1));
    } else if (eff.horizon === 'nakshatra') {
      horizonMode = 1.0;
      horizonGain = eff.wHorizon * revFast;
    } else if (eff.horizon === 'tempelhorizon') {
      horizonMode = 2.0;
      horizonGain = eff.wHorizon * revFast;
    }
  }

  const hasRichBg = eff.horizon === 'naraka' || eff.horizon === 'vajra' || eff.horizon === 'schilderij';
  const restDisk = holo.toonLogo ? smooth((t - duur * 0.42) / 1.35) * (hasRichBg ? 0.62 : 0.52) : 0;
  const restRadiusCss = Math.min(window.innerWidth, window.innerHeight) < 620 ? 156 : 216;
  const holdDim = 1 - (holo.toonLogo ? 0.14 : 0.02) * smooth((t - duur * 0.56) / 1.4);
  const pAmp = holo.parallax;

  // =========================================================================
  // WEBGL2 4-KANAALS ACCUMULATIE + MULTI-PASS COMPOSITOR
  // =========================================================================
  if (renderer) {
    renderer.setQuality(fx.kwaliteit);
    renderer.beginAccum({ dof: cam.dof, focusZ: cam.focusZ });

    // Laag 2 · Periferie op eigen 4e kanaal A ([0, 0, 0, 1])
    renderer.drawLayer(bufPerif, [0, 0, 0, 1], {
      scaleMul: 0.50,
      revealR: revealB * 1.25,
      sharpMix: 0.14,
      centerXShift: parallaxX * 0.020 * pAmp,
      centerYShift: -parallaxY * 0.016 * pAmp,
      dofMul: 0.9,
    });

    // Laag 1 · Hoofdvorm A op kanaal R ([1, 0, 0, 0])
    renderer.drawLayer(bufA, [1, 0, 0, 0], {
      scaleMul: 0.48,
      revealR: revealA,
      sharpMix,
      centerXShift: parallaxX * 0.010 * pAmp,
      centerYShift: -parallaxY * 0.008 * pAmp,
    });

    // Laag 1 · Hoofdvorm B / Tweede Grootheid op kanaal G ([0, 1, 0, 0])
    renderer.drawLayer(bufB, [0, 1, 0, 0], {
      scaleMul: 0.47,
      revealR: revealB,
      sharpMix,
      centerXShift: parallaxX * 0.013 * pAmp,
      centerYShift: -parallaxY * 0.010 * pAmp,
    });

    // 4D Duoprisma & Synapsen (subtiele koppeling in R/G/B)
    renderer.drawLayer(bufDuo, [0.45, 0.35, 0.55, 0], {
      scaleMul: 0.47,
      revealR: Math.min(revealA, revealB),
      sharpMix: sharpMix + 0.12,
      centerXShift: parallaxX * 0.011 * pAmp,
      centerYShift: -parallaxY * 0.009 * pAmp,
    });
    renderer.drawLayer(bufSyn, [0.25, 0.25, 0.72, 0], {
      scaleMul: 0.47,
      revealR: Math.min(revealA, revealB),
      sharpMix: 0.24,
    });

    // Laag 0 · Sefirot / Bindu Kern op kanaal B ([0, 0, 1, 0], scherpste voorgrond!)
    renderer.drawLayer(bufTree, [0, 0, 1, 0], {
      scaleMul: 0.44,
      revealR: revealA * 1.2,
      sharpMix: 0.30,
      centerXShift: -parallaxX * 0.012 * pAmp,
      centerYShift: parallaxY * 0.010 * pAmp,
      dofMul: 0.6,
    });

    renderer.composite({
      dt: paused ? 0 : dt,
      exposure: exposure * holdDim,
      time: t * holo.tempo,
      symOrder,
      neuralAmt,
      neuralSeed,
      paintReveal,
      paintStrength,
      thangkaReveal,
      thangkaStrength,
      thangkaEdgeFire,
      thangkaPeriphery,
      expectedThangkaKey,
      horizonMode,
      horizonGain,
      parallax: [parallaxX * 0.022 * pAmp, parallaxY * 0.016 * pAmp],
      restDisk,
      restRadiusCss,
      binduGlow,
      masterFade: 1.0,
      baseCol: actiefPalet.baseCol,
      colA: actiefPalet.colA,
      colB: actiefPalet.colB,
      colS: actiefPalet.colS,
      colP: actiefPalet.colP || actiefPalet.colB,
      colCross: actiefPalet.colCross,
      // Lichtsmidse shader-factoren
      phosphorAmt: reduced ? Math.min(0.3, fx.nalicht) : fx.nalicht,
      phosphorP7: fx.fosforP7,
      bloomAmt: fx.gloed,
      vortexAmt: fx.vortex,
      inversionAmt: fx.inversie,
      kaleidoFold: fx.caleidoscoop,
      gravityLens: fx.zwaarte,
      dispersion: fx.dispersie,
      iridescence: fx.iridescentie,
      cymaticAmt: fx.klank,
      cymaticMode: fx.toon,
      causticsAmt: fx.caustics,
      fieldWarp: motion.fieldWarp,
    });
  }

  renderLogo(t, duur);
}

// =========================================================================
// STUDIO UI & BINDINGS (5 Categorieën · 5 Tabs · Mengtafel · Wiskunde · Menger)
// =========================================================================
const versionBtns = [];
const catBtns = [];
const spWorldTitle = document.getElementById('sp-world-title');
const spWorldSummary = document.getElementById('sp-world-summary');
const spCatKicker = document.getElementById('sp-cat-kicker');
const catChipsEl = document.getElementById('cat-chips');
const catSubEl = document.getElementById('cat-subtitle');
const versionListEl = document.getElementById('version-list');

// Lagen DOM
const chkLockLayers = document.getElementById('chk-lock-layers');
const selSefira = document.getElementById('sel-sefira');
const chkBliksem = document.getElementById('chk-bliksem');
const chkLogo = document.getElementById('chk-logo');
const selPerif = document.getElementById('sel-perif');
const selHorizon = document.getElementById('sel-horizon');
const slSefirot = document.getElementById('sl-sefirot');
const valSefirot = document.getElementById('val-sefirot');
const slYantra = document.getElementById('sl-yantra');
const valYantra = document.getElementById('val-yantra');
const slPerif = document.getElementById('sl-perif');
const valPerif = document.getElementById('val-perif');
const slHorizon = document.getElementById('sl-horizon');
const valHorizon = document.getElementById('val-horizon');
const slNeural = document.getElementById('sl-neural');
const valNeural = document.getElementById('val-neural');
const slTempo = document.getElementById('sl-tempo');
const valTempo = document.getElementById('val-tempo');
const selA = document.getElementById('sel-a');
const selB = document.getElementById('sel-b');

// Wiskunde & Menger DOM
const slSymN = document.getElementById('sl-sym-n'), valSymN = document.getElementById('val-sym-n');
const slPhi = document.getElementById('sl-phi'), valPhi = document.getElementById('val-phi');
const slCurv = document.getElementById('sl-curv'), valCurv = document.getElementById('val-curv');
const slAlpha = document.getElementById('sl-alpha'), valAlpha = document.getElementById('val-alpha');
const slHp = document.getElementById('sl-hp'), valHp = document.getElementById('val-hp');
const slHq = document.getElementById('sl-hq'), valHq = document.getElementById('val-hq');
const slRec = document.getElementById('sl-rec'), valRec = document.getElementById('val-rec');
const slGa = document.getElementById('sl-ga'), valGa = document.getElementById('val-ga');
const slPclock = document.getElementById('sl-pclock'), valPclock = document.getElementById('val-pclock');
const selMixForm = document.getElementById('sel-mix-form');
const selMixMode = document.getElementById('sel-mix-mode');
const slMixW = document.getElementById('sl-mix-w'), valMixW = document.getElementById('val-mix-w');
const selMixPalet = document.getElementById('sel-mix-palet');
const selMixMotion = document.getElementById('sel-mix-motion');
const selMixField = document.getElementById('sel-mix-field');

// Ruimte DOM
const slOrbit = document.getElementById('sl-orbit'), valOrbit = document.getElementById('val-orbit');
const slZoom = document.getElementById('sl-zoom'), valZoom = document.getElementById('val-zoom');
const slPersp = document.getElementById('sl-persp'), valPersp = document.getElementById('val-persp');
const slRelief = document.getElementById('sl-relief'), valRelief = document.getElementById('val-relief');
const slDof = document.getElementById('sl-dof'), valDof = document.getElementById('val-dof');
const slFocus = document.getElementById('sl-focus'), valFocus = document.getElementById('val-focus');
const slHyperW = document.getElementById('sl-hyperw'), valHyperW = document.getElementById('val-hyperw');
const selHplane = document.getElementById('sel-hplane');
const chkDimFlow = document.getElementById('chk-dimflow');
const slParallax = document.getElementById('sl-parallax'), valParallax = document.getElementById('val-parallax');

// Smidse DOM
const fxRecipeChips = document.getElementById('fx-recipe-chips');
const slFxNalicht = document.getElementById('sl-fx-nalicht'), valFxNalicht = document.getElementById('val-fx-nalicht');
const chkFxP7 = document.getElementById('chk-fx-p7');
const slFxZwaarte = document.getElementById('sl-fx-zwaarte'), valFxZwaarte = document.getElementById('val-fx-zwaarte');
const slFxDisp = document.getElementById('sl-fx-disp'), valFxDisp = document.getElementById('val-fx-disp');
const slFxIrid = document.getElementById('sl-fx-irid'), valFxIrid = document.getElementById('val-fx-irid');
const slFxCaust = document.getElementById('sl-fx-caust'), valFxCaust = document.getElementById('val-fx-caust');
const slFxKlank = document.getElementById('sl-fx-klank'), valFxKlank = document.getElementById('val-fx-klank');
const slFxToon = document.getElementById('sl-fx-toon'), valFxToon = document.getElementById('val-fx-toon');
const slFxInv = document.getElementById('sl-fx-inv'), valFxInv = document.getElementById('val-fx-inv');
const slFxKal = document.getElementById('sl-fx-kal'), valFxKal = document.getElementById('val-fx-kal');
const slFxTorsie = document.getElementById('sl-fx-torsie'), valFxTorsie = document.getElementById('val-fx-torsie');
const slFxVortex = document.getElementById('sl-fx-vortex'), valFxVortex = document.getElementById('val-fx-vortex');
const slFxEchos = document.getElementById('sl-fx-echos'), valFxEchos = document.getElementById('val-fx-echos');
const slFxEschaal = document.getElementById('sl-fx-eschaal'), valFxEschaal = document.getElementById('val-fx-eschaal');
const slFxGloed = document.getElementById('sl-fx-gloed'), valFxGloed = document.getElementById('val-fx-gloed');
const selQuality = document.getElementById('sel-quality');

const btnSave = document.getElementById('btn-save');
const btnRotate = document.getElementById('btn-rotate');
const btnPause = document.getElementById('btn-pause');
const btnReplay = document.getElementById('btn-replay');
const btnReset = document.getElementById('btn-reset');
const btnOrig = document.getElementById('btn-orig');
const btnPrev = document.getElementById('btn-prev');
const btnNext = document.getElementById('btn-next');
const btnHudOrbit = document.getElementById('btn-hud-orbit');
const saveStatus = document.getElementById('save-status');

function rgbCss(arr) {
  if (!arr) return '#f5d68f';
  return `rgb(${Math.round(clamp(arr[0]) * 255)}, ${Math.round(clamp(arr[1]) * 255)}, ${Math.round(clamp(arr[2]) * 255)})`;
}

function renderVersionGrid(catId) {
  renderedCat = catId;
  versionListEl.innerHTML = '';
  versionBtns.length = 0;
  const catObj = CATEGORIEEN.find(c => c.id === catId) || CATEGORIEEN[0];
  catSubEl.textContent = catObj.ondertitel;

  const items = VERSIES.filter(v => v.cat === catId);
  let huidigeGroep = '';
  for (const v of items) {
    if (v.groep && v.groep !== huidigeGroep) {
      huidigeGroep = v.groep;
      const g = document.createElement('div');
      g.className = 'v-group';
      g.textContent = huidigeGroep;
      versionListEl.appendChild(g);
    }
    const pal = PALETTEN[v.palet] || PALETTEN['goud-kobalt'];
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'v-btn';
    b.dataset.id = v.id;
    b.title = v.kort;
    b.innerHTML = `
      <div class="v-btn-top">
        <strong>${v.naam}</strong>
        <span class="v-dots">
          <i style="background:${rgbCss(pal.colA)}"></i>
          <i style="background:${rgbCss(pal.colB)}"></i>
          <i style="background:${pal.logoAccent || '#f5d68f'}"></i>
        </span>
      </div>
      <span>${v.kort}</span>`;
    b.onclick = () => {
      customA = null; customB = null; customNeural = null;
      laatsteSefiraId = '';
      if (v.id === 'kosmos24') kosmosIdx = (kosmosIdx + 1) % KOSMOS_PAREN.length;
      configureerVersie(v, { reset: true, applyWorldDefaults: true });
      paused = false;
      btnPause.textContent = 'Pauze';
    };
    versionListEl.appendChild(b);
    versionBtns.push(b);
  }
  versionBtns.forEach(b => b.classList.toggle('active', b.dataset.id === actieveVersie.id && !customA));
}

function switchTab(tabName) {
  actieveTab = tabName;
  document.querySelectorAll('.sp-tab').forEach(el => el.classList.toggle('active', el.dataset.tab === tabName));
  document.querySelectorAll('.sp-pane').forEach(el => el.classList.toggle('active', el.dataset.pane === tabName));
}

function initStudioUI() {
  // 1. Categorie-chips bouwen
  for (const c of CATEGORIEEN) {
    const count = VERSIES.filter(v => v.cat === c.id).length;
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'cat-chip';
    btn.dataset.cat = c.id;
    btn.style.setProperty('--chip-accent', c.accent);
    btn.textContent = `${c.naam} (${count})`;
    btn.onclick = () => {
      actieveCat = c.id;
      catBtns.forEach(x => x.classList.toggle('active', x.dataset.cat === c.id));
      renderVersionGrid(c.id);
    };
    catChipsEl.appendChild(btn);
    catBtns.push(btn);
  }
  renderVersionGrid(actieveCat);

  // 2. Tabs bedienen
  document.querySelectorAll('.sp-tab').forEach(btn => {
    btn.onclick = () => switchTab(btn.dataset.tab);
  });

  // 3. Vul Sefirot Kern dropdown (met Volg wereld, Bindu en Uit!)
  const addOpt = (parent, val, txt) => {
    const o = document.createElement('option');
    o.value = val; o.textContent = txt;
    parent.appendChild(o);
  };
  addOpt(selSefira, 'preset', 'Volg wereld');
  const ogSef = document.createElement('optgroup');
  ogSef.label = 'Etz Chaim · 10 Sefirot & Da\'at';
  for (const s of SEFIROT) addOpt(ogSef, s.id, `${s.nummer} · ${s.naam} (${s.hebreeuws}) · ${s.betekenis}`);
  selSefira.appendChild(ogSef);
  addOpt(selSefira, 'bindu', 'Alleen Bindu · Centraal Lichtpunt');
  addOpt(selSefira, 'uit', 'Uit (geen kernlaag)');

  // 4. Vul 24 Yantras dropdowns
  for (const y of YANTRAS) {
    addOpt(selA, String(y.id), `${String(y.id).padStart(2, '0')}. ${y.name} (${y.dim})`);
    addOpt(selB, String(y.id), `${String(y.id).padStart(2, '0')}. ${y.name} (${y.dim})`);
  }

  // 5. Vul Eigenschappen-Menger dropdowns (Tweede Grootheid, Palet, Bewegingswet, Veld)
  addOpt(selMixForm, 'geen', 'Geen (alleen hoofdvorm)');
  const formGroups = [
    ['Indiase Tempels & Angkor Wat 3D', VERSIES.filter(v => v.cat === 'tempels')],
    ['Oneindige Dimensies ∞D', VERSIES.filter(v => v.cat === 'oneindig')],
    ['Vedantische Goden 3D', VERSIES.filter(v => v.cat === 'goden')],
    ['Hogere-Dimensionale Bloemen 4D+', VERSIES.filter(v => v.cat === 'bloemen')],
    ['Legendarische Geometrieën', VERSIES.filter(v => ['itjing', 'sriyantra', 'girih', 'indrasnet'].includes(v.id))],
  ];
  for (const [label, arr] of formGroups) {
    const og = document.createElement('optgroup');
    og.label = label;
    for (const v of arr) addOpt(og, v.id, v.naam);
    selMixForm.appendChild(og);
  }
  const ogY = document.createElement('optgroup');
  ogY.label = '24 Hoogdimensionale Yantras';
  for (const y of YANTRAS) addOpt(ogY, `yantra-${y.id}`, `${String(y.id).padStart(2, '0')}. ${y.name} (${y.dim})`);
  selMixForm.appendChild(ogY);

  addOpt(selMixPalet, 'wereld', 'Volg wereld');
  const ogPalW = document.createElement('optgroup');
  ogPalW.label = 'Werelden, Goden, Tempels & Smidse';
  const seenPal = new Set();
  for (const v of VERSIES) {
    if (!seenPal.has(v.palet)) {
      seenPal.add(v.palet);
      addOpt(ogPalW, v.palet, `${v.naam} (${v.palet})`);
    }
  }
  selMixPalet.appendChild(ogPalW);
  const ogPalS = document.createElement('optgroup');
  ogPalS.label = 'Sefirot Paletten';
  for (const s of SEFIROT) addOpt(ogPalS, `sefira:${s.id}`, `${s.naam} · ${s.betekenis}`);
  selMixPalet.appendChild(ogPalS);

  for (const m of BEWEGINGSWETTEN) addOpt(selMixMotion, m.id, `${m.naam}`);

  addOpt(selMixField, 'wereld', 'Volg wereld');
  for (const v of VERSIES) addOpt(selMixField, v.id, `${v.naam} (sym ${v.symOrder})`);

  // 6. Lichtsmidse recept-chips (laden ALLEEN de factoren op de huidige wereld!)
  for (const v of VERSIES.filter(x => x.cat === 'lichtsmidse')) {
    const chip = document.createElement('button');
    chip.type = 'button';
    chip.className = 'sp-pill';
    chip.textContent = v.naam.split(' · ')[0];
    chip.title = `Leg recept '${v.naam}' op de huidige wereld`;
    chip.onclick = () => {
      fx = { ...FX_DEFAULTS, ...(v.fx || {}), kwaliteit: fx.kwaliteit };
      renderer?.resetHistory();
      updateStudioUI();
      requestRender();
      saveStatus.textContent = `Lichtsmidse-recept toegepast: ${v.naam}`;
    };
    fxRecipeChips.appendChild(chip);
  }

  // 7. Lagen handlers (werken NU in ELKE categorie!)
  const onLayerEdit = (layerName, reconfigAssets = false) => {
    laatsteSefiraId = '';
    triggerLayerHighlight(layerName);
    if (reconfigAssets) syncHorizonAssets(actieveVersie);
    actiefPalet = pasPaletToe(resolvePalette(actieveVersie, elapsed));
    tagEl.textContent = bouwMetaTag(actieveVersie, elapsed);
    updateStudioUI();
    requestRender();
  };

  if (chkLockLayers) {
    chkLockLayers.onchange = () => { lockLayers = chkLockLayers.checked; };
  }
  selSefira.onchange = () => {
    holo.kern = selSefira.value;
    holo.bliksem = false;
    if (holo.kern !== 'uit' && holo.kern !== 'preset' && (holo.wSefirot !== null && holo.wSefirot < 0.05)) {
      holo.wSefirot = 1.05;
    }
    onLayerEdit('kern', false);
  };
  chkBliksem.onchange = () => {
    holo.bliksem = chkBliksem.checked;
    if (holo.bliksem && (holo.kern === 'uit' || (holo.kern === 'preset' && actieveVersie.recept?.kern === 'uit'))) {
      holo.kern = 'keter';
    }
    onLayerEdit('kern', false);
  };
  chkLogo.onchange = () => { holo.toonLogo = chkLogo.checked; requestRender(); };
  selPerif.onchange = () => {
    holo.periferie = selPerif.value;
    if (holo.periferie !== 'uit' && holo.periferie !== 'preset' && (holo.wPerif !== null && holo.wPerif < 0.05)) {
      holo.wPerif = 0.96;
    }
    onLayerEdit('perif', false);
  };
  selHorizon.onchange = () => {
    holo.horizon = selHorizon.value;
    if (holo.horizon !== 'uit' && holo.horizon !== 'preset' && (holo.wHorizon !== null && holo.wHorizon < 0.05)) {
      holo.wHorizon = 0.80;
    }
    onLayerEdit('horizon', true);
  };

  slSefirot.oninput = () => {
    holo.wSefirot = parseFloat(slSefirot.value);
    valSefirot.textContent = Math.round(holo.wSefirot * 100) + '%';
    triggerLayerHighlight('kern');
    requestRender();
  };
  slYantra.oninput = () => {
    holo.wYantra = parseFloat(slYantra.value);
    valYantra.textContent = Math.round(holo.wYantra * 100) + '%';
    triggerLayerHighlight('hoofd');
    requestRender();
  };
  slPerif.oninput = () => {
    holo.wPerif = parseFloat(slPerif.value);
    valPerif.textContent = Math.round(holo.wPerif * 100) + '%';
    triggerLayerHighlight('perif');
    requestRender();
  };
  slHorizon.oninput = () => {
    holo.wHorizon = parseFloat(slHorizon.value);
    valHorizon.textContent = Math.round(holo.wHorizon * 100) + '%';
    triggerLayerHighlight('horizon');
    requestRender();
  };
  slNeural.oninput = () => {
    customNeural = parseFloat(slNeural.value);
    valNeural.textContent = Math.round(customNeural * 100) + '%';
    requestRender();
  };
  slTempo.oninput = () => {
    holo.tempo = parseFloat(slTempo.value);
    valTempo.textContent = holo.tempo.toFixed(2) + '×';
    requestRender();
  };

  // Mengtafel Mute / Solo / Reset per laag
  const wireMuteSolo = (key) => {
    const bm = document.getElementById(`btn-mute-${key}`);
    const bs = document.getElementById(`btn-solo-${key}`);
    const br = document.getElementById(`btn-rst-${key}`);
    if (bm) bm.onclick = () => { layerMute[key] = !layerMute[key]; updateStudioUI(); requestRender(); };
    if (bs) bs.onclick = () => { layerSolo = (layerSolo === key) ? null : key; updateStudioUI(); requestRender(); };
    if (br) br.onclick = () => {
      if (key === 'kern') { holo.kern = 'preset'; holo.wSefirot = null; holo.bliksem = false; }
      if (key === 'perif') { holo.periferie = 'preset'; holo.wPerif = null; }
      if (key === 'horizon') { holo.horizon = 'preset'; holo.wHorizon = null; syncHorizonAssets(actieveVersie); }
      updateStudioUI();
      requestRender();
    };
  };
  ['kern', 'hoofd', 'perif', 'horizon'].forEach(wireMuteSolo);

  const applyCustomAB = () => {
    customA = Number(selA.value);
    customB = Number(selB.value);
    tagEl.textContent = bouwMetaTag(actieveVersie, elapsed);
    updateStudioUI();
    requestRender();
  };
  selA.onchange = applyCustomAB;
  selB.onchange = applyCustomAB;

  // 8. Wiskundige Basiseenheden handlers
  slSymN.oninput = () => { math.symOverride = parseInt(slSymN.value, 10); updateMathUI(); requestRender(); };
  slPhi.oninput = () => { math.phi = parseFloat(slPhi.value); updateMathUI(); requestRender(); };
  slCurv.oninput = () => { math.curvature = parseFloat(slCurv.value); updateMathUI(); requestRender(); };
  slAlpha.oninput = () => { math.dimAlpha = parseFloat(slAlpha.value); updateMathUI(); requestRender(); };
  slHp.oninput = () => { math.harmonicP = parseInt(slHp.value, 10); updateMathUI(); requestRender(); };
  slHq.oninput = () => { math.harmonicQ = parseInt(slHq.value, 10); updateMathUI(); requestRender(); };
  slRec.oninput = () => { math.recursion = parseInt(slRec.value, 10); updateMathUI(); requestRender(); };
  slGa.oninput = () => { math.goldenAngle = parseFloat(slGa.value); updateMathUI(); requestRender(); };
  slPclock.oninput = () => { math.primeClock = parseFloat(slPclock.value); updateMathUI(); requestRender(); };

  document.querySelectorAll('[data-phi]').forEach(btn => {
    btn.onclick = () => { math.phi = parseFloat(btn.dataset.phi); updateMathUI(); requestRender(); };
  });
  document.getElementById('btn-rst-math').onclick = () => {
    math = { ...MATH_DEFAULTS };
    updateMathUI();
    requestRender();
  };

  // 9. Eigenschappen-Menger handlers
  selMixForm.onchange = () => { mixer.secondForm = selMixForm.value; tagEl.textContent = bouwMetaTag(actieveVersie, elapsed); updateStudioUI(); requestRender(); };
  selMixMode.onchange = () => { mixer.mixMode = selMixMode.value; requestRender(); };
  slMixW.oninput = () => { mixer.mixWeight = parseFloat(slMixW.value); valMixW.textContent = Math.round(mixer.mixWeight * 100) + '%'; requestRender(); };
  selMixPalet.onchange = () => { mixer.paletteSource = selMixPalet.value; actiefPalet = pasPaletToe(resolvePalette(actieveVersie, elapsed)); updateStudioUI(); requestRender(); };
  selMixMotion.onchange = () => { mixer.motionLaw = selMixMotion.value; updateStudioUI(); requestRender(); };
  selMixField.onchange = () => { mixer.fieldSource = selMixField.value; updateStudioUI(); requestRender(); };

  document.getElementById('btn-rst-mix').onclick = () => {
    mixer = { ...MIXER_DEFAULTS };
    actiefPalet = pasPaletToe(resolvePalette(actieveVersie, elapsed));
    tagEl.textContent = bouwMetaTag(actieveVersie, elapsed);
    updateStudioUI();
    requestRender();
  };

  document.getElementById('btn-alchemy').onclick = () => {
    const pick = arr => arr[Math.floor(Math.random() * arr.length)];
    const pool = VERSIES.filter(v => v.id !== actieveVersie.id && v.cat !== 'lichtsmidse');
    const chosenB = pick(pool);
    const chosenPal = pick(Object.keys(PALETTEN));
    const chosenMot = pick(BEWEGINGSWETTEN.slice(1));
    mixer.secondForm = chosenB.id;
    mixer.mixMode = pick(['superpositie', 'morph', 'duoprisma', 'harmonie']);
    mixer.mixWeight = +(0.38 + Math.random() * 0.42).toFixed(2);
    mixer.paletteSource = chosenPal;
    mixer.motionLaw = chosenMot.id;
    math.curvature = +((Math.random() - 0.5) * 1.4).toFixed(2);
    math.phi = +(1.25 + Math.random() * 1.05).toFixed(3);
    actiefPalet = pasPaletToe(resolvePalette(actieveVersie, elapsed));
    tagEl.textContent = bouwMetaTag(actieveVersie, elapsed);
    updateStudioUI();
    requestRender();
    saveStatus.textContent = `Alchemie-Mix: ${actieveVersie.naam} × ${chosenB.naam} (${mixer.mixMode})`;
  };

  // 10. Ruimte & Camera handlers
  document.querySelectorAll('[data-cam]').forEach(btn => {
    btn.onclick = () => {
      const p = CAM_PRESETS[btn.dataset.cam];
      if (p) startCamTween(p, 780);
    };
  });
  if (btnHudOrbit) {
    btnHudOrbit.onclick = () => {
      cam.orbitSpeed = cam.orbitSpeed > 0.05 ? 0 : 0.24;
      updateSpaceUI();
      requestRender();
    };
  }
  slOrbit.oninput = () => { cam.orbitSpeed = parseFloat(slOrbit.value); updateSpaceUI(); requestRender(); };
  slZoom.oninput = () => { cam.zoom = parseFloat(slZoom.value); updateSpaceUI(); requestRender(); };
  slPersp.oninput = () => { cam.persp = parseFloat(slPersp.value); updateSpaceUI(); requestRender(); };
  slRelief.oninput = () => { cam.relief = parseFloat(slRelief.value); updateSpaceUI(); requestRender(); };
  slDof.oninput = () => { cam.dof = parseFloat(slDof.value); updateSpaceUI(); requestRender(); };
  slFocus.oninput = () => { cam.focusZ = parseFloat(slFocus.value); updateSpaceUI(); requestRender(); };
  slHyperW.oninput = () => { cam.hyperW = parseFloat(slHyperW.value); updateSpaceUI(); requestRender(); };
  selHplane.onchange = () => { cam.hyperPlane = selHplane.value; requestRender(); };
  chkDimFlow.onchange = () => { cam.dimFlow = chkDimFlow.checked; requestRender(); };
  slParallax.oninput = () => { holo.parallax = parseFloat(slParallax.value); valParallax.textContent = Math.round(holo.parallax * 100) + '%'; requestRender(); };

  // 11. Lichtsmidse FX handlers
  const bindFxSlider = (el, key, onChangeExtra) => {
    el.oninput = () => {
      fx[key] = parseFloat(el.value);
      if (onChangeExtra) onChangeExtra();
      updateFxUI();
      requestRender();
    };
  };
  bindFxSlider(slFxNalicht, 'nalicht', () => { if (fx.nalicht <= 0.002) renderer?.resetHistory(); });
  chkFxP7.onchange = () => { fx.fosforP7 = chkFxP7.checked; requestRender(); };
  bindFxSlider(slFxZwaarte, 'zwaarte');
  bindFxSlider(slFxDisp, 'dispersie');
  bindFxSlider(slFxIrid, 'iridescentie');
  bindFxSlider(slFxCaust, 'caustics');
  bindFxSlider(slFxKlank, 'klank');
  bindFxSlider(slFxToon, 'toon');
  bindFxSlider(slFxInv, 'inversie');
  bindFxSlider(slFxKal, 'caleidoscoop');
  bindFxSlider(slFxTorsie, 'torsie');
  bindFxSlider(slFxVortex, 'vortex');
  bindFxSlider(slFxEchos, 'echos');
  bindFxSlider(slFxEschaal, 'echoSchaal');
  bindFxSlider(slFxGloed, 'gloed');
  selQuality.onchange = () => { fx.kwaliteit = selQuality.value; renderer?.setQuality(fx.kwaliteit); requestRender(); };

  document.getElementById('btn-fx-zero').onclick = () => {
    fx = { ...FX_DEFAULTS, gloed: 0.55, kwaliteit: fx.kwaliteit };
    renderer?.resetHistory();
    updateFxUI();
    requestRender();
    saveStatus.textContent = 'Alle Lichtsmidse-factoren staan op nul.';
  };
  document.getElementById('btn-fx-surprise').onclick = () => {
    const pick = arr => arr[Math.floor(Math.random() * arr.length)];
    const w = pick(VERSIES);
    configureerVersie(w, { reset: false, applyWorldDefaults: true });
    const smidse = pick(VERSIES.filter(v => v.cat === 'lichtsmidse'));
    fx = { ...FX_DEFAULTS, ...(smidse.fx || {}), kwaliteit: fx.kwaliteit };
    holo.periferie = pick(['itjing', 'sriyantra', 'girih', 'indrasnet', 'vastu-ring', 'hoysala-ster', 'uit']);
    holo.horizon = pick(['nakshatra', 'tempelhorizon', 'naraka', 'vajra', 'uit']);
    syncHorizonAssets(w);
    updateStudioUI();
    requestRender();
    saveStatus.textContent = `Verrassing: ${w.naam} met ${smidse.naam}`;
  };

  // 12. Voetbalk knoppen
  btnPrev.onclick = () => {
    const idx = VERSIES.findIndex(v => v.id === actieveVersie.id);
    const next = VERSIES[(idx - 1 + VERSIES.length) % VERSIES.length];
    configureerVersie(next, { reset: true, applyWorldDefaults: true });
  };
  btnNext.onclick = () => {
    const idx = VERSIES.findIndex(v => v.id === actieveVersie.id);
    const next = VERSIES[(idx + 1) % VERSIES.length];
    configureerVersie(next, { reset: true, applyWorldDefaults: true });
  };
  btnPause.onclick = () => {
    paused = !paused;
    btnPause.textContent = paused ? 'Hervat' : 'Pauze';
    if (!paused) ensureLoopRunning();
  };
  btnReplay.onclick = () => {
    elapsed = 0;
    doneSent = false;
    paused = false;
    btnPause.textContent = 'Pauze';
    renderer?.resetHistory();
    ensureLoopRunning();
  };
  btnReset.onclick = () => {
    holo = { ...HOLO_DEFAULTS, toonLogo: !isStudio };
    math = { ...MATH_DEFAULTS };
    mixer = { ...MIXER_DEFAULTS };
    fx = { ...FX_DEFAULTS, kwaliteit: fx.kwaliteit };
    layerMute.kern = layerMute.hoofd = layerMute.perif = layerMute.horizon = false;
    layerSolo = null;
    customA = null; customB = null; customNeural = null;
    laatsteSefiraId = '';
    configureerVersie(actieveVersie, { reset: false, applyWorldDefaults: true });
    saveStatus.textContent = 'Alles staat weer op de standaard van deze wereld.';
  };
  btnSave.onclick = () => {
    bewaarVoorkeur(actieveVersie.id);
    bewaarHoloInstellingen(holo);
    saveStatus.textContent = `Bewaard: ${actieveVersie.naam} met jouw lagen.`;
  };
  btnRotate.onclick = () => {
    bewaarVoorkeur('rouleer');
    bewaarHoloInstellingen(holo);
    saveStatus.textContent = `Rouleer bewaard over alle ${VERSIES.length} werelden.`;
  };
  btnOrig.onclick = () => {
    bewaarVoorkeur('origineel');
    location.href = 'origineel.html?start=1';
  };

  function setStudioOpen(open) {
    studioOpen = open;
    holdLoop = isStudio || studioOpen;
    studioPanel.hidden = !studioOpen;
    studioToggle.setAttribute('aria-expanded', String(studioOpen));
    studioBackdrop?.classList.toggle('open', studioOpen);
    if (studioOpen) ensureLoopRunning();
    window.__TAURI_INTERNALS__.invoke('opening_studio', { open: studioOpen }).catch(() => {});
  }

  studioToggle.onclick = ev => { ev.stopPropagation(); setStudioOpen(!studioOpen); };
  if (studioClose) studioClose.onclick = ev => { ev.stopPropagation(); setStudioOpen(false); };
  if (studioBackdrop) studioBackdrop.onclick = ev => { ev.stopPropagation(); setStudioOpen(false); };
  studioPanel.addEventListener('click', ev => ev.stopPropagation());

  // 13. 3D Orbit, Pinch-Zoom & Scroll op #opstart (raakt nooit #studio-panel!)
  stage.addEventListener('pointerdown', ev => {
    if (!isStudio && !studioOpen) return;
    activePointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    try { stage.setPointerCapture(ev.pointerId); } catch {}
    if (activePointers.size === 1) {
      dragActive = true;
      dragMoved = false;
      camTween = null;
      dragStartX = lastDragX = ev.clientX;
      dragStartY = lastDragY = ev.clientY;
      dragStartYaw = cam.yaw;
      dragStartPitch = cam.pitch;
      dragVelYaw = 0; dragVelPitch = 0;
      stage.classList.add('dragging');
    } else if (activePointers.size === 2) {
      const pts = [...activePointers.values()];
      pinchStartDist = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
      pinchStartZoom = cam.zoom;
    }
  });

  stage.addEventListener('pointermove', ev => {
    if (!activePointers.has(ev.pointerId)) {
      pointerTargetX = clamp((ev.clientX / Math.max(window.innerWidth, 1) - 0.5) * 2, -1, 1);
      pointerTargetY = clamp((ev.clientY / Math.max(window.innerHeight, 1) - 0.5) * 2, -1, 1);
      return;
    }
    activePointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    if (activePointers.size === 2 && pinchStartDist > 10) {
      const pts = [...activePointers.values()];
      const dist = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
      cam.zoom = clamp(pinchStartZoom * (dist / pinchStartDist), 0.45, 2.6);
      dragMoved = true;
      updateSpaceUI();
      requestRender();
      return;
    }
    if (dragActive) {
      const dx = ev.clientX - dragStartX;
      const dy = ev.clientY - dragStartY;
      if (Math.hypot(dx, dy) > 6) dragMoved = true;
      const sens = 0.0072;
      cam.yaw = dragStartYaw + dx * sens;
      cam.pitch = clamp(dragStartPitch + dy * sens, -1.52, 1.52);
      dragVelYaw = (ev.clientX - lastDragX) * sens * 0.45;
      dragVelPitch = (ev.clientY - lastDragY) * sens * 0.45;
      lastDragX = ev.clientX;
      lastDragY = ev.clientY;
      requestRender();
    }
  });

  const endPointer = ev => {
    activePointers.delete(ev.pointerId);
    if (activePointers.size === 0) {
      dragActive = false;
      stage.classList.remove('dragging');
    }
  };
  stage.addEventListener('pointerup', endPointer);
  stage.addEventListener('pointercancel', endPointer);
  stage.addEventListener('lostpointercapture', endPointer);

  stage.addEventListener('wheel', ev => {
    if (!isStudio && !studioOpen) return;
    ev.preventDefault();
    camTween = null;
    const factor = ev.deltaY > 0 ? 0.93 : 1.075;
    cam.zoom = clamp(cam.zoom * factor, 0.45, 2.6);
    updateSpaceUI();
    requestRender();
  }, { passive: false });

  stage.addEventListener('dblclick', () => {
    if (isStudio || studioOpen) startCamTween(CAM_PRESETS.mandala, 720);
  });

  stage.addEventListener('click', () => {
    if (dragMoved) { dragMoved = false; return; }
    if (!studioOpen && !isStudio && !doneSent) {
      doneSent = true;
      metrics.done = true;
      window.__TAURI_INTERNALS__.invoke('opening_klaar').catch(() => {});
    }
  });

  window.addEventListener('keydown', ev => {
    if (ev.target && ['INPUT', 'SELECT', 'TEXTAREA'].includes(ev.target.tagName)) return;
    if (ev.key === 'Escape' && studioOpen && isCompactViewport()) {
      setStudioOpen(false);
      return;
    }
    if ((ev.key === 'Escape' || ev.key === ' ' || ev.key === 'Enter') && !studioOpen && !isStudio && !doneSent) {
      ev.preventDefault();
      doneSent = true;
      metrics.done = true;
      window.__TAURI_INTERNALS__.invoke('opening_klaar').catch(() => {});
      return;
    }
    if (isStudio || studioOpen) {
      if (ev.key === 'ArrowRight') btnNext.click();
      else if (ev.key === 'ArrowLeft') btnPrev.click();
      else if (ev.key === ' ') { ev.preventDefault(); btnPause.click(); }
    }
  });

  setStudioOpen(studioOpen);

  // Sla helper op voor externe aansturing (zoals geautomatiseerde test-harness)
  window.__yantraStudio = {
    selectVersion: (id) => {
      const v = vindVersie(id);
      customA = null; customB = null; customNeural = null;
      configureerVersie(v, { reset: false, applyWorldDefaults: true });
    },
    setStudioOpen,
    setTime: (sec) => {
      elapsed = sec;
      tekenFrame(elapsed, 0.016);
    },
    setCamera: (c) => {
      camTween = null;
      Object.assign(cam, c);
      updateSpaceUI();
      tekenFrame(elapsed, 0.016);
    },
    setMath: (m) => {
      Object.assign(math, m);
      updateMathUI();
      tekenFrame(elapsed, 0.016);
    },
    setMixer: (mx) => {
      Object.assign(mixer, mx);
      actiefPalet = pasPaletToe(resolvePalette(actieveVersie, elapsed));
      updateStudioUI();
      tekenFrame(elapsed, 0.016);
    },
    setFx: (f) => {
      Object.assign(fx, f);
      updateFxUI();
      tekenFrame(elapsed, 0.016);
    },
    sampleFrame: () => {
      tekenFrame(elapsed, 0.016);
      const tmp = document.createElement('canvas');
      tmp.width = 64; tmp.height = 40;
      const ctx = tmp.getContext('2d');
      ctx.drawImage(canvas, 0, 0, 64, 40);
      const d = ctx.getImageData(0, 0, 64, 40).data;
      let sum = 0;
      const arr = [];
      for (let i = 0; i < d.length; i += 4) {
        sum += d[i] + d[i + 1] + d[i + 2];
        arr.push(d[i], d[i + 1], d[i + 2]);
      }
      return { lum: sum / (64 * 40 * 3), arr };
    },
    getState: () => ({
      versie: actieveVersie.id,
      eff: resolveEffectiveLayers(actieveVersie),
      cam: { ...cam },
      math: { ...math },
      mixer: { ...mixer },
      fx: { ...fx },
      glError: renderer?.gl?.getError?.() ?? 0,
      segCounts: { A: bufA.segCount, B: bufB.segCount, Tree: bufTree.segCount, Perif: bufPerif.segCount },
    }),
  };
}

function updateMathUI() {
  slSymN.value = String(math.symOverride);
  valSymN.textContent = math.symOverride >= 3 ? `${math.symOverride}-voudig` : 'Wereld';
  slPhi.value = String(math.phi);
  const phiTag = Math.abs(math.phi - 1.618) < 0.01 ? ' (φ)'
               : Math.abs(math.phi - 1.414) < 0.01 ? ' (√2)'
               : Math.abs(math.phi - 1.732) < 0.01 ? ' (√3)'
               : Math.abs(math.phi - 2.718) < 0.015 ? ' (e)' : '';
  valPhi.textContent = math.phi.toFixed(3) + phiTag;
  slCurv.value = String(math.curvature);
  valCurv.textContent = math.curvature < -0.04 ? `${math.curvature.toFixed(2)} · Hyperbolisch H³`
                      : math.curvature > 0.04 ? `+${math.curvature.toFixed(2)} · Sferisch S³`
                      : '0.00 · Euclidisch';
  slAlpha.value = String(math.dimAlpha);
  valAlpha.textContent = math.dimAlpha.toFixed(2);
  slHp.value = String(math.harmonicP); valHp.textContent = String(math.harmonicP);
  slHq.value = String(math.harmonicQ); valHq.textContent = String(math.harmonicQ);
  slRec.value = String(math.recursion); valRec.textContent = String(math.recursion);
  slGa.value = String(math.goldenAngle); valGa.textContent = math.goldenAngle.toFixed(1) + '°';
  slPclock.value = String(math.primeClock); valPclock.textContent = math.primeClock.toFixed(2) + '×';
}

function updateSpaceUI() {
  slOrbit.value = String(cam.orbitSpeed); valOrbit.textContent = Math.round(cam.orbitSpeed * 100) + '%';
  slZoom.value = String(cam.zoom); valZoom.textContent = cam.zoom.toFixed(2) + '×';
  slPersp.value = String(cam.persp); valPersp.textContent = Math.round(cam.persp * 100) + '%';
  slRelief.value = String(cam.relief); valRelief.textContent = Math.round(cam.relief * 100) + '%';
  slDof.value = String(cam.dof); valDof.textContent = Math.round(cam.dof * 100) + '%';
  slFocus.value = String(cam.focusZ); valFocus.textContent = Math.round(cam.focusZ * 100) + '%';
  slHyperW.value = String(cam.hyperW); valHyperW.textContent = Math.round(cam.hyperW * 100) + '%';
  selHplane.value = cam.hyperPlane;
  chkDimFlow.checked = cam.dimFlow;
  slParallax.value = String(holo.parallax); valParallax.textContent = Math.round(holo.parallax * 100) + '%';
  if (btnHudOrbit) btnHudOrbit.classList.toggle('active', cam.orbitSpeed > 0.05);
}

function updateFxUI() {
  slFxNalicht.value = String(fx.nalicht); valFxNalicht.textContent = Math.round(fx.nalicht * 100) + '%';
  chkFxP7.checked = fx.fosforP7;
  slFxZwaarte.value = String(fx.zwaarte); valFxZwaarte.textContent = Math.round(fx.zwaarte * 100) + '%';
  slFxDisp.value = String(fx.dispersie); valFxDisp.textContent = Math.round(fx.dispersie * 100) + '%';
  slFxIrid.value = String(fx.iridescentie); valFxIrid.textContent = Math.round(fx.iridescentie * 100) + '%';
  slFxCaust.value = String(fx.caustics); valFxCaust.textContent = Math.round(fx.caustics * 100) + '%';
  slFxKlank.value = String(fx.klank); valFxKlank.textContent = Math.round(fx.klank * 100) + '%';
  slFxToon.value = String(fx.toon); valFxToon.textContent = String(fx.toon);
  slFxInv.value = String(fx.inversie); valFxInv.textContent = Math.round(fx.inversie * 100) + '%';
  slFxKal.value = String(fx.caleidoscoop); valFxKal.textContent = fx.caleidoscoop >= 2 ? `${fx.caleidoscoop}×` : 'Uit';
  slFxTorsie.value = String(fx.torsie); valFxTorsie.textContent = `${fx.torsie}°`;
  slFxVortex.value = String(fx.vortex); valFxVortex.textContent = Math.round(fx.vortex * 100) + '%';
  slFxEchos.value = String(fx.echos); valFxEchos.textContent = String(fx.echos);
  slFxEschaal.value = String(fx.echoSchaal); valFxEschaal.textContent = fx.echoSchaal.toFixed(2) + '×';
  slFxGloed.value = String(fx.gloed); valFxGloed.textContent = Math.round(fx.gloed * 100) + '%';
  selQuality.value = fx.kwaliteit;

  const fxActive = fx.nalicht > 0 || fx.zwaarte > 0 || fx.dispersie > 0 || fx.iridescentie > 0 ||
                   fx.caustics > 0 || fx.klank > 0 || fx.inversie > 0 || fx.caleidoscoop >= 2 ||
                   fx.torsie > 0 || fx.vortex > 0 || fx.echos > 0;
  document.querySelector('[data-tab="smidse"]')?.classList.toggle('modified', fxActive);
}

function updateStudioUI() {
  const eff = resolveEffectiveLayers(actieveVersie);
  const catObj = CATEGORIEEN.find(c => c.id === actieveVersie.cat) || CATEGORIEEN[0];
  spCatKicker.textContent = `${catObj.naam.toUpperCase()} · ${VERSIES.length} WERELDEN`;
  spWorldTitle.textContent = actieveVersie.naam;
  const kernTxt = eff.kern === 'uit' ? 'Geen kern' : eff.kern === 'bindu' ? 'Bindu' : vindSefira(eff.kern).naam;
  const perifTxt = PERIF_LABELS[eff.periferie] || eff.periferie;
  const horTxt = HORIZON_LABELS[eff.horizon] || eff.horizon;
  spWorldSummary.textContent = `${kernTxt} · ${perifTxt} · ${horTxt}`;

  catBtns.forEach(b => b.classList.toggle('active', b.dataset.cat === actieveCat));
  if (renderedCat !== actieveCat) {
    renderVersionGrid(actieveCat);
  } else {
    versionBtns.forEach(b => b.classList.toggle('active', b.dataset.id === actieveVersie.id && !customA));
  }
  if (chkLockLayers) chkLockLayers.checked = lockLayers;

  selSefira.value = holo.kern;
  chkBliksem.checked = holo.bliksem;
  chkLogo.checked = holo.toonLogo;
  selPerif.value = holo.periferie;
  selHorizon.value = holo.horizon;

  const wS = holo.wSefirot !== null ? holo.wSefirot : (eff.rec.wKern ?? 0.95);
  const wY = holo.wYantra !== null ? holo.wYantra : (eff.rec.wHoofd ?? 1.0);
  const wP = holo.wPerif !== null ? holo.wPerif : (eff.rec.wPerif ?? 0.85);
  const wH = holo.wHorizon !== null ? holo.wHorizon : (eff.rec.wHorizon ?? 0.72);
  slSefirot.value = String(wS); valSefirot.textContent = Math.round(wS * 100) + '%';
  slYantra.value = String(wY); valYantra.textContent = Math.round(wY * 100) + '%';
  slPerif.value = String(wP); valPerif.textContent = Math.round(wP * 100) + '%';
  slHorizon.value = String(wH); valHorizon.textContent = Math.round(wH * 100) + '%';

  const nVal = customNeural !== null ? customNeural : actieveVersie.neuralAmt;
  slNeural.value = String(nVal); valNeural.textContent = Math.round(nVal * 100) + '%';
  slTempo.value = String(holo.tempo); valTempo.textContent = holo.tempo.toFixed(2) + '×';

  // Mute/Solo/Override markers
  document.getElementById('card-kern')?.classList.toggle('overridden', holo.kern !== 'preset');
  document.getElementById('card-perif')?.classList.toggle('overridden', holo.periferie !== 'preset');
  document.getElementById('card-horizon')?.classList.toggle('overridden', holo.horizon !== 'preset');
  ['kern', 'hoofd', 'perif', 'horizon'].forEach(k => {
    document.getElementById(`btn-mute-${k}`)?.classList.toggle('muted', layerMute[k]);
    document.getElementById(`btn-solo-${k}`)?.classList.toggle('on', layerSolo === k);
  });

  const layersMod = holo.kern !== 'preset' || holo.periferie !== 'preset' || holo.horizon !== 'preset';
  document.querySelector('[data-tab="lagen"]')?.classList.toggle('modified', layersMod);

  selMixForm.value = mixer.secondForm;
  selMixMode.value = mixer.mixMode;
  slMixW.value = String(mixer.mixWeight); valMixW.textContent = Math.round(mixer.mixWeight * 100) + '%';
  selMixPalet.value = mixer.paletteSource;
  selMixMotion.value = mixer.motionLaw;
  selMixField.value = mixer.fieldSource;
  const mathMod = math.symOverride >= 3 || Math.abs(math.curvature) > 0.02 || Math.abs(math.phi - MATH_DEFAULTS.phi) > 0.01 || mixer.secondForm !== 'geen';
  document.querySelector('[data-tab="wiskunde"]')?.classList.toggle('modified', mathMod);

  if (!customA) {
    selA.value = String(actieveVersie.id === 'kosmos24' ? kiesKosmosPaar(kosmosIdx).a : (actieveVersie.yantraA || 1));
    selB.value = String(actieveVersie.id === 'kosmos24' ? kiesKosmosPaar(kosmosIdx).b : (actieveVersie.yantraB || 12));
  }

  updateMathUI();
  updateSpaceUI();
  updateFxUI();
}

// =========================================================================
// RAF LOOP & DIRECTE INVALIDATIE (ook in pauze of ?t=!)
// =========================================================================
let renderPending = false;
function requestRender() {
  if (singleFrameMode || !loopRunning) {
    if (!renderPending) {
      renderPending = true;
      requestAnimationFrame(() => {
        renderPending = false;
        stepCamTween(performance.now());
        tekenFrame(elapsed, 0.016);
      });
    }
  }
}

function ensureLoopRunning() {
  if (singleFrameMode || loopRunning) return;
  loopRunning = true;
  lastNow = 0;
  raf = requestAnimationFrame(loop);
}

function loop(now) {
  if (document.hidden) {
    lastNow = now;
    raf = requestAnimationFrame(loop);
    return;
  }
  if (!lastNow) lastNow = now;
  const dt = Math.max(0, Math.min((now - lastNow) * 0.001, 0.25));
  lastNow = now;
  lastDt = dt;

  stepCamTween(now);

  if (!paused) {
    elapsed += dt * ambientBridge.tempoFactor();
  }

  tekenFrame(elapsed, dt);

  if (!beeldSent) {
    beeldSent = true;
    window.__TAURI_INTERNALS__.invoke('opening_beeld').catch(() => {});
  }

  if (!holdLoop && !doneSent && elapsed >= actieveVersie.duur) {
    doneSent = true;
    metrics.done = true;
    setPhase('done');
    loopRunning = false;
    window.__TAURI_INTERNALS__.invoke('opening_klaar').catch(() => {});
    return;
  }

  raf = requestAnimationFrame(loop);
}

async function start() {
  initStudioUI();
  configureerVersie(actieveVersie, { reset: true, applyWorldDefaults: true });
  try { await document.fonts.load('400 32px Bodoni'); } catch {}

  const fixedT = params.has('t') ? parseFloat(params.get('t')) : NaN;
  if (Number.isFinite(fixedT)) {
    singleFrameMode = true;
    const eff = resolveEffectiveLayers(actieveVersie);
    const th = bepaalHorizonBestand(eff.horizon);
    await Promise.all([
      eff.horizon === 'schilderij' ? laadSchilderij() : Promise.resolve(),
      th ? laadThangka(th) : Promise.resolve(),
    ]);
    elapsed = fixedT;
    tekenFrame(elapsed, 0.016);
    metrics.rendered = true;
    window.__TAURI_INTERNALS__.invoke('opening_beeld').catch(() => {});
    return;
  }

  if (reduced && !isStudio) {
    elapsed = actieveVersie.duur * 0.82;
    tekenFrame(elapsed, 0.016);
    window.__TAURI_INTERNALS__.invoke('opening_beeld').catch(() => {});
    setTimeout(() => {
      metrics.done = true;
      window.__TAURI_INTERNALS__.invoke('opening_klaar').catch(() => {});
    }, 1800);
    return;
  }

  ensureLoopRunning();
}

window.addEventListener('beforeunload', () => {
  cancelAnimationFrame(raf);
  ambientBridge.destroy();
  renderer?.destroy();
});

start();
