#![forbid(unsafe_code)]

//! `openos-server`: domein-agnostische HTTP/WebSocket-rand op 127.0.0.1 met per-start sessietoken,
//! constantetijd-vergelijking, Host/Origin/CSP-beveiliging, per-partitie WebSocket-kanalen
//! en embedded Holografische Fresnel-UI.

use axum::{
    Json, Router,
    extract::{
        Path as AxumPath, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use openos_kern::STANDAARD_SA_HZ;
use openos_membraan::{OpenOSOpslag, MaakVerzoek, MembraanFout, PartitieId, Zicht};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use uuid::Uuid;

const INDEX_HTML_TMPL: &str = include_str!("../ui/index.html");
const STYLE_CSS: &str = include_str!("../ui/style.css");
const APP_JS: &str = include_str!("../ui/app.js");

const CSP_HEADER: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; frame-src 'self'; form-action 'none'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
const PREVIEW_CSP_HEADER: &str = "sandbox allow-scripts; default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; form-action 'none'";
const YANTRA_CSP_HEADER: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'self'";

#[derive(Debug, Clone, Serialize)]
struct LiveGebeurtenis {
    soort: String,
    spoor_id: Option<String>,
    tijd_us: i64,
}

pub struct ServerState {
    pub opslag: Arc<OpenOSOpslag>,
    pub token: String,
    pub port: u16,
    beleid_tx: broadcast::Sender<LiveGebeurtenis>,
    partitie_tx: RwLock<BTreeMap<PartitieId, broadcast::Sender<LiveGebeurtenis>>>,
    voorvertoningen: RwLock<BTreeMap<String, String>>,
}

impl ServerState {
    pub fn nieuw(opslag: Arc<OpenOSOpslag>, port: u16) -> Arc<Self> {
        let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let (beleid_tx, _) = broadcast::channel(64);
        Arc::new(Self {
            opslag,
            token,
            port,
            beleid_tx,
            partitie_tx: RwLock::new(BTreeMap::new()),
            voorvertoningen: RwLock::new(BTreeMap::new()),
        })
    }

    fn bewaar_voorvertoning(&self, html: String) -> String {
        let id = Uuid::new_v4().simple().to_string();
        let mut map = self
            .voorvertoningen
            .write()
            .unwrap_or_else(|e| e.into_inner());
        while map.len() >= 32 {
            if let Some(eerste) = map.keys().next().cloned() {
                map.remove(&eerste);
            } else {
                break;
            }
        }
        map.insert(id.clone(), html);
        id
    }

    fn kanaal_voor(&self, p: &PartitieId) -> broadcast::Sender<LiveGebeurtenis> {
        if let Ok(map) = self.partitie_tx.read()
            && let Some(tx) = map.get(p)
        {
            return tx.clone();
        }
        let mut map = self
            .partitie_tx
            .write()
            .unwrap_or_else(|e| e.into_inner());
        map.entry(p.clone())
            .or_insert_with(|| broadcast::channel(256).0)
            .clone()
    }

    fn meld_partitie(&self, partitie: &PartitieId, soort: &str, spoor_id: Option<String>) {
        let tx = self.kanaal_voor(partitie);
        let _ = tx.send(LiveGebeurtenis {
            soort: soort.to_string(),
            spoor_id,
            tijd_us: Utc::now().timestamp_micros(),
        });
    }

    fn meld_beleid(&self, soort: &str) {
        let _ = self.beleid_tx.send(LiveGebeurtenis {
            soort: soort.to_string(),
            spoor_id: None,
            tijd_us: Utc::now().timestamp_micros(),
        });
    }
}

pub fn bouw_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/", get(get_index))
        .route("/style.css", get(get_css))
        .route("/app.js", get(get_js))
        .route("/v1/soorten", get(get_soorten))
        .route("/v1/kosmos", get(get_kosmos))
        .route("/v1/dagstaat", get(get_dagstaat))
        .route("/v1/atomen", get(get_atomen).post(post_atoom))
        .route("/v1/snede", post(post_snede))
        .route("/v1/zoeken", get(get_zoeken))
        .route("/v1/atomen/{id}", get(get_atoom_detail))
        .route("/v1/atomen/{id}/verbinden", post(post_verbinden))
        .route("/v1/atomen/{id}/undo", post(post_undo))
        .route("/v1/atomen/{id}/redo", post(post_redo))
        .route("/v1/atomen/{id}/ab", get(get_ab))
        .route("/v1/atomen/{id}/uitbrengen", post(post_uitbrengen))
        .route("/v1/spore", post(post_spore))
        .route("/v1/voorvertoning/{id}", get(get_voorvertoning))
        .route("/yantra-nalicht/", get(get_yantra_index))
        .route("/yantra-nalicht/{bestand}", get(get_yantra_asset))
        .route("/v1/stop", post(post_stop))
        .route("/v1/beleid/beschermde-week", post(post_beschermde_week))
        .route("/v1/events", get(ws_events))
        .with_state(state)
}

/// Start de lokale OpenOS-server uitsluitend op `127.0.0.1:<port>`.
pub async fn serve(opslag: Arc<OpenOSOpslag>, port: u16) -> Result<(), std::io::Error> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr).await?;
    let actual_port = listener.local_addr()?.port();
    let state = ServerState::nieuw(opslag, actual_port);
    let app = bouw_router(state);
    println!("OpenOS luistert op http://127.0.0.1:{actual_port}/");
    axum::serve(listener, app).await
}

