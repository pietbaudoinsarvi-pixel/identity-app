#![forbid(unsafe_code)]

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::{borrow::Cow, collections::BTreeMap};

pub struct MnemosSoort;

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    #[default]
    Open,
    Aanvaard,
    Betwist,
    Verworpen,
}

impl Status {
    fn sleutel(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Aanvaard => "aanvaard",
            Self::Betwist => "betwist",
            Self::Verworpen => "verworpen",
        }
    }

    fn stand(&self) -> Stand {
        match self {
            Self::Open | Self::Betwist => Stand::Gat,
            Self::Aanvaard => Stand::Waarde,
            Self::Verworpen => Stand::Stilte,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Gedachte {
    titel: String,
    tekst: String,
    gedachte: String,
    status: Status,
    tags: Vec<String>,
    herkomst: Option<String>,
    droom: bool,
}

impl Gedachte {
    fn lees(invoer: &Value) -> Result<Self, KernFout> {
        let invoer = if let Some(tekst) = invoer.as_str() {
            json!({"tekst":tekst})
        } else {
            invoer.clone()
        };
        let mut gedachte: Self =
            serde_json::from_value(invoer).map_err(|fout| KernFout::OngeldigeInvoer {
                soort: "mnemos".into(),
                reden: fout.to_string(),
            })?;
        gedachte.titel = gedachte.titel.trim().to_owned();
        gedachte.tekst = if gedachte.tekst.trim().is_empty() {
            gedachte.gedachte.trim()
        } else {
            gedachte.tekst.trim()
        }
        .to_owned();
        if gedachte.tekst.is_empty() {
            return Err(KernFout::OngeldigeInvoer {
                soort: "mnemos".into(),
                reden: "Vul een gedachte in.".into(),
            });
        }
        gedachte.tags = gedachte
            .tags
            .into_iter()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect();
        gedachte.herkomst = gedachte
            .herkomst
            .map(|bron| bron.trim().to_owned())
            .filter(|bron| !bron.is_empty());
        Ok(gedachte)
    }
}

pub(crate) fn weergavetekst(tekst: &str) -> Cow<'_, str> {
    let gedachtestrepen = ['\u{2013}', '\u{2014}'];
    if tekst.contains(gedachtestrepen) {
        Cow::Owned(tekst.replace(gedachtestrepen, "-"))
    } else {
        Cow::Borrowed(tekst)
    }
}

/// Zet aangeleverde tekst als letterlijke inhoud in een Markdown-artefact.
pub(crate) fn markdown_tekst(tekst: &str) -> String {
    let mut veilig = String::new();
    for (index, regel) in weergavetekst(tekst).lines().enumerate() {
        if index > 0 {
            veilig.push('\n');
        }
        let regel = regel.trim();
        let kan_blok_starten =
            regel.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '='));
        for teken in regel.chars() {
            if matches!(
                teken,
                '\\' | '<' | '>' | '&' | '[' | ']' | '*' | '_' | '#' | '!' | '\u{0060}' | '|' | '~'
            ) || kan_blok_starten && matches!(teken, '-' | '+' | '.' | ')' | '=')
            {
                veilig.push('\\');
            }
            veilig.push(teken);
        }
    }
    veilig
}

