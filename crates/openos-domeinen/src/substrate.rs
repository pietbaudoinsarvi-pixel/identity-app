#![forbid(unsafe_code)]

use crate::mnemos::weergavetekst;
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

pub struct SubstrateSoort;

static MAAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([+-]?(?:[0-9]+(?:[.,][0-9]+)?|[.,][0-9]+))\s*(um|µm|μm|mm|cm|m)\b")
        .expect("geldige maatregex")
});
static ONTBREEKT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b([\p{L}\p{N}_-]+)\s+ontbreekt\b").expect("geldige stukregex")
});

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Snede {
    titel: String,
    tekst: String,
    maten: Vec<Maat>,
    vereiste_stukken: Vec<String>,
    aanwezige_stukken: Vec<String>,
    stilte_velden: Vec<String>,
    ingetrokken: bool,
}

#[derive(Deserialize, Serialize)]
struct Maat {
    bron: String,
    waarde: String,
}

#[derive(Serialize)]
struct Conflict {
    laag_um: i64,
    hoog_um: i64,
    verschil_um: i64,
}

#[derive(Serialize)]
struct Samenvatting {
    maten_um: Vec<i64>,
    conflicten: Vec<Conflict>,
    ontbrekende_stukken: Vec<String>,
}

#[derive(Serialize)]
struct Klasse1Blad {
    soort: &'static str,
    schema_versie: u32,
    #[serde(flatten)]
    samenvatting: Samenvatting,
}

fn invoerfout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: "substrate".into(),
        reden: reden.into(),
    }
}

fn lees_snede(invoer: &Value) -> Result<Snede, KernFout> {
    if let Some(tekst) = invoer.as_str() {
        return Ok(Snede {
            tekst: tekst.into(),
            ..Snede::default()
        });
    }
    serde_json::from_value(invoer.clone()).map_err(|fout| invoerfout(fout.to_string()))
}

fn naar_micrometers(getal: &str, eenheid: &str) -> Option<i64> {
    let decimalen = match eenheid.to_lowercase().as_str() {
        "um" | "µm" | "μm" => 0,
        "mm" => 3,
        "cm" => 4,
        "m" => 6,
        _ => return None,
    };
    let negatief = getal.starts_with('-');
    let positief = getal.trim_start_matches(['+', '-']);
    let (geheel, breuk) = positief.split_once(['.', ',']).unwrap_or((positief, ""));
    let breuk = breuk.trim_end_matches('0');
    if breuk.len() > decimalen {
        return None;
    }
    let nullen = std::iter::repeat_n(b'0', decimalen - breuk.len());
    geheel
        .bytes()
        .chain(breuk.bytes())
        .chain(nullen)
        .try_fold(0i64, |stand, cijfer| {
            let cijfer = i64::from(cijfer - b'0');
            let stand = stand.checked_mul(10)?;
            if negatief {
                stand.checked_sub(cijfer)
            } else {
                stand.checked_add(cijfer)
            }
        })
}

fn bereken(snede: &Snede) -> Result<Samenvatting, KernFout> {
    let mut maten_um = Vec::new();
    for (index, maat) in snede.maten.iter().enumerate() {
        let waarde = maat.waarde.trim();
        let omgezet = MAAT.captures(waarde).and_then(|delen| {
            (delen.get(0)?.as_str() == waarde)
                .then(|| naar_micrometers(&delen[1], &delen[2]))
                .flatten()
        });
        maten_um.push(omgezet.ok_or_else(|| {
            invoerfout(format!(
                "Maat {} past niet exact in gehele micrometers.",
                index + 1
            ))
        })?);
    }

    if snede.maten.is_empty() {
        for delen in MAAT.captures_iter(&snede.tekst) {
            let positie = delen.get(0).expect("volledige match").start();
            if snede.tekst[..positie].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            maten_um.push(naar_micrometers(&delen[1], &delen[2]).ok_or_else(|| {
                invoerfout("Een maat uit de tekst past niet exact in gehele micrometers.")
            })?);
        }
    }

    maten_um.sort_unstable();
    let unieke_maten: Vec<_> = maten_um
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut conflicten = Vec::new();
    for (index, laag_um) in unieke_maten.iter().copied().enumerate() {
        for hoog_um in unieke_maten[index + 1..].iter().copied() {
            let verschil_um = hoog_um
                .checked_sub(laag_um)
                .ok_or_else(|| invoerfout("Het maatverschil past niet in gehele micrometers."))?;
            conflicten.push(Conflict {
                laag_um,
                hoog_um,
                verschil_um,
            });
        }
    }
    let aanwezige: BTreeSet<_> = snede
        .aanwezige_stukken
        .iter()
        .map(|stuk| stuk.trim())
        .collect();
    let ontbrekende_stukken = snede
        .vereiste_stukken
        .iter()
        .map(|stuk| stuk.trim())
        .chain(
            ONTBREEKT
                .captures_iter(&snede.tekst)
                .filter_map(|delen| delen.get(1))
                .map(|stuk| stuk.as_str()),
        )
        .filter(|stuk| !stuk.is_empty() && !aanwezige.contains(stuk))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect();

    Ok(Samenvatting {
        maten_um,
        conflicten,
        ontbrekende_stukken,
    })
}