/// Start een tijdelijke server op een vrije loopback-poort voor integratietests en metingen.
pub async fn start_test_server(
    opslag: Arc<OpenOSOpslag>,
) -> Result<(SocketAddr, String, tokio::task::JoinHandle<()>), std::io::Error> {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await?;
    let addr = listener.local_addr()?;
    let state = ServerState::nieuw(opslag, addr.port());
    let token = state.token.clone();
    let app = bouw_router(state);
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok((addr, token, handle))
}

fn sec_headers(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP_HEADER),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    resp
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn enkele_header<'a>(headers: &'a HeaderMap, naam: &str) -> Result<Option<&'a str>, (StatusCode, Json<Value>)> {
    let mut vals = headers.get_all(naam).iter();
    let Some(first) = vals.next() else {
        return Ok(None);
    };
    if vals.next().is_some() {
        return Err(fout_json(StatusCode::BAD_REQUEST, "Dubbele header geweigerd."));
    }
    let s = first
        .to_str()
        .map_err(|_| fout_json(StatusCode::BAD_REQUEST, "Ongeldige headerwaarde."))?;
    Ok(Some(s))
}

fn check_host(headers: &HeaderMap, port: u16) -> Result<(), (StatusCode, Json<Value>)> {
    let Some(host) = enkele_header(headers, "host")? else {
        return Err(fout_json(StatusCode::FORBIDDEN, "Host-header ontbreekt."));
    };
    let h = host.trim().to_ascii_lowercase();
    let ok = h == format!("127.0.0.1:{port}")
        || h == format!("localhost:{port}")
        || (port == 80 && (h == "127.0.0.1" || h == "localhost"));
    if !ok {
        return Err(fout_json(StatusCode::FORBIDDEN, "Host niet toegestaan."));
    }
    Ok(())
}

fn check_origin(headers: &HeaderMap, port: u16) -> Result<(), (StatusCode, Json<Value>)> {
    let Some(origin) = enkele_header(headers, "origin")? else {
        return Err(fout_json(StatusCode::FORBIDDEN, "Origin-header ontbreekt."));
    };
    let o = origin.trim().to_ascii_lowercase();
    let ok = o == format!("http://127.0.0.1:{port}")
        || o == format!("http://localhost:{port}")
        || (port == 80 && (o == "http://127.0.0.1" || o == "http://localhost"));
    if !ok {
        return Err(fout_json(StatusCode::FORBIDDEN, "Origin niet toegestaan."));
    }
    Ok(())
}

