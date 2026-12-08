#![forbid(unsafe_code)]
//! OpenOS meetbank: exacte statistiek op gehele microseconden plus een efficiëntieratel.
//!
//! Mediaan, p95 en spreiding worden zonder floating point berekend. De drempel kan alleen
//! strenger worden: een p95 binnen de drempel scherpt hem aan, een p95 erboven is een
//! regressie (`Stand::Gat`, ernst 0.8) en laat de oude drempel staan.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const SOORT_ID: &str = "openos";
pub const MAX_METINGEN: usize = 100_000;
pub const REGRESSIE_ERNST: f32 = 0.8;

static DREMPEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)drempel\s*[:=]?\s*(\d+)").expect("geldige regex"));
static VORIGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)vorige\s*[:=]?\s*([\d\s,;]+)").expect("geldige regex"));
static MACHINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?im)machine\s*[:=]\s*([^\n]+)$").expect("geldige regex"));
static GETAL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").expect("geldige regex"));

/// Exacte statistiek van een meetreeks in gehele microseconden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Statistiek {
    pub n: usize,
    pub min: u64,
    pub max: u64,
    /// Twee keer de mediaan, zodat een halve microseconde exact blijft.
    pub mediaan_x2: u128,
    pub p95: u64,
    /// 0-geïndexeerde plek van p95 in de gesorteerde reeks: `ceil(0.95 * n) - 1`.
    pub p95_index: usize,
    pub spreiding: u64,
}

impl Statistiek {
    pub fn bereken(metingen: &[u64]) -> Option<Self> {
        if metingen.is_empty() {
            return None;
        }
        let mut s = metingen.to_vec();
        s.sort_unstable();
        let n = s.len();
        let mediaan_x2 = if n % 2 == 1 {
            u128::from(s[n / 2]) * 2
        } else {
            u128::from(s[n / 2 - 1]) + u128::from(s[n / 2])
        };
        // ceil(0.95 * n) = ceil(95 n / 100), exact op gehele getallen.
        let p95_index = (95 * n).div_ceil(100) - 1;
        Some(Statistiek {
            n,
            min: s[0],
            max: s[n - 1],
            mediaan_x2,
            p95: s[p95_index],
            p95_index,
            spreiding: s[n - 1] - s[0],
        })
    }
}

/// Uitkomst van de efficiëntieratel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ratel {
    /// Geen oude drempel: de p95 wordt de eerste drempel.
    Eerste { nieuwe: u64 },
    /// p95 binnen de drempel: de drempel wordt `min(oud, p95)`.
    Binnen { oud: u64, nieuwe: u64 },
    /// p95 boven de drempel: regressie, de drempel blijft staan.
    Regressie { oud: u64, p95: u64 },
}

impl Ratel {
    pub fn bereken(p95: u64, oude_drempel: Option<u64>) -> Self {
        match oude_drempel {
            None => Ratel::Eerste { nieuwe: p95 },
            Some(oud) if p95 <= oud => Ratel::Binnen {
                oud,
                nieuwe: oud.min(p95),
            },
            Some(oud) => Ratel::Regressie { oud, p95 },
        }
    }

    pub fn nieuwe_drempel(self) -> u64 {
        match self {
            Ratel::Eerste { nieuwe } | Ratel::Binnen { nieuwe, .. } => nieuwe,
            Ratel::Regressie { oud, .. } => oud,
        }
    }
}

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

/// Een geheel getal als JSON, ook buiten het bereik van i64.
fn geheel(x: i128) -> Value {
    if let Ok(v) = i64::try_from(x) {
        json!(v)
    } else if let Ok(v) = u64::try_from(x) {
        json!(v)
    } else {
        json!(x as f64)
    }
}

/// Een getal gegeven in halven: geheel als het kan, anders met `.5`.
fn uit_halven(x2: i128) -> Value {
    if x2 % 2 == 0 {
        geheel(x2 / 2)
    } else {
        json!(x2 as f64 / 2.0)
    }
}

fn stat_json(s: &Statistiek) -> Value {
    json!({
        "n": s.n,
        "min_us": s.min,
        "max_us": s.max,
        "mediaan_us": uit_halven(s.mediaan_x2 as i128),
        "p95_us": s.p95,
        "p95_index": s.p95_index,
        "spreiding_us": s.spreiding,
    })
}

