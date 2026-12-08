#![forbid(unsafe_code)]

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct AgentSSoort;

const GEHEIMEN: [(&str, &str); 6] = [
    ("sk-", "API-sleutel"),
    ("ghp_", "GitHub-token"),
    ("AKIA", "AWS-toegangssleutel"),
    ("BEGIN PRIVATE KEY", "Privésleutel"),
    ("xai-", "xAI-sleutel"),
    ("Bearer ", "Bearer-token"),
];

const VAKTAAL: [&str; 5] = [
    "voordat er een misverstand ontstaat",
    "niet-concurrentie",
    "compliance",
    "synergie-optimalisatie",
    "exclusieve funnel",
];

#[derive(Default, Deserialize)]
#[serde(default)]
struct Ontwerp {
    titel: String,
    tekst: String,
    ontwerp: String,
    mandaat_vervalt_us: Option<i64>,
    kanaal: Option<String>,
    naar_buiten: bool,
    getoetst_op_us: Option<i64>,
}

impl Ontwerp {
    fn lees(invoer: &Value) -> Result<Self, KernFout> {
        if let Some(tekst) = invoer.as_str() {
            return Ok(Self {
                tekst: tekst.into(),
                ..Self::default()
            });
        }
        serde_json::from_value(invoer.clone()).map_err(|fout| KernFout::OngeldigeInvoer {
            soort: "agents".into(),
            reden: fout.to_string(),
        })
    }

    fn bericht(&self) -> &str {
        if self.tekst.trim().is_empty() {
            &self.ontwerp
        } else {
            &self.tekst
        }
    }

    fn mandaat_verlopen(&self, tijd_us: i64) -> bool {
        self.mandaat_vervalt_us
            .is_some_and(|grens| tijd_us >= grens)
    }

    fn spanningen(&self, tijd_us: i64) -> Vec<WeergaveRij> {
        let mut rijen = Vec::new();
        for (veld, tekst) in [
            ("Titel", self.titel.as_str()),
            ("Bericht", self.bericht()),
            ("Kanaal", self.kanaal.as_deref().unwrap_or_default()),
        ] {
            rijen.extend(vak_shuddhi(tekst).into_iter().map(|markering| WeergaveRij {
                sleutel: format!("Vak Shuddhi / {veld}"),
                waarde: markering,
                stand: Stand::Gat,
            }));
        }
        if self.mandaat_verlopen(tijd_us) {
            rijen.push(WeergaveRij {
                sleutel: "Mandaat".into(),
                waarde: "Mandaat verlopen.".into(),
                stand: Stand::Gat,
            });
        }
        rijen
    }
}

fn vak_shuddhi(tekst: &str) -> Vec<String> {
    let mut markeringen = Vec::new();
    if tekst.contains('\u{2014}') {
        markeringen.push("Em-dash gevonden.".into());
    }
    if tekst.contains('\u{2013}') {
        markeringen.push("En-dash gevonden.".into());
    }
    for (patroon, naam) in GEHEIMEN {
        if tekst.contains(patroon) {
            markeringen.push(format!("{naam} gevonden."));
        }
    }
    let kleine_letters = tekst.to_lowercase();
    for uitdrukking in VAKTAAL {
        if kleine_letters.contains(uitdrukking) {
            markeringen.push(format!("HR- of juristentaal gevonden ({uitdrukking})."));
        }
    }
    markeringen
}