fn check_token(headers: &HeaderMap, expected: &str) -> Result<(), (StatusCode, Json<Value>)> {
    let Some(got) = enkele_header(headers, "x-openos-token")? else {
        return Err(fout_json(StatusCode::FORBIDDEN, "Ongeldig sessietoken."));
    };
    if !ct_eq(got.as_bytes(), expected.as_bytes()) {
        return Err(fout_json(StatusCode::FORBIDDEN, "Ongeldig sessietoken."));
    }
    Ok(())
}

fn parse_zicht_str(raw: Option<&str>) -> Result<Zicht, (StatusCode, Json<Value>)> {
    let s = raw.unwrap_or("prive").trim().to_ascii_lowercase();
    if s.is_empty() || s == "prive" || s == "eigen" {
        return Ok(Zicht::prive_basis());
    }
    if s == "kluis" {
        return Ok(Zicht::met_kluis());
    }
    if s == "open" {
        return Zicht::voor_partitie(PartitieId::Open).map_err(membraan_err);
    }
    if let Some(scope) = s.strip_prefix("muur:") {
        return Zicht::muur(scope).map_err(membraan_err);
    }
    Err(fout_json(StatusCode::BAD_REQUEST, "Onbekend zicht."))
}

fn zicht_uit_headers(headers: &HeaderMap) -> Result<(Zicht, String), (StatusCode, Json<Value>)> {
    let raw = enkele_header(headers, "x-openos-zicht")?;
    let z = parse_zicht_str(raw)?;
    let label = raw
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "prive".to_string());
    Ok((z, label))
}

fn is_muur_zicht(z: &Zicht) -> bool {
    z.partities()
        .iter()
        .any(|p| matches!(p, PartitieId::Muur(_)))
}

fn fout_json(status: StatusCode, msg: &str) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "fout": msg })))
}

fn membraan_err(err: MembraanFout) -> (StatusCode, Json<Value>) {
    match &err {
        MembraanFout::GeenMandaat => fout_json(StatusCode::FORBIDDEN, &err.to_string()),
        MembraanFout::NietGevonden => fout_json(StatusCode::NOT_FOUND, &err.to_string()),
        MembraanFout::Conflict | MembraanFout::Bezet => {
            fout_json(StatusCode::CONFLICT, &err.to_string())
        }
        MembraanFout::Gestopt => fout_json(StatusCode::LOCKED, &err.to_string()),
        MembraanFout::Weekbudget => fout_json(StatusCode::TOO_MANY_REQUESTS, &err.to_string()),
        MembraanFout::GeenStap | MembraanFout::OnveiligPad | MembraanFout::Kern(_) => {
            fout_json(StatusCode::BAD_REQUEST, &err.to_string())
        }
        // P1/Beveiliging: lek nooit interne schijfpaden of scope-hashes over HTTP.
        MembraanFout::Corrupt(_) | MembraanFout::Io(_) | MembraanFout::Json(_) => {
            eprintln!("Interne opslagfout: {err}");
            fout_json(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Interne opslagfout. Raadpleeg het lokale proceslog.",
            )
        }
    }
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

async fn get_index(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    let html = INDEX_HTML_TMPL.replace("__OPENOS_TOKEN__", &state.token);
    Ok(sec_headers(Html(html).into_response()))
}

async fn get_css(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    let resp = (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLE_CSS,
    )
        .into_response();
    Ok(sec_headers(resp))
}

async fn get_js(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    let resp = (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        APP_JS,
    )
        .into_response();
    Ok(sec_headers(resp))
}

async fn get_soorten(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    Ok(sec_headers(
        Json(state.opslag.register().alle_meta()).into_response(),
    ))
}

#[derive(Deserialize)]
struct KosmosQuery {
    sa_hz: Option<f64>,
}

async fn get_kosmos(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<KosmosQuery>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, zicht_label) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    let sa = q.sa_hz.unwrap_or(STANDAARD_SA_HZ);
    let kosmos = state.opslag.kosmos(&zicht, sa, now);
    let beleid_vol = state.opslag.beleid_stand(now);
    // P1: Muur-zicht ontvangt geen privé-weekbudgettelling of privé-STOP-reden.
    let beleid_json = if is_muur_zicht(&zicht) {
        json!({ "stop": beleid_vol.stop })
    } else {
        serde_json::to_value(&beleid_vol).unwrap_or(Value::Null)
    };
    let soorten = state.opslag.register().alle_meta();
    Ok(sec_headers(
        Json(json!({
            "zicht": zicht_label,
            "sa_hz": sa,
            "kosmos": kosmos,
            "beleid": beleid_json,
            "soorten": soorten,
        }))
        .into_response(),
    ))
}

