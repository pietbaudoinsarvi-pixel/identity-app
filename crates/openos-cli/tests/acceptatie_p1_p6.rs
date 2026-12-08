#![forbid(unsafe_code)]

use openos_domeinen::registreer_alle_domeinen;
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Register, Richting, STANDAARD_SA_HZ, Soort,
    SoortMeta, Stand, UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use openos_membraan::{OpenOSOpslag, MaakVerzoek, PartitieId, UitbrengAntwoord, Zicht};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use tempfile::tempdir;

fn reg_12() -> Register {
    let mut r = Register::nieuw();
    registreer_alle_domeinen(&mut r);
    r
}

/// P5: Een 13e soort rechtstreeks vanuit een externe testcrate, met 0 wijzigingen in kern/membraan/server.
struct ProefSoort13;

impl Soort for ProefSoort13 {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "proef13".into(),
            naam: "Proef13".into(),
            korte_zin: "Dertiende soort bewijst open kern".into(),
            richting: Richting::Midden,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![VeldSchema {
                sleutel: "tekst".into(),
                label: "Tekst".into(),
                soort: VeldType::Tekst,
                verplicht: true,
                voorbeeld: "hallo".into(),
            }],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let tekst = invoer
            .get("tekst")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if tekst.is_empty() {
            return Err(KernFout::OngeldigeInvoer {
                soort: "proef13".into(),
                reden: "tekst vereist".into(),
            });
        }
        let mut vrij = BTreeMap::new();
        vrij.insert("tekst".into(), json!(tekst));
        Ok(NormalisatieUitkomst {
            titel: format!("Proef13: {tekst}"),
            stand: Stand::Waarde,
            lading: json!({ "tekst": tekst }),
            zoektekst: tekst.to_string(),
            samenvatting: format!("Dertiende soort verwerkte: {tekst}"),
            levende_kleur: None,
            gat_ernst: 0.0,
            vrijgeefbare_velden: vrij,
            weergave_rijen: vec![WeergaveRij {
                sleutel: "tekst".into(),
                waarde: tekst.to_string(),
                stand: Stand::Waarde,
            }],
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        _lading: &Value,
        vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let txt = vrijgeefbaar
            .get("tekst")
            .and_then(Value::as_str)
            .unwrap_or("");
        Ok(UitbrengResultaat {
            bestandsnaam: "proef13.txt".into(),
            mime_type: "text/plain; charset=utf-8".into(),
            bytes: format!("{titel}: {txt}").into_bytes(),
            samenvatting: "Proef13 uitgebracht".into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[test]
fn p5_dertiende_soort_en_keten_over_verre_domeinen() {
    let dir = tempdir().unwrap();
    let mut reg = reg_12();
    reg.registreer(Arc::new(ProefSoort13));
    assert_eq!(reg.aantal(), 17);

    let ops = OpenOSOpslag::open(dir.path(), reg).unwrap();
    let prive = Zicht::prive_basis();
    let polder = Zicht::muur("poldermarketing").unwrap();
    let t0 = 1_780_000_000_000_000i64;

    // 1. Proef13 maken + uitbrengen
    let p13 = ops
        .snede(&prive, "dertiende werkt", Some("proef13"), Some("op-p13"), t0)
        .unwrap();
    assert_eq!(p13.envelop.soort_id, "proef13");
    let p13_uit = ops
        .uitbrengen(&prive, &p13.envelop.spoor_id, Some("op-p13-uit"), t0)
        .unwrap();
    let UitbrengAntwoord::Publiek(p13_pub) = p13_uit else {
        panic!("Proef13 moet PubliekZicht leveren");
    };
    assert!(
        String::from_utf8(p13_pub.gegevens().artefact.bytes.clone())
            .unwrap()
            .contains("dertiende werkt")
    );

    // 2. Keten: Leesfeed (lokaal XML) -> Mnemos -> Substrate (4 cm vs 42 mm) -> PubliekZicht -> Offerte achter Muur
    let xml = r#"<rss version="2.0"><channel><title>Werk</title><item><guid>g1</guid><title>Bouwmaat 40 mm</title><link>https://voorbeeld.nl/1</link><pubDate>2026-12-07</pubDate></item></channel></rss>"#;
    let feed = ops
        .maken(
            &prive,
            MaakVerzoek {
                soort_id: "leesfeed".into(),
                partitie: PartitieId::Eigen,
                invoer: json!({ "titel": "Werkfeed", "xml": xml, "limiet": 5 }),
                spoor_id: None,
                op_id: Some("op-feed".into()),
                tijd_us: t0 + 1,
            },
        )
        .unwrap();

    let gedachte = ops
        .maken(
            &prive,
            MaakVerzoek {
                soort_id: "mnemos".into(),
                partitie: PartitieId::Eigen,
                invoer: json!({
                    "titel": "Maatnotitie huizen",
                    "tekst": "Tekening noemt 4 cm voor de aansluiting bij dit huis.",
                    "status": "aanvaard"
                }),
                spoor_id: None,
                op_id: Some("op-mnem".into()),
                tijd_us: t0 + 2,
            },
        )
        .unwrap();
    ops.verbinden(
        &prive,
        &gedachte.envelop.spoor_id,
        &feed.envelop.spoor_id,
        "uit_signaal",
        Some("op-link-1"),
        t0 + 3,
    )
    .unwrap();

    let dossier = ops
        .maken(
            &prive,
            MaakVerzoek {
                soort_id: "substrate".into(),
                partitie: PartitieId::Eigen,
                invoer: json!({
                    "titel": "Dossier kozijn",
                    "maten": [
                        { "bron": "tekening", "waarde": "4 cm" },
                        { "bron": "bestek", "waarde": "40 mm" },
                        { "bron": "mail", "waarde": "42 mm" }
                    ],
                    "vereiste_stukken": ["revisietekening"],
                    "aanwezige_stukken": []
                }),
                spoor_id: None,
                op_id: Some("op-sub".into()),
                tijd_us: t0 + 4,
            },
        )
        .unwrap();
    assert_eq!(dossier.envelop.stand, Stand::Gat);
    ops.verbinden(
        &prive,
        &dossier.envelop.spoor_id,
        &gedachte.envelop.spoor_id,
        "uit_gedachte",
        Some("op-link-sub-mnem"),
        t0 + 4,
    )
    .unwrap();

    // P3: Open Gat geeft kerf en zwevingsstem in Kosmos
    let kosmos_gat = ops.kosmos(&prive, STANDAARD_SA_HZ, t0 + 5);
    assert!(!kosmos_gat.wortel.kerven.is_empty());
    assert!(!kosmos_gat.wortel.stemmen.is_empty());

    // Vrijgave van Substrate (Klasse1Blad via PubliekZicht)
    let vrij = ops
        .uitbrengen(&prive, &dossier.envelop.spoor_id, Some("op-uit-sub"), t0 + 6)
        .unwrap();
    let UitbrengAntwoord::Publiek(pub_zicht) = vrij else {
        panic!("Substrate moet PubliekZicht leveren");
    };

    // Offerte achter Muur(poldermarketing), verbonden aan de vrijgegeven Substrate-referentie
    let offerte = ops
        .maken(
            &polder,
            MaakVerzoek {
                soort_id: "offerte".into(),
                partitie: PartitieId::muur("poldermarketing").unwrap(),
                invoer: json!({
                    "titel": "Offerte Kozijn",
                    "klant": "Bakkerij Noord",
                    "merk": "poldermarketing",
                    "regels": [
                        { "omschrijving": "Inmeten", "aantal": 2, "prijs_cent": 1250, "btw_pct": 21 },
                        { "omschrijving": "Kennismaking", "aantal": 1, "prijs_cent": 0, "btw_pct": 0 },
                        { "omschrijving": "Maatverschil 2 mm", "aantal": 1, "prijs_cent": null, "btw_pct": 21 }
                    ]
                }),
                spoor_id: None,
                op_id: Some("op-off".into()),
                tijd_us: t0 + 7,
            },
        )
        .unwrap();
    ops.verbinden_vrijgave(
        &polder,
        &offerte.envelop.spoor_id,
        &pub_zicht,
        "dossier_vrijgave",
        Some("op-link-off"),
        t0 + 8,
    )
    .unwrap();

    let off_uit = ops
        .uitbrengen(&polder, &offerte.envelop.spoor_id, Some("op-uit-off"), t0 + 9)
        .unwrap();
    let UitbrengAntwoord::Klant(kv) = off_uit else {
        panic!("Offerte moet KlantVrijgave leveren");
    };
    assert_eq!(kv.scope(), "poldermarketing");
    let html = String::from_utf8(kv.gegevens().artefact.bytes.clone()).unwrap();
    assert!(html.contains("Bakkerij Noord"));

    // Herstart: alles inclusief Proef13 en herkomstlinks overleeft herstart
    drop(ops);
    let mut reg2 = reg_12();
    reg2.registreer(Arc::new(ProefSoort13));
    let ops2 = OpenOSOpslag::open(dir.path(), reg2).unwrap();
    assert_eq!(
        ops2.openen(&prive, &p13.envelop.spoor_id).unwrap().atoom.envelop.soort_id,
        "proef13"
    );
    let off2 = ops2.openen(&polder, &offerte.envelop.spoor_id).unwrap();
    assert_eq!(off2.herkomstlinks.len(), 1);
}

#[test]
fn p1_non_interferentie_zeekomkommer_7731_en_p3_gat_oplossen() {
    let d1 = tempdir().unwrap();
    let d2 = tempdir().unwrap();
    let t0 = 1_780_100_000_000_000i64;
    let prive = Zicht::prive_basis();
    let bombos = Zicht::muur("bombos").unwrap();
    let polder = Zicht::muur("poldermarketing").unwrap();

    let o1 = OpenOSOpslag::open(d1.path(), reg_12()).unwrap();
    let o2 = OpenOSOpslag::open(d2.path(), reg_12()).unwrap();

    // Gelijke privé-snede in beide instanties
    let s1 = o1
        .snede(&prive, "Rustig werk zonder conflict", Some("mnemos"), Some("op-1"), t0)
        .unwrap();
    let _s2 = o2
        .snede(&prive, "Rustig werk zonder conflict", Some("mnemos"), Some("op-1"), t0)
        .unwrap();

    // Alleen in o2: geheime Bombos-offerte met zeekomkommer-7731 en een open Gat!
    o2.maken(
        &bombos,
        MaakVerzoek {
            soort_id: "offerte".into(),
            partitie: PartitieId::muur("bombos").unwrap(),
            invoer: json!({
                "titel": "zeekomkommer-7731 geheim",
                "klant": "Bombos Klant",
                "merk": "bombos",
                "regels": [{ "omschrijving": "zeekomkommer-7731", "aantal": 1, "prijs_cent": null }]
            }),
            spoor_id: None,
            op_id: Some("op-bom".into()),
            tijd_us: t0 + 1,
        },
    )
    .unwrap();

    // Non-interferentie: privé-kosmos, zoeken, lijst, dagstaat en tanpura-stemmen zijn BYTE-IDENTIEK!
    let k1 = serde_json::to_vec(&o1.kosmos(&prive, STANDAARD_SA_HZ, t0 + 10)).unwrap();
    let k2 = serde_json::to_vec(&o2.kosmos(&prive, STANDAARD_SA_HZ, t0 + 10)).unwrap();
    assert_eq!(k1, k2);
    assert!(o2.zoeken(&prive, "zeekomkommer-7731", 10).is_empty());
    assert!(o2.zoeken(&polder, "zeekomkommer-7731", 10).is_empty());
    assert!(!o2.zoeken(&bombos, "zeekomkommer-7731", 10).is_empty());

    // P3: Mutatie op kind verandert wortel-delta en signatuur
    let voor = o1.kosmos(&prive, STANDAARD_SA_HZ, t0 + 10).wortel;
    o1.maken(
        &prive,
        MaakVerzoek {
            soort_id: "mnemos".into(),
            partitie: PartitieId::Eigen,
            invoer: json!({ "titel": "Aanvaard", "tekst": "Rustig werk", "status": "aanvaard" }),
            spoor_id: Some(s1.envelop.spoor_id),
            op_id: Some("op-2".into()),
            tijd_us: t0 + 11,
        },
    )
    .unwrap();
    let na = o1.kosmos(&prive, STANDAARD_SA_HZ, t0 + 12).wortel;
    assert_ne!(voor.signatuur_hex, na.signatuur_hex);
    assert!(na.stemmen.is_empty());
}

#[test]
fn p2_alle_12_domeinen_overleven_herstart() {
    let dir = tempdir().unwrap();
    let t0 = 1_780_200_000_000_000i64;
    let prive = Zicht::prive_basis();
    let polder = Zicht::muur("poldermarketing").unwrap();

    let ops = OpenOSOpslag::open(dir.path(), reg_12()).unwrap();
    assert_eq!(ops.register().aantal(), 16);

    let gevallen: Vec<(&str, PartitieId, Value, bool)> = vec![
        ("substrate", PartitieId::Eigen, json!({"titel":"Sub","maten":[{"bron":"a","waarde":"4 cm"},{"bron":"b","waarde":"40 mm"}]}), false),
        ("agents", PartitieId::Eigen, json!({"titel":"Agent","tekst":"Kort helder bericht zonder fouten.","naar_buiten":false}), false),
        ("mnemos", PartitieId::Eigen, json!({"titel":"Brein","tekst":"Een huis staat stevig.","status":"aanvaard"}), false),
        ("leesfeed", PartitieId::Eigen, json!({"titel":"Feed","tekst":"Rustig signaal vandaag"}), false),
        ("leeslamp", PartitieId::Eigen, json!({"titel":"Het Boek","auteur":"Piet","formaat":"md","thema":"sepia","voortgang_pct":25.0,"inhoud":"Eerste hoofdstuk in alle rust."}), false),
        ("fightloop", PartitieId::Eigen, json!({"tekst":"sparring 45m rpe 8 5 rondes"}), false),
        ("taal", PartitieId::Eigen, json!("underquiet"), false),
        ("wanneertje", PartitieId::Eigen, json!({"titel":"Koffie","plek":"Zaltbommel","opties":["Vrijdag 10:00","Zaterdag 14:00"]}), false),
        ("offerte", PartitieId::muur("poldermarketing").unwrap(), json!({"titel":"Off","klant":"K","merk":"poldermarketing","regels":[{"omschrijving":"Werk","aantal":1,"prijs_cent":1000}]}), true),
        ("kunst", PartitieId::Eigen, json!({"titel":"Expo","taal":"nl","peildatum":"2026-12-08","werken":[{"titel_nl":"Licht","titel_en":"Light","maker":"PxB","jaar":2026,"credit":"Foto PxB","toestemming":true,"geldig_tot":"2027-12-31","bijschrift_nl":"Helder","bijschrift_en":"Clear"}]}), false),
        ("nada", PartitieId::Eigen, json!({"titel":"Klank","sa_hz":240.0,"verhouding":[3,2],"duur_ms":200,"solo_sinus":true}), false),
        ("yantra", PartitieId::Eigen, json!({"titel":"Q6","vorm":"q6","straal":180.0}), false),
        ("ritme", PartitieId::Eigen, json!({"titel":"Worp","munten":[[2,2,2],[2,2,2],[2,2,2],[2,2,2],[2,2,2],[2,2,2]]}), false),
        ("identity", PartitieId::Eigen, json!({"titel":"Spar","berichten":[{"afzender":"Piet","tekst":"Helder plan met bron.","bron":"plan.md"}]}), false),
        ("modernpeople", PartitieId::Open, json!({"titel":"Tafel","stappen":[{"id":"a","naam":"Openen","na":[],"klaar":true},{"id":"b","naam":"Delen","na":["a"],"klaar":true}],"feiten":[{"tekst":"Open deur","openbaar":true},{"tekst":"Prive","openbaar":false}]}), false),
        ("openos", PartitieId::Eigen, json!({"titel":"Meet","metingen_us":[10,20,30,40,50],"drempel_us":60}), false),
    ];

    let mut sporen = Vec::new();
    for (i, (soort, part, invoer, is_muur)) in gevallen.into_iter().enumerate() {
        let z = if is_muur { &polder } else { &prive };
        let a = ops
            .maken(
                z,
                MaakVerzoek {
                    soort_id: soort.into(),
                    partitie: part,
                    invoer,
                    spoor_id: None,
                    op_id: Some(format!("op-12-{i}")),
                    tijd_us: t0 + i as i64,
                },
            )
            .unwrap_or_else(|e| panic!("maken faalde voor {soort}: {e}"));
        let uit = ops
            .uitbrengen(z, &a.envelop.spoor_id, Some(&format!("uit-12-{i}")), t0 + 100 + i as i64)
            .unwrap_or_else(|e| panic!("uitbrengen faalde voor {soort}: {e}"));
        match uit {
            UitbrengAntwoord::Publiek(p) => assert!(!p.gegevens().artefact.bytes.is_empty()),
            UitbrengAntwoord::Klant(k) => assert!(!k.gegevens().artefact.bytes.is_empty()),
        }
        sporen.push((soort.to_string(), a.envelop.spoor_id, is_muur));
    }

    drop(ops);
    let ops2 = OpenOSOpslag::open(dir.path(), reg_12()).unwrap();
    for (soort, spoor_id, is_muur) in sporen {
        let z = if is_muur { &polder } else { &prive };
        let det = ops2
            .openen(z, &spoor_id)
            .unwrap_or_else(|e| panic!("herstart faalde voor {soort}: {e}"));
        assert_eq!(det.atoom.envelop.soort_id, soort);
    }
}

#[tokio::test]
async fn p1_en_utf8_http_server_beveiliging() {
    let dir = tempdir().unwrap();
    let ops = Arc::new(OpenOSOpslag::open(dir.path(), reg_12()).unwrap());
    let (addr, token, handle) = openos_server::start_test_server(ops).await.unwrap();

    // Test 1: index.html bevat UTF-8 en het per-start token
    let html = http_get(addr, "/", &[("Host", &addr.to_string())]).await;
    assert!(html.0 == 200);
    assert!(html.1.contains("<meta charset=\"utf-8\""));
    assert!(html.1.contains(&token));

    // Test 2: Host DNS-rebinding -> 403
    let evil_host = http_get(addr, "/v1/soorten", &[("Host", "evil.com"), ("X-OpenOS-Token", &token)]).await;
    assert_eq!(evil_host.0, 403);

    // Test 3: Ontbrekend token -> 403
    let no_tok = http_get(addr, "/v1/soorten", &[("Host", &addr.to_string())]).await;
    assert_eq!(no_tok.0, 403);

    // Test 4: UTF-8 rondgang over /v1/snede (met Origin + Token)
    let origin = format!("http://{addr}");
    let post = http_post(
        addr,
        "/v1/snede",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"tekst":"Metataal ○ | · en 40 µm café","soort_id":"mnemos"}"#,
    )
    .await;
    assert_eq!(post.0, 201, "body={}", post.1);
    let created: Value = serde_json::from_str(&post.1).unwrap();
    let spoor_id = created["envelop"]["spoor_id"].as_str().unwrap();
    let det = http_get(
        addr,
        &format!("/v1/atomen/{spoor_id}"),
        &[("Host", &addr.to_string()), ("X-OpenOS-Token", &token)],
    )
    .await;
    assert_eq!(det.0, 200);
    assert!(det.1.contains("○ | ·"), "body={}", det.1);
    assert!(det.1.contains("µm"), "body={}", det.1);
    assert!(det.1.contains("café"), "body={}", det.1);

    // Test 5: POST zonder Origin -> 403
    let no_orig = http_post(
        addr,
        "/v1/snede",
        &[
            ("Host", &addr.to_string()),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"tekst":"mag niet"}"#,
    )
    .await;
    assert_eq!(no_orig.0, 403);

    // Test 6 (P2): HTTP retry met zelfde op_id na klokstap -> 201 zelfde spoor, gewijzigde invoer -> 409
    let r1 = http_post(
        addr,
        "/v1/snede",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"tekst":"Herhaalbare snede","soort_id":"mnemos","op_id":"retry-1"}"#,
    )
    .await;
    assert_eq!(r1.0, 201);
    tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    let r2 = http_post(
        addr,
        "/v1/snede",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"tekst":"Herhaalbare snede","soort_id":"mnemos","op_id":"retry-1"}"#,
    )
    .await;
    assert_eq!(r2.0, 201);
    let j1: Value = serde_json::from_str(&r1.1).unwrap();
    let j2: Value = serde_json::from_str(&r2.1).unwrap();
    assert_eq!(j1["envelop"]["spoor_id"], j2["envelop"]["spoor_id"]);

    let r_conflict = http_post(
        addr,
        "/v1/snede",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"tekst":"Andere tekst met zelfde op_id","soort_id":"mnemos","op_id":"retry-1"}"#,
    )
    .await;
    assert_eq!(r_conflict.0, 409);

    // Test 7 (P1 over HTTP): Zelfde op_id achter Muur(bombos) slaagt (geen bestaansorakel!),
    // onleesbaar Zicht geeft 400, en Muur lekt geen weekbudget of geheimen naar prive.
    let bad_z = http_get(
        addr,
        "/v1/kosmos",
        &[
            ("Host", &addr.to_string()),
            ("X-OpenOS-Token", &token),
            ("X-OpenOS-Zicht", "onzin"),
        ],
    )
    .await;
    assert_eq!(bad_z.0, 400);

    let muur_post = http_post(
        addr,
        "/v1/atomen",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("X-OpenOS-Zicht", "muur:bombos"),
            ("Content-Type", "application/json"),
        ],
        r#"{"soort_id":"offerte","op_id":"retry-1","invoer":{"titel":"zeekomkommer-7731","klant":"Bombos","merk":"bombos","regels":[{"omschrijving":"zeekomkommer-7731","aantal":1,"prijs_cent":null}]}}"#,
    )
    .await;
    assert_eq!(muur_post.0, 201, "body={}", muur_post.1);

