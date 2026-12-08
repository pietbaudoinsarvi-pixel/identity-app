// Ambient WebSocket-brug tussen Identity (/api/projecten + /ws) en Yantra Nalicht.
// Stille verbindingslaag: draait alleen op lokale/Tailscale Identity-origin of met ?identity=<url>.
// Geen rode badges; vertaalt status ('stil' | 'aandacht' | 'stop') in een vloeiende ademhalingsfactor.

export function startAmbientBridge(params) {
  const state = {
    verbonden: false,
    status: 'stil',
    openKaarten: 0,
    stopActief: false,
    weekbudget: null,
    targetFactor: 1.0,
    currentFactor: 1.0,
  };

  const explicit = params.get('identity');
  const ambientDisabled = params.get('ambient') === 'uit';
  const host = location.hostname || '';
  const isIdentityHost =
    host === '127.0.0.1' ||
    host === 'localhost' ||
    host.endsWith('.ts.net');

  let baseUrl = null;
  if (!ambientDisabled) {
    if (explicit && /^https?:\/\/(127\.0\.0\.1|localhost|[\w.-]+\.ts\.net)(:\d+)?$/i.test(explicit)) {
      baseUrl = explicit.replace(/\/$/, '');
    } else if (isIdentityHost && location.protocol.startsWith('http')) {
      baseUrl = location.origin;
    }
  }

  let ws = null;
  let reconnectTimer = null;
  let closed = false;

  function updateFromOverview(ov) {
    if (!ov || typeof ov !== 'object') return;
    state.status = ov.status || 'stil';
    state.stopActief = Boolean(ov.stop_actief);
    state.openKaarten = Array.isArray(ov.open_kaarten) ? ov.open_kaarten.length : 0;
    state.weekbudget = ov.weekbudget || null;

    if (state.stopActief || state.status === 'stop') {
      state.targetFactor = 0.22;
    } else if (state.status === 'aandacht' || state.openKaarten > 0) {
      state.targetFactor = Math.min(1.45, 1.15 + state.openKaarten * 0.05);
    } else {
      state.targetFactor = 1.0;
    }

    window.__identityAmbient = {
      verbonden: state.verbonden,
      status: state.status,
      openKaarten: state.openKaarten,
      stopActief: state.stopActief,
      weekbudget: state.weekbudget,
    };
    window.dispatchEvent(new CustomEvent('identity-ambient', { detail: window.__identityAmbient }));
  }

  async function refresh() {
    if (!baseUrl || closed) return false;
    try {
      const resp = await fetch(`${baseUrl}/api/projecten`, { cache: 'no-store' });
      if (resp.ok) {
        const ov = await resp.json();
        updateFromOverview(ov);
        return true;
      }
    } catch {
      // Stil negeren wanneer Identity niet bereikbaar is (bijv. losse Vercel-preview)
    }
    return false;
  }

  function connectWs(delayMs = 1500) {
    if (!baseUrl || closed) return;
    try {
      const wsUrl = baseUrl.replace(/^http/i, 'ws') + '/ws';
      ws = new WebSocket(wsUrl);
      ws.addEventListener('open', () => {
        state.verbonden = true;
        refresh();
      });
      ws.addEventListener('message', ev => {
        try {
          const msg = JSON.parse(ev.data);
          if (msg && typeof msg.type === 'string' && msg.type.startsWith('project.')) {
            refresh();
          }
        } catch {}
      });
      ws.addEventListener('close', () => {
        state.verbonden = false;
        if (!closed) {
          reconnectTimer = setTimeout(() => connectWs(Math.min(delayMs * 2, 15000)), delayMs);
        }
      });
      ws.addEventListener('error', () => {
        try { ws.close(); } catch {}
      });
    } catch {}
  }

  if (baseUrl) {
    refresh().then(ok => {
      if (ok && !closed) connectWs();
    });
  }

  return {
    tempoFactor() {
      state.currentFactor += (state.targetFactor - state.currentFactor) * 0.03;
      return state.currentFactor;
    },
    destroy() {
      closed = true;
      if (reconnectTimer) clearTimeout(reconnectTimer);
      try { ws?.close(); } catch {}
    },
  };
}
