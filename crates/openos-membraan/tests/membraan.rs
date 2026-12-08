#![forbid(unsafe_code)]
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Register, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat,
};
use openos_membraan::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, io::Write, path::Path, sync::Arc};
use tempfile::{TempDir, tempdir};
const WEEK: i64 = 604_800_000_000;
const NU: i64 = 1_796_688_000_000_000;

struct TestSoort(&'static str, KlasseNaam);
impl Soort for TestSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: self.0.into(),
            klasse: self.1,
            naam: self.0.into(),
            korte_zin: String::new(),
            richting: Richting::Bron,
            schema_versie: 1,
            velden: vec![],
        }
    }
    fn normaliseer(&self, invoer: &Value, _: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let tekst = invoer["tekst"].as_str().unwrap_or_default();
        let stand = if invoer["gat"] == true {
            Stand::Gat
        } else {
            Stand::Waarde
        };
        Ok(NormalisatieUitkomst {
            titel: tekst.into(),
            stand,
            lading: invoer.clone(),
            zoektekst: tekst.into(),
            samenvatting: tekst.into(),
            levende_kleur: None,
            gat_ernst: if stand == Stand::Gat { 0.87 } else { 0.0 },
            vrijgeefbare_velden: BTreeMap::from([("aantal".into(), json!(1))]),
            weergave_rijen: vec![],
        })
    }
    fn uitbrengen(
        &self,
        _: &str,
        lading: &Value,
        v: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        if lading["ingetrokken"] == true {
            return Err(KernFout::UitbrengGeweigerd("Ingetrokken".into()));
        }
        Ok(UitbrengResultaat {
            bestandsnaam: "blad.json".into(),
            mime_type: "application/json".into(),
            bytes: if lading["onveilig_artefact"] == true {
                serde_json::to_vec(lading).unwrap()
            } else {
                serde_json::to_vec(v).unwrap()
            },
            samenvatting: "Een blad".into(),
            telt_voor_weekbudget: self.0 == "substrate",
        })
    }
}
fn register() -> Register {
    let mut r = Register::nieuw();
    for (id, k) in [
        ("blad", KlasseNaam::Open),
        ("substrate", KlasseNaam::Eigen),
        ("geheim", KlasseNaam::Kluis),
        ("offerte", KlasseNaam::Muur),
    ] {
        r.registreer(Arc::new(TestSoort(id, k)));
    }
    r
}
fn open(dir: &TempDir) -> OpenOSOpslag {
    OpenOSOpslag::open(dir.path(), register()).unwrap()
}
fn verzoek(p: PartitieId, tekst: &str, op: &str) -> MaakVerzoek {
    let id = match p {
        PartitieId::Open => "blad",
        PartitieId::Eigen => "substrate",
        PartitieId::Kluis => "geheim",
        PartitieId::Muur(_) => "offerte",
    };
    MaakVerzoek {
        soort_id: id.into(),
        partitie: p,
        invoer: json!({"tekst":tekst}),
        tijd_us: NU,
        op_id: Some(op.into()),
        spoor_id: None,
    }
}
fn bytes(v: impl Serialize) -> Vec<u8> {
    serde_json::to_vec(&v).unwrap()
}
fn projecties(s: &OpenOSOpslag, z: &Zicht) -> Vec<Vec<u8>> {
    vec![
        bytes(s.kosmos(z, 136.1, NU)),
        bytes(s.zoeken(z, "zeekomkommer-7731", 20)),
        bytes(s.lijst(z, None)),
        bytes(s.dagstaat(z, NU)),
        bytes(s.zoeken(z, "huis", 20)),
    ]
}
#[test]
fn p1_verschillende_muurgeschiedenissen_zijn_byte_identiek_buiten_zicht() {
    let mut basis = Vec::new();
    let mut polder = Vec::new();
    let mut eigen_log = Vec::new();
    for lengte in [1, 9] {
        let dir = tempdir().unwrap();
        let s = open(&dir);
        let z = Zicht::prive_basis();
        let bombos = Zicht::muur(" BOMBOS ").unwrap();
        let pm = Zicht::muur("poldermarketing").unwrap();
        for i in 0..lengte {
            let mut r = verzoek(
                PartitieId::Muur("bombos".into()),
                "zeekomkommer-7731",
                &format!("b{i}"),
            );
            r.invoer["gat"] = json!(true);
            r.invoer["tekst"] = json!(format!("zeekomkommer-7731 huis {lengte} {i}"));
            let a = s.maken(&bombos, r).unwrap();
            assert!(s.openen(&pm, &a.envelop.spoor_id).is_err());
        }
        let p = s
            .maken(
                &pm,
                verzoek(PartitieId::muur("poldermarketing").unwrap(), "Polder", "p"),
            )
            .unwrap();
        s.maken(&z, verzoek(PartitieId::Eigen, "privaat huis", "e"))
            .unwrap();
        s.maken(&z, verzoek(PartitieId::Open, "open huis", "o"))
            .unwrap();
        assert_eq!(s.zoeken(&bombos, "zeekomkommer-7731", 20).len(), lengte);
        assert!(s.zoeken(&pm, "zeekomkommer-7731", 20).is_empty());
        assert_eq!(s.lijst(&pm, None).len(), 2);
        assert!(s.openen(&bombos, &p.envelop.spoor_id).is_err());
        let k = s.kosmos(&z, 136.1, NU);
        assert_eq!(k.domeinen["offerte"], openos_kern::stille_muur_beeld());
        basis.push(projecties(&s, &z));
        polder.push(projecties(&s, &pm));
        eigen_log.push(fs::read(dir.path().join("p/eigen/events.jsonl")).unwrap());
    }
    assert_eq!(basis[0], basis[1]);
    assert_eq!(polder[0], polder[1]);
    assert_eq!(eigen_log[0], eigen_log[1]);
}
#[test]
fn p2_replay_cursor_takken_stop_en_idempotentie() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::prive_basis();
    let req = verzoek(PartitieId::Eigen, "oud huis", "a");
    let a = s.maken(&z, req.clone()).unwrap();
    let id = &a.envelop.spoor_id;
    let mut edit = verzoek(PartitieId::Eigen, "tekening", "b");
    edit.spoor_id = Some(id.clone());
    let b = s.maken(&z, edit.clone()).unwrap();
    let detail = bytes(s.openen(&z, id).unwrap());
    drop(s);
    let s = open(&dir);
    assert_eq!(detail, bytes(s.openen(&z, id).unwrap()));
    assert_eq!(bytes(&a), bytes(s.maken(&z, req.clone()).unwrap()));
    let mut conflict = req;
    conflict.invoer = json!("anders");
    assert!(matches!(s.maken(&z, conflict), Err(MembraanFout::Conflict)));
    assert_eq!(
        s.terugkijken_undo(&z, id, NU).unwrap().atoom.envelop,
        a.envelop
    );
    assert!(s.zoeken(&z, "tekeningen", 10).is_empty());
    assert_eq!(
        s.terugkijken_redo(&z, id, NU).unwrap().atoom.envelop,
        b.envelop
    );
    s.terugkijken_undo(&z, id, NU).unwrap();
    edit.op_id = Some("c".into());
    edit.invoer = json!({"tekst":"conflict"});
    let c = s.maken(&z, edit.clone()).unwrap();
    let ab = s.vergelijk_ab(&z, id).unwrap();
    assert_eq!(ab.oud.envelop, b.envelop);
    assert_eq!(ab.nieuw.envelop, c.envelop);
    let d = s.openen(&z, id).unwrap();
    assert_eq!(d.takken.len(), 2);
    assert_eq!(d.geschiedenis.len(), 3);
    s.zet_stop(true, "pauze", NU).unwrap();
    assert!(dir.path().join("control/STOP").is_file());
    drop(s);
    let s = open(&dir);
    assert!(s.beleid_stand(NU).stop);
    assert_eq!(bytes(ab), bytes(s.vergelijk_ab(&z, id).unwrap()));
    assert!(matches!(
        s.uitbrengen(&z, id, None, NU),
        Err(MembraanFout::Gestopt)
    ));
    assert!(matches!(
        s.terugkijken_undo(&z, id, NU),
        Err(MembraanFout::Gestopt)
    ));
    assert!(matches!(
        s.terugkijken_redo(&z, id, NU),
        Err(MembraanFout::Gestopt)
    ));
    edit.op_id = None;
    assert!(matches!(s.maken(&z, edit), Err(MembraanFout::Gestopt)));
    s.zet_stop(false, "hervat", NU).unwrap();
    assert!(!dir.path().join("control/STOP").exists());
    s.terugkijken_undo(&z, id, NU).unwrap();
    assert!(!s.beleid_stand(NU).stop);
}
#[test]
fn p2_budget_replay_beschermde_week_en_klokterugloop() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::prive_basis();
    let a = s.snede(&z, "eerste", None, Some("eerste"), NU).unwrap();
    let id = &a.envelop.spoor_id;
    let mut edit = verzoek(PartitieId::Eigen, "tweede", "tweede");
    edit.spoor_id = Some(id.clone());
    s.maken(&z, edit).unwrap();
    let eerste = s.uitbrengen(&z, id, Some("uit"), NU).unwrap();
    let herhaal = s.uitbrengen(&z, id, Some("uit"), NU).unwrap();
    assert_eq!(bytes(&eerste), bytes(herhaal));
    let antwoorden = (0..3)
        .map(|_| s.uitbrengen(&z, id, None, NU))
        .collect::<Vec<_>>();
    assert_eq!(antwoorden.iter().filter(|r| r.is_ok()).count(), 2);
    assert!(matches!(antwoorden[2], Err(MembraanFout::Weekbudget)));
    s.terugkijken_undo(&z, id, NU).unwrap();
    drop(s);
    let s = open(&dir);
    assert_eq!(
        bytes(eerste),
        bytes(s.uitbrengen(&z, id, Some("uit"), NU).unwrap())
    );
    assert!(matches!(
        s.uitbrengen(&z, id, None, NU - WEEK),
        Err(MembraanFout::Weekbudget)
    ));
    s.zet_beschermde_week(true, NU + WEEK).unwrap();
    s.uitbrengen(&z, id, None, NU + WEEK).unwrap();
    drop(s);
    let s = open(&dir);
    assert!(matches!(
        s.uitbrengen(&z, id, None, NU),
        Err(MembraanFout::Weekbudget)
    ));
    assert_eq!(
        s.beleid_stand(NU).hoogste_geziene_week,
        openos_kern::amsterdam_iso_week(NU + WEEK)
    );
    assert!(s.uitbrengen(&z, id, None, NU + 2 * WEEK).is_ok());
}
#[test]
fn p4_jail_kluis_en_schrijverslot() {
    let dir = tempdir().unwrap();
    assert!(matches!(
        OpenOSOpslag::open(&dir.path().join("../buiten"), register()),
        Err(MembraanFout::OnveiligPad)
    ));
    for fout in [
        "../buiten",
        "a/b",
        "a:b",
        "é",
        "",
        "123456789012345678901234567890123",
    ] {
        assert!(Zicht::muur(fout).is_err());
        assert!(serde_json::from_value::<PartitieId>(json!({"muur":fout})).is_err())
    }
    let s = open(&dir);
    assert!(matches!(
        OpenOSOpslag::open(dir.path(), register()),
        Err(MembraanFout::Bezet)
    ));
    let z = Zicht::met_kluis();
    let a = s
        .maken(&z, verzoek(PartitieId::Kluis, "geheim wilde orchidee", "k"))
        .unwrap();
    drop(s);
    let path = dir.path().join("p/kluis/events.jsonl");
    for p in [&path, &dir.path().join("control/commits.jsonl")] {
        assert!(!fs::read_to_string(p).unwrap().contains("orchidee"));
    }
    assert_eq!(
        fs::metadata(dir.path().join("control/kluis.key"))
            .unwrap()
            .len(),
        32
    );
    let s = open(&dir);
    assert_eq!(
        s.openen(&z, &a.envelop.spoor_id).unwrap().atoom.envelop,
        a.envelop
    );
    drop(s);
    fs::write(dir.path().join("control/kluis.key"), [12; 32]).unwrap();
    assert!(matches!(
        OpenOSOpslag::open(dir.path(), register()),
        Err(MembraanFout::Corrupt(_))
    ));
}
fn voeg_bytes(p: &Path, b: &[u8]) {
    fs::OpenOptions::new()
        .append(true)
        .open(p)
        .unwrap()
        .write_all(b)
        .unwrap()
}
#[test]
fn p4_gescheurde_staart_herstelt_en_middencorruptie_stopt() {
    for log in ["p/eigen/events.jsonl", "control/commits.jsonl"] {
        let dir = tempdir().unwrap();
        let s = open(&dir);
        let z = Zicht::prive_basis();
        for i in 0..3 {
            s.snede(&z, "huis", None, Some(&i.to_string()), NU).unwrap();
        }
        let verwacht = bytes(s.lijst(&z, None));
        drop(s);
        let p = dir.path().join(log);
        let origineel = fs::read(&p).unwrap();
        for staart in [b"{\"los".as_slice(), b"?\n"] {
            voeg_bytes(&p, staart);
            let s = open(&dir);
            assert_eq!(verwacht, bytes(s.lijst(&z, None)));
            drop(s);
            assert_eq!(fs::read(&p).unwrap(), origineel);
        }
        let mut regels = String::from_utf8(origineel)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let mut mid: Value = serde_json::from_str(&regels[1]).unwrap();
        if log.contains("commits") {
            mid["crc32"] = json!(0)
        } else {
            mid["regel_hash"] = json!("valselijk")
        }
        regels[1] = mid.to_string();
        fs::write(&p, regels.join("\n") + "\n").unwrap();
        assert!(matches!(
            OpenOSOpslag::open(dir.path(), register()),
            Err(MembraanFout::Corrupt(_))
        ));
    }
}
#[test]
fn bm25_nederlands_en_vervanging_van_postings() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::prive_basis();
    let a = s
        .snede(&z, "huis tekening conflict", None, None, NU)
        .unwrap();
    for q in ["huizen", "tekeningen", "conflicten"] {
        assert_eq!(s.zoeken(&z, q, 1)[0].atoom.envelop, a.envelop)
    }
    let mut edit = verzoek(PartitieId::Eigen, "tuin", "vervang");
    edit.spoor_id = Some(a.envelop.spoor_id.clone());
    s.maken(&z, edit).unwrap();
    assert!(s.zoeken(&z, "huizen", 4).is_empty());
}
#[test]
fn vrijgave_mandaat_en_relatiegrenzen() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::prive_basis();
    let m = Zicht::muur("klant").unwrap();
    let eigen = s
        .snede(&z, "verborgen brief", None, None, NU)
        .unwrap()
        .envelop
        .spoor_id;
    let openbaar = s
        .maken(&z, verzoek(PartitieId::Open, "open", "o"))
        .unwrap()
        .envelop
        .spoor_id;
    let offerte = s
        .maken(
            &m,
            verzoek(PartitieId::muur("klant").unwrap(), "klantgeheim", "k"),
        )
        .unwrap()
        .envelop
        .spoor_id;
    assert!(
        s.verbinden(&m, &offerte, &openbaar, "bron", None, NU)
            .is_err()
    );
    assert!(s.verbinden(&m, &offerte, &eigen, "bron", None, NU).is_err());
    assert!(
        s.verbinden(&z, &openbaar, &eigen, "bron", None, NU)
            .is_err()
    );
    assert!(
        s.maken(&m, verzoek(PartitieId::Open, "lek", "lek"))
            .is_err()
    );
    let UitbrengAntwoord::Publiek(v) = s.uitbrengen(&z, &eigen, None, NU).unwrap() else {
        panic!()
    };
    assert!(!String::from_utf8(bytes(&v)).unwrap().contains("verborgen"));
    let d = s
        .verbinden_vrijgave(&m, &offerte, &v, "bron", Some("link"), NU)
        .unwrap();
    assert_eq!(d.herkomstlinks[0].doel_spoor, v.gegevens().referentie);
    assert!(
        s.verbinden(
            &m,
            &offerte,
            &v.gegevens().referentie,
            "bron",
            Some("link"),
            NU
        )
        .is_ok()
    );
    let UitbrengAntwoord::Klant(k) = s.uitbrengen(&m, &offerte, None, NU).unwrap() else {
        panic!()
    };
    assert_eq!(k.scope(), "klant");
    assert!(!k.gegevens().artefact.bytes.is_empty());
    let mut r = verzoek(PartitieId::Eigen, "ingetrokken", "weigering");
    r.invoer["ingetrokken"] = json!(true);
    let a = s.maken(&z, r).unwrap();
    assert!(s.uitbrengen(&z, &a.envelop.spoor_id, None, NU).is_err());
    assert_eq!(s.beleid_stand(NU).weekbudget, 1);
}
#[test]
fn crash_tussen_event_en_commit_en_herstel_bevestigde_regel() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::prive_basis();
    let a = s.snede(&z, "eerste", None, Some("a"), NU).unwrap();
    let journal = dir.path().join("control/commits.jsonl");
    let ervoor = fs::metadata(&journal).unwrap().len();
    let b = s.snede(&z, "tweede", None, Some("b"), NU).unwrap();
    drop(s);
    let events = dir.path().join("p/eigen/events.jsonl");
    let origineel = fs::read(&events).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&events)
        .unwrap()
        .set_len(origineel.len() as u64 - 19)
        .unwrap();
    let s = open(&dir);
    assert_eq!(s.lijst(&z, None).len(), 2);
    drop(s);
    assert_eq!(fs::read(&events).unwrap(), origineel);
    fs::OpenOptions::new()
        .write(true)
        .open(&journal)
        .unwrap()
        .set_len(ervoor + 12)
        .unwrap();
    let s = open(&dir);
    assert_eq!(s.lijst(&z, None).len(), 1);
    assert!(s.openen(&z, &a.envelop.spoor_id).is_ok());
    assert!(s.openen(&z, &b.envelop.spoor_id).is_err());
    let opnieuw = s.snede(&z, "tweede", None, Some("b"), NU).unwrap();
    assert_eq!(opnieuw.envelop, b.envelop);
    drop(s);
    assert_eq!(fs::read(&events).unwrap(), origineel);
}
#[test]
fn gelijktijdige_aanvragen_reserveren_exact_drie_gesprekken() {
    let dir = tempdir().unwrap();
    let s = Arc::new(open(&dir));
    let a = s
        .snede(&Zicht::prive_basis(), "huis", None, None, NU)
        .unwrap();
    let toegekend = std::thread::scope(|scope| {
        let mut threads = vec![];
        for _ in 0..12 {
            threads.push(
                scope.spawn(|| s.uitbrengen(&Zicht::prive_basis(), &a.envelop.spoor_id, None, NU)),
            )
        }
        threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .filter(Result::is_ok)
            .count()
    });
    assert_eq!(toegekend, 3);
    drop(s);
    let s = open(&dir);
    assert_eq!(s.beleid_stand(NU).weekbudget, 3);
}
#[test]
fn inspectie_van_latere_beleidsweek_is_duurzaam() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let week = s.beleid_stand(NU + WEEK).hoogste_geziene_week;
    drop(s);
    let s = open(&dir);
    assert_eq!(s.beleid_stand(NU).hoogste_geziene_week, week);
}
#[test]
fn domeinmandaat_klasse_en_operatie_id_worden_getoetst() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::met_kluis();
    let mut r = verzoek(PartitieId::Eigen, "toets", "a");
    r.invoer["mandaat_vervalt_us"] = json!(NU + 1);
    let a = s.maken(&z, r.clone()).unwrap();
    assert!(matches!(
        s.uitbrengen(&z, &a.envelop.spoor_id, None, NU + 1),
        Err(MembraanFout::GeenMandaat)
    ));
    r.partitie = PartitieId::Open;
    assert!(matches!(s.maken(&z, r), Err(MembraanFout::GeenMandaat)));
    // P1: Zelfde op_id in een andere partitie mag NIET botsen (geen kruispartitie-orakel!).
    assert!(s.maken(&z, verzoek(PartitieId::Open, "iets anders", "a")).is_ok());
    // Binnen dezelfde partitie geeft afwijkende invoer wel Conflict:
    assert!(matches!(
        s.maken(&z, verzoek(PartitieId::Eigen, "iets anders", "a")),
        Err(MembraanFout::Conflict)
    ));
    assert_eq!(s.beleid_stand(NU).weekbudget, 0);
}
#[cfg(windows)]
#[test]
fn p4_junction_in_datapad_en_in_partitiemap_wordt_geweigerd() {
    use std::fs::create_dir;
    fn junction_point(doel: &Path, link: &Path) -> std::io::Result<()> {
        let uitvoer=std::process::Command::new("powershell.exe")
            .args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:OPENOS_TEST_LINK -Target $env:OPENOS_TEST_DOEL | Out-Null"])
            .env("OPENOS_TEST_LINK",link).env("OPENOS_TEST_DOEL",doel).output()?;
        assert!(
            uitvoer.status.success(),
            "{}",
            String::from_utf8_lossy(&uitvoer.stderr)
        );
        Ok(())
    }
    let temp = tempdir().unwrap();
    let root = temp.path().join("data");
    let buiten = temp.path().join("buiten");
    create_dir(&buiten).unwrap();
    junction_point(&buiten, &root).unwrap();
    assert!(matches!(
        OpenOSOpslag::open(&root, register()),
        Err(MembraanFout::OnveiligPad)
    ));
    fs::remove_dir(&root).unwrap();
    drop(OpenOSOpslag::open(&root, register()).unwrap());
    let eigen = root.join("p/eigen");
    fs::remove_dir(&eigen).unwrap();
    junction_point(&buiten, &eigen).unwrap();
    assert!(matches!(
        OpenOSOpslag::open(&root, register()),
        Err(MembraanFout::OnveiligPad)
    ));
    assert_eq!(fs::read_dir(&buiten).unwrap().count(), 0);
    fs::remove_dir(&eigen).unwrap();
}