    let prive_zoek = http_get(
        addr,
        "/v1/zoeken?q=zeekomkommer-7731",
        &[("Host", &addr.to_string()), ("X-OpenOS-Token", &token)],
    )
    .await;
    assert_eq!(prive_zoek.0, 200);
    assert_eq!(prive_zoek.1.trim(), "[]");

    let muur_kosmos = http_get(
        addr,
        "/v1/kosmos",
        &[
            ("Host", &addr.to_string()),
            ("X-OpenOS-Token", &token),
            ("X-OpenOS-Zicht", "muur:bombos"),
        ],
    )
    .await;
    assert_eq!(muur_kosmos.0, 200);
    assert!(!muur_kosmos.1.contains("weekbudget"));

    // Concrete Spore-artefact via POST /v1/spore: geldig voorstel slaagt, eenzijdige keuze geweigerd door handproof
    let spore_ok = http_post(
        addr,
        "/v1/spore",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"soort":"meerwerkkaart","titel":"Houtrot dorpel","vraag_of_besluit":"Direct herstellen voor EUR 480?","afzender_naam":"Jan","ontvanger_naam":"Petra","datum":"2026-12-08","feiten":["Houtrot gevonden"],"onzekerheden":["Bij uitstel blijft kozijn open"],"varianten":[{"id":"v1","naam":"Herstel","omschrijving":"Direct herstellen","bedrag_cent":48000,"doorlooptijd":"+1 dag","gevolg_bij_uitstel":"Blijft open"}],"acties":[{"id":"akkoord","label":"Akkoord","aard":"akkoord"},{"id":"uitstel","label":"Uitstellen","aard":"uitstel"}],"reflex_regel":"keuze_totaal","vorige_hash":null}"#,
    )
    .await;
    assert_eq!(spore_ok.0, 200, "body={}", spore_ok.1);
    assert!(spore_ok.1.contains("pakket_hash"));
    assert!(spore_ok.1.contains("Gebruik dit format"));

    let spore_bad = http_post(
        addr,
        "/v1/spore",
        &[
            ("Host", &addr.to_string()),
            ("Origin", &origin),
            ("X-OpenOS-Token", &token),
            ("Content-Type", "application/json"),
        ],
        r#"{"soort":"meerwerkkaart","titel":"Eenzijdig","vraag_of_besluit":"Teken nu?","afzender_naam":"Jan","ontvanger_naam":"Petra","datum":"2026-12-08","feiten":["Feit"],"onzekerheden":[],"varianten":[],"acties":[{"id":"akkoord","label":"Akkoord","aard":"akkoord"}],"reflex_regel":null,"vorige_hash":null}"#,
    )
    .await;
    assert_eq!(spore_bad.0, 400, "body={}", spore_bad.1);

    handle.abort();
}

async fn http_get(addr: std::net::SocketAddr, path: &str, headers: &[(&str, &str)]) -> (u16, String) {
    raw_http(addr, "GET", path, headers, "").await
}

async fn http_post(
    addr: std::net::SocketAddr,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    raw_http(addr, "POST", path, headers, body).await
}

async fn raw_http(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut req = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if !body.is_empty() {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).await.unwrap();
    let txt = String::from_utf8_lossy(&buf).into_owned();
    let code = txt
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|n| n.parse::<u16>().ok())
        .unwrap_or(0);
    let body_out = txt.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
    (code, body_out)
}
