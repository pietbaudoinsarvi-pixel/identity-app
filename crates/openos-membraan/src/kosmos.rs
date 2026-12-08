#![forbid(unsafe_code)]
use crate::{OpenOSOpslag, PartitieId, Zicht, dienst::Binnen, proef::Revisie};
use openos_kern::{
    Beeld, BeeldInvoer, KlasseNaam, Stand, amsterdam_iso_week, bereken_beeld, bereken_spanning,
    naar_amsterdam_lokaal, stille_muur_beeld,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FeitAard {
    Maak,
    Verbind,
    Terugkijk,
    Uitbreng,
}
pub(crate) struct WeekFeit {
    pub tijd: i64,
    pub aard: FeitAard,
    pub stand: Stand,
    pub spoor: String,
    pub revisie: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Dagstaat {
    pub doorslag: String,
    pub verschil: String,
    pub wanneer: String,
    /// Van onder naar boven: maken, herzien, verbinden, terugkijken, Gat, uitbrengen.
    pub hexagram_lijnen: [bool; 6],
    pub king_wen_nr: u8,
    pub king_wen_naam: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct MoireLink {
    pub bron_spoor: String,
    pub doel_spoor: String,
    pub aard: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct KosmosStand {
    pub wortel: Beeld,
    pub domeinen: BTreeMap<String, Beeld>,
    pub stille_muur: Beeld,
    pub herkomstlinks: Vec<MoireLink>,
    pub dagstaat: Dagstaat,
}

fn king_wen(l: [bool; 6]) -> (u8, &'static str) {
    // Rijen zijn het bovenste trigram, kolommen het onderste. Volgorde:
    // hemel, meer, vuur, donder, wind, water, berg, aarde.
    const PLAATS: [usize; 8] = [7, 3, 5, 1, 6, 2, 4, 0];
    const TABEL: [[u8; 8]; 8] = [
        [1, 10, 13, 25, 44, 6, 33, 12],
        [43, 58, 49, 17, 28, 47, 31, 45],
        [14, 38, 30, 21, 50, 64, 56, 35],
        [34, 54, 55, 51, 32, 40, 62, 16],
        [9, 61, 37, 42, 57, 59, 53, 20],
        [5, 60, 63, 3, 48, 29, 39, 8],
        [26, 41, 22, 27, 18, 4, 52, 23],
        [11, 19, 36, 24, 46, 7, 15, 2],
    ];
    const NAMEN: [&str; 64] = [
        "Het Scheppende",
        "Het Ontvangende",
        "De Aanvangsmoeilijkheid",
        "De Jeugddwaasheid",
        "Het Wachten",
        "De Strijd",
        "Het Leger",
        "De Saamhorigheid",
        "De Temmende Kracht van het Kleine",
        "Het Optreden",
        "De Vrede",
        "De Stilstand",
        "Gemeenschap met Mensen",
        "Het Bezit van het Grote",
        "De Bescheidenheid",
        "De Geestdrift",
        "Het Navolgen",
        "Het Werk aan het Bedorvene",
        "De Toenadering",
        "De Beschouwing",
        "Het Doorbijten",
        "De Bekoorlijkheid",
        "De Versplintering",
        "De Terugkeer",
        "De Onschuld",
        "De Temmende Kracht van het Grote",
        "De Mondhoeken",
        "Het Overwicht van het Grote",
        "Het Onpeilbare",
        "Het Zich Hechtende",
        "De Inwerking",
        "De Duurzaamheid",
        "De Terugtocht",
        "De Macht van het Grote",
        "De Vooruitgang",
        "De Verduistering van het Licht",
        "Het Gezin",
        "De Tegenstelling",
        "De Hindernis",
        "De Bevrijding",
        "De Vermindering",
        "De Vermeerdering",
        "De Doorbraak",
        "Het Tegemoetkomen",
        "Het Verzamelen",
        "Het Omhoogdringen",
        "De Benauwenis",
        "De Waterput",
        "De Omwenteling",
        "De Spijspot",
        "Het Opwindende",
        "Het Stilhouden",
        "De Ontwikkeling",
        "Het Huwende Meisje",
        "De Volheid",
        "De Zwerver",
        "Het Zachtmoedige",
        "Het Blijmoedige",
        "De Oplossing",
        "De Beperking",
        "Innerlijke Waarheid",
        "Het Overwicht van het Kleine",
        "Na de Voleinding",
        "Voor de Voleinding",
    ];
    let trigram = |i: usize| {
        PLAATS[usize::from(l[i]) + 2 * usize::from(l[i + 1]) + 4 * usize::from(l[i + 2])]
    };
    let nr = TABEL[trigram(3)][trigram(0)];
    (nr, NAMEN[usize::from(nr) - 1])
}
fn vouw(s: &Binnen, z: &Zicht, t: i64) -> Dagstaat {
    let week = amsterdam_iso_week(t);
    let mut lijnen = [false; 6];
    let mut laatste = None;
    let mut sporen = BTreeSet::new();
    let mut revisies = BTreeSet::new();
    let mut aantal = 0;
    for p in z.partities() {
        let feiten = s.partities.get(p).and_then(|part| part.feiten.get(&week));
        for f in feiten.into_iter().flatten().filter(|f| f.tijd <= t) {
            aantal += 1;
            laatste = Some(laatste.map_or(f.tijd, |v: i64| v.max(f.tijd)));
            sporen.insert(&f.spoor);
            revisies.insert(&f.revisie);
            lijnen[match f.aard {
                FeitAard::Maak => 0,
                FeitAard::Verbind => 2,
                FeitAard::Terugkijk => 3,
                FeitAard::Uitbreng => 5,
            }] = true;
            lijnen[4] |= f.stand == Stand::Gat;
        }
    }
    lijnen[1] = revisies.len() > sporen.len();
    let (nr, naam) = king_wen(lijnen);
    Dagstaat {
        doorslag: format!("{aantal} bewerkingen op {} sporen", sporen.len()),
        verschil: format!("{} verschillende revisies", revisies.len()),
        wanneer: laatste
            .map(|tijd| {
                naar_amsterdam_lokaal(tijd)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            })
            .unwrap_or_else(|| week.sleutel()),
        hexagram_lijnen: lijnen,
        king_wen_nr: nr,
        king_wen_naam: naam.into(),
    }
}
fn groep(naam: &str, klasse: KlasseNaam, leden: &[(&PartitieId, &Revisie)], sa: f64) -> Beeld {
    let mut kinderen = Vec::with_capacity(leden.len());
    let mut gaten = Vec::new();
    let mut kleur = None;
    for (p, r) in leden {
        let hash = r.hash();
        kinderen.push(hash);
        if r.envelop.stand == Stand::Gat {
            let sp = bereken_spanning(&hash, Stand::Gat, p.klasse(), r.inhoud.gat_ernst);
            if let Some(hoek) = sp.kerf_graden {
                gaten.push((hoek, sp.ernst))
            }
        }
        if kleur.is_none() {
            kleur = r.inhoud.levende_kleur.clone()
        }
    }
    bereken_beeld(&BeeldInvoer {
        inhoud_hash: &Sha256::digest(naam.as_bytes()).into(),
        stand: if leden.is_empty() {
            Stand::Stilte
        } else {
            Stand::Waarde
        },
        klasse,
        levende_kleur: kleur,
        kind_hashes: &kinderen,
        open_gaten: &gaten,
        sa_hz: sa,
    })
}
impl OpenOSOpslag {
    pub fn dagstaat(&self, z: &Zicht, tijd_us: i64) -> Dagstaat {
        vouw(&self.binnen.read(), z, tijd_us)
    }
    pub fn kosmos(&self, z: &Zicht, sa_hz: f64, tijd_us: i64) -> KosmosStand {
        let s = self.binnen.read();
        let mut per_domein = BTreeMap::<&str, Vec<(&PartitieId, &Revisie)>>::new();
        let mut alle = Vec::new();
        let mut links = Vec::new();
        for p in z.partities() {
            if let Some(part) = s.partities.get(p) {
                for spoor in part.sporen.values() {
                    let r = spoor.nu();
                    alle.push((p, r));
                    per_domein
                        .entry(&r.envelop.soort_id)
                        .or_default()
                        .push((p, r));
                    for link in &r.envelop.relaties {
                        links.push(MoireLink {
                            bron_spoor: r.envelop.spoor_id.clone(),
                            doel_spoor: link.doel_spoor.clone(),
                            aard: link.aard.clone(),
                        })
                    }
                }
            }
        }
        let mut domeinen = BTreeMap::new();
        for meta in self.register().alle_meta() {
            if z.partities().iter().any(|p| p.klasse() == meta.klasse) {
                let leden = per_domein
                    .get(meta.id.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                domeinen.insert(meta.id.clone(), groep(&meta.id, meta.klasse, leden, sa_hz));
            } else if meta.klasse == KlasseNaam::Muur {
                domeinen.insert(meta.id, stille_muur_beeld());
            }
        }
        KosmosStand {
            wortel: groep("openos", KlasseNaam::Open, &alle, sa_hz),
            domeinen,
            stille_muur: stille_muur_beeld(),
            herkomstlinks: links,
            dagstaat: vouw(&s, z, tijd_us),
        }
    }
}