async fn get_dagstaat(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    Ok(sec_headers(
        Json(state.opslag.dagstaat(&zicht, now)).into_response(),
    ))
}

#[derive(Deserialize)]
struct LijstQuery {
    soort: Option<String>,
    limiet: Option<usize>,
}

async fn get_atomen(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<LijstQuery>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let mut rijen = state.opslag.lijst(&zicht, q.soort.as_deref());
    let limiet = q.limiet.unwrap_or(200).min(1000);
    rijen.truncate(limiet);
    Ok(sec_headers(Json(rijen).into_response()))
}

#[derive(Deserialize)]
struct ZoekQuery {
    q: Option<String>,
    limiet: Option<usize>,
}

async fn get_zoeken(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<ZoekQuery>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let query = q.q.unwrap_or_default();
    let limiet = q.limiet.unwrap_or(25).min(100);
    let hits = state.opslag.zoeken(&zicht, &query, limiet);
    Ok(sec_headers(Json(hits).into_response()))
}

async fn get_atoom_detail(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let detail = state.opslag.openen(&zicht, &id).map_err(membraan_err)?;
    Ok(sec_headers(Json(detail).into_response()))
}

#[derive(Deserialize)]
struct SnedeBody {
    tekst: String,
    soort_id: Option<String>,
    op_id: Option<String>,
}

async fn post_snede(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<SnedeBody>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    let atoom = state
        .opslag
        .snede(
            &zicht,
            &body.tekst,
            body.soort_id.as_deref(),
            body.op_id.as_deref(),
            now,
        )
        .map_err(membraan_err)?;
    state.meld_partitie(
        &atoom.partitie,
        "atoom.gemaakt",
        Some(atoom.envelop.spoor_id.clone()),
    );
    Ok(sec_headers((StatusCode::CREATED, Json(atoom)).into_response()))
}

#[derive(Deserialize)]
struct MaakBody {
    soort_id: String,
    partitie: Option<PartitieId>,
    invoer: Value,
    spoor_id: Option<String>,
    op_id: Option<String>,
}

async fn post_atoom(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<MaakBody>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let soort = state
        .opslag
        .register()
        .vind(&body.soort_id)
        .map_err(|e| membraan_err(MembraanFout::Kern(e)))?;
    let klasse = soort.meta().klasse;
    let partitie = match body.partitie {
        Some(p) => p,
        None => zicht
            .partities()
            .iter()
            .find(|p| p.klasse() == klasse)
            .cloned()
            .ok_or_else(|| membraan_err(MembraanFout::GeenMandaat))?,
    };
    let req = MaakVerzoek {
        soort_id: body.soort_id,
        partitie,
        invoer: body.invoer,
        spoor_id: body.spoor_id,
        op_id: body.op_id,
        tijd_us: Utc::now().timestamp_micros(),
    };
    let atoom = state.opslag.maken(&zicht, req).map_err(membraan_err)?;
    state.meld_partitie(
        &atoom.partitie,
        "atoom.gemaakt",
        Some(atoom.envelop.spoor_id.clone()),
    );
    Ok(sec_headers((StatusCode::CREATED, Json(atoom)).into_response()))
}

#[derive(Deserialize)]
struct VerbindBody {
    doel_spoor: String,
    aard: String,
    op_id: Option<String>,
}

