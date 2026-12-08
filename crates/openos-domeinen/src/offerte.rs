#![forbid(unsafe_code)]

use crate::mnemos::weergavetekst;
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use quick_xml::escape::escape;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

pub struct OfferteSoort;

const INZAGE_EN_TERUGGAVE: &str = "Je ziet het werk dat je betaalt; wat daarbuiten valt blijft van jou; bevalt het niet, dan blijft alles op je eigen schijf.";

static TEKSTREGEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^([+-]?[0-9]+)\s*[x×]\s*(?:(?:EUR\s*|€\s*)?([+-]?[0-9]+(?:[.,][0-9]+)?)\s+|(ntb)\s+)?(.+)$")
        .expect("geldige offerteregelregex")
});

#[derive(Default, Deserialize)]
#[serde(default)]
struct Offerte {
    titel: String,
    klant: String,
    merk: String,
    tekst: String,
    regels: Vec<Regel>,
    open_punten: Vec<String>,
}

#[derive(Deserialize, Serialize)]
struct Regel {
    omschrijving: String,
    aantal: i64,
    prijs_cent: Option<i64>,
    btw_pct: Option<u8>,
    bron: Option<String>,
}

struct Berekening {
    subtotaal_cent: i64,
    btw_cent: i64,
    totaal_cent: i64,
    regelbedragen: Vec<Option<i64>>,
    open_punten: Vec<String>,
}

fn invoerfout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: "offerte".into(),
        reden: reden.into(),
    }
}

fn lees_offerte(invoer: &Value) -> Result<Offerte, KernFout> {
    let invoer = if let Some(tekst) = invoer.as_str() {
        json!({"tekst":tekst})
    } else {
        invoer.clone()
    };
    let mut offerte: Offerte =
        serde_json::from_value(invoer).map_err(|fout| invoerfout(fout.to_string()))?;
    if offerte.regels.is_empty() && !offerte.tekst.trim().is_empty() {
        offerte.regels = lees_tekstregels(&offerte.tekst)?;
    }
    offerte.open_punten.retain(|punt| !punt.trim().is_empty());
    if offerte.regels.is_empty() && offerte.open_punten.is_empty() {
        return Err(invoerfout("Voeg een offerteregel of open punt toe."));
    }
    for regel in &offerte.regels {
        if regel.omschrijving.trim().is_empty() {
            return Err(invoerfout("Vul op elke offerteregel een omschrijving in."));
        }
    }
    Ok(offerte)
}

fn lees_tekstregels(tekst: &str) -> Result<Vec<Regel>, KernFout> {
    let mut grenzen = vec![0];
    for (index, teken) in tekst.char_indices() {
        // Een komma tussen twee cijfers hoort bij het decimale bedrag.
        let decimaal = teken == ','
            && index
                .checked_sub(1)
                .is_some_and(|voor| tekst.as_bytes()[voor].is_ascii_digit())
            && tekst
                .as_bytes()
                .get(index + 1)
                .is_some_and(u8::is_ascii_digit);
        if matches!(teken, ',' | ';' | '\n') && !decimaal {
            grenzen.push(index + 1);
        }
    }
    grenzen.push(tekst.len());
    grenzen
        .windows(2)
        .filter_map(|paar| {
            let deel = tekst[paar[0]..paar[1]]
                .trim_end_matches([',', ';', '\n'])
                .trim();
            (!deel.is_empty()).then_some(deel)
        })
        .map(|deel| {
            let (aantal, prijs_cent, omschrijving) = match TEKSTREGEL.captures(deel) {
                Some(delen) => {
                    let aantal = delen[1]
                        .parse()
                        .map_err(|_| invoerfout("Een aantal valt buiten het toegestane bereik."))?;
                    let prijs_cent = delen
                        .get(2)
                        .map(|prijs| lees_cent(prijs.as_str()))
                        .transpose()?;
                    (
                        aantal,
                        prijs_cent,
                        verwijder_ntb(delen.get(4).expect("omschrijving").as_str()),
                    )
                }
                None => (1, None, verwijder_ntb(deel)),
            };
            Ok(Regel {
                omschrijving: omschrijving.into(),
                aantal,
                prijs_cent,
                btw_pct: None,
                bron: None,
            })
        })
        .collect()
}

fn verwijder_ntb(omschrijving: &str) -> &str {
    if let Some((naam, suffix)) = omschrijving.trim().rsplit_once(char::is_whitespace)
        && suffix.eq_ignore_ascii_case("ntb")
    {
        return naam.trim();
    }
    omschrijving.trim()
}

