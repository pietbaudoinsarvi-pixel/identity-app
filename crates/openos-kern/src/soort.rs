#![forbid(unsafe_code)]

use crate::klasse::{KlasseNaam, Richting, Stand, Werking};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum KernFout {
    #[error("Onbekende soort: {0}")]
    OnbekendeSoort(String),
    #[error("Ongeldige invoer voor {soort}: {reden}")]
    OngeldigeInvoer { soort: String, reden: String },
    #[error("Uitbrengen niet ondersteund of geblokkeerd: {0}")]
    UitbrengGeweigerd(String),
}

/// Veldbeschrijving waarmee de ene generieke UI elk domein rendert zonder eigen JavaScript per soort.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeldSchema {
    pub sleutel: String,
    pub label: String,
    pub soort: VeldType,
    pub verplicht: bool,
    pub voorbeeld: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VeldType {
    Tekst,
    LangeTekst,
    Getal,
    Keuze,
    Lijst,
    Json,
}

/// Resultaat van het normaliseren en doorrekenen van een domeininvoer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalisatieUitkomst {
    pub titel: String,
    pub stand: Stand,
    /// Genormaliseerde, deterministische JSON-lading die op schijf wordt bewaard.
    pub lading: Value,
    /// Tekst voor de partitie-gebonden BM25-zoekindex.
    pub zoektekst: String,
    /// Korte menselijke samenvatting (max 1-2 zinnen, geen em-dashes).
    pub samenvatting: String,
    /// Optionele kleur wanneer iets leeft (klank, kunst, live signaal).
    pub levende_kleur: Option<String>,
    /// Ernst van een eventueel Gat (0.0..=1.0) voor kerfbreedte en zweving.
    pub gat_ernst: f32,
    /// Vrijgeefbare velden (uitsluitend wat ooit via PubliekZicht of KlantVrijgave naar buiten mag).
    pub vrijgeefbare_velden: BTreeMap<String, Value>,
    /// Uitkomst-details voor directe weergave in het generieke werkvlak.
    pub weergave_rijen: Vec<WeergaveRij>,
}

/// Eén generieke resultaatregel in het werkvlak (zonder domeinspecifieke UI-code).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeergaveRij {
    pub sleutel: String,
    pub waarde: String,
    pub stand: Stand,
}

/// Uitvoer van het werkwoord `Uitbrengen`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UitbrengResultaat {
    pub bestandsnaam: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub samenvatting: String,
    /// True wanneer dit uitbrengen een extern gesprek/budget-eenheid kost (Agent S 3/week).
    pub telt_voor_weekbudget: bool,
}

/// Gedeelde vaste envelop van elk atoom op schijf (klein, vast aantal velden: P5).
/// Bevat bewust GEEN afgeleide `Bos`-velden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelop {
    pub spoor_id: String,
    pub revisie_hash: String,
    pub vorige: Option<String>,
    pub soort_id: String,
    pub schema_versie: u32,
    pub bron_hash: String,
    pub tijd_us: i64,
    pub stand: Stand,
    pub titel: String,
    pub werking: Werking,
    pub relaties: Vec<Relatie>,
}

/// Gerichte herkomstlink tussen twee atomen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relatie {
    pub doel_spoor: String,
    pub aard: String,
}

/// Metadata over een geregistreerde `Soort`, bedoeld voor de Kosmos en de generieke UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoortMeta {
    pub id: String,
    pub naam: String,
    pub korte_zin: String,
    pub richting: Richting,
    pub klasse: KlasseNaam,
    pub schema_versie: u32,
    pub velden: Vec<VeldSchema>,
}

/// De open trait die de kern domein-agnostisch maakt (P5: een 13e soort vereist 0 wijzigingen in kern/membraan/server).
pub trait Soort: Send + Sync {
    fn meta(&self) -> SoortMeta;

    /// Normaliseert, valideert en rekent de domeininvoer deterministisch door.
    fn normaliseer(&self, invoer: &Value, tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout>;

    /// Produceert het concrete uitbreng-artefact (HTML, WAV, Klasse1Blad JSON, Markdown, etc.).
    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout>;
}

/// Canonieke SHA-256 hash van een JSON-waarde (sleutels gesorteerd via BTreeMap-recursie).
pub fn canonieke_hash(v: &Value) -> [u8; 32] {
    let mut out = String::new();
    schrijf_canoniek(v, &mut out);
    Sha256::digest(out.as_bytes()).into()
}

fn schrijf_canoniek(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => out.push_str(&serde_json::to_string(s).unwrap_or_default()),
        Value::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                schrijf_canoniek(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_default());
                out.push(':');
                schrijf_canoniek(&map[*k], out);
            }
            out.push('}');
        }
    }
}

/// Centraal register van alle aangehaakte `Soort`-implementaties.
#[derive(Default, Clone)]
pub struct Register {
    soorten: BTreeMap<String, Arc<dyn Soort>>,
}

impl Register {
    pub fn nieuw() -> Self {
        Self::default()
    }

    pub fn registreer(&mut self, soort: Arc<dyn Soort>) {
        let id = soort.meta().id;
        self.soorten.insert(id, soort);
    }

    pub fn vind(&self, id: &str) -> Result<Arc<dyn Soort>, KernFout> {
        self.soorten
            .get(id)
            .cloned()
            .ok_or_else(|| KernFout::OnbekendeSoort(id.to_string()))
    }

    pub fn alle_meta(&self) -> Vec<SoortMeta> {
        self.soorten.values().map(|s| s.meta()).collect()
    }

    pub fn aantal(&self) -> usize {
        self.soorten.len()
    }
}