async fn post_verbinden(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<VerbindBody>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    let detail = state
        .opslag
        .verbinden(
            &zicht,
            &id,
            &body.doel_spoor,
            &body.aard,
            body.op_id.as_deref(),
            now,
        )
        .map_err(membraan_err)?;
    state.meld_partitie(&detail.atoom.partitie, "atoom.verbonden", Some(id));
    Ok(sec_headers(Json(detail).into_response()))
}

async fn post_undo(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    let detail = state
        .opslag
        .terugkijken_undo(&zicht, &id, now)
        .map_err(membraan_err)?;
    state.meld_partitie(&detail.atoom.partitie, "atoom.undo", Some(id));
    Ok(sec_headers(Json(detail).into_response()))
}

async fn post_redo(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    let detail = state
        .opslag
        .terugkijken_redo(&zicht, &id, now)
        .map_err(membraan_err)?;
    state.meld_partitie(&detail.atoom.partitie, "atoom.redo", Some(id));
    Ok(sec_headers(Json(detail).into_response()))
}

async fn get_ab(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let ab = state.opslag.vergelijk_ab(&zicht, &id).map_err(membraan_err)?;
    Ok(sec_headers(Json(ab).into_response()))
}

#[derive(Deserialize, Default)]
struct UitbrengBody {
    op_id: Option<String>,
}

async fn post_uitbrengen(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    body: Option<Json<UitbrengBody>>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    let now = Utc::now().timestamp_micros();
    let op_id = body.and_then(|b| b.0.op_id);
    let detail_voor = state.opslag.openen(&zicht, &id).map_err(membraan_err)?;
    let ant = state
        .opslag
        .uitbrengen(&zicht, &id, op_id.as_deref(), now)
        .map_err(membraan_err)?;
    state.meld_partitie(&detail_voor.atoom.partitie, "atoom.uitgebracht", Some(id));
    let (soort_vrijgave, scope, gegevens) = match &ant {
        openos_membraan::UitbrengAntwoord::Publiek(p) => ("publiek", None, p.gegevens()),
        openos_membraan::UitbrengAntwoord::Klant(k) => ("klant", Some(k.scope()), k.gegevens()),
    };
    let tekst_voorbeeld = if gegevens.artefact.bytes.len() <= 256 * 1024
        && (gegevens.artefact.mime_type.starts_with("text/")
            || gegevens.artefact.mime_type.contains("json")
            || gegevens.artefact.mime_type.contains("svg"))
    {
        String::from_utf8(gegevens.artefact.bytes.clone()).ok()
    } else {
        None
    };
    let preview_id = if gegevens.artefact.mime_type.starts_with("text/html")
        && gegevens.artefact.bytes.len() <= 512 * 1024
        && let Ok(html) = String::from_utf8(gegevens.artefact.bytes.clone())
    {
        Some(state.bewaar_voorvertoning(html))
    } else {
        None
    };
    Ok(sec_headers(
        Json(json!({
            "vrijgave": soort_vrijgave,
            "scope": scope,
            "referentie": gegevens.referentie,
            "velden": gegevens.velden,
            "bestandsnaam": gegevens.artefact.bestandsnaam,
            "mime_type": gegevens.artefact.mime_type,
            "samenvatting": gegevens.artefact.samenvatting,
            "telt_voor_weekbudget": gegevens.artefact.telt_voor_weekbudget,
            "bytes_len": gegevens.artefact.bytes.len(),
            "bytes_b64": base64_encode(&gegevens.artefact.bytes),
            "tekst": tekst_voorbeeld,
            "preview_id": preview_id,
        }))
        .into_response(),
    ))
}

fn breuk_tekst(b: &openos_kern::Breuk) -> &str {
    match b {
        openos_kern::Breuk::BeweegtZonderOorzaak(s)
        | openos_kern::Breuk::KostInSchaduw(s)
        | openos_kern::Breuk::UitgangDuurderDanIngang(s)
        | openos_kern::Breuk::NeeKleinerDanJa(s)
        | openos_kern::Breuk::MeerdereBrandpunten(s)
        | openos_kern::Breuk::SchijnOfTeller(s) => s.as_str(),
    }
}

