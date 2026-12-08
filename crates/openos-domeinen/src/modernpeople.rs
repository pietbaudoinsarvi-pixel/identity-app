#![forbid(unsafe_code)]
//! Modern People: een open tafel met stappen in een vaste volgorde en een feitenblad.
//!
//! Deze soort is `KlasseNaam::Open`: alles wat in de lading staat, mag gezien worden.
//! Daarom komen privéfeiten er nooit in; alleen hun aantal wordt bijgehouden.
//! Stappen worden topologisch gesorteerd met het algoritme van Kahn; een cyclus is ongeldig.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::LazyLock;

const SOORT_ID: &str = "modernpeople";
const MAX_STAPPEN: usize = 1000;
const MAX_FEITEN: usize = 1000;

static STAP_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*[-*]\s*\[( |x)\]\s*(?:([A-Za-z0-9_.-]+)\s*:\s*)?(.+?)\s*(?:\(\s*na\s*:\s*([^)]*)\))?\s*$")
        .expect("geldige regex")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stap {
    pub id: String,
    pub naam: String,
    pub na: Vec<String>,
    pub klaar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feit {
    pub tekst: String,
    pub openbaar: bool,
}

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

/// Sorteert stappen topologisch (Kahn). Bij gelijke beschikbaarheid gaat de stap voor
/// die eerder in de invoer stond, zodat de volgorde voorspelbaar is.
/// Geeft indices in `stappen` terug, of een fout met de stappen die in een cyclus vastzitten.
pub fn topologisch(stappen: &[Stap]) -> Result<Vec<usize>, String> {
    let index: BTreeMap<&str, usize> = stappen
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();
    let mut ingraad = vec![0usize; stappen.len()];
    let mut volgers: Vec<Vec<usize>> = vec![Vec::new(); stappen.len()];
    for (i, s) in stappen.iter().enumerate() {
        let mut gezien = BTreeSet::new();
        for voor in &s.na {
            let &j = index
                .get(voor.as_str())
                .ok_or_else(|| format!("stap {} wacht op onbekende stap {voor}", s.id))?;
            if j == i {
                return Err(format!("stap {} wacht op zichzelf", s.id));
            }
            if gezien.insert(j) {
                ingraad[i] += 1;
                volgers[j].push(i);
            }
        }
    }
    let mut klaar_voor: BTreeSet<usize> = (0..stappen.len()).filter(|&i| ingraad[i] == 0).collect();
    let mut volgorde = Vec::with_capacity(stappen.len());
    while let Some(i) = klaar_voor.pop_first() {
        volgorde.push(i);
        for &k in &volgers[i] {
            ingraad[k] -= 1;
            if ingraad[k] == 0 {
                klaar_voor.insert(k);
            }
        }
    }
    if volgorde.len() < stappen.len() {
        let vast: Vec<&str> = (0..stappen.len())
            .filter(|i| ingraad[*i] > 0)
            .map(|i| stappen[i].id.as_str())
            .collect();
        return Err(format!("cyclus in de volgorde tussen: {}", vast.join(", ")));
    }
    Ok(volgorde)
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

fn slug(naam: &str) -> String {
    let s: String = naam
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s.split('-').filter(|d| !d.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "stap".into() } else { s.chars().take(40).collect() }
}

/// Wat losse tekst oplevert.
#[derive(Debug, Default)]
struct TekstLezing {
    titel: Option<String>,
    gastheer: Option<String>,
    stappen: Vec<Stap>,
    feiten: Vec<Feit>,
}

/// Leest losse tekst:
/// `# Titel`, `gastheer: Naam`, `- [ ] id: naam (na: a, b)`, `feit: ...` (openbaar), `privé: ...`.
fn lees_tekst(tekst: &str) -> TekstLezing {
    let mut l = TekstLezing::default();
    for regel in tekst.lines().map(str::trim).filter(|r| !r.is_empty()) {
        let klein = regel.to_lowercase();
        if let Some(t) = regel.strip_prefix("# ") {
            l.titel = Some(t.trim().to_string());
        } else if let Some(c) = STAP_RE.captures(regel) {
            let naam = c[3].trim().to_string();
            let id = c.get(2).map(|m| m.as_str().to_string()).unwrap_or_else(|| slug(&naam));
            let na = c
                .get(4)
                .map(|m| {
                    m.as_str()
                        .split(',')
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            l.stappen.push(Stap {
                id,
                naam,
                na,
                klaar: c[1].eq_ignore_ascii_case("x"),
            });
        } else if klein.starts_with("gastheer:") {
            l.gastheer = Some(regel["gastheer:".len()..].trim().to_string());
        } else if klein.starts_with("feit:") {
            l.feiten.push(Feit {
                tekst: regel["feit:".len()..].trim().to_string(),
                openbaar: true,
            });
        } else if let Some(rest) = ["privé:", "prive:"]
            .iter()
            .find_map(|p| klein.starts_with(p).then(|| &regel[p.len()..]))
        {
            l.feiten.push(Feit {
                tekst: rest.trim().to_string(),
                openbaar: false,
            });
        }
    }
    l
}

fn lees_stappen(v: &Value) -> Result<Vec<Stap>, KernFout> {
    let lijst = v.as_array().ok_or_else(|| fout("stappen moet een lijst zijn"))?;
    let mut uit = Vec::with_capacity(lijst.len());
    for (i, s) in lijst.iter().enumerate() {
        let id = s
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .ok_or_else(|| fout(format!("stap {} mist een id", i + 1)))?;
        let naam = match s.get("naam") {
            None | Some(Value::Null) => id.to_string(),
            Some(Value::String(n)) if n.trim().is_empty() => id.to_string(),
            Some(Value::String(n)) => n.trim().to_string(),
            Some(_) => return Err(fout(format!("naam van stap {id} moet tekst zijn"))),
        };
        let na = match s.get("na") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a
                .iter()
                .map(|x| {
                    x.as_str()
                        .map(|t| t.trim().to_string())
                        .ok_or_else(|| fout(format!("na van stap {id} bevat iets anders dan een id")))
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(fout(format!("na van stap {id} moet een lijst zijn"))),
        };
        let klaar = match s.get("klaar") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err(fout(format!("klaar van stap {id} moet true of false zijn"))),
        };
        uit.push(Stap {
            id: id.to_string(),
            naam,
            na,
            klaar,
        });
    }
    Ok(uit)
}

fn lees_feiten(v: &Value) -> Result<Vec<Feit>, KernFout> {
    let lijst = v.as_array().ok_or_else(|| fout("feiten moet een lijst zijn"))?;
    let mut uit = Vec::with_capacity(lijst.len());
    for (i, f) in lijst.iter().enumerate() {
        let tekst = f
            .get("tekst")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .ok_or_else(|| fout(format!("feit {} mist tekst", i + 1)))?;
        // Standaard privé: alleen wat uitdrukkelijk openbaar is, gaat mee.
        let openbaar = match f.get("openbaar") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err(fout(format!("openbaar van feit {} moet true of false zijn", i + 1))),
        };
        uit.push(Feit {
            tekst: tekst.to_string(),
            openbaar,
        });
    }
    Ok(uit)
}

pub struct ModernPeopleSoort;

impl Soort for ModernPeopleSoort {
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
            naam: "Modern People".into(),
            korte_zin: "Een open tafel: stappen in de juiste volgorde en alleen openbare feiten.".into(),
            richting: Richting::Midden,
            klasse: KlasseNaam::Open,
            schema_versie: 1,
            velden: vec![
                veld("titel", "Titel", VeldType::Tekst, "Tafel van donderdag"),
                veld("stappen", "Stappen", VeldType::Json, "[{\"id\":\"A\",\"naam\":\"Uitnodigen\",\"na\":[],\"klaar\":true}]"),
                veld("feiten", "Feiten", VeldType::Json, "[{\"tekst\":\"We beginnen om 19:00\",\"openbaar\":true}]"),
                veld("gastheer", "Gastheer", VeldType::Tekst, "Piet"),
                veld("tekst", "Of als losse tekst", VeldType::LangeTekst, "- [x] A: Uitnodigen\n- [ ] B: Koken (na: A)\nfeit: We beginnen om 19:00"),
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let obj = als_object(invoer)?;
        let tl = tekst_veld(&obj, "tekst")?.map(lees_tekst).unwrap_or_default();

        let stappen = match obj.get("stappen").filter(|v| !v.is_null()) {
            Some(v) => lees_stappen(v)?,
            None => tl.stappen,
        };
        let feiten = match obj.get("feiten").filter(|v| !v.is_null()) {
            Some(v) => lees_feiten(v)?,
            None => tl.feiten,
        };
        if stappen.len() > MAX_STAPPEN {
            return Err(fout(format!("hoogstens {MAX_STAPPEN} stappen")));
        }
        if feiten.len() > MAX_FEITEN {
            return Err(fout(format!("hoogstens {MAX_FEITEN} feiten")));
        }
        let mut ids = BTreeSet::new();
        for s in &stappen {
            if !ids.insert(s.id.as_str()) {
                return Err(fout(format!("stap-id {} komt dubbel voor", s.id)));
            }
        }
        let volgorde = topologisch(&stappen).map_err(fout)?;

        let gastheer = tekst_veld(&obj, "gastheer")?
            .map(str::to_string)
            .or(tl.gastheer)
            .map(|g| g.trim().chars().take(80).collect::<String>())
            .filter(|g| !g.is_empty());
        let titel = tekst_veld(&obj, "titel")?
            .map(str::to_string)
            .or(tl.titel)
            .map(|t| t.trim().chars().take(200).collect::<String>())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| match &gastheer {
                Some(g) => format!("Tafel bij {g}"),
                None => "Open tafel".into(),
            });

        // Alleen openbare feiten bestaan vanaf hier nog.
        let open_feiten: Vec<String> = feiten
            .iter()
            .filter(|f| f.openbaar)
            .map(|f| f.tekst.clone())
            .collect();
        let prive_weggelaten = feiten.len() - open_feiten.len();

        let klaar: BTreeSet<&str> = stappen
            .iter()
            .filter(|s| s.klaar)
            .map(|s| s.id.as_str())
            .collect();
        let mut tafel = Vec::with_capacity(stappen.len());
        let mut kan_nu = Vec::new();
        let mut te_vroeg = Vec::new();
        for (plek, &i) in volgorde.iter().enumerate() {
            let s = &stappen[i];
            let wacht_op: Vec<&str> = s
                .na
                .iter()
                .map(String::as_str)
                .filter(|v| !klaar.contains(v))
                .collect();
            let status = if s.klaar {
                if wacht_op.is_empty() { "klaar" } else { "klaar voor zijn beurt" }
            } else if wacht_op.is_empty() {
                "kan nu"
            } else {
                "wacht"
            };
            if status == "kan nu" {
                kan_nu.push(s.id.clone());
            }
            if s.klaar && !wacht_op.is_empty() {
                te_vroeg.push(s.id.clone());
            }
            tafel.push(json!({
                "plek": plek + 1,
                "id": s.id,
                "naam": s.naam,
                "na": s.na,
                "klaar": s.klaar,
                "status": status,
                "wacht_op": wacht_op,
            }));
        }
        let open = stappen.iter().filter(|s| !s.klaar).count();

        let (stand, gat_ernst) = if stappen.is_empty() && open_feiten.is_empty() {
            (Stand::Stilte, 0.0)
        } else if open > 0 || !te_vroeg.is_empty() {
            let deel = (open.max(te_vroeg.len()) as f32) / (stappen.len().max(1) as f32);
            (Stand::Gat, deel.clamp(0.15, 1.0))
        } else {
            (Stand::Waarde, 0.0)
        };

        let lading = json!({
            "versie": 1,
            "titel": titel,
            "gastheer": gastheer,
            "tafel": tafel,
            "volgorde": volgorde.iter().map(|&i| stappen[i].id.clone()).collect::<Vec<_>>(),
            "kan_nu": kan_nu,
            "klaar_voor_zijn_beurt": te_vroeg,
            "open_feiten": open_feiten,
            "prive_feiten_weggelaten": prive_weggelaten,
        });

        let mut rijen = vec![WeergaveRij {
            sleutel: "Volgorde".into(),
            waarde: if stappen.is_empty() {
                "geen stappen".into()
            } else {
                volgorde
                    .iter()
                    .map(|&i| stappen[i].id.as_str())
                    .collect::<Vec<_>>()
                    .join(" -> ")
            },
            stand: Stand::Waarde,
        }];
        rijen.push(WeergaveRij {
            sleutel: "Stappen".into(),
            waarde: format!("{} van {} klaar", stappen.len() - open, stappen.len()),
            stand: if open == 0 { Stand::Waarde } else { Stand::Gat },
        });
        if !kan_nu.is_empty() {
            rijen.push(WeergaveRij {
                sleutel: "Kan nu".into(),
                waarde: kan_nu.join(", "),
                stand: Stand::Gat,
            });
        }
        if !te_vroeg.is_empty() {
            rijen.push(WeergaveRij {
                sleutel: "Klaar voor zijn beurt".into(),
                waarde: te_vroeg.join(", "),
                stand: Stand::Gat,
            });
        }
        rijen.push(WeergaveRij {
            sleutel: "Open feiten".into(),
            waarde: format!("{} gedeeld, {prive_weggelaten} privé buiten het blad gehouden", open_feiten.len()),
            stand: Stand::Waarde,
        });

        let samenvatting = format!(
            "{} van {} stappen klaar{}; {} open feiten.",
            stappen.len() - open,
            stappen.len(),
            if kan_nu.is_empty() {
                String::new()
            } else {
                format!(", nu aan de beurt: {}", kan_nu.join(", "))
            },
            open_feiten.len()
        );

        let mut zoektekst = format!("modern people tafel {titel}");
        if let Some(g) = &gastheer {
            zoektekst.push_str(&format!(" {g}"));
        }
        for s in &stappen {
            zoektekst.push_str(&format!(" {} {}", s.id, s.naam));
        }
        for f in &open_feiten {
            zoektekst.push(' ');
            zoektekst.push_str(f);
        }

        let mut vrij = BTreeMap::new();
        vrij.insert("titel".into(), Value::String(titel.clone()));
        vrij.insert("feiten".into(), json!(open_feiten));
        vrij.insert("tafel".into(), lading["tafel"].clone());
        if let Some(g) = &gastheer {
            vrij.insert("gastheer".into(), Value::String(g.clone()));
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
        vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        // Het blad leest uitsluitend uit de vrijgeefbare velden.
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let tafel = vrijgeefbaar
            .get("tafel")
            .or_else(|| lading.get("tafel"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let feiten: Vec<String> = vrijgeefbaar
            .get("feiten")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();

        let mut md = String::new();
        let _ = writeln!(md, "# {titel}\n");
        if let Some(g) = vrijgeefbaar.get("gastheer").and_then(Value::as_str) {
            let _ = writeln!(md, "Gastheer: {g}\n");
        }
        let _ = writeln!(md, "## Tafel\n");
        if tafel.is_empty() {
            let _ = writeln!(md, "Nog geen stappen.\n");
        } else {
            let _ = writeln!(md, "| # | Stap | Na | Status |");
            let _ = writeln!(md, "|---:|---|---|---|");
            for r in &tafel {
                let na: Vec<&str> = r["na"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let vink = if r["klaar"].as_bool() == Some(true) { "[x]" } else { "[ ]" };
                let _ = writeln!(
                    md,
                    "| {} | {vink} {} | {} | {} |",
                    r["plek"],
                    s(r, "naam"),
                    if na.is_empty() { "-".to_string() } else { na.join(", ") },
                    s(r, "status")
                );
            }
            let _ = writeln!(md);
        }
        let _ = writeln!(md, "## Open feiten\n");
        if feiten.is_empty() {
            let _ = writeln!(md, "Nog geen openbare feiten.");
        }
        for f in &feiten {
            let _ = writeln!(md, "- {f}");
        }

        Ok(UitbrengResultaat {
            bestandsnaam: "feitenblad.md".into(),
            mime_type: "text/markdown".into(),
            samenvatting: format!("Open tafel met {} stappen en {} feiten", tafel.len(), feiten.len()),
            bytes: md.into_bytes(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIVE: &str = "Bas heeft schulden bij de bank";

    fn tafel() -> Value {
        json!({
            "titel": "Donderdagtafel",
            "gastheer": "Piet",
            "stappen": [
                {"id": "B", "naam": "Koken", "na": ["A"], "klaar": false},
                {"id": "A", "naam": "Boodschappen", "na": [], "klaar": true},
                {"id": "C", "naam": "Afwassen", "na": ["B"]},
            ],
            "feiten": [
                {"tekst": "We eten om 19:00", "openbaar": true},
                {"tekst": PRIVE, "openbaar": false},
                {"tekst": "Ook zonder vlag niet openbaar"},
            ]
        })
    }

    #[test]
    fn a_voor_b_en_open_stappen_geven_een_gat() {
        let u = ModernPeopleSoort.normaliseer(&tafel(), 0).unwrap();
        assert_eq!(u.lading["volgorde"], json!(["A", "B", "C"]));
        assert_eq!(u.lading["kan_nu"], json!(["B"]));
        assert_eq!(u.stand, Stand::Gat);
        assert!(u.gat_ernst > 0.0);
    }

    #[test]
    fn privefeit_komt_nergens_terecht() {
        let s = ModernPeopleSoort;
        let u = s.normaliseer(&tafel(), 0).unwrap();
        assert_eq!(u.vrijgeefbare_velden["feiten"], json!(["We eten om 19:00"]));
        assert_eq!(u.lading["open_feiten"], json!(["We eten om 19:00"]));
        assert_eq!(u.lading["prive_feiten_weggelaten"], 2);
        let r = s.uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden).unwrap();
        assert_eq!(r.bestandsnaam, "feitenblad.md");
        assert_eq!(r.mime_type, "text/markdown");
        assert!(!r.telt_voor_weekbudget);
        let md = String::from_utf8(r.bytes).unwrap();
        let alles = format!(
            "{}{}{}{:?}{:?}{md}",
            u.lading, u.zoektekst, u.samenvatting, u.weergave_rijen, u.vrijgeefbare_velden
        );
        assert!(!alles.contains("schulden"));
        assert!(!alles.contains("zonder vlag"));
        assert!(md.contains("- We eten om 19:00"));
        assert!(md.contains("Gastheer: Piet"));
        assert!(!md.contains('\u{2014}') && !md.contains('\u{2013}'));
    }

    #[test]
    fn alles_klaar_is_waarde() {
        let u = ModernPeopleSoort
            .normaliseer(
                &json!({"stappen": [
                    {"id": "A", "klaar": true},
                    {"id": "B", "na": ["A"], "klaar": true},
                ]}),
                0,
            )
            .unwrap();
        assert_eq!(u.stand, Stand::Waarde);
    }

    #[test]
    fn klaar_voor_zijn_beurt_is_een_gat() {
        let u = ModernPeopleSoort
            .normaliseer(
                &json!({"stappen": [
                    {"id": "A", "klaar": false},
                    {"id": "B", "na": ["A"], "klaar": true},
                ]}),
                0,
            )
            .unwrap();
        assert_eq!(u.lading["klaar_voor_zijn_beurt"], json!(["B"]));
        assert_eq!(u.stand, Stand::Gat);
    }

    #[test]
    fn cyclus_en_onbekende_stap_zijn_ongeldig() {
        for slecht in [
            json!({"stappen": [{"id": "A", "na": ["B"]}, {"id": "B", "na": ["A"]}]}),
            json!({"stappen": [{"id": "A", "na": ["A"]}]}),
            json!({"stappen": [{"id": "A", "na": ["Z"]}]}),
            json!({"stappen": [{"id": "A"}, {"id": "A"}]}),
            json!({"stappen": [{"naam": "zonder id"}]}),
            json!({"feiten": [{"tekst": "x", "openbaar": "ja"}]}),
        ] {
            assert!(matches!(
                ModernPeopleSoort.normaliseer(&slecht, 0),
                Err(KernFout::OngeldigeInvoer { .. })
            ), "{slecht}");
        }
        let fout = topologisch(&[
            Stap { id: "A".into(), naam: "A".into(), na: vec!["C".into()], klaar: false },
            Stap { id: "B".into(), naam: "B".into(), na: vec!["A".into()], klaar: false },
            Stap { id: "C".into(), naam: "C".into(), na: vec!["B".into()], klaar: false },
            Stap { id: "D".into(), naam: "D".into(), na: vec![], klaar: false },
        ])
        .unwrap_err();
        assert!(fout.contains("A, B, C"), "{fout}");
    }

    #[test]
    fn losse_tekst_wordt_een_tafel() {
        let u = ModernPeopleSoort
            .normaliseer(
                &json!("# Zondagtafel\ngastheer: Anna\n- [ ] B: Koken (na: A)\n- [x] A: Boodschappen\nfeit: Iedereen welkom\nprivé: sleutel ligt onder de mat"),
                0,
            )
            .unwrap();
        assert_eq!(u.titel, "Zondagtafel");
        assert_eq!(u.lading["gastheer"], "Anna");
        assert_eq!(u.lading["volgorde"], json!(["A", "B"]));
        assert_eq!(u.lading["open_feiten"], json!(["Iedereen welkom"]));
        assert!(!u.lading.to_string().contains("mat"));
    }

    #[test]
    fn meta_is_open_klasse() {
        let m = ModernPeopleSoort.meta();
        assert_eq!(m.id, "modernpeople");
        assert_eq!(m.richting, Richting::Midden);
        assert_eq!(m.klasse, KlasseNaam::Open);
    }
}
