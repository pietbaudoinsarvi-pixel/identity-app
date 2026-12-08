#![forbid(unsafe_code)]
//! Identity: een gesprek vouwen, met twee doorzichtige spar-perspectieven.
//!
//! Beide wachters zijn vaste, lokale regels (expliciet gelabeld als "lokale regelmodus"),
//! geen taalmodel. De Vragenwachter wijst vragen aan die niemand daarna beantwoordde; de
//! Bronnenwachter wijst feitelijke beweringen zonder bron aan. Elk bericht krijgt een plek
//! op de vaste Etz Chaim-tabel.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

const SOORT_ID: &str = "identity";
pub const MODUS: &str = "lokale regelmodus";
const MAX_BERICHTEN: usize = 2000;
const MAX_TEKENS: usize = 20_000;

/// Vaste Etz Chaim-tabel (versie 1): naam, betekenis in een gesprek, trefwoorden.
/// Volgorde van de tabel is de volgorde van de boom; de toewijzing gebruikt `VOORRANG`.
pub const SEFIROT: [(&str, &str, &[&str]); 11] = [
    ("Keter", "doel en bedoeling", &["doel", "doelen", "bedoeling", "missie", "waartoe", "visie"]),
    ("Chokhmah", "ingeving en idee", &["idee", "ideeën", "wat als", "stel dat", "misschien", "ingeving"]),
    ("Binah", "begrip en analyse", &["omdat", "dus", "analyse", "betekent", "verklaart", "oorzaak"]),
    ("Da'at", "open vraag, kennis die nog zoekt", &[]),
    ("Chesed", "ruimte en waardering", &["dank", "bedankt", "dankjewel", "fijn", "mooi", "welkom", "graag"]),
    ("Gevurah", "grens en tegenspraak", &["maar", "nee", "oneens", "niet eens", "klopt niet", "fout", "bezwaar", "grens", "weiger"]),
    ("Tiferet", "beslissing en evenwicht", &["besluit", "besluiten", "besloten", "we doen", "afgesproken", "akkoord", "kiezen voor", "gekozen", "beslist"]),
    ("Netzach", "plan en volharding", &["plan", "planning", "morgen", "volgende week", "doorzetten", "volhouden"]),
    ("Hod", "taal en vorm", &["formulering", "tekst", "woord", "woorden", "structuur", "uitleg"]),
    ("Yesod", "verbinding en afspraak", &["samen", "afspraak", "bellen", "contact", "ontmoeten", "verbinden"]),
    ("Malkuth", "uitvoer in de wereld", &["gedaan", "klaar", "verstuurd", "gebouwd", "opgeleverd", "geleverd", "live", "gepubliceerd", "verzonden"]),
];

/// Toewijzingsvolgorde: de eerste sefira waarvan een regel past, wint.
/// Beslissing gaat voor uitvoer, uitvoer voor tegenspraak, tegenspraak voor een open vraag.
const VOORRANG: [&str; 11] = [
    "Tiferet", "Malkuth", "Gevurah", "Da'at", "Keter", "Chokhmah", "Binah", "Netzach", "Yesod",
    "Chesed", "Hod",
];
const STANDAARD_SEFIRA: &str = "Hod";

static ZIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^.!?\n]+[.!?]*").expect("geldige regex"));
static PROCENT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)%|\bprocent\b").expect("geldige regex"));
static BEDRAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[€$]|\beuro\b|\beur\b").expect("geldige regex"));
static GETAL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d").expect("geldige regex"));
static ABSOLUUT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(altijd|nooit)\b").expect("geldige regex"));
static REGEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*([^:\n]{1,40}?)\s*:\s*(.+)$").expect("geldige regex"));
static BRON_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\(\[]\s*bron\s*:\s*([^\)\]]+?)\s*[\)\]]").expect("geldige regex")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bericht {
    pub afzender: String,
    pub tekst: String,
    pub bron: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenVraag {
    /// Berichtnummer, vanaf 1.
    pub bericht: usize,
    pub afzender: String,
    pub vraag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BronlozeClaim {
    pub bericht: usize,
    pub afzender: String,
    pub zin: String,
    pub soort: &'static str,
}

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

fn zinnen(tekst: &str) -> Vec<&str> {
    ZIN_RE
        .find_iter(tekst)
        .map(|m| m.as_str().trim())
        .filter(|z| z.chars().any(char::is_alphanumeric))
        .collect()
}

fn is_vraag(zin: &str) -> bool {
    zin.trim_end().ends_with('?')
}

fn zelfde_afzender(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Vragenwachter: elke vraag zonder later antwoord van iemand anders.
/// Een antwoord is een later bericht van een andere afzender met minstens een zin die zelf geen vraag is.
pub fn vragenwachter(berichten: &[Bericht]) -> Vec<OpenVraag> {
    let mut open = Vec::new();
    for (i, b) in berichten.iter().enumerate() {
        let beantwoord = berichten[i + 1..].iter().any(|later| {
            !zelfde_afzender(&later.afzender, &b.afzender)
                && zinnen(&later.tekst).iter().any(|z| !is_vraag(z))
        });
        if beantwoord {
            continue;
        }
        for z in zinnen(&b.tekst).into_iter().filter(|z| is_vraag(z)) {
            open.push(OpenVraag {
                bericht: i + 1,
                afzender: b.afzender.clone(),
                vraag: z.to_string(),
            });
        }
    }
    open
}

/// Welk soort feitelijke bewering een zin doet, of `None`.
pub fn soort_bewering(zin: &str) -> Option<&'static str> {
    if is_vraag(zin) {
        return None;
    }
    if PROCENT_RE.is_match(zin) {
        Some("procent")
    } else if BEDRAG_RE.is_match(zin) {
        Some("bedrag")
    } else if GETAL_RE.is_match(zin) {
        Some("getal")
    } else if ABSOLUUT_RE.is_match(zin) {
        Some("altijd of nooit")
    } else {
        None
    }
}

/// Bronnenwachter: elke feitelijke bewering in een bericht zonder `bron`.
pub fn bronnenwachter(berichten: &[Bericht]) -> Vec<BronlozeClaim> {
    let mut claims = Vec::new();
    for (i, b) in berichten.iter().enumerate() {
        if b.bron.as_deref().is_some_and(|s| !s.trim().is_empty()) {
            continue;
        }
        for z in zinnen(&b.tekst) {
            if let Some(soort) = soort_bewering(z) {
                claims.push(BronlozeClaim {
                    bericht: i + 1,
                    afzender: b.afzender.clone(),
                    zin: z.to_string(),
                    soort,
                });
            }
        }
    }
    claims
}

fn genormaliseerd(tekst: &str) -> String {
    let woorden: Vec<String> = tekst
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    format!(" {} ", woorden.join(" "))
}

/// Projecteert een bericht op de vaste Etz Chaim-tabel.
pub fn sefira_voor(tekst: &str) -> &'static str {
    let norm = genormaliseerd(tekst);
    let heeft_vraag = zinnen(tekst).iter().any(|z| is_vraag(z));
    for naam in VOORRANG {
        if naam == "Da'at" {
            if heeft_vraag {
                return "Da'at";
            }
            continue;
        }
        let (_, _, woorden) = SEFIROT
            .iter()
            .find(|(n, _, _)| *n == naam)
            .expect("voorrang noemt alleen sefirot uit de tabel");
        if woorden.iter().any(|w| norm.contains(&format!(" {w} "))) {
            return naam;
        }
    }
    STANDAARD_SEFIRA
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

fn bool_veld(obj: &Map<String, Value>, sleutel: &str, standaard: bool) -> Result<bool, KernFout> {
    match obj.get(sleutel) {
        None | Some(Value::Null) => Ok(standaard),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(fout(format!("{sleutel} moet true of false zijn"))),
    }
}

/// Leest losse tekst als gesprek: elke regel `Naam: tekst`, met optioneel `(bron: ...)`.
/// Een regel zonder naam hoort bij het vorige bericht.
pub fn lees_gesprek(tekst: &str) -> Vec<Bericht> {
    let mut uit: Vec<Bericht> = Vec::new();
    for regel in tekst.lines().map(str::trim).filter(|r| !r.is_empty()) {
        let (afzender, inhoud) = match REGEL_RE.captures(regel) {
            Some(c) if !c[1].contains(['(', '[', '/']) => {
                (Some(c[1].trim().to_string()), c[2].to_string())
            }
            _ => (None, regel.to_string()),
        };
        let bron = BRON_RE.captures(&inhoud).map(|c| c[1].trim().to_string());
        let schoon = BRON_RE.replace_all(&inhoud, "").trim().to_string();
        match (afzender, uit.last_mut()) {
            (None, Some(vorige)) => {
                vorige.tekst.push(' ');
                vorige.tekst.push_str(&schoon);
                if vorige.bron.is_none() {
                    vorige.bron = bron;
                }
            }
            (afz, _) => uit.push(Bericht {
                afzender: afz.unwrap_or_else(|| "onbekend".into()),
                tekst: schoon,
                bron,
            }),
        }
    }
    uit
}

fn lees_berichten(obj: &Map<String, Value>) -> Result<Vec<Bericht>, KernFout> {
    let berichten = if let Some(v) = obj.get("berichten").filter(|v| !v.is_null()) {
        let lijst = v.as_array().ok_or_else(|| fout("berichten moet een lijst zijn"))?;
        let mut uit = Vec::with_capacity(lijst.len());
        for (i, b) in lijst.iter().enumerate() {
            let veld = |k: &str| b.get(k).and_then(Value::as_str).map(str::trim);
            let afzender = veld("afzender")
                .filter(|s| !s.is_empty())
                .ok_or_else(|| fout(format!("bericht {} mist een afzender", i + 1)))?;
            let tekst = veld("tekst")
                .ok_or_else(|| fout(format!("bericht {} mist tekst", i + 1)))?;
            let bron = match b.get("bron") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) if s.trim().is_empty() => None,
                Some(Value::String(s)) => Some(s.trim().to_string()),
                Some(_) => return Err(fout(format!("bron van bericht {} moet tekst zijn", i + 1))),
            };
            uit.push(Bericht {
                afzender: afzender.to_string(),
                tekst: tekst.to_string(),
                bron,
            });
        }
        uit
    } else if let Some(t) = tekst_veld(obj, "tekst")? {
        lees_gesprek(t)
    } else {
        Vec::new()
    };
    if berichten.len() > MAX_BERICHTEN {
        return Err(fout(format!("hoogstens {MAX_BERICHTEN} berichten")));
    }
    if let Some(b) = berichten.iter().find(|b| b.tekst.chars().count() > MAX_TEKENS) {
        return Err(fout(format!(
            "een bericht van {} is langer dan {MAX_TEKENS} tekens",
            b.afzender
        )));
    }
    Ok(berichten)
}