fn lees_cent(bedrag: &str) -> Result<i64, KernFout> {
    let (euros, fractie) = bedrag
        .trim_start_matches(['+', '-'])
        .split_once(['.', ','])
        .unwrap_or((bedrag.trim_start_matches(['+', '-']), ""));
    if fractie.len() > 2 {
        return Err(invoerfout("Een prijs moet exact in gehele centen passen."));
    }
    let mut cijfers = euros
        .bytes()
        .chain(fractie.bytes())
        .chain(std::iter::repeat_n(b'0', 2 - fractie.len()));
    let negatief = bedrag.starts_with('-');
    cijfers
        .try_fold(0i64, |centen, cijfer| {
            let centen = centen.checked_mul(10)?;
            let cijfer = i64::from(cijfer - b'0');
            if negatief {
                centen.checked_sub(cijfer)
            } else {
                centen.checked_add(cijfer)
            }
        })
        .ok_or_else(|| invoerfout("Een prijs valt buiten het bereik van gehele centen."))
}

fn bereken(offerte: &Offerte) -> Result<Berekening, KernFout> {
    let overloop = || invoerfout("Een bedrag valt buiten het bereik van gehele centen.");
    let mut subtotaal_cent = 0i64;
    let mut btw_cent = 0i64;
    let mut open_punten = offerte.open_punten.clone();
    let mut regelbedragen = Vec::with_capacity(offerte.regels.len());
    for (index, regel) in offerte.regels.iter().enumerate() {
        let Some(prijs_cent) = regel.prijs_cent else {
            open_punten.push(format!(
                "Prijs nog te bepalen op regel {} ({})",
                index + 1,
                regel.omschrijving
            ));
            regelbedragen.push(None);
            continue;
        };
        let regelbedrag = regel.aantal.checked_mul(prijs_cent).ok_or_else(overloop)?;
        regelbedragen.push(Some(regelbedrag));
        subtotaal_cent = subtotaal_cent
            .checked_add(regelbedrag)
            .ok_or_else(overloop)?;
        if let Some(pct) = regel.btw_pct {
            let pct = i64::from(pct);
            // Splits hele euro's af en rond halve centen per regel van nul af.
            let gehele_btw = (regelbedrag / 100).checked_mul(pct).ok_or_else(overloop)?;
            let rest = (regelbedrag % 100).checked_mul(pct).ok_or_else(overloop)?;
            let afgeronde_btw = rest.checked_add(rest.signum() * 50).ok_or_else(overloop)? / 100;
            btw_cent = btw_cent
                .checked_add(gehele_btw.checked_add(afgeronde_btw).ok_or_else(overloop)?)
                .ok_or_else(overloop)?;
        }
    }
    let totaal_cent = subtotaal_cent.checked_add(btw_cent).ok_or_else(overloop)?;
    Ok(Berekening {
        subtotaal_cent,
        btw_cent,
        totaal_cent,
        regelbedragen,
        open_punten,
    })
}

fn euro(cent: i64) -> String {
    let teken = if cent < 0 { "-" } else { "" };
    let bedrag = cent.unsigned_abs();
    format!("EUR {teken}{},{:02}", bedrag / 100, bedrag % 100)
}

fn merknaam(merk: &str) -> &str {
    let merk = merk.trim();
    if merk.eq_ignore_ascii_case("poldermarketing") {
        "Poldermarketing"
    } else if merk.eq_ignore_ascii_case("bombos") {
        "Bombos"
    } else {
        merk
    }
}