fn als_object(invoer: &Value) -> Result<Map<String, Value>, KernFout> {
    match invoer {
        Value::Object(m) => Ok(m.clone()),
        Value::String(s) => {
            let mut m = Map::new();
            m.insert("tekst".into(), Value::String(s.clone()));
            Ok(m)
        }
        _ => Err(fout("invoer moet een object of een losse tekst zijn")),
    }
}

fn tekst_veld<'a>(obj: &'a Map<String, Value>, sleutel: &str) -> Result<Option<&'a str>, KernFout> {
    match obj.get(sleutel) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(fout(format!("{sleutel} moet een tekenreeks zijn"))),
    }
}

fn lees_reeks(v: &Value, wat: &str) -> Result<Vec<u64>, KernFout> {
    let a = v
        .as_array()
        .ok_or_else(|| fout(format!("{wat} moet een lijst met gehele microseconden zijn")))?;
    if a.len() > MAX_METINGEN {
        return Err(fout(format!("{wat}: hoogstens {MAX_METINGEN} metingen")));
    }
    a.iter()
        .enumerate()
        .map(|(i, x)| {
            x.as_u64().ok_or_else(|| {
                fout(format!(
                    "{wat}: waarde {} ({x}) is geen geheel getal van 0 of meer",
                    i + 1
                ))
            })
        })
        .collect()
}

fn getallen(tekst: &str) -> Vec<u64> {
    GETAL_RE
        .find_iter(tekst)
        .filter_map(|m| m.as_str().parse().ok())
        .collect()
}

/// Wat losse tekst als "10 20 30 40 50 drempel 60" oplevert.
#[derive(Debug, Default)]
struct TekstLezing {
    metingen: Vec<u64>,
    drempel: Option<u64>,
    vorige: Option<Vec<u64>>,
    machine: Option<String>,
}

fn lees_tekst(tekst: &str) -> TekstLezing {
    let mut rest = tekst.to_string();
    let machine = MACHINE_RE
        .captures(&rest)
        .map(|c| c[1].trim().to_string());
    rest = MACHINE_RE.replace_all(&rest, " ").into_owned();
    let drempel = DREMPEL_RE.captures(&rest).and_then(|c| c[1].parse().ok());
    rest = DREMPEL_RE.replace_all(&rest, " ").into_owned();
    let vorige = VORIGE_RE.captures(&rest).map(|c| getallen(&c[1]));
    rest = VORIGE_RE.replace_all(&rest, " ").into_owned();
    TekstLezing {
        metingen: getallen(&rest),
        drempel,
        vorige: vorige.filter(|v| !v.is_empty()),
        machine,
    }
}

pub struct OpenOsSoort;

