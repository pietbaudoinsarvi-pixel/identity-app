#![forbid(unsafe_code)]

use openos_domeinen::registreer_alle_domeinen;
use openos_kern::{Register, STANDAARD_SA_HZ};
use openos_membraan::{OpenOSOpslag, MaakVerzoek, PartitieId, UitbrengAntwoord, Zicht};
use chrono::Utc;
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "openos",
    version,
    about = "Identity: een cross-platform Rust-werkvlak voor alle apps van Piet, met handproof en Concrete Spore-artefacten"
)]
struct Cli {
    /// Eigen datamap voor OpenOS (nooit in een bestaande projectrepo).
    #[arg(long, default_value = "data")]
    data: PathBuf,

    /// Actief zicht: prive, kluis, open of muur:<scope> (bijv. muur:poldermarketing).
    #[arg(long, default_value = "prive")]
    zicht: String,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start de lokale HTTP/WebSocket-server met embedded Holografische Fresnel-UI (127.0.0.1).
    Serve {
        #[arg(long, default_value_t = 4800)]
        port: u16,
    },
    /// Toont alle geregistreerde soorten (schema's, richtingen en membraanklassen).
    Soorten,
    /// Legt met een gebaar een directe Snede vast.
    Snede {
        tekst: String,
        #[arg(long)]
        soort: Option<String>,
        #[arg(long)]
        op_id: Option<String>,
    },
    /// Maakt een nieuw atoom of een nieuwe PROEF-revisie met JSON-invoer.
    Maken {
        soort: String,
        /// JSON-invoerstring of pad met `@bestand.json`.
        invoer: String,
        #[arg(long)]
        spoor: Option<String>,
        #[arg(long)]
        op_id: Option<String>,
    },
    /// Opent een spoor met volledige revisiegeschiedenis en Fresnel-beeld.
    Openen { spoor: String },
    /// Somt alle zichtbare atomen op (optioneel gefilterd op soort).
    Lijst {
        #[arg(long)]
        soort: Option<String>,
    },
    /// Zoekt met Nederlandse BM25 binnen het actieve zicht.
    Zoeken {
        query: String,
        #[arg(long, default_value_t = 20)]
        limiet: usize,
    },
    /// Legt een herkomstlink tussen twee sporen (of van Muur naar een publieke vrijgave).
    Verbinden {
        bron: String,
        doel: String,
        #[arg(long, default_value = "herkomst")]
        aard: String,
        #[arg(long)]
        op_id: Option<String>,
    },
    /// Spoelt een spoor een stap terug (PROEF undo).
    Undo { spoor: String },
    /// Spoelt een spoor een stap vooruit (PROEF redo).
    Redo { spoor: String },
    /// Vergelijkt A (vorige tak/revisie) en B (huidige cursor).
    Ab { spoor: String },
    /// Brengt een spoor uit via de Mandaat- en Vrijgavepoort (optioneel opslaan in `<data>/uit/<naam>`).
    Uitbrengen {
        spoor: String,
        #[arg(long)]
        uit_naam: Option<String>,
        #[arg(long)]
        op_id: Option<String>,
    },
    /// Zet de duurzame globale STOP aan of uit.
    Stop {
        #[arg(long, default_value_t = false)]
        opheffen: bool,
        #[arg(long, default_value = "Handmatige STOP via openos-cli")]
        reden: String,
    },
    /// Zet de beschermde week (max 1 gesprek per week) aan of uit.
    BeschermdeWeek {
        #[arg(long, default_value_t = false)]
        uit: bool,
    },
    /// Toont het Kosmos-overzicht (Fresnel-platen, moirelinks en Dagstaat) voor het actieve zicht.
    Kosmos {
        #[arg(long, default_value_t = STANDAARD_SA_HZ)]
        sa_hz: f64,
    },
    /// Toont de deterministische Dagstaat en King Wen-aflezing van de week.
    Dagstaat,
    /// Meet koude start, opslagheropening en BM25-latentie op N testatomen (P6, standaard 10000).
    Bench {
        #[arg(long, default_value_t = 10000)]
        aantal: usize,
    },
}

fn parse_zicht(raw: &str) -> Result<Zicht, String> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s == "prive" || s == "eigen" {
        return Ok(Zicht::prive_basis());
    }
    if s == "kluis" {
        return Ok(Zicht::met_kluis());
    }
    if s == "open" {
        return Zicht::voor_partitie(PartitieId::Open).map_err(|e| e.to_string());
    }
    if let Some(scope) = s.strip_prefix("muur:") {
        return Zicht::muur(scope).map_err(|e| e.to_string());
    }
    Err(format!("Onbekend zicht: {raw}"))
}