#[test]
fn p2_procesherstart_zonder_drop_bewart_stop_en_laat_slot_los() {
    let variabele = "OPENOS_MEMBRAAN_TEST_HERSTART";
    if let Some(dir) = std::env::var_os(variabele) {
        let s = OpenOSOpslag::open(Path::new(&dir), register()).unwrap();
        s.snede(
            &Zicht::prive_basis(),
            "procesfeit",
            None,
            Some("proces"),
            NU,
        )
        .unwrap();
        s.zet_stop(true, "processtop", NU).unwrap();
        std::process::exit(0)
    }
    let dir = tempdir().unwrap();
    let kind = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "p2_procesherstart_zonder_drop_bewart_stop_en_laat_slot_los",
        ])
        .env(variabele, dir.path())
        .output()
        .unwrap();
    assert!(
        kind.status.success(),
        "{}",
        String::from_utf8_lossy(&kind.stderr)
    );
    let s = open(&dir);
    assert_eq!(s.lijst(&Zicht::prive_basis(), None).len(), 1);
    assert!(s.beleid_stand(NU).stop);
}

#[test]
fn kluis_vraagt_een_reproduceerbare_projectie_en_geeft_geen_muurbron() {
    let dir = tempdir().unwrap();
    let s = open(&dir);
    let z = Zicht::met_kluis();
    let a = s
        .maken(&z, verzoek(PartitieId::Kluis, "privé-inhoud", "veilig"))
        .unwrap();
    let id = &a.envelop.spoor_id;
    assert!(s.open_atoom::<Eigen>(&z, id).is_err());
    assert_eq!(s.open_atoom::<Kluis>(&z, id).unwrap().envelop(), &a.envelop);
    let UitbrengAntwoord::Publiek(v) = s.uitbrengen(&z, id, None, NU).unwrap() else {
        panic!()
    };
    assert_eq!(v.gegevens().artefact.bytes, br#"{"aantal":1}"#);
    let m = Zicht::muur("veilig").unwrap();
    let o = s
        .maken(
            &m,
            verzoek(PartitieId::muur("veilig").unwrap(), "offerte", "off"),
        )
        .unwrap();
    assert!(
        s.verbinden_vrijgave(&m, &o.envelop.spoor_id, &v, "bron", None, NU)
            .is_err()
    );
    let mut r = verzoek(PartitieId::Kluis, "privé-inhoud", "onveilig");
    r.invoer["onveilig_artefact"] = json!(true);
    let a = s.maken(&z, r).unwrap();
    assert!(matches!(
        s.uitbrengen(&z, &a.envelop.spoor_id, None, NU),
        Err(MembraanFout::GeenMandaat)
    ));
}
