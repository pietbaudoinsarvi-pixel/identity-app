"use strict";

(() => {
  const TOKEN = document.querySelector('meta[name="openos-token"]')?.content || "";
  const REDUCED_MOTION = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const IS_TOUCH = window.matchMedia("(pointer: coarse)").matches;
  const SA_HZ = 136.10;

  const state = {
    mode: "punt", // "punt" | "kosmos" | "stilte"
    zicht: "prive",
    zichtSeq: 0,
    kosmos: null,
    beleid: null,
    soorten: [],
    actiefSpoor: null,
    hoverDomein: null,
    muisX: 0,
    muisY: 0,
    ws: null,
    wsRetryMs: 1000,
    kosmosPlaten: [],
    holdStart: 0,
    holdTimer: null,
    snedePulse: 0,
    wheelAcc: 0,
    lokaalStop: false,
  };

  const elCanvas = document.getElementById("plaat");
  const ctx = elCanvas.getContext("2d");
  const elForm = document.getElementById("snede-form");
  const elInvoer = document.getElementById("invoer");
  const elFluister = document.getElementById("fluister");
  const elDagstaat = document.getElementById("dagstaat-strook");
  const elPaneel = document.getElementById("paneel");
  const elPaneelZegel = document.getElementById("paneel-zegel");
  const elPaneelTitel = document.getElementById("paneel-titel");
  const elPaneelSub = document.getElementById("paneel-sub");
  const elPaneelInhoud = document.getElementById("paneel-inhoud");
  const elKnopZicht = document.getElementById("knop-zicht");
  const elKnopSluit = document.getElementById("knop-sluit");
  const elStemvork = document.getElementById("stemvork");
  const elFavicon = document.getElementById("favicon");

  if (!IS_TOUCH) elInvoer.focus();

  function fluister(tekst) {
    elFluister.textContent = tekst || "";
  }

  function nieuwOpId() {
    if (window.crypto?.randomUUID) return window.crypto.randomUUID();
    return `op-${Date.now()}-${Math.random().toString(16).slice(2)}`;
  }

  function clearNode(node) {
    while (node.firstChild) node.removeChild(node.firstChild);
  }

  function el(tag, cls, text) {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text !== undefined && text !== null) n.textContent = String(text);
    return n;
  }

  function isStopActief() {
    return Boolean(state.lokaalStop || state.beleid?.stop);
  }

  // ---------- HTTP + WebSocket met per-Zicht beveiliging en verouderde-respons-filter ----------
  async function api(method, path, body) {
    const headers = {
      "X-OpenOS-Token": TOKEN,
      "X-OpenOS-Zicht": state.zicht,
    };
    if (body !== undefined) headers["Content-Type"] = "application/json";
    const resp = await fetch(path, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) throw new Error(data.fout || `HTTP ${resp.status}`);
    return data;
  }

  function verbindWs() {
    if (state.ws) {
      try { state.ws.close(); } catch (_) {}
      state.ws = null;
    }
    const seq = state.zichtSeq;
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${proto}//${location.host}/v1/events?token=${encodeURIComponent(TOKEN)}&zicht=${encodeURIComponent(state.zicht)}`;
    const ws = new WebSocket(url);
    ws.onopen = () => { state.wsRetryMs = 1000; };
    ws.onmessage = () => {
      if (seq === state.zichtSeq) verversKosmos();
    };
    ws.onclose = () => {
      if (state.ws === ws && seq === state.zichtSeq) {
        const wacht = state.wsRetryMs;
        state.wsRetryMs = Math.min(15000, state.wsRetryMs * 2);
        setTimeout(() => {
          if (seq === state.zichtSeq) verbindWs();
        }, wacht);
      }
    };
    state.ws = ws;
  }

  async function verversKosmos() {
    const seq = state.zichtSeq;
    try {
      const data = await api("GET", `/v1/kosmos?sa_hz=${SA_HZ}`);
      if (seq !== state.zichtSeq) return; // Verwerp verouderd antwoord na Zicht-wissel (Astra)
      state.kosmos = data.kosmos;
      state.beleid = data.beleid;
      state.lokaalStop = Boolean(data.beleid?.stop);
      state.soorten = data.soorten || [];
      elKnopZicht.textContent = `Zicht: ${state.zicht}`;
      updateDagstaatStrook();
      updateFavicon(state.kosmos?.wortel);

      const stilte = state.mode === "stilte";
      const gestopt = isStopActief();
      klankMotor.updateStemmen(
        stilte || gestopt ? [] : (state.kosmos?.wortel?.stemmen || []),
        gestopt,
        stilte
      );

      if (gestopt) {
        fluister("STOP actief. Ctrl+. of /verder heft op.");
      } else if (state.zicht.startsWith("muur:")) {
        fluister(`Achter de Muur (${state.zicht.slice(5)})`);
      } else if (!elFluister.textContent) {
        fluister("");
      }
    } catch (e) {
      fluister(e.message);
    }
  }

  // ---------- Gestemde 136.10 Hz Tanpura + Echte Zwevingsparen (Opus Ronde 2 & 5) ----------
  const klankMotor = (() => {
    let ac = null;
    let masterGain = null;
    let soundBus = null;
    let droneGain = null;
    let periodicWave = null;
    let pluckTimer = null;
    let actief = false;
    let snaarIdx = 0;
    const gatStemmen = new Map(); // plek -> { oscPure, oscDet, gain }

    // Organisch 4.8s ritme: Pa (1.0s) . Sa (1.0s) . Sa (1.0s) . Kharaj Sa (1.8s rust)
    const cyclus = [
      { freq: SA_HZ * 0.75, wachtMs: 1000 }, // Pa mandra 102.08 Hz
      { freq: SA_HZ,        wachtMs: 1000 }, // Sa 136.10 Hz (0.0 cent)
      { freq: SA_HZ,        wachtMs: 1000 }, // Sa 136.10 Hz (0.0 cent exact)
      { freq: SA_HZ * 0.5,  wachtMs: 1800 }, // Kharaj Sa 68.05 Hz + adempauze
    ];

    function initAudio() {
      if (ac) return;
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      ac = new AudioCtx();

      const lp = ac.createBiquadFilter();
      lp.type = "lowpass";
      lp.frequency.value = 4000;

      masterGain = ac.createGain();
      masterGain.gain.value = 1.0;

      soundBus = ac.createGain();
      soundBus.gain.value = 1.0;

      droneGain = ac.createGain();
      droneGain.gain.value = 0.03; // -30 dBFS

      droneGain.connect(soundBus);
      soundBus.connect(lp);
      lp.connect(masterGain);
      masterGain.connect(ac.destination);

      const real = new Float32Array(21);
      const imag = new Float32Array(21);
      for (let n = 1; n <= 20; n++) imag[n] = 1 / Math.pow(n, 0.8);
      periodicWave = ac.createPeriodicWave(real, imag);
    }

    function planVolgendeTokkel() {
      clearTimeout(pluckTimer);
      if (!ac || !actief || document.hidden || isStopActief()) return;
      const stap = cyclus[snaarIdx % cyclus.length];
      snaarIdx++;
      const now = ac.currentTime;

      const osc = ac.createOscillator();
      osc.setPeriodicWave(periodicWave);
      osc.frequency.setValueAtTime(stap.freq, now);

      // Echte jivari-bloei: parallelle zachte bas + zwevende bandpassformant (Q = 6.5, 800 -> 3000 Hz)
      const bodyLp = ac.createBiquadFilter();
      bodyLp.type = "lowpass";
      bodyLp.frequency.setValueAtTime(950, now);

      const jivari = ac.createBiquadFilter();
      jivari.type = "bandpass";
      jivari.Q.value = 6.5;
      jivari.frequency.setValueAtTime(800, now);
      jivari.frequency.exponentialRampToValueAtTime(3000, now + 1.1);
      jivari.frequency.exponentialRampToValueAtTime(1100, now + 2.6);

      const jivGain = ac.createGain();
      jivGain.gain.value = 0.42;

      const env = ac.createGain();
      env.gain.setValueAtTime(0.0001, now);
      env.gain.linearRampToValueAtTime(0.32, now + 0.008);
      env.gain.exponentialRampToValueAtTime(0.0005, now + 4.4);

      osc.connect(bodyLp);
      bodyLp.connect(env);
      osc.connect(jivari);
      jivari.connect(jivGain);
      jivGain.connect(env);
      env.connect(droneGain);

      osc.start(now);
      osc.stop(now + 4.5);

      const jitter = (Math.random() - 0.5) * 60;
      pluckTimer = setTimeout(planVolgendeTokkel, Math.max(400, stap.wachtMs + jitter));
    }

    function start() {
      initAudio();
      if (!ac) return;
      if (ac.state === "suspended") ac.resume();
      actief = true;
      localStorage.setItem("openos_drone", "1");
      elStemvork.setAttribute("aria-pressed", "true");
      masterGain.gain.setTargetAtTime(1.0, ac.currentTime, 0.25);
      planVolgendeTokkel();
      updateStemmen(
        state.mode === "stilte" || isStopActief()
          ? []
          : (state.kosmos?.wortel?.stemmen || []),
        isStopActief(),
        state.mode === "stilte"
      );
    }

    function stop() {
      actief = false;
      localStorage.setItem("openos_drone", "0");
      elStemvork.setAttribute("aria-pressed", "false");
      clearTimeout(pluckTimer);
      if (ac && masterGain) {
        masterGain.gain.setTargetAtTime(0.0001, ac.currentTime, 0.15);
      }
      doofAlleStemmen(false);
    }

    // `oplossen = true` alleen wanneer een Gat werkelijk sluit (nooit bij STOP of Stilte!)
    function doofAlleStemmen(oplossen) {
      if (!ac) return;
      const now = ac.currentTime;
      for (const [plek, v] of Array.from(gatStemmen.entries())) {
        if (oplossen) {
          v.oscDet.detune.setTargetAtTime(0, now, 0.6);
          v.gain.gain.setTargetAtTime(0.0001, now + 2.0, 1.2);
          setTimeout(() => { try { v.oscPure.stop(); v.oscDet.stop(); } catch (_) {} }, 6200);
        } else {
          v.gain.gain.setTargetAtTime(0.0001, now, 0.15);
          setTimeout(() => { try { v.oscPure.stop(); v.oscDet.stop(); } catch (_) {} }, 900);
        }
        gatStemmen.delete(plek);
      }
    }

    function updateStemmen(stemmen, isStop, isStilte) {
      if (!ac || !actief) return;
      const now = ac.currentTime;
      if (isStop) {
        clearTimeout(pluckTimer);
        masterGain.gain.setTargetAtTime(0.0001, now, 0.12);
        doofAlleStemmen(false); // Geen valse oplossing bij STOP!
        return;
      }
      masterGain.gain.setTargetAtTime(document.hidden ? 0.0001 : 1.0, now, 0.2);
      if (!pluckTimer && !document.hidden) planVolgendeTokkel();

      if (isStilte) {
        doofAlleStemmen(false); // Stilte zwijgt zonder valse oplossing
        return;
      }

      const gewenst = new Map();
      for (const s of (stemmen || []).slice(0, 3)) gewenst.set(s.plek, s);

      // Werkelijk gesloten gaten: vertraag zweving tot zuivere eenklank (tau 0.6s), houd 2s, fade 4s
      for (const [plek, v] of Array.from(gatStemmen.entries())) {
        if (!gewenst.has(plek)) {
          v.oscDet.detune.setTargetAtTime(0, now, 0.6);
          v.gain.gain.setTargetAtTime(0.0001, now + 2.0, 1.2);
          setTimeout(() => { try { v.oscPure.stop(); v.oscDet.stop(); } catch (_) {} }, 6200);
          gatStemmen.delete(plek);
        }
      }

      // Open gaten: eigen zwevingspaar (zuivere harmonische + verstemde harmonische, even luid)
      for (const [plek, s] of gewenst.entries()) {
        let v = gatStemmen.get(plek);
        if (!v) {
          const oscPure = ac.createOscillator();
          const oscDet = ac.createOscillator();
          const gain = ac.createGain();
          oscPure.type = "sine";
          oscDet.type = "sine";
          oscPure.frequency.setValueAtTime(s.basis_hz, now);
          oscDet.frequency.setValueAtTime(s.basis_hz, now);
          oscDet.detune.setValueAtTime(s.cents, now);
          gain.gain.setValueAtTime(0.0001, now);
          gain.gain.setTargetAtTime(0.0055, now, 0.9);
          oscPure.connect(gain);
          oscDet.connect(gain);
          gain.connect(soundBus);
          oscPure.start(now);
          oscDet.start(now);
          v = { oscPure, oscDet, gain };
          gatStemmen.set(plek, v);
        } else {
          v.oscPure.frequency.setTargetAtTime(s.basis_hz, now, 0.25);
          v.oscDet.frequency.setTargetAtTime(s.basis_hz, now, 0.25);
          v.oscDet.detune.setTargetAtTime(s.cents, now, 0.3);
        }
      }
    }

    function duck(aan) {
      if (!ac || !soundBus) return;
      // Demt zowel drone als gat-stemmen 12 dB tijdens WAV-weergave
      soundBus.gain.setTargetAtTime(aan ? 0.25 : 1.0, ac.currentTime, 0.2);
    }

    document.addEventListener("visibilitychange", () => {
      if (!ac || !masterGain || !actief) return;
      if (document.hidden) {
        clearTimeout(pluckTimer);
        pluckTimer = null;
        masterGain.gain.setTargetAtTime(0.0001, ac.currentTime, 0.2);
      } else if (!isStopActief()) {
        masterGain.gain.setTargetAtTime(1.0, ac.currentTime, 0.25);
        planVolgendeTokkel();
      }
    });

    return {
      toggle() { actief ? stop() : start(); },
      updateStemmen,
      duck,
      noodRem() {
        clearTimeout(pluckTimer);
        pluckTimer = null;
        if (ac && masterGain) {
          masterGain.gain.setTargetAtTime(0.0001, ac.currentTime, 0.08);
          doofAlleStemmen(false);
        }
      },
    };
  })();

  // ---------- Zuivere Fresnel-zoneplaat (exacte wet r_k = R*sqrt((k+delta)/N) + 0° kerf-wrap) ----------
  function boogSegmentenZonderKerven(kerven) {
    if (!kerven || kerven.length === 0) return [[0, 360]];
    const gaten = [];
    for (const k of kerven) {
      const s = ((k.start_graden % 360) + 360) % 360;
      const w = Math.max(20, Math.min(340, k.breedte_graden || 20));
      if (s + w <= 360) {
        gaten.push([s, s + w]);
      } else {
        // P3 fix: splits kerven die over 0/360 graden heen lopen in twee stukken
        gaten.push([s, 360]);
        gaten.push([0, s + w - 360]);
      }
    }
    gaten.sort((a, b) => a[0] - b[0]);
    const uit = [];
    let cur = 0;
    for (const [s, e] of gaten) {
      if (s > cur) uit.push([cur, Math.min(360, s)]);
      cur = Math.max(cur, e);
    }
    if (cur < 360) uit.push([cur, 360]);
    return uit.length ? uit : [[0, 300]];
  }

  function zichtbareZoneCap(N, R, dpr) {
    return Math.min(N, Math.min(24, Math.max(1, Math.floor((R * dpr) / 3))));
  }

  function maakFresnelSvg(beeld, maat, titel) {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", `0 0 ${maat} ${maat}`);
    svg.setAttribute("width", String(maat));
    svg.setAttribute("height", String(maat));
    const t = document.createElementNS(ns, "title");
    t.textContent = titel || "OpenOS zoneplaat";
    svg.appendChild(t);

    if (!beeld) return svg;
    const cx = maat / 2;
    const cy = maat / 2;
    const R = maat * 0.44;
    const dpr = window.devicePixelRatio || 1;
    const N = Math.max(1, beeld.zones?.length || 3);
    const nZicht = zichtbareZoneCap(N, R, dpr);
    const delta = beeld.delta || 0;

    // Exacte Fresnel-wet: r_k = R * sqrt((k + delta) / N), k = 0..nZicht-1
    let d = "";
    for (let k = 0; k < nZicht; k++) {
      const z = beeld.zones[k];
      if (!z || !z.fase) continue;
      const rIn = R * Math.sqrt((k + delta) / N);
      const rOut = k + 1 < N ? R * Math.sqrt((k + 1 + delta) / N) : R;
      if (rOut - rIn < 0.6) continue;
      d += `M ${(cx + rOut).toFixed(2)} ${cy} A ${rOut.toFixed(2)} ${rOut.toFixed(2)} 0 1 0 ${(cx - rOut).toFixed(2)} ${cy} A ${rOut.toFixed(2)} ${rOut.toFixed(2)} 0 1 0 ${(cx + rOut).toFixed(2)} ${cy} `;
      if (rIn > 0.5) {
        d += `M ${(cx + rIn).toFixed(2)} ${cy} A ${rIn.toFixed(2)} ${rIn.toFixed(2)} 0 1 1 ${(cx - rIn).toFixed(2)} ${cy} A ${rIn.toFixed(2)} ${rIn.toFixed(2)} 0 1 1 ${(cx + rIn).toFixed(2)} ${cy} `;
      }
    }
    if (d) {
      const path = document.createElementNS(ns, "path");
      path.setAttribute("d", d);
      path.setAttribute("fill", "currentColor");
      path.setAttribute("fill-opacity", "0.16");
      path.setAttribute("fill-rule", "evenodd");
      svg.appendChild(path);
    }

    if (nZicht < N) {
      const rOut = R;
      const rIn = R * Math.sqrt((nZicht + delta) / N);
      const rest = document.createElementNS(ns, "circle");
      rest.setAttribute("cx", String(cx));
      rest.setAttribute("cy", String(cy));
      rest.setAttribute("r", ((rIn + rOut) / 2).toFixed(2));
      rest.setAttribute("fill", "none");
      rest.setAttribute("stroke", "currentColor");
      rest.setAttribute("stroke-opacity", "0.18");
      rest.setAttribute("stroke-width", Math.max(0.8, rOut - rIn).toFixed(2));
      svg.appendChild(rest);
    }

    const segs = boogSegmentenZonderKerven(beeld.kerven);
    const stralen = beeld.rand === "dubbel" ? [R, R - 2.2] : [R];
    for (const r of stralen) {
      for (const [a0, a1] of segs) {
        if (a1 - a0 >= 359.5) {
          const c = document.createElementNS(ns, "circle");
          c.setAttribute("cx", String(cx));
          c.setAttribute("cy", String(cy));
          c.setAttribute("r", r.toFixed(2));
          c.setAttribute("fill", "none");
          c.setAttribute("stroke", "currentColor");
          c.setAttribute("stroke-width", "1");
          svg.appendChild(c);
        } else {
          const rad0 = ((a0 - 90) * Math.PI) / 180;
          const rad1 = ((a1 - 90) * Math.PI) / 180;
          const x0 = cx + r * Math.cos(rad0);
          const y0 = cy + r * Math.sin(rad0);
          const x1 = cx + r * Math.cos(rad1);
          const y1 = cy + r * Math.sin(rad1);
          const large = a1 - a0 > 180 ? 1 : 0;
          const arc = document.createElementNS(ns, "path");
          arc.setAttribute("d", `M ${x0.toFixed(2)} ${y0.toFixed(2)} A ${r.toFixed(2)} ${r.toFixed(2)} 0 ${large} 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`);
          arc.setAttribute("fill", "none");
          arc.setAttribute("stroke", "currentColor");
          arc.setAttribute("stroke-width", "1");
          svg.appendChild(arc);
        }
      }
    }

    const dot = document.createElementNS(ns, "circle");
    dot.setAttribute("cx", String(cx));
    dot.setAttribute("cy", String(cy));
    dot.setAttribute("r", String(Math.max(2, maat * 0.08)));
    if (beeld.punt?.gevuld) {
      dot.setAttribute("fill", beeld.punt.kleur || "currentColor");
    } else {
      dot.setAttribute("fill", "none");
      dot.setAttribute("stroke", beeld.punt?.kleur || "currentColor");
      dot.setAttribute("stroke-width", "1.2");
    }
    svg.appendChild(dot);
    return svg;
  }

  function updateFavicon(wortel) {
    if (!wortel || !elFavicon) return;
    const svg = maakFresnelSvg(wortel, 16, "Identity");
    svg.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    svg.setAttribute("style", "color:#ece6dc;background:#06070a");
    const serialized = new XMLSerializer().serializeToString(svg);
    elFavicon.href = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(serialized)}`;
  }

  function tekenFresnelCanvas(c, beeld, cx, cy, R, dpr, adem, dichtheidBeperkt, fgColor, parallaxX, parallaxY) {
    if (!beeld) return;
    const N = Math.max(1, beeld.zones?.length || 3);
    const maxN = dichtheidBeperkt ? 5 : N;
    const nZicht = zichtbareZoneCap(maxN, R, dpr);
    const delta = beeld.delta || 0;

    c.save();
    // Gevulde even-odd Fresnel-zones (exacte wet r_k = R * sqrt((k+delta)/N), strikt binnen R)
    for (let k = 0; k < nZicht; k++) {
      const z = beeld.zones[k];
      const depth = (k + 1) / nZicht;
      const px = cx + parallaxX * depth;
      const py = cy + parallaxY * depth;
      const rIn = R * Math.sqrt((k + delta) / N);
      const rOut = k + 1 < N ? Math.min(R, R * Math.sqrt((k + 1 + delta) / N)) : R;

      if (z && z.fase && rOut - rIn >= 0.8) {
        c.beginPath();
        c.arc(px, py, rOut, 0, Math.PI * 2, false);
        if (rIn > 0.5) c.arc(px, py, rIn, 0, Math.PI * 2, true);
        c.fillStyle = fgColor;
        c.globalAlpha = 0.085;
        c.fill("evenodd");
      }

      c.beginPath();
      c.arc(px, py, Math.max(1.5, Math.round(rIn) + 0.5), 0, Math.PI * 2);
      c.strokeStyle = fgColor;
      c.lineWidth = z && z.fase ? 1.0 : 0.55;
      c.globalAlpha = z && z.fase ? 0.34 : 0.13;
      c.stroke();
    }

    if (nZicht < N) {
      c.beginPath();
      c.arc(cx, cy, Math.round(R * 0.96) + 0.5, 0, Math.PI * 2);
      c.strokeStyle = fgColor;
      c.lineWidth = 1;
      c.globalAlpha = 0.25;
      c.stroke();
    }

    // Hoofdrand (enkel of dubbel) met exacte 360°-wrap kerven
    const segs = boogSegmentenZonderKerven(beeld.kerven);
    const stralen = beeld.rand === "dubbel" ? [R, R - 4] : [R];
    c.globalAlpha = isStopActief() ? 0.95 : 0.85;
    c.strokeStyle = fgColor;
    c.lineWidth = isStopActief() ? 1.8 : 1.15;
    for (const rRaw of stralen) {
      const r = Math.round(rRaw) + 0.5;
      for (const [a0, a1] of segs) {
        c.beginPath();
        c.arc(cx, cy, r, ((a0 - 90) * Math.PI) / 180, ((a1 - 90) * Math.PI) / 180);
        c.stroke();
      }
    }

    // Drie subtiele kompasmerktekens op 9, 12 en 3 uur
    if (R >= 70) {
      c.globalAlpha = 0.42;
      for (const deg of [270, 0, 90]) {
        const rad = ((deg - 90) * Math.PI) / 180;
        c.beginPath();
        c.moveTo(cx + (R - 5) * Math.cos(rad), cy + (R - 5) * Math.sin(rad));
        c.lineTo(cx + (R + 4) * Math.cos(rad), cy + (R + 4) * Math.sin(rad));
        c.stroke();
      }
    }

    // Centrale punt
    const dotR = Math.max(2.5, Math.min(8, R * 0.045) * (1 + adem * 0.16));
    c.globalAlpha = 1;
    c.beginPath();
    c.arc(cx, cy, dotR, 0, Math.PI * 2);
    const puntKleur = beeld.punt?.kleur || fgColor;
    if (beeld.punt?.gevuld) {
      c.fillStyle = puntKleur;
      c.fill();
    } else {
      c.strokeStyle = puntKleur;
      c.lineWidth = 1.5;
      c.stroke();
    }
    c.restore();
  }

  function tekenFrame(ts) {
    const rect = elCanvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(100, Math.floor(rect.width * dpr));
    const h = Math.max(100, Math.floor(rect.height * dpr));
    if (elCanvas.width !== w || elCanvas.height !== h) {
      elCanvas.width = w;
      elCanvas.height = h;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cw = rect.width;
    const ch = rect.height;
    ctx.clearRect(0, 0, cw, ch);

    const fg = getComputedStyle(document.body).getPropertyValue("--fg").trim() || "#ece6dc";
    const adem = REDUCED_MOTION || isStopActief() ? 0 : Math.sin(ts * 0.00131);
    const px = REDUCED_MOTION ? 0 : state.muisX * 2.0;
    const py = REDUCED_MOTION ? 0 : state.muisY * 2.0;

    if (state.mode === "kosmos" && state.kosmos) {
      tekenKosmos(cw, ch, dpr, adem, fg, px, py);
    } else {
      const wortel = state.kosmos?.wortel || {
        zones: [{ n: 1, fase: true }, { n: 2, fase: false }, { n: 3, fase: true }],
        delta: 0.2,
        punt: { gevuld: false, kleur: null },
        rand: state.zicht.startsWith("muur:") ? "dubbel" : "enkel",
        kerven: [],
      };
      const R = Math.min(cw, ch) * (isStopActief() ? 0.24 : 0.38);
      tekenFresnelCanvas(ctx, wortel, cw / 2, ch / 2, R, dpr, adem, false, fg, px, py);

      // Visuele terugkoppeling van een pas gemaakte Snede: een ring die uit het punt groeit
      if (state.snedePulse > 0) {
        const dt = (ts - state.snedePulse) / 650;
        if (dt >= 1) {
          state.snedePulse = 0;
        } else {
          ctx.save();
          ctx.beginPath();
          ctx.arc(cw / 2, ch / 2, 4 + R * dt, 0, Math.PI * 2);
          ctx.strokeStyle = fg;
          ctx.globalAlpha = (1 - dt) * 0.65;
          ctx.lineWidth = 1.2;
          ctx.stroke();
          ctx.restore();
        }
      }

      // Visuele vulring tijdens 600ms STOP-hold (Opus)
      if (state.holdStart > 0) {
        const p = Math.min(1, (performance.now() - state.holdStart) / 600);
        ctx.save();
        ctx.beginPath();
        ctx.arc(cw / 2, ch / 2, R + 8, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * p);
        ctx.strokeStyle = fg;
        ctx.globalAlpha = 0.85;
        ctx.lineWidth = 2;
        ctx.stroke();
        ctx.restore();
      }
    }
    requestAnimationFrame(tekenFrame);
  }

  function tekenKosmos(cw, ch, dpr, adem, fg, px, py) {
    const soorten = state.soorten;
    const prive = soorten.filter((s) => s.klasse !== "muur");
    const muren = soorten.filter((s) => s.klasse === "muur");
    const muurX = cw * 0.76;

    // Verticale Muur-scheidingslijn (gewicht reageert subtiel op actief Muur-zicht)
    ctx.save();
    ctx.strokeStyle = fg;
    ctx.globalAlpha = state.zicht.startsWith("muur:") ? 0.78 : 0.42;
    ctx.lineWidth = state.zicht.startsWith("muur:") ? 1.6 : 1;
    ctx.beginPath();
    ctx.moveTo(Math.round(muurX) + 0.5, 22);
    ctx.lineTo(Math.round(muurX) + 0.5, ch - 22);
    ctx.stroke();
    ctx.restore();

    const platen = [];
    const ringCx = cw * 0.35;
    const ringCy = ch * 0.5;
    const ringR = Math.min(cw * 0.25, ch * 0.36);
    const maxNietOverlap =
      prive.length > 1 ? ringR * Math.sin(Math.PI / prive.length) * 0.86 : 44;
    const plaatR = Math.max(18, Math.min(42, maxNietOverlap));

    prive.forEach((s, i) => {
      const ang = (i / Math.max(1, prive.length)) * Math.PI * 2 - Math.PI / 2;
      platen.push({
        soort: s,
        ang,
        x: ringCx + Math.cos(ang) * ringR,
        y: ringCy + Math.sin(ang) * ringR,
        r: plaatR,
        beeld: state.kosmos.domeinen?.[s.id] || state.kosmos.wortel,
      });
    });

    muren.forEach((s, i) => {
      const y = ch * (0.46 + (i * 0.26) / Math.max(1, muren.length));
      platen.push({
        soort: s,
        ang: null,
        x: cw * 0.88,
        y,
        r: Math.min(40, plaatR * 1.15),
        beeld: state.kosmos.domeinen?.[s.id] || state.kosmos.stille_muur,
      });
    });

    // Echte optische moiré: trek platen met gedeelde herkomstlinks ~30% in overlap (Opus)
    const links = state.kosmos.herkomstlinks || [];
    if (links.length > 0 && prive.length > 1) {
      const actiefMetKinderen = platen.filter(
        (p) => p.soort.klasse !== "muur" && (p.beeld?.zichtbare_kinderen || 0) > 0
      );
      if (actiefMetKinderen.length >= 2) {
        const a = actiefMetKinderen[0];
        const b = actiefMetKinderen[1];
        const dx = b.x - a.x;
        const dy = b.y - a.y;
        const dist = Math.hypot(dx, dy);
        const doelDist = a.r * 1.4; // ~30% overlap -> echte difference-moirébanden!
        if (dist > doelDist && dist > 1) {
          const shift = (dist - doelDist) * 0.5;
          a.x += (dx / dist) * shift;
          a.y += (dy / dist) * shift;
          b.x -= (dx / dist) * shift;
          b.y -= (dy / dist) * shift;
        }
      }
    }
    state.kosmosPlaten = platen;

    ctx.save();
    ctx.globalCompositeOperation = "difference";
    for (const p of platen) {
      const isFocus = state.hoverDomein === p.soort.id;
      const heeftGat = (p.beeld?.kerven?.length || 0) > 0;
      tekenFresnelCanvas(
        ctx,
        p.beeld,
        p.x,
        p.y,
        p.r,
        dpr,
        isFocus ? adem : 0,
        !(isFocus || heeftGat),
        fg,
        isFocus ? px : 0,
        isFocus ? py : 0
      );
    }
    ctx.restore();

    // Rustige domeinlabels langs elke plaat (goud bij focus, gedempt krijt in rust)
    const accent = getComputedStyle(document.body).getPropertyValue("--accent").trim() || "#f5d68f";
    ctx.save();
    ctx.font = '11px "Segoe UI", system-ui, sans-serif';
    ctx.textBaseline = "middle";
    for (const p of platen) {
      const isFocus = state.hoverDomein === p.soort.id;
      ctx.fillStyle = isFocus ? accent : fg;
      ctx.globalAlpha = isFocus ? 0.96 : 0.62;
      if (p.ang === null) {
        ctx.textAlign = "center";
        ctx.fillText(p.soort.naam, p.x, p.y + p.r + 15);
      } else {
        const lx = p.x + Math.cos(p.ang) * (p.r + 14);
        const ly = p.y + Math.sin(p.ang) * (p.r + 14);
        const cosA = Math.cos(p.ang);
        ctx.textAlign = cosA > 0.25 ? "left" : cosA < -0.25 ? "right" : "center";
        ctx.fillText(p.soort.naam, lx, ly);
      }
    }
    ctx.restore();

    for (const p of platen) {
      if (state.hoverDomein === p.soort.id) {
        ctx.save();
        ctx.fillStyle = fg;
        ctx.font = '12px "Segoe UI", system-ui, sans-serif';
        ctx.textAlign = "center";
        ctx.fillText(p.soort.naam, p.x, p.y + p.r + 16);
        ctx.restore();
      }
    }
  }

  function updateDagstaatStrook() {
    clearNode(elDagstaat);
    const d = state.kosmos?.dagstaat;
    if (!d || state.mode !== "kosmos") {
      elDagstaat.hidden = true;
      return;
    }
    elDagstaat.hidden = false;

    const hexBox = el("div", "hex-lijnen");
    for (const yang of d.hexagram_lijnen || []) {
      hexBox.appendChild(el("div", `hex-lijn ${yang ? "yang" : "yin"}`));
    }
    elDagstaat.appendChild(hexBox);

    const tekstBox = el("div");
    tekstBox.appendChild(el("div", "kaart-titel", `#${d.king_wen_nr} ${d.king_wen_naam}`));
    tekstBox.appendChild(
      el("div", "kaart-meta", `${d.doorslag} · ${d.verschil} · ${d.wanneer}`)
    );
    elDagstaat.appendChild(tekstBox);
  }

  // ---------- Slimme schema-formulierparser (Sol 12-domeinen audit) ----------
  function parseVeldWaarde(veld, raw) {
    const trimmed = raw.trim();
    if (!trimmed) return { leeg: true };
    if (veld.soort === "getal") {
      const n = Number(trimmed);
      if (!Number.isFinite(n)) return { fout: `${veld.label}: verwacht een getal.` };
      return { waarde: n };
    }
    if (veld.soort === "json") {
      if (trimmed === "true") return { waarde: true };
      if (trimmed === "false") return { waarde: false };
      try {
        return { waarde: JSON.parse(trimmed) };
      } catch (_) {
        return { fout: `${veld.label}: ongeldige JSON.` };
      }
    }
    if (veld.soort === "lijst") {
      if (trimmed.startsWith("[")) {
        try {
          const arr = JSON.parse(trimmed);
          if (Array.isArray(arr)) return { waarde: arr };
        } catch (_) {
          return { fout: `${veld.label}: ongeldige JSON-lijst.` };
        }
      }
      const delen = trimmed.split(",").map((x) => x.trim()).filter(Boolean);
      const alleGetallen = delen.length > 0 && delen.every((x) => /^-?\d+(\.\d+)?$/.test(x));
      return { waarde: alleGetallen ? delen.map(Number) : delen };
    }
    if (veld.soort === "keuze") {
      if (trimmed === "true") return { waarde: true };
      if (trimmed === "false") return { waarde: false };
      return { waarde: trimmed };
    }
    return { waarde: trimmed };
  }

  function maakKaartKnop(beeld, titel, meta, onClick) {
    const kaart = el("button", "kaart");
    kaart.type = "button";
    kaart.appendChild(maakFresnelSvg(beeld, 28, titel));
    const body = el("div", "kaart-body");
    body.appendChild(el("div", "kaart-titel", titel));
    body.appendChild(el("div", "kaart-meta", meta));
    kaart.appendChild(body);
    kaart.onclick = onClick;
    return kaart;
  }

  // ---------- Generieke schuiflaag (0 domeinspecifieke JS) ----------
  function sluitPaneel() {
    elPaneel.hidden = true;
    state.actiefSpoor = null;
    if (!IS_TOUCH) elInvoer.focus();
  }

  function openPaneelKop(beeld, titel, sub) {
    clearNode(elPaneelZegel);
    elPaneelZegel.appendChild(maakFresnelSvg(beeld || state.kosmos?.wortel, 40, titel));
    elPaneelTitel.textContent = titel;
    elPaneelSub.textContent = sub;
    elKnopZicht.textContent = `Zicht: ${state.zicht}`;
    elPaneel.hidden = false;
    elPaneelInhoud.scrollTop = 0;
  }

  async function openRichting(richting) {
    try {
      const lijst = state.soorten.filter((s) => s.richting === richting);
      const atomen = await api("GET", "/v1/atomen?limiet=60");
      const namen = { bron: "Bron", mandaat: "Mandaat", gevolg: "Gevolg", midden: "Maken" };
      openPaneelKop(state.kosmos?.wortel, namen[richting] || richting, `${lijst.length} soorten`);
      clearNode(elPaneelInhoud);

      elPaneelInhoud.appendChild(el("div", "sectie-kop", "Soorten"));
      for (const s of lijst) {
        const b = state.kosmos?.domeinen?.[s.id];
        elPaneelInhoud.appendChild(
          maakKaartKnop(b, s.naam, `${s.korte_zin} (${s.klasse})`, () => openSoortWerkvlak(s))
        );
      }

      const vanRichting = atomen.filter((a) => lijst.some((s) => s.id === a.envelop.soort_id));
      if (vanRichting.length > 0) {
        elPaneelInhoud.appendChild(el("div", "sectie-kop", "Recent"));
        for (const a of vanRichting.slice(0, 12)) {
          elPaneelInhoud.appendChild(
            maakKaartKnop(
              a.beeld,
              a.envelop.titel,
              `${a.envelop.soort_id} · ${a.envelop.stand} · ${a.samenvatting}`,
              () => openAtoomDetail(a.envelop.spoor_id)
            )
          );
        }
      }
    } catch (e) {
      fluister(e.message);
    }
  }

  async function openSoortWerkvlak(soortMeta) {
    const beeld = state.kosmos?.domeinen?.[soortMeta.id];
    openPaneelKop(beeld, soortMeta.naam, `${soortMeta.korte_zin} · klasse: ${soortMeta.klasse}`);
    clearNode(elPaneelInhoud);

    // P1/Fable: toon geen Muur-formulier buiten een Muur-zicht (voorkomt gegarandeerde 403)
    if (soortMeta.klasse === "muur" && !state.zicht.startsWith("muur:")) {
      elPaneelInhoud.appendChild(
        el("p", "kaart-meta", "Dit domein leeft achter de Muur. Kies een eigen Muur-scope om het te openen.")
      );
      const scopeForm = el("form", "veld-groep");
      const scopeInp = el("input");
      scopeInp.placeholder = "Naam van de Muur-scope (bijv. klantnaam)";
      const btnOpen = el("button", "knop", "Open achter de Muur");
      btnOpen.type = "submit";
      scopeForm.append(scopeInp, btnOpen);
      scopeForm.onsubmit = async (ev) => {
        ev.preventDefault();
        const sc = scopeInp.value.trim().toLowerCase();
        if (!sc) return;
        await wisselZicht(`muur:${sc}`);
        await openSoortWerkvlak(soortMeta);
      };
      elPaneelInhoud.appendChild(scopeForm);
      return;
    }

    if (soortMeta.id === "yantra") {
      const studioBtn = el("button", "knop knop-accent", "Open Yantra Nalicht 3D Studio (Tempels, Goden, ∞D)");
      studioBtn.type = "button";
      studioBtn.onclick = openYantraNalichtStudio;
      elPaneelInhoud.appendChild(studioBtn);
    }

    elPaneelInhoud.appendChild(bouwSchemaFormulier(soortMeta, null, null));
    elPaneelInhoud.scrollTop = 0;

    try {
      const atomen = await api("GET", `/v1/atomen?soort=${encodeURIComponent(soortMeta.id)}&limiet=50`);
      if (atomen.length > 0) {
        elPaneelInhoud.appendChild(el("div", "sectie-kop", `Bestaande (${atomen.length})`));
        for (const a of atomen) {
          elPaneelInhoud.appendChild(
            maakKaartKnop(a.beeld, a.envelop.titel, `${a.envelop.stand} · ${a.samenvatting}`, () =>
              openAtoomDetail(a.envelop.spoor_id)
            )
          );
        }
      }
    } catch (e) {
      fluister(e.message);
    }
  }

  function bouwSchemaFormulier(soortMeta, spoorId, voorIngevuld) {
    const form = el("form");
    const inputs = new Map();
    const foutBox = el("div", "veld-fout");
    foutBox.hidden = true;

    const velden = soortMeta.velden && soortMeta.velden.length
      ? soortMeta.velden
      : [{ sleutel: "tekst", label: "Invoer", soort: "langetekst", verplicht: true, voorbeeld: "Schrijf een feit..." }];

    for (const v of velden) {
      const grp = el("div", "veld-groep");
      grp.appendChild(el("label", null, v.label));
      const inp = v.soort === "langetekst" || v.soort === "json" ? el("textarea") : el("input");
      if (v.soort === "getal") {
        inp.type = "number";
        inp.step = "any"; // Sol: laat decimalen zoals 136.10 toe
      }
      inp.placeholder = v.voorbeeld || "";
      if (voorIngevuld && voorIngevuld[v.sleutel] !== undefined && voorIngevuld[v.sleutel] !== null) {
        const val = voorIngevuld[v.sleutel];
        inp.value = typeof val === "object" ? JSON.stringify(val, null, 2) : String(val);
      }
      grp.appendChild(inp);
      form.appendChild(grp);
      inputs.set(v.sleutel, { veld: v, inp });
    }

    form.appendChild(foutBox);
    const balk = el("div", "knop-balk");
    const btnMaak = el("button", "knop", spoorId ? "Bewaar nieuwe versie" : "Maken");
    btnMaak.type = "submit";
    balk.appendChild(btnMaak);
    form.appendChild(balk);

    form.onsubmit = async (ev) => {
      ev.preventDefault();
      foutBox.hidden = true;
      const invoer = {};
      for (const [sleutel, { veld, inp }] of inputs.entries()) {
        const parsed = parseVeldWaarde(veld, inp.value);
        if (parsed.fout) {
          foutBox.textContent = parsed.fout;
          foutBox.hidden = false;
          return;
        }
        if (!parsed.leeg) invoer[sleutel] = parsed.waarde;
      }
      try {
        const gemaakt = await api("POST", "/v1/atomen", {
          soort_id: soortMeta.id,
          spoor_id: spoorId || undefined,
          invoer,
          op_id: nieuwOpId(),
        });
        await verversKosmos();
        await openAtoomDetail(gemaakt.envelop.spoor_id);
      } catch (e) {
        foutBox.textContent = e.message;
        foutBox.hidden = false;
      }
    };
    return form;
  }

  async function openAtoomDetail(spoorId) {
    try {
      const detail = await api("GET", `/v1/atomen/${encodeURIComponent(spoorId)}`);
      state.actiefSpoor = spoorId;
      const a = detail.atoom;
      openPaneelKop(
        a.beeld,
        a.envelop.titel,
        `${a.envelop.soort_id} · ${a.envelop.stand} · ${detail.actieve_tak} · ${detail.geschiedenis.length} versies`
      );
      clearNode(elPaneelInhoud);

      elPaneelInhoud.appendChild(el("p", null, a.samenvatting));

      const balk = el("div", "knop-balk");
      const btnUit = el("button", "knop", "Uitbrengen");
      btnUit.onclick = () => voerUitbrengenUit(spoorId);
      const btnUndo = el("button", "knop", "Terug");
      btnUndo.onclick = async () => {
        try {
          await api("POST", `/v1/atomen/${encodeURIComponent(spoorId)}/undo`, {});
          await verversKosmos();
          await openAtoomDetail(spoorId);
        } catch (e) { fluister(e.message); }
      };
      const btnRedo = el("button", "knop", "Vooruit");
      btnRedo.onclick = async () => {
        try {
          await api("POST", `/v1/atomen/${encodeURIComponent(spoorId)}/redo`, {});
          await verversKosmos();
          await openAtoomDetail(spoorId);
        } catch (e) { fluister(e.message); }
      };
      const btnAb = el("button", "knop", "A | B");
      btnAb.onclick = () => toonAbVergelijk(spoorId);
      const btnVerbind = el("button", "knop", "Verbinden");
      btnVerbind.onclick = () => toonInlineVerbinder(spoorId);

      balk.append(btnUit, btnUndo, btnRedo, btnAb, btnVerbind);
      elPaneelInhoud.appendChild(balk);

      const actieVak = el("div");
      actieVak.id = "detail-actie-vak";
      elPaneelInhoud.appendChild(actieVak);

      if (a.weergave_rijen && a.weergave_rijen.length) {
        elPaneelInhoud.appendChild(el("div", "sectie-kop", "Berekende waarden"));
        const tbl = el("table", "rij-tabel");
        for (const r of a.weergave_rijen) {
          const tr = el("tr");
          tr.appendChild(el("td", null, r.sleutel));
          tr.appendChild(el("td", null, `${r.waarde} (${r.stand})`));
          tbl.appendChild(tr);
        }
        elPaneelInhoud.appendChild(tbl);
      }

      // Schema-gedreven vervolgrevisie (geen ruwe JSON-dump meer, Opus)
      const soortMeta = state.soorten.find((s) => s.id === a.envelop.soort_id);
      if (soortMeta) {
        elPaneelInhoud.appendChild(el("div", "sectie-kop", "Herzien"));
        elPaneelInhoud.appendChild(bouwSchemaFormulier(soortMeta, spoorId, detail.lading));
      }

      if (detail.herkomstlinks && detail.herkomstlinks.length) {
        elPaneelInhoud.appendChild(el("div", "sectie-kop", "Herkomstlinks"));
        for (const l of detail.herkomstlinks) {
          elPaneelInhoud.appendChild(el("div", "kaart-meta", `${l.aard} -> ${l.doel_spoor}`));
        }
      }
    } catch (e) {
      fluister(e.message);
    }
  }

  async function toonAbVergelijk(spoorId) {
    const vak = document.getElementById("detail-actie-vak");
    if (!vak) return;
    clearNode(vak);
    try {
      const ab = await api("GET", `/v1/atomen/${encodeURIComponent(spoorId)}/ab`);
      vak.appendChild(el("div", "sectie-kop", "Vergelijk A | B"));
      const tbl = el("table", "rij-tabel");
      const r1 = el("tr");
      r1.append(el("td", null, "A (vorig)"), el("td", null, `${ab.oud.envelop.stand} · ${ab.oud.samenvatting}`));
      const r2 = el("tr");
      r2.append(el("td", null, "B (nu)"), el("td", null, `${ab.nieuw.envelop.stand} · ${ab.nieuw.samenvatting}`));
      tbl.append(r1, r2);
      vak.appendChild(tbl);
    } catch (e) {
      vak.appendChild(el("div", "kaart-meta", e.message));
    }
  }

  async function toonInlineVerbinder(spoorId) {
    const vak = document.getElementById("detail-actie-vak");
    if (!vak) return;
    clearNode(vak);
    vak.appendChild(el("div", "sectie-kop", "Verbind met bestaand spoor"));
    const grp = el("div", "veld-groep");
    const zoekInp = el("input");
    zoekInp.placeholder = "Zoek doelspoor of plak vrijgave-referentie...";
    const lijstBox = el("div");
    grp.append(zoekInp, lijstBox);
    vak.appendChild(grp);

    const koppel = async (doel) => {
      try {
        await api("POST", `/v1/atomen/${encodeURIComponent(spoorId)}/verbinden`, {
          doel_spoor: doel,
          aard: "herkomst",
          op_id: nieuwOpId(),
        });
        await verversKosmos();
        await openAtoomDetail(spoorId);
      } catch (e) { fluister(e.message); }
    };

    const verversKandidaten = async () => {
      clearNode(lijstBox);
      const q = zoekInp.value.trim();
      if (q.startsWith("vrijgave/")) {
        const b = el("button", "knop", `Koppel vrijgave ${q.slice(0, 22)}...`);
        b.onclick = () => koppel(q);
        lijstBox.appendChild(b);
        return;
      }
      try {
        const items = q
          ? (await api("GET", `/v1/zoeken?q=${encodeURIComponent(q)}&limiet=6`)).map((h) => h.atoom)
          : (await api("GET", "/v1/atomen?limiet=6"));
        for (const it of items.filter((x) => x.envelop.spoor_id !== spoorId)) {
          lijstBox.appendChild(
            maakKaartKnop(it.beeld, it.envelop.titel, it.envelop.soort_id, () => koppel(it.envelop.spoor_id))
          );
        }
      } catch (_) {}
    };

    zoekInp.oninput = verversKandidaten;
    verversKandidaten();
    zoekInp.focus();
  }

  function openYantraNalichtStudio() {
    sluitYantraNalichtStudio();
    const wrap = el("div");
    wrap.id = "nalicht-overlay";
    const sluit = el("button", "", "Terug naar Identity (Esc)");
    sluit.id = "nalicht-sluit";
    sluit.type = "button";
    sluit.onclick = sluitYantraNalichtStudio;
    const frame = el("iframe");
    frame.title = "Yantra Nalicht 3D Studio";
    frame.src = "/yantra-nalicht/?studio=1&start=1";
    wrap.append(sluit, frame);
    document.body.appendChild(wrap);
  }

  function sluitYantraNalichtStudio() {
    const oud = document.getElementById("nalicht-overlay");
    if (oud) oud.remove();
  }

  function lokaleDatumIso() {
    const d = new Date();
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, "0");
    const dag = String(d.getDate()).padStart(2, "0");
    return `${y}-${m}-${dag}`;
  }

  function openSporeBouwer() {
    openPaneelKop(
      state.kosmos?.wortel,
      "Concrete Spore-kaart",
      "Zelfstandige offline kaart zonder account, getoetst door handproof"
    );
    clearNode(elPaneelInhoud);

    const form = el("form");
    const maakVeld = (label, id, placeholder, isArea, startWaarde) => {
      const grp = el("div", "veld-groep");
      const lbl = el("label", "", label);
      lbl.htmlFor = id;
      const inp = el(isArea ? "textarea" : "input");
      inp.id = id;
      inp.placeholder = placeholder;
      if (startWaarde) inp.value = startWaarde;
      grp.append(lbl, inp);
      return { grp, inp };
    };

    const grpSoort = el("div", "veld-groep");
    const lblSoort = el("label", "", "Kaartsoort");
    lblSoort.htmlFor = "spore-soort";
    const selSoort = el("select");
    selSoort.id = "spore-soort";
    for (const [val, txt] of [
      ["meerwerkkaart", "Meerwerkkaart"],
      ["variant_offerte", "Variant-offerte"],
      ["overdrachtskaartje", "Overdrachtskaartje"],
      ["besliskaart", "Besliskaart"],
      ["wanneertje", "Wanneertje"],
    ]) {
      const o = el("option", "", txt);
      o.value = val;
      selSoort.appendChild(o);
    }
    grpSoort.append(lblSoort, selSoort);

    const fTitel = maakVeld("Titel", "spore-titel", "Bijv. Houtrot linker onderdorpel", false);
    const fVraag = maakVeld(
      "Vraag of besluit (eerste scherm)",
      "spore-vraag",
      "Bijv. Herstellen we de dorpel meteen mee voor EUR 480 incl. btw?",
      true
    );
    const fVan = maakVeld("Afzender", "spore-van", "Jouw naam", false);
    const fVoor = maakVeld("Ontvanger", "spore-voor", "Naam van ontvanger", false);
    const fDatum = maakVeld("Datum", "spore-datum", "JJJJ-MM-DD", false, lokaleDatumIso());
    const fFeiten = maakVeld(
      "Feiten (een per regel)",
      "spore-feiten",
      "Bijv. Houtrot ontdekt achter de linker onderdorpel.",
      true
    );
    const fOnzeker = maakVeld(
      "Onzekerheden of gevolgen bij uitstel (een per regel)",
      "spore-onzeker",
      "Bijv. Bij uitstel werken we dit kozijn voorlopig niet af.",
      true
    );
    const fVarNaam = maakVeld("Optie of variant (optioneel)", "spore-v1-naam", "Bijv. Direct herstellen", false);
    const fVarCent = maakVeld("Bedrag in hele centen (optioneel, bijv. 48000)", "spore-v1-cent", "Leeg laten als geen bedrag", false);
    const fVarTijd = maakVeld("Doorlooptijd (optioneel)", "spore-v1-tijd", "Bijv. +1 werkdag", false);
    const fVarGevolg = maakVeld("Gevolg bij uitstel (optioneel)", "spore-v1-gevolg", "Bijv. Kozijn blijft tijdelijk onafgewerkt", false);

    const knoppen = el("div", "knop-gelijk");
    const btnBouw = el("button", "knop", "Bouw en toets kaart");
    btnBouw.type = "submit";
    const btnSluit = el("button", "knop", "Sluiten");
    btnSluit.type = "button";
    btnSluit.onclick = sluitPaneel;
    knoppen.append(btnBouw, btnSluit);

    const uitVak = el("div");
    form.append(
      grpSoort,
      fTitel.grp,
      fVraag.grp,
      fVan.grp,
      fVoor.grp,
      fDatum.grp,
      fFeiten.grp,
      fOnzeker.grp,
      fVarNaam.grp,
      fVarCent.grp,
      fVarTijd.grp,
      fVarGevolg.grp,
      knoppen
    );

    form.onsubmit = async (ev) => {
      ev.preventDefault();
      clearNode(uitVak);
      const regels = (s) => s.split(/\r?\n/).map((x) => x.trim()).filter(Boolean);
      const centVal = fVarCent.inp.value.trim();
      let bedragCent = null;
      if (centVal !== "") {
        if (!/^\d+$/.test(centVal)) {
          uitVak.appendChild(el("div", "veld-fout", "Vul hele centen zonder komma of minteken in (bijv. 48000), of laat leeg."));
          return;
        }
        bedragCent = Number(centVal);
      }
      const varNaam = fVarNaam.inp.value.trim();
      const varianten = varNaam
        ? [
            {
              id: "v1",
              naam: varNaam,
              omschrijving: fVraag.inp.value.trim(),
              bedrag_cent: bedragCent,
              doorlooptijd: fVarTijd.inp.value.trim(),
              gevolg_bij_uitstel: fVarGevolg.inp.value.trim(),
            },
          ]
        : [];
      const model = {
        soort: selSoort.value,
        titel: fTitel.inp.value.trim(),
        vraag_of_besluit: fVraag.inp.value.trim(),
        afzender_naam: fVan.inp.value.trim(),
        ontvanger_naam: fVoor.inp.value.trim(),
        datum: fDatum.inp.value.trim(),
        feiten: regels(fFeiten.inp.value),
        onzekerheden: regels(fOnzeker.inp.value),
        varianten,
        acties: [
          { id: "akkoord", label: "Akkoord", aard: "akkoord" },
          { id: "uitstel", label: "Uitstellen", aard: "uitstel" },
          { id: "vraag", label: "Ik heb een vraag", aard: "vraag" },
        ],
        reflex_regel: varianten.length ? "keuze_totaal" : null,
        vorige_hash: null,
      };
      try {
        const res = await api("POST", "/v1/spore", model);
        const blob = new Blob([res.view_html], { type: "text/html; charset=utf-8" });
        const url = URL.createObjectURL(blob);
        uitVak.appendChild(el("div", "sectie-kop", `Handproof geslaagd · hash ${res.seal.pakket_hash.slice(0, 12)}`));
        const dl = el("a", "knop", `Download ${res.bestandsnaam}`);
        dl.href = url;
        dl.download = res.bestandsnaam;
        uitVak.appendChild(dl);
        if (res.preview_id) {
          const frame = el("iframe", "html-voorvertoning");
          frame.setAttribute("sandbox", "allow-scripts");
          frame.title = res.bestandsnaam;
          frame.src = `/v1/voorvertoning/${encodeURIComponent(res.preview_id)}`;
          uitVak.appendChild(frame);
        }
        uitVak.scrollIntoView({ behavior: "smooth", block: "start" });
      } catch (e) {
        uitVak.appendChild(el("div", "veld-fout", e.message));
      }
    };

    elPaneelInhoud.append(form, uitVak);
  }

  async function voerUitbrengenUit(spoorId) {
    const vak = document.getElementById("detail-actie-vak") || elPaneelInhoud;
    clearNode(vak);
    try {
      const uit = await api("POST", `/v1/atomen/${encodeURIComponent(spoorId)}/uitbrengen`, {
        op_id: nieuwOpId(),
      });
      await verversKosmos();
      vak.appendChild(el("div", "sectie-kop", `Uitgebracht: ${uit.bestandsnaam} (${uit.vrijgave})`));
      vak.appendChild(el("div", "kaart-meta", `Referentie: ${uit.referentie} · ${uit.bytes_len} bytes`));

      if (uit.bytes_b64) {
        const bin = Uint8Array.from(atob(uit.bytes_b64), (c) => c.charCodeAt(0));
        const blob = new Blob([bin], { type: uit.mime_type || "application/octet-stream" });
        const url = URL.createObjectURL(blob);

        const dl = el("a", "knop", `Download ${uit.bestandsnaam}`);
        dl.href = url;
        dl.download = uit.bestandsnaam;
        vak.appendChild(dl);

        if (uit.mime_type === "audio/wav") {
          const audio = el("audio", "audio-speler");
          audio.controls = true;
          audio.src = url;
          audio.onplay = () => klankMotor.duck(true);
          audio.onended = () => klankMotor.duck(false);
          audio.onpause = () => klankMotor.duck(false);
          vak.appendChild(audio);
        } else if (uit.mime_type === "image/svg+xml") {
          // Veilige beeldweergave via Blob-URL in <img> (geen script-uitvoering, Sol + Fable)
          const img = el("img", "svg-beeld");
          img.alt = uit.bestandsnaam;
          img.src = url;
          vak.appendChild(img);
        } else if (uit.mime_type && uit.mime_type.startsWith("text/html") && uit.preview_id) {
          // Geisoleerde voorvertoning via eigen sandbox-CSP route (opaque origin, geen toegang tot OpenOS-token)
          const frame = el("iframe", "html-voorvertoning");
          frame.setAttribute("sandbox", "allow-scripts");
          frame.title = uit.bestandsnaam;
          frame.src = `/v1/voorvertoning/${encodeURIComponent(uit.preview_id)}`;
          vak.appendChild(frame);
        } else if (uit.tekst) {
          vak.appendChild(el("pre", "voorvertoning", uit.tekst));
        }
      }
    } catch (e) {
      vak.appendChild(el("div", "veld-fout", e.message));
    }
  }

  async function toonZoekresultaten(query) {
    try {
      const hits = await api("GET", `/v1/zoeken?q=${encodeURIComponent(query)}`);
      openPaneelKop(state.kosmos?.wortel, `Zoeken: ${query}`, `${hits.length} treffers binnen ${state.zicht}`);
      clearNode(elPaneelInhoud);
      if (!hits.length) {
        elPaneelInhoud.appendChild(el("p", "kaart-meta", "Geen treffers in dit zicht."));
        return;
      }
      for (const h of hits) {
        const a = h.atoom;
        elPaneelInhoud.appendChild(
          maakKaartKnop(
            a.beeld,
            a.envelop.titel,
            `${a.envelop.soort_id} · score ${h.score.toFixed(2)} · ${a.samenvatting}`,
            () => openAtoomDetail(a.envelop.spoor_id)
          )
        );
      }
    } catch (e) {
      fluister(e.message);
    }
  }

  async function wisselZicht(nieuwZicht) {
    state.zicht = nieuwZicht;
    state.zichtSeq += 1;
    sluitPaneel();
    verbindWs();
    await verversKosmos();
  }

  async function activeerStop(reden) {
    // Opus: eerst lokaal dempen en verkleinen, daarna duurzaam vastleggen op server
    state.lokaalStop = true;
    klankMotor.noodRem();
    fluister("STOP actief.");
    try {
      await api("POST", "/v1/stop", { actief: true, reden });
      await verversKosmos();
    } catch (e) {
      fluister(`Lokaal gestopt; server meldt: ${e.message}`);
    }
  }

  async function hefStopOp() {
    try {
      await api("POST", "/v1/stop", { actief: false, reden: "" });
      state.lokaalStop = false;
      await verversKosmos();
    } catch (e) {
      fluister(e.message);
    }
  }

  // ---------- Invoerregel: gewone tekst is ALTIJD een Snede; `/` opent commando's; `?` zoekt ----------
  elForm.onsubmit = async (ev) => {
    ev.preventDefault();
    const raw = elInvoer.value.trim();
    if (!raw) return;

    try {
      if (raw.startsWith("/")) {
        const cmd = raw.slice(1).trim();
        const low = cmd.toLowerCase();
        if (low === "stop") {
          await activeerStop("Invoerregel /stop");
          elInvoer.value = "";
          return;
        }
        if (low === "verder") {
          await hefStopOp();
          elInvoer.value = "";
          return;
        }
        if (low === "prive") {
          await wisselZicht("prive");
          elInvoer.value = "";
          return;
        }
        if (low.startsWith("muur:") || low.startsWith("muur ")) {
          const scope = low.startsWith("muur:") ? low.slice(5).trim() : low.slice(5).trim();
          if (/^[a-z0-9_-]{1,32}$/.test(scope)) {
            await wisselZicht(`muur:${scope}`);
            elInvoer.value = "";
            return;
          }
          fluister("Ongeldige Muur-scope (gebruik letters, cijfers, - of _).");
          return;
        }
        if (low === "spore" || low === "kaart" || low === "meerwerk") {
          elInvoer.value = "";
          openSporeBouwer();
          return;
        }
        if (low === "nalicht" || low === "yantra-nalicht" || low === "studio") {
          elInvoer.value = "";
          openYantraNalichtStudio();
          return;
        }
        const match = state.soorten.find(
          (s) => s.id.startsWith(low) || s.naam.toLowerCase().startsWith(low)
        );
        if (match) {
          elInvoer.value = "";
          await openSoortWerkvlak(match);
          return;
        }
        fluister(`Onbekend commando: /${cmd}`);
        return;
      }

      if (raw.startsWith("?")) {
        elInvoer.value = "";
        await toonZoekresultaten(raw.slice(1).trim());
        return;
      }

      // Dynamische standaardsoort uit het register (0 hardcoded domeinnamen in JS!)
      const gewensteKlasse = state.zicht.startsWith("muur:") ? "muur" : "eigen";
      const doelSoort =
        state.soorten.find((s) => s.klasse === gewensteKlasse && s.richting === "mandaat") ||
        state.soorten.find((s) => s.klasse === gewensteKlasse) ||
        state.soorten[0];
      if (!doelSoort) {
        fluister("Geen soort beschikbaar in dit zicht.");
        return;
      }
      const gemaakt = await api("POST", "/v1/snede", {
        tekst: raw,
        soort_id: doelSoort.id,
        op_id: nieuwOpId(),
      });
      // Wis invoer pas na bevestigde opslag (Fable)
      elInvoer.value = "";
      state.snedePulse = performance.now();
      await verversKosmos();
      fluister(`Vastgelegd (${gemaakt.envelop.stand}): ${gemaakt.envelop.titel}`);
    } catch (e) {
      fluister(e.message);
    }
  };

  // ---------- Bediening van de 7 startelementen & veilige sneltoetsen ----------
  function zetMode(m) {
    state.mode = m;
    document.body.dataset.mode = m;
    updateDagstaatStrook();
    klankMotor.updateStemmen(
      m === "stilte" || isStopActief() ? [] : (state.kosmos?.wortel?.stemmen || []),
      isStopActief(),
      m === "stilte"
    );
  }

  document.getElementById("rand-bron").onclick = () => openRichting("bron");
  document.getElementById("rand-mandaat").onclick = () => openRichting("mandaat");
  document.getElementById("rand-gevolg").onclick = () => openRichting("gevolg");
  document.getElementById("rand-kosmos").onclick = () => {
    sluitPaneel();
    zetMode(state.mode === "kosmos" ? "punt" : "kosmos");
  };
  elStemvork.onclick = () => klankMotor.toggle();
  elKnopSluit.onclick = sluitPaneel;
  elKnopZicht.onclick = async () => {
    // Geen hardcoded klantnamen en geen dode kluis-cyclus (Fable)
    if (state.zicht === "prive") {
      openPaneelKop(state.kosmos?.wortel, "Zicht kiezen", "Kies prive of een eigen Muur-scope");
      clearNode(elPaneelInhoud);
      const f = el("form", "veld-groep");
      const inp = el("input");
      inp.placeholder = "Muur-scope (bijv. klantnaam)";
      const b = el("button", "knop", "Open achter deze Muur");
      b.type = "submit";
      f.append(inp, b);
      f.onsubmit = async (ev) => {
        ev.preventDefault();
        const sc = inp.value.trim().toLowerCase();
        if (!/^[a-z0-9_-]{1,32}$/.test(sc)) {
          fluister("Gebruik 1 tot 32 tekens (a-z, 0-9, - of _).");
          return;
        }
        await wisselZicht(`muur:${sc}`);
      };
      elPaneelInhoud.appendChild(f);
    } else {
      await wisselZicht("prive");
    }
  };

  function annuleerHold() {
    clearTimeout(state.holdTimer);
    state.holdTimer = null;
    state.holdStart = 0;
  }

  elCanvas.addEventListener("mousemove", (ev) => {
    const r = elCanvas.getBoundingClientRect();
    state.muisX = ((ev.clientX - r.left) / r.width - 0.5) * 2;
    state.muisY = ((ev.clientY - r.top) / r.height - 0.5) * 2;
    if (state.mode === "kosmos") {
      const mx = ev.clientX - r.left;
      const my = ev.clientY - r.top;
      const hit = state.kosmosPlaten.find((p) => Math.hypot(mx - p.x, my - p.y) <= p.r + 8);
      state.hoverDomein = hit ? hit.soort.id : null;
    }
  });

  elCanvas.addEventListener("pointerdown", () => {
    annuleerHold();
    state.holdStart = performance.now();
    // STOP-hold zet de rem ALTIJD aan, schakelt hem nooit per ongeluk weer uit (Opus)
    state.holdTimer = setTimeout(() => {
      state.holdTimer = null;
      state.holdStart = 0;
      activeerStop("Ring ingedrukt");
    }, 600);
  });

  elCanvas.addEventListener("pointercancel", annuleerHold);
  elCanvas.addEventListener("pointerleave", annuleerHold);

  elCanvas.addEventListener("pointerup", (ev) => {
    if (!state.holdTimer) return;
    annuleerHold();
    if (state.mode === "stilte") {
      zetMode("punt");
      return;
    }
    if (state.mode === "kosmos") {
      const r = elCanvas.getBoundingClientRect();
      const mx = ev.clientX - r.left;
      const my = ev.clientY - r.top;
      const hit = state.kosmosPlaten.find((p) => Math.hypot(mx - p.x, my - p.y) <= p.r + 8);
      if (hit) openSoortWerkvlak(hit.soort);
      return;
    }
    openRichting("midden");
  });

  elCanvas.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter" || ev.key === " ") {
      ev.preventDefault();
      if (state.mode === "stilte") zetMode("punt");
      else openRichting("midden");
    }
  });

  elCanvas.addEventListener("wheel", (ev) => {
    ev.preventDefault();
    state.wheelAcc += ev.deltaY;
    if (state.wheelAcc > 80) {
      state.wheelAcc = 0;
      zetMode("kosmos");
    } else if (state.wheelAcc < -80) {
      state.wheelAcc = 0;
      zetMode("punt");
    }
  }, { passive: false });

  window.addEventListener("keydown", async (ev) => {
    if (ev.ctrlKey && ev.key === ".") {
      ev.preventDefault();
      if (isStopActief()) await hefStopOp();
      else await activeerStop("Ctrl+. STOP");
      return;
    }
    if (ev.key === "Escape") {
      if (document.getElementById("nalicht-overlay")) sluitYantraNalichtStudio();
      else if (!elPaneel.hidden) sluitPaneel();
      else zetMode(state.mode === "stilte" ? "punt" : "stilte");
      return;
    }

    // Opus & Fable fix: NOOIT een sneltoets afvuren als een ander invoerveld of een gevulde invoerregel focus heeft!
    const act = document.activeElement;
    const isVeld = act && (act.tagName === "INPUT" || act.tagName === "TEXTAREA" || act.tagName === "SELECT");
    if (isVeld && (act !== elInvoer || elInvoer.value.length > 0)) return;
    if (!elPaneel.hidden) return;

    if (ev.key === "ArrowLeft") { ev.preventDefault(); openRichting("bron"); }
    else if (ev.key === "ArrowUp") { ev.preventDefault(); openRichting("mandaat"); }
    else if (ev.key === "ArrowRight") { ev.preventDefault(); openRichting("gevolg"); }
    else if (ev.key === "-") { ev.preventDefault(); sluitPaneel(); zetMode("kosmos"); }
    else if (ev.key === "+" || ev.key === "=") { ev.preventDefault(); zetMode("punt"); }
    else if (ev.key === "d" || ev.key === "D") {
      document.body.dataset.theme = document.body.dataset.theme === "dag" ? "nacht" : "dag";
    }
  });

  verbindWs();
  verversKosmos();
  requestAnimationFrame(tekenFrame);
})();