fn bouw_register() -> Register {
    let mut reg = Register::nieuw();
    registreer_alle_domeinen(&mut reg);
    reg
}

fn lees_invoer_json(raw: &str) -> Result<Value, String> {
    if let Some(pad) = raw.strip_prefix('@') {
        let txt = std::fs::read_to_string(pad).map_err(|e| format!("Kan {pad} niet lezen: {e}"))?;
        serde_json::from_str(&txt).map_err(|e| format!("Ongeldige JSON in {pad}: {e}"))
    } else {
        serde_json::from_str(raw).map_err(|e| format!("Ongeldige JSON: {e}"))
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let zicht = match parse_zicht(&cli.zicht) {
        Ok(z) => z,
        Err(e) => {
            eprintln!("Fout: {e}");
            std::process::exit(2);
        }
    };

    if let Command::Bench { aantal } = cli.cmd {
        run_bench(aantal);
        return;
    }

    let reg = bouw_register();
    if matches!(cli.cmd, Command::Soorten) {
        println!(
            "{}",
            serde_json::to_string_pretty(&reg.alle_meta()).unwrap_or_default()
        );
        return;
    }

    let opslag = match OpenOSOpslag::open(&cli.data, reg) {
        Ok(o) => Arc::new(o),
        Err(e) => {
            eprintln!("Fout bij openen van {}: {e}", cli.data.display());
            std::process::exit(1);
        }
    };
    let now = Utc::now().timestamp_micros();

    let resultaat: Result<Value, String> = match cli.cmd {
        Command::Serve { port } => {
            if let Err(e) = openos_server::serve(opslag, port).await {
                eprintln!("Serverfout: {e}");
                std::process::exit(1);
            }
            return;
        }
        Command::Snede {
            tekst,
            soort,
            op_id,
        } => opslag
            .snede(&zicht, &tekst, soort.as_deref(), op_id.as_deref(), now)
            .map(|a| serde_json::to_value(a).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Maken {
            soort,
            invoer,
            spoor,
            op_id,
        } => lees_invoer_json(&invoer).and_then(|val| {
            let meta = opslag
                .register()
                .vind(&soort)
                .map_err(|e| e.to_string())?
                .meta();
            let partitie = zicht
                .partities()
                .iter()
                .find(|p| p.klasse() == meta.klasse)
                .cloned()
                .ok_or_else(|| "Soort valt buiten het actieve zicht.".to_string())?;
            opslag
                .maken(
                    &zicht,
                    MaakVerzoek {
                        soort_id: soort,
                        partitie,
                        invoer: val,
                        spoor_id: spoor,
                        op_id,
                        tijd_us: now,
                    },
                )
                .map(|a| serde_json::to_value(a).unwrap_or(Value::Null))
                .map_err(|e| e.to_string())
        }),
        Command::Openen { spoor } => opslag
            .openen(&zicht, &spoor)
            .map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Lijst { soort } => Ok(serde_json::to_value(
            opslag.lijst(&zicht, soort.as_deref()),
        )
        .unwrap_or(Value::Null)),
        Command::Zoeken { query, limiet } => Ok(serde_json::to_value(
            opslag.zoeken(&zicht, &query, limiet),
        )
        .unwrap_or(Value::Null)),
        Command::Verbinden {
            bron,
            doel,
            aard,
            op_id,
        } => opslag
            .verbinden(&zicht, &bron, &doel, &aard, op_id.as_deref(), now)
            .map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Undo { spoor } => opslag
            .terugkijken_undo(&zicht, &spoor, now)
            .map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Redo { spoor } => opslag
            .terugkijken_redo(&zicht, &spoor, now)
            .map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Ab { spoor } => opslag
            .vergelijk_ab(&zicht, &spoor)
            .map(|ab| serde_json::to_value(ab).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Uitbrengen {
            spoor,
            uit_naam,
            op_id,
        } => {
            // P4: Valideer uitvoerpad binnen `<data>/uit/` VÓÓR uitbrengen (zodat nooit budget verloren gaat bij schrijffout).
            let doel_pad = if let Some(naam) = uit_naam {
                let schoon = naam.trim();
                if schoon.is_empty()
                    || schoon.contains('/')
                    || schoon.contains('\\')
                    || schoon.contains("..")
                    || schoon.contains(':')
                {
                    Err("Ongeldige uitvoerbestandsnaam (alleen bestandsnaam binnen data/uit/ toegestaan).".to_string())
                } else {
                    let uit_dir = cli.data.join("uit");
                    match std::fs::create_dir_all(&uit_dir) {
                        Err(e) => Err(format!("Kan uitvoermap niet aanmaken: {e}")),
                        Ok(()) => {
                            let pad = uit_dir.join(schoon);
                            if pad.exists() {
                                Err(format!(
                                    "Uitvoerbestand {} bestaat al (overschrijven geweigerd).",
                                    pad.display()
                                ))
                            } else {
                                Ok(Some(pad))
                            }
                        }
                    }
                }
            } else {
                Ok(None)
            };
            doel_pad.and_then(|pad_opt| {
                opslag
                    .uitbrengen(&zicht, &spoor, op_id.as_deref(), now)
                    .map_err(|e| e.to_string())
                    .and_then(|ant| {
                        let (soort_vrijgave, scope, gegevens) = match &ant {
                            UitbrengAntwoord::Publiek(p) => ("publiek", None, p.gegevens()),
                            UitbrengAntwoord::Klant(k) => {
                                ("klant", Some(k.scope()), k.gegevens())
                            }
                        };
                        if let Some(pad) = pad_opt {
                            use std::io::Write;
                            let mut f = std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(&pad)
                                .map_err(|e| format!("Kan artefact niet aanmaken: {e}"))?;
                            f.write_all(&gegevens.artefact.bytes)
                                .map_err(|e| format!("Kan artefact niet schrijven: {e}"))?;
                        }
                        Ok(json!({
                            "vrijgave": soort_vrijgave,
                            "scope": scope,
                            "referentie": gegevens.referentie,
                            "bestandsnaam": gegevens.artefact.bestandsnaam,
                            "mime_type": gegevens.artefact.mime_type,
                            "bytes": gegevens.artefact.bytes.len(),
                            "samenvatting": gegevens.artefact.samenvatting,
                        }))
                    })
            })
        }
        Command::Stop { opheffen, reden } => opslag
            .zet_stop(!opheffen, if opheffen { "" } else { &reden }, now)
            .map(|b| serde_json::to_value(b).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::BeschermdeWeek { uit } => opslag
            .zet_beschermde_week(!uit, now)
            .map(|b| serde_json::to_value(b).unwrap_or(Value::Null))
            .map_err(|e| e.to_string()),
        Command::Kosmos { sa_hz } => {
            Ok(serde_json::to_value(opslag.kosmos(&zicht, sa_hz, now)).unwrap_or(Value::Null))
        }
        Command::Dagstaat => {
            Ok(serde_json::to_value(opslag.dagstaat(&zicht, now)).unwrap_or(Value::Null))
        }
        Command::Soorten | Command::Bench { .. } => unreachable!(),
    };

    match resultaat {
        Ok(val) => println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default()),
        Err(e) => {
            eprintln!("Fout: {e}");
            std::process::exit(1);
        }
    }
}

fn run_bench(aantal: usize) {
    let tmp = std::env::temp_dir().join(format!("openos-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("bench dir");

    let t0 = Instant::now();
    let opslag = OpenOSOpslag::open(&tmp, bouw_register()).expect("open");
    let koud_leeg_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let z = Zicht::prive_basis();
    let now = Utc::now().timestamp_micros();
    let t_write = Instant::now();
    for i in 0..aantal {
        opslag
            .snede(
                &z,
                &format!("Proefnotitie {i} over tekening 40 mm en huizen in Amsterdam"),
                Some("mnemos"),
                None,
                now + i as i64,
            )
            .expect("snede");
    }
    let write_ms = t_write.elapsed().as_secs_f64() * 1000.0;
    drop(opslag);

    let t_reopen = Instant::now();
    let opslag2 = OpenOSOpslag::open(&tmp, bouw_register()).expect("reopen");
    let reopen_ms = t_reopen.elapsed().as_secs_f64() * 1000.0;

    let t_zoek = Instant::now();
    let hits = opslag2.zoeken(&z, "huizen tekening", 10);
    let zoek_ms = t_zoek.elapsed().as_secs_f64() * 1000.0;

    let t_kosmos = Instant::now();
    let k = opslag2.kosmos(&z, STANDAARD_SA_HZ, now + aantal as i64);
    let kosmos_ms = t_kosmos.elapsed().as_secs_f64() * 1000.0;

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "aantal_atomen": aantal,
            "koud_leeg_open_ms": (koud_leeg_ms * 100.0).round() / 100.0,
            "schrijven_ms": (write_ms * 100.0).round() / 100.0,
            "heropenen_ms": (reopen_ms * 100.0).round() / 100.0,
            "bm25_top10_ms": (zoek_ms * 1000.0).round() / 1000.0,
            "bm25_hits": hits.len(),
            "kosmos_ms": (kosmos_ms * 100.0).round() / 100.0,
            "wortel_zones": k.wortel.zones.len(),
            "dagstaat_king_wen": k.dagstaat.king_wen_nr,
        }))
        .unwrap_or_default()
    );
    drop(opslag2);
    let _ = std::fs::remove_dir_all(&tmp);
}