impl Soort for OfferteSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "offerte".into(),
            naam: "Offerte".into(),
            korte_zin: "Reken bekende bedragen door en maak ontbrekende afspraken zichtbaar."
                .into(),
            richting: Richting::Gevolg,
            klasse: KlasseNaam::Muur,
            schema_versie: 1,
            velden: [
                ("titel", "Titel", VeldType::Tekst, "Offerte voor advies"),
                ("klant", "Klant", VeldType::Tekst, "De opdrachtgever"),
                ("merk", "Merk", VeldType::Tekst, "poldermarketing"),
                (
                    "tekst",
                    "Losse offerteregels",
                    VeldType::LangeTekst,
                    "2 x 1250 advies, 1 x 0 kennismaking, ontwerp ntb",
                ),
                (
                    "regels",
                    "Offerteregels in centen",
                    VeldType::Json,
                    r#"[{"omschrijving":"Advies","aantal":2,"prijs_cent":125000,"btw_pct":21}]"#,
                ),
                ("open_punten", "Open punten", VeldType::Lijst, "[]"),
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
        let offerte = lees_offerte(invoer)?;
        let berekening = bereken(&offerte)?;
        let aantal_open = berekening.open_punten.len();
        let stand = if aantal_open == 0 {
            Stand::Waarde
        } else {
            Stand::Gat
        };
        let titel = weergavetekst(if offerte.titel.trim().is_empty() {
            "Offerte"
        } else {
            offerte.titel.trim()
        })
        .into_owned();
        let mut weergave_rijen: Vec<_> = offerte
            .regels
            .iter()
            .zip(&berekening.regelbedragen)
            .map(|(regel, bedrag)| WeergaveRij {
                sleutel: weergavetekst(&regel.omschrijving).into_owned(),
                waarde: bedrag.map_or_else(|| "Prijs nog te bepalen".into(), euro),
                stand: if bedrag.is_some() {
                    Stand::Waarde
                } else {
                    Stand::Gat
                },
            })
            .collect();
        weergave_rijen.extend(berekening.open_punten.iter().map(|punt| WeergaveRij {
            sleutel: "Open punt".into(),
            waarde: weergavetekst(punt).into_owned(),
            stand: Stand::Gat,
        }));
        weergave_rijen.extend(
            [
                ("Bekend subtotaal", berekening.subtotaal_cent),
                ("Berekende btw", berekening.btw_cent),
                ("Bekend totaal", berekening.totaal_cent),
            ]
            .into_iter()
            .map(|(sleutel, bedrag)| WeergaveRij {
                sleutel: sleutel.into(),
                waarde: euro(bedrag),
                stand: Stand::Waarde,
            }),
        );
        let zoektekst = std::iter::once(titel.as_str())
            .chain([offerte.klant.as_str(), offerte.merk.as_str()])
            .chain(offerte.regels.iter().flat_map(|regel| {
                [
                    regel.omschrijving.as_str(),
                    regel.bron.as_deref().unwrap_or_default(),
                ]
            }))
            .chain(berekening.open_punten.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(NormalisatieUitkomst {
            stand,
            zoektekst,
            lading: json!({
                "titel": titel, "klant": offerte.klant, "merk": offerte.merk, "regels": offerte.regels,
                "open_punten": offerte.open_punten, "alle_open_punten": berekening.open_punten,
                "regelbedragen_cent": berekening.regelbedragen,
                "subtotaal_cent": berekening.subtotaal_cent, "btw_cent": berekening.btw_cent,
                "totaal_cent": berekening.totaal_cent, "inzage_en_teruggave": INZAGE_EN_TERUGGAVE,
            }),
            titel,
            samenvatting: format!(
                "Bekend totaal {} met {aantal_open} open punten.",
                euro(berekening.totaal_cent)
            ),
            levende_kleur: None,
            gat_ernst: (aantal_open as f32 * 0.25).min(1.0),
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
        let offerte = lees_offerte(lading)?;
        let berekening = bereken(&offerte)?;
        let titel = escape(weergavetekst(titel));
        let mut html = format!(
            "<!doctype html>\n<html lang=\"nl\"><head><meta charset=\"utf-8\"><title>{titel}</title></head>\n<body><main>\n<h1>{titel}</h1>\n"
        );
        let merk = merknaam(&offerte.merk);
        if !merk.is_empty() {
            let _ = writeln!(html, "<p>Van {}</p>", escape(weergavetekst(merk)));
        }
        if !offerte.klant.trim().is_empty() {
            let _ = writeln!(
                html,
                "<p>Voor {}</p>",
                escape(weergavetekst(offerte.klant.trim()))
            );
        }
        html.push_str("<table><thead><tr><th>Omschrijving</th><th>Aantal</th><th>Stukprijs</th><th>Btw</th><th>Bedrag</th></tr></thead><tbody>\n");
        for (regel, bedrag) in offerte.regels.iter().zip(berekening.regelbedragen) {
            let prijs = regel
                .prijs_cent
                .map_or_else(|| "Nog te bepalen".into(), euro);
            let btw = regel
                .btw_pct
                .map_or_else(|| "Niet opgegeven".into(), |pct| format!("{pct}%"));
            let bedrag = bedrag.map_or_else(|| "Nog te bepalen".into(), euro);
            let _ = writeln!(
                html,
                "<tr><th scope=\"row\">{}</th><td>{}</td><td>{prijs}</td><td>{btw}</td><td>{bedrag}</td></tr>",
                escape(weergavetekst(&regel.omschrijving)),
                regel.aantal
            );
        }
        let _ = writeln!(
            html,
            "</tbody></table>\n<dl><dt>Bekend subtotaal</dt><dd>{}</dd><dt>Berekende btw</dt><dd>{}</dd><dt>Bekend totaal</dt><dd>{}</dd></dl>",
            euro(berekening.subtotaal_cent),
            euro(berekening.btw_cent),
            euro(berekening.totaal_cent)
        );
        if !berekening.open_punten.is_empty() {
            html.push_str("<h2>Open punten</h2><ul>\n");
            for punt in &berekening.open_punten {
                let _ = writeln!(html, "<li>{}</li>", escape(weergavetekst(punt)));
            }
            html.push_str("</ul>\n");
        }
        let _ = writeln!(
            html,
            "<h2>Inzage en teruggave</h2><p>{}</p>\n</main></body></html>",
            escape(INZAGE_EN_TERUGGAVE)
        );
        Ok(UitbrengResultaat {
            bestandsnaam: "offerte.html".into(),
            mime_type: "text/html; charset=utf-8".into(),
            bytes: html.into_bytes(),
            samenvatting: "Offerte met bekende bedragen en afspraken.".into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nulbedrag_is_afgesproken_en_ontbrekende_prijs_is_een_open_punt() {
        let uit = OfferteSoort
            .normaliseer(
                &json!({
                    "klant":"<script> & 'Piet'", "merk":"poldermarketing",
                    "regels":[
                        {"omschrijving":"advies","aantal":2,"prijs_cent":125000,"bron":"Privébron"},
                        {"omschrijving":"kennismaking","aantal":1,"prijs_cent":0},
                        {"omschrijving":"<ontwerp>","aantal":1,"prijs_cent":null}
                    ],
                }),
                0,
            )
            .unwrap();
        assert_eq!(OfferteSoort.meta().klasse, KlasseNaam::Muur);
        assert_eq!(uit.stand, Stand::Gat);
        assert_eq!(uit.lading["subtotaal_cent"], 250000);
        assert_eq!(uit.lading["totaal_cent"], 250000);
        assert_eq!(uit.lading["regelbedragen_cent"], json!([250000, 0, null]));
        assert_eq!(uit.lading["alle_open_punten"].as_array().unwrap().len(), 1);
        assert_eq!(uit.weergave_rijen[1].waarde, "EUR 0,00");
        assert_eq!(OfferteSoort.normaliseer(&uit.lading, 0).unwrap(), uit);

        let artefact = OfferteSoort
            .uitbrengen("A < B \u{2014} advies", &uit.lading, &BTreeMap::new())
            .unwrap();
        assert_eq!(artefact.bestandsnaam, "offerte.html");
        assert_eq!(artefact.mime_type, "text/html; charset=utf-8");
        assert!(!artefact.telt_voor_weekbudget);
        let html = String::from_utf8(artefact.bytes).unwrap();
        assert!(html.contains("A &lt; B - advies"));
        assert!(!html.contains('\u{2014}'));
        assert!(html.contains("&lt;script&gt; &amp; &apos;Piet&apos;"));
        assert!(html.contains("&lt;ontwerp&gt;"));
        assert!(html.contains("EUR 2500,00"));
        assert!(html.contains("Poldermarketing"));
        assert!(html.contains(INZAGE_EN_TERUGGAVE));
        assert!(!html.contains("<script>"));
        assert!(!html.contains("Privébron"));
    }

    #[test]
    fn losse_regels_en_gehele_btw_met_afgeronde_cent() {
        let uit = OfferteSoort
            .normaliseer(
                &json!({"tekst":"2 x 1250 advies, 1 x 0 kennismaking, ontwerp ntb"}),
                0,
            )
            .unwrap();
        assert_eq!(uit.lading["subtotaal_cent"], 250000);
        assert_eq!(uit.lading["regels"][2]["omschrijving"], "ontwerp");
        assert_eq!(uit.lading["alle_open_punten"].as_array().unwrap().len(), 1);
        let komma = OfferteSoort
            .normaliseer(&json!("2 x 1,25 advies; 1 x -0.50 korting"), 0)
            .unwrap();
        assert_eq!(komma.lading["totaal_cent"], 200);
        let btw = OfferteSoort
            .normaliseer(
                &json!({"regels":[
                    {"omschrijving":"advies","aantal":2,"prijs_cent":125000,"btw_pct":21},
                    {"omschrijving":"afronding","aantal":1,"prijs_cent":50,"btw_pct":21},
                ]}),
                0,
            )
            .unwrap();
        assert_eq!(btw.stand, Stand::Waarde);
        assert_eq!(btw.lading["btw_cent"], 52511);
        assert_eq!(btw.lading["totaal_cent"], 302561);
    }

    #[test]
    fn bedragen_buiten_het_bereik_worden_geweigerd() {
        for regels in [
            json!([{"omschrijving":"a","aantal":2,"prijs_cent":i64::MAX}]),
            json!([{"omschrijving":"a","aantal":1,"prijs_cent":i64::MAX},
                   {"omschrijving":"b","aantal":1,"prijs_cent":1}]),
            json!([{"omschrijving":"a","aantal":1,"prijs_cent":i64::MAX,"btw_pct":21}]),
        ] {
            assert!(
                OfferteSoort
                    .normaliseer(&json!({"regels":regels}), 0)
                    .is_err()
            );
        }
    }
}