impl Soort for AgentSSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "agents".into(),
            naam: "Agent S".into(),
            korte_zin: "Toets een ontwerp aan Vak Shuddhi en het mandaat.".into(),
            richting: Richting::Mandaat,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                ("titel", "Titel", VeldType::Tekst, "Uitnodiging voor demo"),
                (
                    "tekst",
                    "Bericht",
                    VeldType::LangeTekst,
                    "Wil je donderdag meekijken?",
                ),
                (
                    "mandaat_vervalt_us",
                    "Mandaat verloopt op (UTC in microseconden)",
                    VeldType::Getal,
                    "1893456000000000",
                ),
                ("kanaal", "Kanaal", VeldType::Tekst, "e-mail"),
                ("naar_buiten", "Naar buiten", VeldType::Json, "false"),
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

    fn normaliseer(&self, invoer: &Value, tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let ontwerp = Ontwerp::lees(invoer)?;
        let bericht = ontwerp.bericht();
        if bericht.trim().is_empty() {
            return Err(KernFout::OngeldigeInvoer {
                soort: "agents".into(),
                reden: "Vul een bericht in.".into(),
            });
        }

        let mut weergave_rijen = ontwerp.spanningen(tijd_us);
        let aantal_gaten = weergave_rijen.len();
        let stand = if aantal_gaten == 0 {
            Stand::Waarde
        } else {
            Stand::Gat
        };
        if aantal_gaten == 0 {
            weergave_rijen.push(WeergaveRij {
                sleutel: "Vak Shuddhi".into(),
                waarde: "Stemtoets doorstaan.".into(),
                stand,
            });
            weergave_rijen.push(WeergaveRij {
                sleutel: "Mandaat".into(),
                waarde: ontwerp.mandaat_vervalt_us.map_or_else(
                    || "Geen vervaldatum opgegeven.".into(),
                    |grens| format!("Geldig tot {grens} µs UTC."),
                ),
                stand,
            });
        }
        let titel = if ontwerp.titel.trim().is_empty() || !vak_shuddhi(&ontwerp.titel).is_empty() {
            "Spanningskaart"
        } else {
            ontwerp.titel.trim()
        }
        .to_owned();
        let samenvatting = if aantal_gaten == 0 {
            "Het bericht doorstaat Vak Shuddhi en de mandaattoets.".into()
        } else {
            format!("De Spanningskaart heeft {aantal_gaten} blokkades.")
        };

        Ok(NormalisatieUitkomst {
            zoektekst: if aantal_gaten == 0 {
                format!("{titel}\n{bericht}")
            } else {
                titel.clone()
            },
            stand,
            lading: json!({
                "titel": ontwerp.titel, "tekst": bericht, "mandaat_vervalt_us": ontwerp.mandaat_vervalt_us,
                "kanaal": ontwerp.kanaal, "naar_buiten": ontwerp.naar_buiten,
                "getoetst_op_us": tijd_us, "spanningskaart": weergave_rijen,
            }),
            titel,
            samenvatting,
            levende_kleur: None,
            gat_ernst: (aantal_gaten as f32 * 0.25).min(1.0),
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
        let ontwerp = Ontwerp::lees(lading)?;
        let nu = Utc::now().timestamp_micros();
        let toetstijd = ontwerp.getoetst_op_us.map_or(nu, |eerder| eerder.max(nu));
        let bericht = ontwerp.bericht();
        if bericht.trim().is_empty() {
            return Err(KernFout::UitbrengGeweigerd("Het bericht is leeg.".into()));
        }
        if ontwerp.mandaat_verlopen(toetstijd) {
            return Err(KernFout::UitbrengGeweigerd("Mandaat verlopen.".into()));
        }
        if !ontwerp.spanningen(toetstijd).is_empty() || !vak_shuddhi(titel).is_empty() {
            return Err(KernFout::UitbrengGeweigerd(
                "Vak Shuddhi houdt het bericht tegen.".into(),
            ));
        }
        Ok(UitbrengResultaat {
            bestandsnaam: "bericht.txt".into(),
            mime_type: "text/plain".into(),
            bytes: bericht.as_bytes().to_vec(),
            samenvatting: "Bericht vrijgegeven.".into(),
            telt_voor_weekbudget: ontwerp.naar_buiten,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanningskaart_markeert_alle_overtredingen_zonder_geheimen_te_herhalen() {
        let bericht = "Dag\u{2014}Piet\u{2013}sk-testgeheim ghp_test AKIA123 BEGIN PRIVATE KEY xai-test Bearer test. \
            Voordat er een misverstand ontstaat: Niet-concurrentie, COMPLIANCE, synergie-optimalisatie, exclusieve funnel.";
        let invoer = json!({"titel":"Proef","ontwerp":bericht,"naar_buiten":true});
        let kaart = AgentSSoort.normaliseer(&invoer, 0).unwrap();
        assert_eq!(kaart.stand, Stand::Gat);
        assert_eq!(kaart.weergave_rijen.len(), 13);
        assert!(
            kaart
                .weergave_rijen
                .iter()
                .any(|rij| rij.waarde == "Em-dash gevonden.")
        );
        assert!(
            kaart
                .weergave_rijen
                .iter()
                .any(|rij| rij.waarde == "API-sleutel gevonden.")
        );
        assert!(!format!("{:?}", kaart.weergave_rijen).contains("sk-testgeheim"));
        assert!(!kaart.zoektekst.contains("sk-testgeheim"));
        assert!(matches!(
            AgentSSoort.uitbrengen(&kaart.titel, &kaart.lading, &BTreeMap::new()),
            Err(KernFout::UitbrengGeweigerd(_))
        ));
    }

    #[test]
    fn mandaat_verloopt_op_de_grens_en_wordt_bij_uitbrengen_opnieuw_getoetst() {
        let invoer = json!({"tekst":"Mag ik je bellen?","mandaat_vervalt_us":10});
        let geldig = AgentSSoort.normaliseer(&invoer, 9).unwrap();
        assert_eq!(geldig.stand, Stand::Waarde);
        let verlopen = AgentSSoort.normaliseer(&invoer, 10).unwrap();
        assert_eq!(verlopen.stand, Stand::Gat);
        assert_eq!(verlopen.weergave_rijen[0].waarde, "Mandaat verlopen.");
        assert!(
            AgentSSoort
                .uitbrengen(&geldig.titel, &geldig.lading, &BTreeMap::new())
                .is_err()
        );
    }

    #[test]
    fn alleen_een_extern_bericht_telt_voor_het_weekbudget() {
        for naar_buiten in [false, true] {
            let kaart = AgentSSoort
                .normaliseer(
                    &json!({
                        "ontwerp":"Donderdag past voor mij.\nGroet, Piet",
                        "kanaal":"e-mail", "naar_buiten":naar_buiten,
                        "mandaat_vervalt_us":Utc::now().timestamp_micros() + 60_000_000,
                    }),
                    0,
                )
                .unwrap();
            let uit = AgentSSoort
                .uitbrengen(&kaart.titel, &kaart.lading, &BTreeMap::new())
                .unwrap();
            assert_eq!(uit.bestandsnaam, "bericht.txt");
            assert_eq!(uit.mime_type, "text/plain");
            assert_eq!(uit.bytes, b"Donderdag past voor mij.\nGroet, Piet");
            assert_eq!(uit.telt_voor_weekbudget, naar_buiten);
        }
    }
}