impl Soort for OpenOsSoort {
    fn meta(&self) -> SoortMeta {
        let veld = |sleutel: &str, label: &str, soort, verplicht, voorbeeld: &str| VeldSchema {
            sleutel: sleutel.into(),
            label: label.into(),
            soort,
            verplicht,
            voorbeeld: voorbeeld.into(),
        };
        SoortMeta {
            id: SOORT_ID.into(),
            naam: "OpenOS meetbank".into(),
            korte_zin: "Exacte mediaan, p95 en spreiding, met een drempel die alleen strenger kan.".into(),
            richting: Richting::Gevolg,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![
                veld("titel", "Titel", VeldType::Tekst, false, "Opstarttijd"),
                veld("metingen_us", "Metingen in microseconden", VeldType::Lijst, true, "[10, 20, 30, 40, 50]"),
                veld("drempel_us", "Huidige drempel in microseconden", VeldType::Getal, false, "60"),
                veld("vorige_metingen_us", "Vorige metingen", VeldType::Lijst, false, "[12, 22, 31, 44, 58]"),
                veld("machine", "Machine", VeldType::Tekst, false, "laptop 2"),
                veld("tekst", "Of als losse tekst", VeldType::LangeTekst, false, "10 20 30 40 50 drempel 60"),
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let obj = als_object(invoer)?;
        let tl = tekst_veld(&obj, "tekst")?.map(lees_tekst).unwrap_or_default();

        let metingen = match obj.get("metingen_us").filter(|v| !v.is_null()) {
            Some(v) => lees_reeks(v, "metingen_us")?,
            None => tl.metingen,
        };
        if metingen.len() > MAX_METINGEN {
            return Err(fout(format!("hoogstens {MAX_METINGEN} metingen")));
        }
        let stat = Statistiek::bereken(&metingen)
            .ok_or_else(|| fout("geef minstens een meting in microseconden"))?;
        let drempel = match obj.get("drempel_us") {
            None | Some(Value::Null) => tl.drempel,
            Some(v) => Some(v.as_u64().ok_or_else(|| {
                fout("drempel_us moet een geheel getal van 0 of meer zijn")
            })?),
        };
        let vorige = match obj.get("vorige_metingen_us").filter(|v| !v.is_null()) {
            Some(v) => Some(lees_reeks(v, "vorige_metingen_us")?),
            None => tl.vorige,
        };
        let vorige_stat = match &vorige {
            Some(v) => Some(
                Statistiek::bereken(v)
                    .ok_or_else(|| fout("vorige_metingen_us is leeg"))?,
            ),
            None => None,
        };
        let machine = tekst_veld(&obj, "machine")?
            .map(str::to_string)
            .or(tl.machine)
            .map(|m| m.trim().chars().take(80).collect::<String>())
            .filter(|m| !m.is_empty());
        let titel = tekst_veld(&obj, "titel")?
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| t.chars().take(200).collect::<String>())
            .unwrap_or_else(|| match &machine {
                Some(m) => format!("Meetbank op {m}"),
                None => "Meetbank".into(),
            });

        let ratel = Ratel::bereken(stat.p95, drempel);
        let nieuwe = ratel.nieuwe_drempel();
        let (stand, gat_ernst, uitkomst, oordeel) = match ratel {
            Ratel::Eerste { nieuwe } => (
                Stand::Waarde,
                0.0,
                "eerste",
                format!("eerste drempel vastgelegd op {nieuwe} us"),
            ),
            Ratel::Binnen { oud, nieuwe } if nieuwe < oud => (
                Stand::Waarde,
                0.0,
                "binnen",
                format!("binnen de drempel; aangescherpt van {oud} naar {nieuwe} us"),
            ),
            Ratel::Binnen { oud, .. } => (
                Stand::Waarde,
                0.0,
                "binnen",
                format!("precies op de drempel van {oud} us"),
            ),
            Ratel::Regressie { oud, p95 } => (
                Stand::Gat,
                REGRESSIE_ERNST,
                "regressie",
                format!("regressie: p95 {p95} us ligt {} us boven de drempel van {oud} us", p95 - oud),
            ),
        };

        let vergelijking = vorige_stat.as_ref().map(|v| {
            let d_med = stat.mediaan_x2 as i128 - v.mediaan_x2 as i128;
            let d_p95 = i128::from(stat.p95) - i128::from(v.p95);
            let d_spr = i128::from(stat.spreiding) - i128::from(v.spreiding);
            let richting = match d_p95.signum() {
                -1 => "sneller",
                1 => "trager",
                _ => "gelijk",
            };
            json!({
                "vorige": stat_json(v),
                "delta": {
                    "mediaan_us": uit_halven(d_med),
                    "p95_us": geheel(d_p95),
                    "spreiding_us": geheel(d_spr),
                },
                "richting": richting,
            })
        });

        let lading = json!({
            "versie": 1,
            "titel": titel,
            "machine": machine,
            "statistiek": stat_json(&stat),
            "drempel_us": drempel,
            "nieuwe_drempel_us": nieuwe,
            "uitkomst": uitkomst,
            "oordeel": oordeel,
            "vergelijking": vergelijking,
            "metingen_us": metingen,
        });

        let med = uit_halven(stat.mediaan_x2 as i128);
        let mut rijen = vec![
            WeergaveRij {
                sleutel: "Mediaan".into(),
                waarde: format!("{med} us over {} metingen", stat.n),
                stand: Stand::Waarde,
            },
            WeergaveRij {
                sleutel: "p95".into(),
                waarde: format!("{} us (plek {} van {})", stat.p95, stat.p95_index + 1, stat.n),
                stand,
            },
            WeergaveRij {
                sleutel: "Spreiding".into(),
                waarde: format!("{} us ({} tot {})", stat.spreiding, stat.min, stat.max),
                stand: Stand::Waarde,
            },
            WeergaveRij {
                sleutel: "Drempel".into(),
                waarde: oordeel.clone(),
                stand,
            },
        ];
        if let Some(v) = &vergelijking {
            rijen.push(WeergaveRij {
                sleutel: "Tegen vorige".into(),
                waarde: format!(
                    "{}: mediaan {}, p95 {}, spreiding {} us",
                    v["richting"].as_str().unwrap_or(""),
                    v["delta"]["mediaan_us"],
                    v["delta"]["p95_us"],
                    v["delta"]["spreiding_us"]
                ),
                stand: Stand::Waarde,
            });
        }

        let mut vrij = BTreeMap::new();
        vrij.insert("titel".into(), Value::String(titel.clone()));
        vrij.insert("n".into(), json!(stat.n));
        vrij.insert("mediaan_us".into(), med.clone());
        vrij.insert("p95_us".into(), json!(stat.p95));
        vrij.insert("spreiding_us".into(), json!(stat.spreiding));
        vrij.insert("nieuwe_drempel_us".into(), json!(nieuwe));

        let mut zoektekst = format!("openos meetbank {titel} {uitkomst}");
        if let Some(m) = &machine {
            zoektekst.push_str(&format!(" {m}"));
        }

        Ok(NormalisatieUitkomst {
            samenvatting: format!(
                "Mediaan {med} us, p95 {} us, spreiding {} us; {oordeel}.",
                stat.p95, stat.spreiding
            ),
            titel,
            stand,
            lading,
            zoektekst,
            levende_kleur: None,
            gat_ernst,
            vrijgeefbare_velden: vrij,
            weergave_rijen: rijen,
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let stat = lading
            .get("statistiek")
            .filter(|s| s.is_object())
            .ok_or_else(|| KernFout::UitbrengGeweigerd("lading mist de statistiek".into()))?;
        let rapport = json!({
            "rapport": "openos-openos-meetbank",
            "versie": 1,
            "titel": titel,
            "machine": lading.get("machine"),
            "eenheid": "microseconde",
            "statistiek": stat,
            "p95_regel": "index ceil(0.95 * n) - 1 in de oplopend gesorteerde reeks",
            "drempel_us": lading.get("drempel_us"),
            "nieuwe_drempel_us": lading.get("nieuwe_drempel_us"),
            "uitkomst": lading.get("uitkomst"),
            "oordeel": lading.get("oordeel"),
            "vergelijking": lading.get("vergelijking"),
            "metingen_us": lading.get("metingen_us"),
        });
        let bytes = serde_json::to_vec_pretty(&rapport)
            .map_err(|e| KernFout::UitbrengGeweigerd(format!("rapport niet te schrijven: {e}")))?;
        Ok(UitbrengResultaat {
            bestandsnaam: "meetbank.json".into(),
            mime_type: "application/json".into(),
            samenvatting: format!(
                "Meetrapport: {}",
                lading.get("oordeel").and_then(Value::as_str).unwrap_or("")
            ),
            bytes,
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tien_tot_vijftig_met_drempel_zestig() {
        let u = OpenOsSoort
            .normaliseer(&json!({"metingen_us": [50, 10, 40, 20, 30], "drempel_us": 60}), 0)
            .unwrap();
        let s = &u.lading["statistiek"];
        assert_eq!(s["mediaan_us"], 30);
        assert_eq!(s["p95_us"], 50);
        assert_eq!(s["p95_index"], 4);
        assert_eq!(s["spreiding_us"], 40);
        assert_eq!(u.lading["nieuwe_drempel_us"], 50);
        assert_eq!(u.lading["uitkomst"], "binnen");
        assert_eq!(u.stand, Stand::Waarde);
        assert_eq!(u.gat_ernst, 0.0);
    }

    #[test]
    fn p95_boven_drempel_is_regressie() {
        let u = OpenOsSoort
            .normaliseer(&json!({"metingen_us": [10, 20, 30, 40, 100], "drempel_us": 60}), 0)
            .unwrap();
        assert_eq!(u.stand, Stand::Gat);
        assert_eq!(u.gat_ernst, 0.8);
        assert_eq!(u.lading["uitkomst"], "regressie");
        // De ratel laat een regressie nooit de drempel verruimen.
        assert_eq!(u.lading["nieuwe_drempel_us"], 60);
    }

    #[test]
    fn zonder_drempel_wordt_p95_de_eerste_drempel() {
        let u = OpenOsSoort.normaliseer(&json!({"metingen_us": [7]}), 0).unwrap();
        assert_eq!(u.lading["nieuwe_drempel_us"], 7);
        assert_eq!(u.lading["uitkomst"], "eerste");
    }

    #[test]
    fn mediaan_en_p95_op_gehele_getallen() {
        let s = Statistiek::bereken(&[1, 2, 3, 4]).unwrap();
        assert_eq!(s.mediaan_x2, 5);
        assert_eq!(uit_halven(5), json!(2.5));
        let s = Statistiek::bereken(&[10, 20, 30, 40]).unwrap();
        assert_eq!(uit_halven(s.mediaan_x2 as i128), json!(25));
        let honderd: Vec<u64> = (1..=100).collect();
        let s = Statistiek::bereken(&honderd).unwrap();
        assert_eq!((s.p95_index, s.p95), (94, 95));
        let twintig: Vec<u64> = (1..=20).collect();
        assert_eq!(Statistiek::bereken(&twintig).unwrap().p95, 19);
        let s = Statistiek::bereken(&[u64::MAX, u64::MAX]).unwrap();
        assert_eq!(uit_halven(s.mediaan_x2 as i128), json!(u64::MAX));
        assert_eq!(s.spreiding, 0);
        assert!(Statistiek::bereken(&[]).is_none());
    }

    #[test]
    fn vergelijking_met_vorige_geeft_exacte_deltas() {
        let u = OpenOsSoort
            .normaliseer(
                &json!({
                    "metingen_us": [10, 20, 30, 40, 50],
                    "vorige_metingen_us": [10, 20, 31, 40, 60],
                }),
                0,
            )
            .unwrap();
        let v = &u.lading["vergelijking"];
        assert_eq!(v["delta"]["mediaan_us"], -1);
        assert_eq!(v["delta"]["p95_us"], -10);
        assert_eq!(v["delta"]["spreiding_us"], -10);
        assert_eq!(v["richting"], "sneller");
        let u = OpenOsSoort
            .normaliseer(&json!({"metingen_us": [1, 2], "vorige_metingen_us": [1, 1]}), 0)
            .unwrap();
        assert_eq!(u.lading["vergelijking"]["delta"]["mediaan_us"], json!(0.5));
    }

    #[test]
    fn losse_tekst_haalt_getallen_en_drempel_eruit() {
        let u = OpenOsSoort
            .normaliseer(&json!("10 20 30 40 50 drempel 60\nmachine: laptop 2"), 0)
            .unwrap();
        assert_eq!(u.lading["metingen_us"], json!([10, 20, 30, 40, 50]));
        assert_eq!(u.lading["drempel_us"], 60);
        assert_eq!(u.lading["nieuwe_drempel_us"], 50);
        assert_eq!(u.lading["machine"], "laptop 2");
        assert_eq!(u.titel, "Meetbank op laptop 2");
        let u = OpenOsSoort
            .normaliseer(&json!("12 14 16 vorige: 11 13 15"), 0)
            .unwrap();
        assert_eq!(u.lading["metingen_us"], json!([12, 14, 16]));
        assert_eq!(u.lading["vergelijking"]["delta"]["p95_us"], 1);
    }

    #[test]
    fn ongeldige_metingen_worden_geweigerd() {
        for slecht in [
            json!({"metingen_us": []}),
            json!({"metingen_us": [10, -5]}),
            json!({"metingen_us": [1.5]}),
            json!({"metingen_us": "10 20"}),
            json!({"metingen_us": [1], "drempel_us": -1}),
            json!({"metingen_us": [1], "vorige_metingen_us": []}),
            json!("geen getallen hier"),
        ] {
            assert!(matches!(
                OpenOsSoort.normaliseer(&slecht, 0),
                Err(KernFout::OngeldigeInvoer { .. })
            ), "{slecht}");
        }
    }

    #[test]
    fn meetrapport_is_geldige_json() {
        let s = OpenOsSoort;
        let u = s
            .normaliseer(&json!({"metingen_us": [10, 20, 30, 40, 50], "drempel_us": 60}), 0)
            .unwrap();
        let r = s.uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden).unwrap();
        assert_eq!(r.bestandsnaam, "meetbank.json");
        assert_eq!(r.mime_type, "application/json");
        assert!(!r.telt_voor_weekbudget);
        let v: Value = serde_json::from_slice(&r.bytes).unwrap();
        assert_eq!(v["statistiek"]["p95_us"], 50);
        assert_eq!(v["nieuwe_drempel_us"], 50);
        assert_eq!(v["eenheid"], "microseconde");
    }

    #[test]
    fn meta_klopt() {
        let m = OpenOsSoort.meta();
        assert_eq!(m.id, "openos");
        assert_eq!(m.richting, Richting::Gevolg);
        assert_eq!(m.klasse, KlasseNaam::Eigen);
    }
}