async fn post_spore(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let _ = zicht_uit_headers(&headers)?;
    if state.opslag.beleid_stand(Utc::now().timestamp_micros()).stop {
        return Err(fout_json(
            StatusCode::LOCKED,
            "STOP is actief: er wordt geen uitgaande kaart gemaakt.",
        ));
    }
    let model: openos_kern::ShareModel = serde_json::from_slice(&body)
        .map_err(|_| fout_json(StatusCode::BAD_REQUEST, "Ongeldige kaartinvoer."))?;
    let pakket = openos_kern::bouw_spore_pakket(model).map_err(|breuken| {
        let lijst: Vec<&str> = breuken.iter().map(breuk_tekst).collect();
        fout_json(
            StatusCode::BAD_REQUEST,
            &format!("Kaart niet door handproof: {}", lijst.join(" ")),
        )
    })?;
    let slug: String = pakket
        .model
        .titel
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(48)
        .collect();
    let slug = slug.trim_matches('-');
    let bestandsnaam = if slug.is_empty() {
        "kaart.html".to_string()
    } else {
        format!("kaart-{slug}.html")
    };
    let preview_id = state.bewaar_voorvertoning(pakket.view_html.clone());
    Ok(sec_headers(
        Json(json!({
            "bestandsnaam": bestandsnaam,
            "view_html": pakket.view_html,
            "preview_id": preview_id,
            "seal": pakket.seal,
            "reflex": pakket.reflex,
        }))
        .into_response(),
    ))
}

async fn get_voorvertoning(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    let html = state
        .voorvertoningen
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .cloned()
        .ok_or_else(|| fout_json(StatusCode::NOT_FOUND, "Voorvertoning niet gevonden."))?;
    let mut resp = Html(html).into_response();
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(PREVIEW_CSP_HEADER),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    Ok(resp)
}

async fn get_yantra_index(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    serve_yantra_bestand(&state, &headers, "index.html")
}

async fn get_yantra_asset(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxumPath(bestand): AxumPath<String>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    serve_yantra_bestand(&state, &headers, &bestand)
}

fn serve_yantra_bestand(
    state: &ServerState,
    headers: &HeaderMap,
    bestand: &str,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(headers, state.port)?;
    let (mime, bytes): (&'static str, &'static [u8]) = match bestand {
        "index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../yantra-nalicht/index.html"),
        ),
        "opening-nieuw.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/opening-nieuw.js"),
        ),
        "yantras-kern.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/yantras-kern.js"),
        ),
        "versies.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/versies.js"),
        ),
        "sefirot-data.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/sefirot-data.js"),
        ),
        "legendarisch.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/legendarisch.js"),
        ),
        "neural-renderer.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/neural-renderer.js"),
        ),
        "ambient-bridge.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/ambient-bridge.js"),
        ),
        "camera3d.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/camera3d.js"),
        ),
        "geo-creatief.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/geo-creatief.js"),
        ),
        "geo-tempels.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/geo-tempels.js"),
        ),
        "geo-dimensies.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/geo-dimensies.js"),
        ),
        "geo-goden.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/geo-goden.js"),
        ),
        "geo-bloemen.js" => (
            "application/javascript; charset=utf-8",
            include_bytes!("../yantra-nalicht/geo-bloemen.js"),
        ),
        "schilderij-1280.webp" => (
            "image/webp",
            include_bytes!("../yantra-nalicht/schilderij-1280.webp"),
        ),
        "tibet_naraka_tijger.webp" => (
            "image/webp",
            include_bytes!("../yantra-nalicht/tibet_naraka_tijger.webp"),
        ),
        "tibet_mandala_vuur.webp" => (
            "image/webp",
            include_bytes!("../yantra-nalicht/tibet_mandala_vuur.webp"),
        ),
        "groeikaart.r16" => (
            "application/octet-stream",
            include_bytes!("../yantra-nalicht/groeikaart.r16"),
        ),
        _ => return Err(fout_json(StatusCode::NOT_FOUND, "Bestand niet gevonden.")),
    };
    let mut resp = ([(header::CONTENT_TYPE, mime)], bytes).into_response();
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(YANTRA_CSP_HEADER),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(resp)
}