impl Soort for MnemosSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "mnemos".into(),
            naam: "Mnemos".into(),
            korte_zin: "Leg gedachten vast en houd bij waarover je nog wilt besluiten.".into(),
            richting: Richting::Bron,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                (
                    "titel",
                    "Titel",
                    VeldType::Tekst,
                    false,
                    "Een stiller begin",
                ),
                (
                    "tekst",
                    "Gedachte",
                    VeldType::LangeTekst,
                    true,
                    "Een uur lezen voor de eerste afspraak.",
                ),
                (
                    "status",
                    "Status",
                    VeldType::Keuze,
                    false,
                    "open | aanvaard | betwist | verworpen",
                ),
                (
                    "tags",
                    "Tags",
                    VeldType::Lijst,
                    false,
                    r#"["ritme","lezen"]"#,
                ),
                (
                    "herkomst",
                    "Herkomst",
                    VeldType::Tekst,
                    false,
                    "Ochtendnotitie",
                ),
                ("droom", "Droom", VeldType::Json, false, "false"),
            ]
            .into_iter()
            .map(|(sleutel, label, soort, verplicht, voorbeeld)| VeldSchema {
                sleutel: sleutel.into(),
                label: label.into(),
                soort,
                verplicht,
                voorbeeld: voorbeeld.into(),
            })
            .collect(),
        }
    }

    fn normaliseer(&self, invoer: &Value, _: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let gedachte = Gedachte::lees(invoer)?;
        let titel = if gedachte.titel.is_empty() {
            "Gedachte".into()
        } else {
            weergavetekst(&gedachte.titel).into_owned()
        };
        let status = gedachte.status.sleutel();
        let stand = gedachte.status.stand();
        let samenvatting = match gedachte.status {
            Status::Open => "De gedachte wacht op een besluit.",
            Status::Betwist => "De gedachte is betwist en wacht op een besluit.",
            Status::Aanvaard => "De gedachte is aanvaard.",
            Status::Verworpen => "De gedachte is verworpen.",
        };
        let mut weergave_rijen = vec![WeergaveRij {
            sleutel: "Status".into(),
            waarde: status.into(),
            stand,
        }];
        if let Some(bron) = &gedachte.herkomst {
            weergave_rijen.push(WeergaveRij {
                sleutel: "Herkomst".into(),
                waarde: weergavetekst(bron).into_owned(),
                stand: Stand::Waarde,
            });
        }
        if gedachte.droom {
            weergave_rijen.push(WeergaveRij {
                sleutel: "Herkomstsoort".into(),
                waarde: "Droom".into(),
                stand: Stand::Waarde,
            });
        }
        let zoektekst = [
            titel.as_str(),
            &gedachte.tekst,
            &gedachte.tags.join(" "),
            gedachte.herkomst.as_deref().unwrap_or_default(),
        ]
        .join("\n");
        Ok(NormalisatieUitkomst {
            stand,
            lading: json!({
                "titel": titel, "tekst": gedachte.tekst, "status": status, "tags": gedachte.tags,
                "herkomst": gedachte.herkomst, "droom": gedachte.droom,
            }),
            titel,
            zoektekst,
            samenvatting: samenvatting.into(),
            levende_kleur: None,
            gat_ernst: if stand == Stand::Gat { 0.35 } else { 0.0 },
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
        let gedachte = Gedachte::lees(lading)?;
        let mut blad = format!(
            "# {}\n\n{}\n\n## Status\n\n{}\n",
            markdown_tekst(&titel.split_whitespace().collect::<Vec<_>>().join(" ")),
            markdown_tekst(&gedachte.tekst),
            gedachte.status.sleutel()
        );
        if !gedachte.tags.is_empty() {
            let _ = write!(
                blad,
                "\n## Tags\n\n{}\n",
                markdown_tekst(&gedachte.tags.join(", "))
            );
        }
        if let Some(bron) = &gedachte.herkomst {
            let _ = write!(blad, "\n## Herkomst\n\n{}\n", markdown_tekst(bron));
        }
        if gedachte.droom {
            blad.push_str("\nVastgelegd als droom.\n");
        }
        Ok(UitbrengResultaat {
            bestandsnaam: "gedachte.md".into(),
            mime_type: "text/markdown".into(),
            bytes: blad.into_bytes(),
            samenvatting: "Gedachte op een kompasblad.".into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_bepaalt_stand_en_staat_stabiel_in_de_lading() {
        for (status, stand) in [
            ("open", Stand::Gat),
            ("betwist", Stand::Gat),
            ("aanvaard", Stand::Waarde),
            ("verworpen", Stand::Stilte),
        ] {
            let invoer = json!({"gedachte":"Oefening","status":status});
            let uit = MnemosSoort.normaliseer(&invoer, 0).unwrap();
            assert_eq!(uit.stand, stand);
            assert_eq!(uit.lading["status"], status);
            assert_eq!(MnemosSoort.normaliseer(&uit.lading, 0).unwrap(), uit);
        }
        assert_eq!(
            MnemosSoort
                .normaliseer(&json!({"tekst":"Oefening"}), 0)
                .unwrap()
                .lading["status"],
            "open"
        );
        assert!(
            MnemosSoort
                .normaliseer(&json!({"tekst":"Oefening","status":"onbekend"}), 0)
                .is_err()
        );
    }

    #[test]
    fn bm25_krijgt_alle_zoekvelden_en_kompasblad_is_schoon() {
        let gedachte = MnemosSoort.normaliseer(&json!({
                    "titel":"Avond", "gedachte":"Vorm\n\n<script>alert(1)</script>",
            "status":"aanvaard", "tags":["aandacht","ritme"], "herkomst":"Schrift", "droom":true,
        }), 0).unwrap();
        for woord in ["Avond", "Vorm", "aandacht", "ritme", "Schrift"] {
            assert!(gedachte.zoektekst.contains(woord));
        }
        let blad = MnemosSoort
            .uitbrengen(&gedachte.titel, &gedachte.lading, &BTreeMap::new())
            .unwrap();
        assert_eq!(blad.bestandsnaam, "gedachte.md");
        assert_eq!(blad.mime_type, "text/markdown");
        assert!(!blad.telt_voor_weekbudget);
        let tekst = String::from_utf8(blad.bytes).unwrap();
        assert!(tekst.starts_with("# Avond\n\nVorm\n\n"));
        assert!(tekst.contains("\\<script\\>"));
        assert!(!tekst.contains("<script>"));
        assert!(tekst.contains("Vastgelegd als droom."));
    }
}