impl Soort for SubstrateSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "substrate".into(),
            naam: "Substrate".into(),
            korte_zin: "Toets maatvoering en vereiste stukken voor een Snede.".into(),
            richting: Richting::Mandaat,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                ("titel", "Titel", VeldType::Tekst, "Revisie entree"),
                (
                    "tekst",
                    "Snede",
                    VeldType::LangeTekst,
                    "Tekening zegt 4 cm, mail zegt 42 mm, revisietekening ontbreekt",
                ),
                (
                    "maten",
                    "Maten",
                    VeldType::Json,
                    r#"[{"bron":"tekening","waarde":"4 cm"}]"#,
                ),
                (
                    "vereiste_stukken",
                    "Vereiste stukken",
                    VeldType::Lijst,
                    r#"["revisietekening"]"#,
                ),
                (
                    "aanwezige_stukken",
                    "Aanwezige stukken",
                    VeldType::Lijst,
                    "[]",
                ),
                (
                    "stilte_velden",
                    "Bewust stilgelaten velden",
                    VeldType::Lijst,
                    "[]",
                ),
                ("ingetrokken", "Ingetrokken", VeldType::Json, "false"),
            ]
            .into_iter()
            .map(|(sleutel, label, soort, voorbeeld)| VeldSchema {
                sleutel: sleutel.into(),
                label: label.into(),
                soort,
                verplicht: false,
                voorbeeld: voorbeeld.into(),
            })
            .collect(),
        }
    }

    fn normaliseer(&self, invoer: &Value, _: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let snede = lees_snede(invoer)?;
        let uitkomst = bereken(&snede)?;
        let heeft_gat = !uitkomst.conflicten.is_empty() || !uitkomst.ontbrekende_stukken.is_empty();
        let stand = if heeft_gat {
            Stand::Gat
        } else if uitkomst.maten_um.is_empty()
            && snede
                .stilte_velden
                .iter()
                .any(|veld| !veld.trim().is_empty())
        {
            Stand::Stilte
        } else {
            Stand::Waarde
        };
        let grootste_afwijking = uitkomst
            .conflicten
            .iter()
            .map(|conflict| conflict.verschil_um)
            .max()
            .unwrap_or(0);
        let gat_ernst = if heeft_gat {
            (0.15
                + grootste_afwijking as f32 / 10_000.0
                + uitkomst.ontbrekende_stukken.len() as f32 * 0.15)
                .min(1.0)
        } else {
            0.0
        };

        let weergave_rijen = uitkomst
            .maten_um
            .iter()
            .map(|maat| WeergaveRij {
                sleutel: "Maat".into(),
                waarde: format!("{maat} µm"),
                stand: Stand::Waarde,
            })
            .chain(uitkomst.conflicten.iter().map(|conflict| WeergaveRij {
                sleutel: "Maatconflict".into(),
                waarde: format!(
                    "{} en {} µm verschillen {} µm",
                    conflict.laag_um, conflict.hoog_um, conflict.verschil_um
                ),
                stand: Stand::Gat,
            }))
            .chain(uitkomst.ontbrekende_stukken.iter().map(|stuk| WeergaveRij {
                sleutel: "Ontbrekend stuk".into(),
                waarde: weergavetekst(stuk).into_owned(),
                stand: Stand::Gat,
            }))
            .chain(
                snede
                    .stilte_velden
                    .iter()
                    .filter(|veld| !veld.trim().is_empty())
                    .map(|veld| WeergaveRij {
                        sleutel: "Bewuste stilte".into(),
                        waarde: weergavetekst(veld).into_owned(),
                        stand: Stand::Stilte,
                    }),
            )
            .collect();

        let titel = weergavetekst(if snede.titel.trim().is_empty() {
            "Snede"
        } else {
            snede.titel.trim()
        })
        .into_owned();
        let samenvatting = format!(
            "{} maatconflicten en {} ontbrekende stukken.",
            uitkomst.conflicten.len(),
            uitkomst.ontbrekende_stukken.len()
        );
        let vrijgeefbare_velden = BTreeMap::from([
            ("maten_um".into(), json!(uitkomst.maten_um)),
            ("conflicten".into(), json!(uitkomst.conflicten)),
            (
                "ontbrekende_stukken".into(),
                json!(uitkomst.ontbrekende_stukken),
            ),
        ]);
        let lading = json!({
            "titel": titel, "tekst": snede.tekst, "maten": snede.maten,
            "vereiste_stukken": snede.vereiste_stukken, "aanwezige_stukken": snede.aanwezige_stukken,
            "stilte_velden": snede.stilte_velden, "ingetrokken": snede.ingetrokken,
            "maten_um": uitkomst.maten_um, "conflicten": uitkomst.conflicten,
            "ontbrekende_stukken": uitkomst.ontbrekende_stukken,
        });
        Ok(NormalisatieUitkomst {
            zoektekst: format!("{titel}\n{}", snede.tekst),
            titel,
            stand,
            lading,
            samenvatting,
            levende_kleur: None,
            gat_ernst,
            vrijgeefbare_velden,
            weergave_rijen,
        })
    }

    fn uitbrengen(
        &self,
        _: &str,
        lading: &Value,
        _: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let snede = lees_snede(lading)?;
        if snede.ingetrokken {
            return Err(KernFout::UitbrengGeweigerd(
                "De Snede is ingetrokken.".into(),
            ));
        }
        let blad = Klasse1Blad {
            soort: "Klasse1Blad",
            schema_versie: 1,
            samenvatting: bereken(&snede)?,
        };
        let bytes = serde_json::to_vec_pretty(&blad)
            .map_err(|fout| KernFout::UitbrengGeweigerd(fout.to_string()))?;
        Ok(UitbrengResultaat {
            bestandsnaam: "klasse1blad.json".into(),
            mime_type: "application/json".into(),
            bytes,
            samenvatting: "Klasse1Blad met maatvoering en vereiste stukken.".into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exacte_maten_conflicten_en_stukken_zonder_privenotities() {
        let invoer = json!({
            "titel": "Privétitel",
            "maten": [
                {"bron":"Besloten mail", "waarde":"4 cm"}, {"bron":"Tekening", "waarde":"40 mm"},
                {"bron":"Notitie", "waarde":"42 mm"}
            ],
            "vereiste_stukken": ["schets", "revisie", "revisie"],
            "aanwezige_stukken": ["schets"],
            "stilte_velden": ["privénotitie"]
        });
        let snede = SubstrateSoort.normaliseer(&invoer, 0).unwrap();
        assert_eq!(snede.stand, Stand::Gat);
        assert!(snede.gat_ernst > 0.15);
        assert_eq!(snede.vrijgeefbare_velden.len(), 3);
        assert_eq!(
            snede.vrijgeefbare_velden["conflicten"],
            json!([
                {"laag_um":40000, "hoog_um":42000, "verschil_um":2000}
            ])
        );
        assert_eq!(
            snede.vrijgeefbare_velden["maten_um"],
            json!([40000, 40000, 42000])
        );
        assert_eq!(
            snede.vrijgeefbare_velden["ontbrekende_stukken"],
            json!(["revisie"])
        );
        let blad = SubstrateSoort
            .uitbrengen(&snede.titel, &snede.lading, &snede.vrijgeefbare_velden)
            .unwrap();
        assert_eq!(
            blad,
            SubstrateSoort
                .uitbrengen("Privé", &snede.lading, &BTreeMap::new())
                .unwrap()
        );
        assert_eq!(blad.bestandsnaam, "klasse1blad.json");
        assert_eq!(blad.mime_type, "application/json");
        assert!(!blad.telt_voor_weekbudget);
        let json: Value = serde_json::from_slice(&blad.bytes).unwrap();
        assert_eq!(json["soort"], "Klasse1Blad");
        assert_eq!(json.as_object().unwrap().len(), 5);
        assert!(
            !String::from_utf8(blad.bytes)
                .unwrap()
                .contains("Besloten mail")
        );
    }

    #[test]
    fn losse_snede_stilte_intrekking_en_bereik() {
        let losse = SubstrateSoort.normaliseer(&json!({
            "tekst": "Tekening zegt 4 cm, mail zegt 42 mm, zie ook 0,04 m en 40000 um. Revisietekening ontbreekt."
        }), 0).unwrap();
        assert_eq!(
            losse.lading["maten_um"],
            json!([40000, 40000, 40000, 42000])
        );
        assert_eq!(
            losse.lading["ontbrekende_stukken"],
            json!(["Revisietekening"])
        );
        assert_eq!(losse.stand, Stand::Gat);
        let stilte = SubstrateSoort
            .normaliseer(&json!({"stilte_velden":["maat"],"ingetrokken":true}), 0)
            .unwrap();
        assert_eq!(stilte.stand, Stand::Stilte);
        assert!(matches!(
            SubstrateSoort.uitbrengen("", &stilte.lading, &BTreeMap::new()),
            Err(KernFout::UitbrengGeweigerd(_))
        ));
        let akkoord = SubstrateSoort
            .normaliseer(&json!("0,001 mm en 1 µm"), 0)
            .unwrap();
        assert_eq!(akkoord.stand, Stand::Waarde);
        assert_eq!(akkoord.lading["maten_um"], json!([1, 1]));
        for tekst in [
            "0,1 um",
            "9223372036854775808 um",
            "-9223372036854775808 um en 0 um",
        ] {
            assert!(
                SubstrateSoort.normaliseer(&json!(tekst), 0).is_err(),
                "{tekst}"
            );
        }
    }
}