#[derive(Deserialize)]
struct StopBody {
    actief: bool,
    reden: Option<String>,
}

async fn post_stop(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<StopBody>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    // P1: Vanuit een Muur-zicht mag je wel op de rem trappen, maar zonder vrije tekst over de muur te schrijven.
    let reden = if is_muur_zicht(&zicht) {
        if body.actief { "STOP geactiveerd" } else { "" }
    } else {
        body.reden.as_deref().unwrap_or("")
    };
    let now = Utc::now().timestamp_micros();
    let beleid = state
        .opslag
        .zet_stop(body.actief, reden, now)
        .map_err(membraan_err)?;
    state.meld_beleid("beleid.stop");
    let uit = if is_muur_zicht(&zicht) {
        json!({ "stop": beleid.stop })
    } else {
        serde_json::to_value(&beleid).unwrap_or(Value::Null)
    };
    Ok(sec_headers(Json(uit).into_response()))
}

#[derive(Deserialize)]
struct BeschermdeWeekBody {
    actief: bool,
}

async fn post_beschermde_week(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<BeschermdeWeekBody>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    check_token(&headers, &state.token)?;
    let (zicht, _) = zicht_uit_headers(&headers)?;
    if is_muur_zicht(&zicht) {
        return Err(fout_json(
            StatusCode::FORBIDDEN,
            "Beschermde week kan alleen vanuit prive-zicht worden gewijzigd.",
        ));
    }
    let now = Utc::now().timestamp_micros();
    let beleid = state
        .opslag
        .zet_beschermde_week(body.actief, now)
        .map_err(membraan_err)?;
    state.meld_beleid("beleid.week");
    Ok(sec_headers(Json(beleid).into_response()))
}

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
    zicht: Option<String>,
}

async fn ws_events(
    ws: WebSocketUpgrade,
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_host(&headers, state.port)?;
    check_origin(&headers, state.port)?;
    let Some(tok) = q.token.as_deref() else {
        return Err(fout_json(StatusCode::FORBIDDEN, "Ongeldig WS-token."));
    };
    if !ct_eq(tok.as_bytes(), state.token.as_bytes()) {
        return Err(fout_json(StatusCode::FORBIDDEN, "Ongeldig WS-token."));
    }
    let zicht = parse_zicht_str(q.zicht.as_deref())?;
    let mut ontvangers = vec![state.beleid_tx.subscribe()];
    for p in zicht.partities() {
        ontvangers.push(state.kanaal_voor(p).subscribe());
    }
    Ok(ws
        .max_message_size(8 * 1024)
        .max_frame_size(4 * 1024)
        .on_upgrade(move |socket| handle_ws(socket, ontvangers)))
}

async fn handle_ws(
    socket: WebSocket,
    ontvangers: Vec<broadcast::Receiver<LiveGebeurtenis>>,
) {
    let (mut sender, mut receiver) = socket.split();
    let (m_tx, mut m_rx) = tokio::sync::mpsc::channel::<LiveGebeurtenis>(64);

    let mut forwarders = Vec::with_capacity(ontvangers.len());
    for mut rx in ontvangers {
        let tx = m_tx.clone();
        forwarders.push(tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        if tx.send(ev).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let resync = LiveGebeurtenis {
                            soort: "herlaad".into(),
                            spoor_id: None,
                            tijd_us: Utc::now().timestamp_micros(),
                        };
                        if tx.send(resync).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }));
    }
    drop(m_tx);

    let stuur = tokio::spawn(async move {
        while let Some(ev) = m_rx.recv().await {
            if let Ok(txt) = serde_json::to_string(&ev)
                && sender.send(Message::Text(txt.into())).await.is_err()
            {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        if matches!(msg, Message::Close(_)) {
            break;
        }
    }
    stuur.abort();
    for f in forwarders {
        f.abort();
    }
}