pub struct IdentitySoort;

impl Soort for IdentitySoort {
    fn meta(&self) -> SoortMeta {
        let veld = |sleutel: &str, label: &str, soort, voorbeeld: &str| VeldSchema {
            sleutel: sleutel.into(),
            label: label.into(),
            soort,
            verplicht: false,
            voorbeeld: voorbeeld.into(),
        };
        SoortMeta {
            id: SOORT_ID.into(),
            naam: "Flow State".into(),
            korte_zin: "Een gesprek gevouwen, met open vragen en bronloze claims aangewezen.".into(),
            richting: Richting::Bron,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![
                veld("titel", "Titel", VeldType::Tekst, "Gesprek over de offerte"),
                veld("berichten", "Berichten", VeldType::Json, "[{\"afzender\":\"Anna\",\"tekst\":\"Wanneer leveren we?\"}]"),
                veld("rol", "Bekeken als", VeldType::Tekst, "voorzitter"),
                veld("spar_actief", "Wachters aan", VeldType::Keuze, "true"),
                veld("schaduw", "Schaduw: niets vrijgeven", VeldType::Keuze, "false"),
                veld("tekst", "Of als losse tekst", VeldType::LangeTekst, "Anna: Wanneer leveren we?\nBas: Vrijdag."),
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let obj = als_object(invoer)?;
        let berichten = lees_berichten(&obj)?;
        let spar = bool_veld(&obj, "spar_actief", true)?;
        let schaduw = bool_veld(&obj, "schaduw", false)?;
        let rol = tekst_veld(&obj, "rol")?
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .map(|r| r.chars().take(80).collect::<String>());
        let titel = match tekst_veld(&obj, "titel")?.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => t.chars().take(200).collect(),
            None => match berichten.first() {
                Some(b) => format!("Gesprek met {}", b.afzender),
                None => "Leeg gesprek".into(),
            },
        };

        let sefirot: Vec<&str> = berichten.iter().map(|b| sefira_voor(&b.tekst)).collect();
        let (open, claims) = if spar {
            (vragenwachter(&berichten), bronnenwachter(&berichten))
        } else {
            (Vec::new(), Vec::new())
        };

        let mut verdeling: Vec<Value> = Vec::new();
        for (naam, betekenis, _) in SEFIROT {
            let aantal = sefirot.iter().filter(|s| **s == naam).count();
            verdeling.push(json!({"sefira": naam, "betekenis": betekenis, "aantal": aantal}));
        }

        let afzenders: Vec<String> = {
            let mut v: Vec<String> = Vec::new();
            for b in &berichten {
                if !v.iter().any(|x| zelfde_afzender(x, &b.afzender)) {
                    v.push(b.afzender.clone());
                }
            }
            v
        };

        let (stand, gat_ernst) = if berichten.is_empty() {
            (Stand::Stilte, 0.0)
        } else if !open.is_empty() || !claims.is_empty() {
            let n = (open.len() + claims.len()) as f32;
            (Stand::Gat, (0.3 + 0.1 * n).min(1.0))
        } else {
            (Stand::Waarde, 0.0)
        };

        let lading = json!({
            "versie": 1,
            "titel": titel,
            "rol": rol,
            "spar_actief": spar,
            "schaduw": schaduw,
            "modus": MODUS,
            "afzenders": afzenders,
            "berichten": berichten.iter().zip(&sefirot).enumerate().map(|(i, (b, s))| json!({
                "nr": i + 1,
                "afzender": b.afzender,
                "tekst": b.tekst,
                "bron": b.bron,
                "sefira": s,
            })).collect::<Vec<_>>(),
            "vragenwachter": if spar { json!({
                "modus": MODUS,
                "open_vragen": open.iter().map(|v| json!({
                    "bericht": v.bericht, "afzender": v.afzender, "vraag": v.vraag,
                })).collect::<Vec<_>>(),
            }) } else { Value::Null },
            "bronnenwachter": if spar { json!({
                "modus": MODUS,
                "bronloze_claims": claims.iter().map(|c| json!({
                    "bericht": c.bericht, "afzender": c.afzender, "zin": c.zin, "soort": c.soort,
                })).collect::<Vec<_>>(),
            }) } else { Value::Null },
            "sefira_verdeling": verdeling,
        });

        let mut rijen = vec![WeergaveRij {
            sleutel: "Berichten".into(),
            waarde: format!("{} van {} afzenders", berichten.len(), afzenders.len()),
            stand: if berichten.is_empty() { Stand::Stilte } else { Stand::Waarde },
        }];
        if spar {
            rijen.push(WeergaveRij {
                sleutel: "Vragenwachter (lokale regelmodus)".into(),
                waarde: match open.len() {
                    0 => "elke vraag is beantwoord".into(),
                    n => format!("{n} vraag of vragen staan open"),
                },
                stand: if open.is_empty() { Stand::Waarde } else { Stand::Gat },
            });
            rijen.push(WeergaveRij {
                sleutel: "Bronnenwachter (lokale regelmodus)".into(),
                waarde: match claims.len() {
                    0 => "geen bronloze claims".into(),
                    n => format!("{n} bewering(en) zonder bron"),
                },
                stand: if claims.is_empty() { Stand::Waarde } else { Stand::Gat },
            });
        } else {
            rijen.push(WeergaveRij {
                sleutel: "Wachters".into(),
                waarde: "uit".into(),
                stand: Stand::Stilte,
            });
        }
        let zwaarste = SEFIROT
            .iter()
            .map(|(n, _, _)| (*n, sefirot.iter().filter(|s| *s == n).count()))
            .filter(|(_, a)| *a > 0)
            .max_by_key(|(_, a)| *a);
        if let Some((naam, aantal)) = zwaarste {
            rijen.push(WeergaveRij {
                sleutel: "Zwaartepunt in de boom".into(),
                waarde: format!("{naam} ({aantal} berichten)"),
                stand: Stand::Waarde,
            });
        }

        let samenvatting = if berichten.is_empty() {
            "Nog geen berichten.".to_string()
        } else if !spar {
            format!("{} berichten gevouwen; wachters staan uit.", berichten.len())
        } else {
            format!(
                "{} berichten gevouwen; {} open vragen en {} bronloze claims ({MODUS}).",
                berichten.len(),
                open.len(),
                claims.len()
            )
        };

        let mut zoektekst = format!("identity gesprek {titel}");
        for b in &berichten {
            zoektekst.push(' ');
            zoektekst.push_str(&b.afzender);
            zoektekst.push(' ');
            zoektekst.push_str(&b.tekst);
        }

        // Schaduw: wachters kijken mee, maar er gaat niets naar buiten.
        let mut vrij = BTreeMap::new();
        if !schaduw {
            vrij.insert("titel".into(), Value::String(titel.clone()));
            vrij.insert("aantal_berichten".into(), json!(berichten.len()));
            vrij.insert("sefira_verdeling".into(), lading["sefira_verdeling"].clone());
        }

        Ok(NormalisatieUitkomst {
            titel,
            stand,
            lading,
            zoektekst,
            samenvatting,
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
        let berichten = lading
            .get("berichten")
            .and_then(Value::as_array)
            .ok_or_else(|| KernFout::UitbrengGeweigerd("lading mist berichten".into()))?;
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let mut md = String::new();
        let _ = writeln!(md, "# {titel}\n");
        let _ = writeln!(
            md,
            "_{}: de Vragenwachter en de Bronnenwachter zijn vaste regels die je hieronder kunt nalopen, geen taalmodel._\n",
            hoofdletter(MODUS)
        );
        if let Some(rol) = lading.get("rol").and_then(Value::as_str) {
            let _ = writeln!(md, "Bekeken als: {rol}\n");
        }
        if lading.get("schaduw").and_then(Value::as_bool) == Some(true) {
            let _ = writeln!(md, "Schaduwmodus: dit verslag blijft binnen.\n");
        }

        let _ = writeln!(md, "## Gesprek\n");
        for b in berichten {
            let bron = b
                .get("bron")
                .and_then(Value::as_str)
                .map(|x| format!(" (bron: {x})"))
                .unwrap_or_default();
            let _ = writeln!(
                md,
                "{}. **{}** [{}]: {}{}",
                b["nr"],
                s(b, "afzender"),
                s(b, "sefira"),
                s(b, "tekst"),
                bron
            );
        }
        let _ = writeln!(md);

        match lading.get("vragenwachter").filter(|v| v.is_object()) {
            Some(v) => {
                let _ = writeln!(md, "## Vragenwachter\n");
                let open = v["open_vragen"].as_array().cloned().unwrap_or_default();
                if open.is_empty() {
                    let _ = writeln!(md, "Elke vraag kreeg later een antwoord van iemand anders.\n");
                }
                for o in &open {
                    let _ = writeln!(
                        md,
                        "- Bericht {}, {}: \"{}\" staat nog open.",
                        o["bericht"],
                        s(o, "afzender"),
                        s(o, "vraag")
                    );
                }
                if !open.is_empty() {
                    let _ = writeln!(md);
                }
                let _ = writeln!(md, "## Bronnenwachter\n");
                let claims = lading["bronnenwachter"]["bronloze_claims"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if claims.is_empty() {
                    let _ = writeln!(md, "Geen feitelijke bewering zonder bron.\n");
                }
                for c in &claims {
                    let _ = writeln!(
                        md,
                        "- Bericht {}, {}: \"{}\" ({}) heeft geen bron.",
                        c["bericht"],
                        s(c, "afzender"),
                        s(c, "zin"),
                        s(c, "soort")
                    );
                }
                if !claims.is_empty() {
                    let _ = writeln!(md);
                }
            }
            None => {
                let _ = writeln!(md, "Wachters stonden uit.\n");
            }
        }

        let _ = writeln!(md, "## Boom des levens\n");
        let _ = writeln!(md, "| Sefira | In dit gesprek | Berichten |");
        let _ = writeln!(md, "|---|---|---:|");
        for r in lading["sefira_verdeling"].as_array().into_iter().flatten() {
            let _ = writeln!(md, "| {} | {} | {} |", s(r, "sefira"), s(r, "betekenis"), r["aantal"]);
        }

        Ok(UitbrengResultaat {
            bestandsnaam: "gesprek.md".into(),
            mime_type: "text/markdown".into(),
            samenvatting: format!("Gespreksverslag van {} berichten", berichten.len()),
            bytes: md.into_bytes(),
            telt_voor_weekbudget: false,
        })
    }
}

fn hoofdletter(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gesprek() -> Value {
        json!({
            "titel": "Levering",
            "berichten": [
                {"afzender": "Anna", "tekst": "Wanneer leveren we de eerste versie?"},
                {"afzender": "Bas", "tekst": "Vrijdag, dat is afgesproken."},
                {"afzender": "Anna", "tekst": "Mooi. Klanten haken nu 40 procent vaker af. Kunnen we ook de prijs verlagen?"},
                {"afzender": "Anna", "tekst": "Het rapport staat online.", "bron": "https://example.org/rapport"},
            ]
        })
    }

    #[test]
    fn vraag_en_bronloze_claim_geven_een_gat() {
        let u = IdentitySoort.normaliseer(&gesprek(), 0).unwrap();
        assert_eq!(u.stand, Stand::Gat);
        assert!(u.gat_ernst > 0.0);
        let open = u.lading["vragenwachter"]["open_vragen"].as_array().unwrap();
        // De eerste vraag is door Bas beantwoord; de prijsvraag van Anna niet.
        assert_eq!(open.len(), 1);
        assert_eq!(open[0]["bericht"], 3);
        assert_eq!(open[0]["vraag"], "Kunnen we ook de prijs verlagen?");
        let claims = u.lading["bronnenwachter"]["bronloze_claims"].as_array().unwrap();
        assert_eq!(claims.len(), 1);
        assert_eq!(claims[0]["zin"], "Klanten haken nu 40 procent vaker af.");
        assert_eq!(claims[0]["soort"], "procent");
        assert_eq!(u.lading["vragenwachter"]["modus"], "lokale regelmodus");
        assert_eq!(u.lading["bronnenwachter"]["modus"], "lokale regelmodus");
    }

    #[test]
    fn beantwoord_en_met_bron_is_waarde() {
        let u = IdentitySoort
            .normaliseer(
                &json!({"berichten": [
                    {"afzender": "Anna", "tekst": "Hoeveel kost het?"},
                    {"afzender": "Bas", "tekst": "Het kost 1200 euro.", "bron": "offerte 2026-14"},
                ]}),
                0,
            )
            .unwrap();
        assert_eq!(u.stand, Stand::Waarde);
        assert_eq!(u.gat_ernst, 0.0);
    }

    #[test]
    fn eigen_vervolg_is_geen_antwoord_en_altijd_is_een_claim() {
        let b = vec![
            Bericht { afzender: "Anna".into(), tekst: "Werkt dit?".into(), bron: None },
            Bericht { afzender: "anna".into(), tekst: "Het werkt nooit.".into(), bron: None },
        ];
        assert_eq!(vragenwachter(&b).len(), 1);
        let c = bronnenwachter(&b);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].soort, "altijd of nooit");
    }

    #[test]
    fn sefira_projectie_volgt_de_vaste_tabel() {
        assert_eq!(sefira_voor("Wanneer leveren we?"), "Da'at");
        assert_eq!(sefira_voor("Nee, dat klopt niet."), "Gevurah");
        assert_eq!(sefira_voor("We doen het zo, besloten."), "Tiferet");
        assert_eq!(sefira_voor("De site is live en verstuurd."), "Malkuth");
        assert_eq!(sefira_voor("Wat is ons doel hier"), "Keter");
        assert_eq!(sefira_voor("Dank je, heel fijn."), "Chesed");
        assert_eq!(sefira_voor("Hallo allemaal"), "Hod");
        assert_eq!(SEFIROT.len(), 11);
        let u = IdentitySoort.normaliseer(&gesprek(), 0).unwrap();
        let b = u.lading["berichten"].as_array().unwrap();
        assert_eq!(b[0]["sefira"], "Da'at");
        assert_eq!(b[1]["sefira"], "Tiferet");
    }

    #[test]
    fn losse_tekst_wordt_een_gesprek() {
        let u = IdentitySoort
            .normaliseer(
                &json!("Anna: Wanneer leveren we?\nBas: Vrijdag 12 december (bron: planning v3)\nen dan meteen live."),
                0,
            )
            .unwrap();
        let b = u.lading["berichten"].as_array().unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[1]["afzender"], "Bas");
        assert_eq!(b[1]["bron"], "planning v3");
        assert_eq!(b[1]["tekst"], "Vrijdag 12 december en dan meteen live.");
        assert_eq!(u.stand, Stand::Waarde);
    }

    #[test]
    fn schaduw_geeft_niets_vrij_en_spar_uit_zet_wachters_uit() {
        let mut v = gesprek();
        v["schaduw"] = json!(true);
        let u = IdentitySoort.normaliseer(&v, 0).unwrap();
        assert!(u.vrijgeefbare_velden.is_empty());
        assert_eq!(u.stand, Stand::Gat);

        let mut v = gesprek();
        v["spar_actief"] = json!(false);
        let u = IdentitySoort.normaliseer(&v, 0).unwrap();
        assert!(u.lading["vragenwachter"].is_null());
        assert_eq!(u.stand, Stand::Waarde);
    }

    #[test]
    fn gespreksverslag_noemt_open_vraag_en_claim() {
        let s = IdentitySoort;
        let u = s.normaliseer(&gesprek(), 0).unwrap();
        let r = s.uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden).unwrap();
        assert_eq!(r.bestandsnaam, "gesprek.md");
        assert_eq!(r.mime_type, "text/markdown");
        assert!(!r.telt_voor_weekbudget);
        let md = String::from_utf8(r.bytes).unwrap();
        assert!(md.contains("Lokale regelmodus"));
        assert!(md.contains("Kunnen we ook de prijs verlagen?\" staat nog open"));
        assert!(md.contains("40 procent"));
        assert!(md.contains("| Tiferet |"));
        assert!(!md.contains('\u{2014}') && !md.contains('\u{2013}'));
    }

    #[test]
    fn ongeldige_berichten_worden_geweigerd() {
        for slecht in [
            json!({"berichten": [{"tekst": "zonder afzender"}]}),
            json!({"berichten": "geen lijst"}),
            json!({"berichten": [{"afzender": "A", "tekst": "x", "bron": 3}]}),
            json!({"spar_actief": "ja"}),
        ] {
            assert!(matches!(
                IdentitySoort.normaliseer(&slecht, 0),
                Err(KernFout::OngeldigeInvoer { .. })
            ));
        }
    }

    #[test]
    fn meta_klopt() {
        let m = IdentitySoort.meta();
        assert_eq!(m.id, "identity");
        assert_eq!(m.richting, Richting::Bron);
        assert_eq!(m.klasse, KlasseNaam::Eigen);
    }
}
