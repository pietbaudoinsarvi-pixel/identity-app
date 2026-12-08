#![forbid(unsafe_code)]

use crate::mnemos::weergavetekst;
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij, naar_amsterdam_lokaal,
};
use chrono::NaiveDate;
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub struct KunstSoort;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Taal {
    #[default]
    Nl,
    En,
}

impl Taal {
    fn code(self) -> &'static str {
        match self {
            Self::Nl => "nl",
            Self::En => "en",
        }
    }

    fn kies<'a>(self, nl: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Nl => nl,
            Self::En => en,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Archief {
    titel: String,
    taal: Taal,
    peildatum: Option<String>,
    werken: Vec<Werk>,
    tekst: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Werk {
    titel_nl: String,
    titel_en: String,
    maker: String,
    jaar: Option<Jaar>,
    credit: String,
    toestemming: bool,
    geldig_tot: String,
    bijschrift_nl: String,
    bijschrift_en: String,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Jaar {
    Getal(i32),
    Tekst(String),
}

impl Archief {
    fn lees(invoer: &Value) -> Result<Self, KernFout> {
        if let Some(tekst) = invoer.as_str() {
            return Ok(Self {
                tekst: tekst.into(),
                ..Self::default()
            });
        }
        serde_json::from_value(invoer.clone()).map_err(|fout| KernFout::OngeldigeInvoer {
            soort: "kunst".into(),
            reden: fout.to_string(),
        })
    }

    fn peildatum(&self, tijd_us: i64) -> Result<NaiveDate, KernFout> {
        self.peildatum.as_deref().map_or_else(
            || Ok(naar_amsterdam_lokaal(tijd_us).date()),
            |waarde| {
                datum(waarde).ok_or_else(|| KernFout::OngeldigeInvoer {
                    soort: "kunst".into(),
                    reden: "Gebruik JJJJ-MM-DD voor de peildatum.".into(),
                })
            },
        )
    }
}

fn datum(waarde: &str) -> Option<NaiveDate> {
    let datum = NaiveDate::parse_from_str(waarde.trim(), "%Y-%m-%d").ok()?;
    (waarde.trim().len() == 10 && datum.format("%Y-%m-%d").to_string() == waarde.trim())
        .then_some(datum)
}

impl Werk {
    fn titel(&self, taal: Taal) -> &str {
        let titel = taal.kies(&self.titel_nl, &self.titel_en).trim();
        if titel.is_empty() {
            taal.kies("Zonder titel", "Untitled")
        } else {
            titel
        }
    }

    fn afwijzingen(&self, peildatum: NaiveDate, taal: Taal) -> Vec<&'static str> {
        let mut redenen = Vec::new();
        if !self.toestemming {
            redenen.push(taal.kies("toestemming ontbreekt", "permission is missing"));
        }
        if self.credit.trim().is_empty() {
            redenen.push(taal.kies("credit ontbreekt", "credit is missing"));
        }
        match datum(&self.geldig_tot) {
            Some(geldig_tot) if geldig_tot >= peildatum => {}
            Some(_) => redenen.push(taal.kies("toestemming verlopen", "permission has expired")),
            None => redenen.push(taal.kies(
                "geldige einddatum ontbreekt",
                "valid expiry date is missing",
            )),
        }
        redenen
    }

    fn schrijf_html(&self, html: &mut String, taal: Taal) {
        let volgorde = match taal {
            Taal::Nl => [Taal::Nl, Taal::En],
            Taal::En => [Taal::En, Taal::Nl],
        };
        html.push_str("<article>\n");
        for taal in volgorde {
            let code = taal.code();
            let titel = escape(weergavetekst(self.titel(taal)));
            let bijschrift = escape(weergavetekst(
                taal.kies(&self.bijschrift_nl, &self.bijschrift_en).trim(),
            ));
            let _ = writeln!(
                html,
                "<section lang=\"{code}\"><h2>{titel}</h2><p>{bijschrift}</p></section>"
            );
        }
        let jaar = self
            .jaar
            .as_ref()
            .map_or_else(String::new, |jaar| match jaar {
                Jaar::Getal(jaar) => jaar.to_string(),
                Jaar::Tekst(jaar) => jaar.trim().into(),
            });
        let _ = writeln!(
            html,
            "<dl><dt>{}</dt><dd>{}</dd><dt>{}</dt><dd>{}</dd><dt>Credit</dt><dd>{}</dd></dl>\n</article>",
            taal.kies("Maker", "Artist"),
            escape(weergavetekst(self.maker.trim())),
            taal.kies("Jaar", "Year"),
            escape(weergavetekst(&jaar)),
            escape(weergavetekst(self.credit.trim()))
        );
    }
}

impl Soort for KunstSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "kunst".into(),
            naam: "Picturing Museums".into(),
            korte_zin: "Stel een tweetalig tentoonstellingsblad samen met geldige toestemming.".into(),
            richting: Richting::Gevolg,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                ("titel", "Tentoonstelling", VeldType::Tekst, "Licht in kamers"),
                ("taal", "Eerste taal", VeldType::Keuze, "nl | en"),
                ("peildatum", "Peildatum", VeldType::Tekst, "2026-12-08"),
                ("werken", "Werken", VeldType::Json, r#"[{"titel_nl":"Kamer","titel_en":"Room","maker":"Piet","jaar":2026,"credit":"Collectie PxB","toestemming":true,"geldig_tot":"2027-12-31","bijschrift_nl":"Ochtendlicht.","bijschrift_en":"Morning light."}]"#),
                ("tekst", "Archiefnotitie", VeldType::LangeTekst, "Beschrijving of herkomst van het werk"),
            ].into_iter().map(|(sleutel, label, soort, voorbeeld)| VeldSchema {
                sleutel: sleutel.into(), label: label.into(), soort, verplicht: false, voorbeeld: voorbeeld.into(),
            }).collect(),
        }
    }

    fn normaliseer(&self, invoer: &Value, tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let archief = Archief::lees(invoer)?;
        let taal = archief.taal;
        let peildatum = archief.peildatum(tijd_us)?;
        let titel = weergavetekst(if archief.titel.trim().is_empty() {
            taal.kies("Tentoonstelling", "Exhibition")
        } else {
            archief.titel.trim()
        })
        .into_owned();
        let mut geldig = 0;
        let mut weergave_rijen: Vec<_> = archief
            .werken
            .iter()
            .map(|werk| {
                let redenen = werk.afwijzingen(peildatum, taal);
                let (stand, waarde) = if redenen.is_empty() {
                    geldig += 1;
                    (
                        Stand::Waarde,
                        taal.kies("Toestemming geldig", "Permission valid").into(),
                    )
                } else {
                    (Stand::Gat, redenen.join(", "))
                };
                WeergaveRij {
                    sleutel: weergavetekst(werk.titel(taal)).into_owned(),
                    waarde,
                    stand,
                }
            })
            .collect();
        if archief.werken.is_empty() {
            weergave_rijen.push(WeergaveRij {
                sleutel: taal.kies("Toestemming", "Permission").into(),
                waarde: taal
                    .kies(
                        "Voeg een werk met geldige toestemming en credit toe.",
                        "Add a work with valid permission and a credit.",
                    )
                    .into(),
                stand: Stand::Gat,
            });
        }
        let afgewezen = archief.werken.len() - geldig;
        let stand = if geldig == 0 || afgewezen > 0 {
            Stand::Gat
        } else {
            Stand::Waarde
        };
        let samenvatting = match taal {
            Taal::Nl => format!("{geldig} werken vrijgegeven, {afgewezen} werken afgewezen."),
            Taal::En => format!("{geldig} works cleared, {afgewezen} works declined."),
        };
        let zoektekst = [titel.as_str(), &archief.tekst]
            .into_iter()
            .chain(archief.werken.iter().flat_map(|werk| {
                [
                    werk.titel_nl.as_str(),
                    &werk.titel_en,
                    &werk.maker,
                    &werk.credit,
                    &werk.bijschrift_nl,
                    &werk.bijschrift_en,
                ]
            }))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(NormalisatieUitkomst {
            stand,
            zoektekst,
            lading: json!({
                "titel": titel, "taal": taal, "peildatum": peildatum.to_string(), "werken": archief.werken,
                "tekst": archief.tekst, "aantal_geldig": geldig, "aantal_afgewezen": afgewezen,
            }),
            titel,
            samenvatting,
            levende_kleur: Some("#d9a441".into()),
            gat_ernst: if stand == Stand::Gat {
                (0.25 + afgewezen as f32 * 0.15).min(1.0)
            } else {
                0.0
            },
            vrijgeefbare_velden: BTreeMap::new(),
            weergave_rijen,
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let archief = Archief::lees(lading)?;
        let taal = archief.taal;
        let peildatum = archief.peildatum(chrono::Utc::now().timestamp_micros())?;
        let mut geldige_werken = archief
            .werken
            .iter()
            .filter(|werk| werk.afwijzingen(peildatum, taal).is_empty())
            .peekable();
        if geldige_werken.peek().is_none() {
            return Err(KernFout::UitbrengGeweigerd(
                taal.kies(
                    "Geen werk met geldige toestemming en credit.",
                    "No work has valid permission and a credit.",
                )
                .into(),
            ));
        }
        let code = taal.code();
        let titel = escape(weergavetekst(titel));
        let mut html = format!(
            "<!doctype html>\n<html lang=\"{code}\"><head><meta charset=\"utf-8\"><title>{titel}</title></head>\n<body><main>\n<h1>{titel}</h1>\n<p>PxB / Picturing Museums</p>\n"
        );
        for werk in geldige_werken {
            werk.schrijf_html(&mut html, taal);
        }
        html.push_str("</main></body></html>\n");
        Ok(UitbrengResultaat {
            bestandsnaam: "tentoonstelling.html".into(),
            mime_type: "text/html; charset=utf-8".into(),
            bytes: html.into_bytes(),
            samenvatting: taal
                .kies(
                    "Tweetalig tentoonstellingsblad.",
                    "Bilingual exhibition sheet.",
                )
                .into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alleen_geldige_werken_verschijnen_in_beide_talen_en_html_is_geescapet() {
        let uit = KunstSoort.normaliseer(&json!({
            "titel": "PxB <album>", "taal": "en", "peildatum": "2026-12-08",
            "werken": [
                {"titel_nl":"Licht & lucht","titel_en":"Light \"inside\"","maker":"A < B","jaar":2026,
                 "credit":"Collectie 'PxB' & anderen","toestemming":true,"geldig_tot":"2026-12-08",
                 "bijschrift_nl":"<script>alert(1)</script>","bijschrift_en":"Out < Inside"},
                {"titel_nl":"Vervallen","titel_en":"Expired","credit":"PxB","toestemming":true,"geldig_tot":"2026-12-07"},
                {"titel_en":"No permission","credit":"PxB","toestemming":false,"geldig_tot":"2027-01-01"},
                {"titel_en":"No credit","credit":"  ","toestemming":true,"geldig_tot":"2027-01-01"}
            ]
        }), 0).unwrap();
        assert_eq!(uit.stand, Stand::Gat);
        assert_eq!(uit.levende_kleur.as_deref(), Some("#d9a441"));
        assert_eq!(uit.lading["aantal_geldig"], 1);
        assert_eq!(uit.lading["aantal_afgewezen"], 3);
        assert_eq!(uit.weergave_rijen[1].waarde, "permission has expired");
        let artefact = KunstSoort
            .uitbrengen(&uit.titel, &uit.lading, &BTreeMap::new())
            .unwrap();
        assert_eq!(artefact.bestandsnaam, "tentoonstelling.html");
        assert_eq!(artefact.mime_type, "text/html; charset=utf-8");
        assert!(!artefact.telt_voor_weekbudget);
        let html = String::from_utf8(artefact.bytes).unwrap();
        for inhoud in [
            "PxB &lt;album&gt;",
            "Licht &amp; lucht",
            "Light &quot;inside&quot;",
            "A &lt; B",
            "Collectie &apos;PxB&apos; &amp; anderen",
            "&lt;script&gt;alert(1)&lt;/script&gt;",
            "Out &lt; Inside",
        ] {
            assert!(html.contains(inhoud), "{inhoud}");
        }
        assert!(
            html.find("section lang=\"en\"").unwrap() < html.find("section lang=\"nl\"").unwrap()
        );
        for inhoud in ["Expired", "No permission", "No credit", "<script>"] {
            assert!(!html.contains(inhoud), "{inhoud}");
        }
    }

    #[test]
    fn peildatum_is_amsterdams_en_notitie_verleent_geen_toestemming() {
        let tijd = chrono::DateTime::parse_from_rfc3339("2026-12-07T23:00:00Z")
            .unwrap()
            .timestamp_micros();
        let notitie = KunstSoort
            .normaliseer(&json!("Een studie voor de volgende tentoonstelling."), tijd)
            .unwrap();
        assert_eq!(notitie.lading["peildatum"], "2026-12-08");
        assert_eq!(notitie.stand, Stand::Gat);
        assert!(matches!(
            KunstSoort.uitbrengen(&notitie.titel, &notitie.lading, &BTreeMap::new()),
            Err(KernFout::UitbrengGeweigerd(_))
        ));
        let werk = KunstSoort.normaliseer(&json!({"werken":[
            {"titel_nl":"Studie","credit":"PxB","toestemming":true,"geldig_tot":"2026-12-08"}
        ]}), tijd).unwrap();
        assert_eq!(werk.stand, Stand::Waarde);
        let fout = KunstSoort.normaliseer(&json!({"peildatum":"2026-02-30"}), tijd);
        assert!(matches!(fout, Err(KernFout::OngeldigeInvoer { .. })));
    }
}
