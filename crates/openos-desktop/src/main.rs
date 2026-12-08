#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! OpenOS Desktop: één cross-platform Tauri 2 applicatie die de volledige Rust-kern,
//! het membraan en alle domeinen lokaal in hetzelfde proces draait.

use openos_domeinen::registreer_alle_domeinen;
use openos_kern::Register;
use openos_membraan::OpenOSOpslag;
use openos_server::ServerState;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::webview::DownloadEvent;
use tauri::{WebviewUrl, WebviewWindowBuilder};
use tokio::net::TcpListener;

fn niet_leeg_env(sleutel: &str) -> Option<PathBuf> {
    std::env::var(sleutel)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn standaard_datapad() -> PathBuf {
    if let Some(pad) = niet_leeg_env("OPENOS_DATA_DIR") {
        return pad;
    }
    #[cfg(target_os = "windows")]
    if let Some(local) = niet_leeg_env("LOCALAPPDATA") {
        return local.join("Identity").join("data");
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = niet_leeg_env("HOME") {
        return home
            .join("Library")
            .join("Application Support")
            .join("Identity")
            .join("data");
    }
    if let Some(xdg) = niet_leeg_env("XDG_DATA_HOME") {
        return xdg.join("identity").join("data");
    }
    if let Some(home) = niet_leeg_env("HOME") {
        return home
            .join(".local")
            .join("share")
            .join("identity")
            .join("data");
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("identity-data")))
        .unwrap_or_else(|| PathBuf::from("identity-data"))
}

fn download_map() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(profile) = niet_leeg_env("USERPROFILE") {
        let dl = profile.join("Downloads");
        if dl.is_dir() {
            return dl;
        }
    }
    if let Some(home) = niet_leeg_env("HOME") {
        let dl = home.join("Downloads");
        if dl.is_dir() {
            return dl;
        }
    }
    standaard_datapad().join("uit")
}

fn start_lokale_server(datapad: PathBuf) -> Result<u16, String> {
    let mut register = Register::nieuw();
    registreer_alle_domeinen(&mut register);
    let opslag = Arc::new(
        OpenOSOpslag::open(&datapad, register)
            .map_err(|e| format!("Identity draait mogelijk al op deze datamap ({e})."))?,
    );

    let (tx, rx) = std::sync::mpsc::channel::<Result<u16, String>>();
    std::thread::Builder::new()
        .name("openos-server".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(Err(format!("Tokio runtime fout: {e}")));
                    return;
                }
            };
            rt.block_on(async move {
                let addr: SocketAddr = ([127, 0, 0, 1], 0).into();
                let listener = match TcpListener::bind(addr).await {
                    Ok(l) => l,
                    Err(e) => {
                        let _ = tx.send(Err(format!("Kon lokale poort niet binden: {e}")));
                        return;
                    }
                };
                let port = match listener.local_addr() {
                    Ok(a) => a.port(),
                    Err(e) => {
                        let _ = tx.send(Err(format!("Kon lokale poort niet lezen: {e}")));
                        return;
                    }
                };
                let state = ServerState::nieuw(opslag, port);
                let router = openos_server::bouw_router(state);
                let _ = tx.send(Ok(port));
                let _ = axum::serve(listener, router).await;
            });
        })
        .map_err(|e| format!("Kon server-thread niet starten: {e}"))?;

    rx.recv()
        .map_err(|e| format!("Server meldde geen poort terug: {e}"))?
}

fn fout_url(melding: &str) -> tauri::Url {
    let veilig = melding
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let html = format!(
        "<!doctype html><html lang=\"nl\"><head><meta charset=\"utf-8\"><title>Identity</title>\
<style>html,body{{margin:0;height:100%;background:#05060a;color:#ece6dc;font-family:system-ui,sans-serif;display:grid;place-items:center;padding:24px}}\
main{{max-width:460px;border:1px solid #35312a;padding:24px;line-height:1.5}}h1{{font-size:18px;margin:0 0 8px}}p{{margin:0;color:#b8b0a3}}</style>\
</head><body><main><h1>Identity kan nu niet openen</h1><p>{veilig}</p></main></body></html>"
    );
    let mut encoded = String::with_capacity(html.len() * 2);
    for b in html.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(b));
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{b:02X}");
        }
    }
    format!("data:text/html;charset=utf-8,{encoded}")
        .parse()
        .expect("geldige data-URL")
}

fn main() {
    let datapad = standaard_datapad();
    let start = start_lokale_server(datapad);

    tauri::Builder::default()
        .setup(move |app| {
            let (url, lokale_poort) = match start {
                Ok(port) => (
                    format!("http://127.0.0.1:{port}/")
                        .parse()
                        .expect("geldige lokale URL"),
                    Some(port),
                ),
                Err(melding) => (fout_url(&melding), None),
            };
            let dl_root = download_map();

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Identity")
                .inner_size(1240.0, 820.0)
                .min_inner_size(420.0, 600.0)
                .center()
                .on_navigation(move |target| match target.scheme() {
                    "about" | "blob" | "data" => true,
                    "http" => {
                        target.host_str() == Some("127.0.0.1")
                            && target.port() == lokale_poort
                    }
                    _ => false,
                })
                .on_download(move |_webview, event| {
                    if let DownloadEvent::Requested { destination, .. } = event {
                        let _ = std::fs::create_dir_all(&dl_root);
                        let naam = destination
                            .file_name()
                            .map(|n| n.to_os_string())
                            .unwrap_or_else(|| "openos-uitvoer.html".into());
                        *destination = dl_root.join(naam);
                    }
                    true
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("OpenOS desktop kon niet starten");
}
