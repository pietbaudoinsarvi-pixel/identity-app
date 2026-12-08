#![forbid(unsafe_code)]
use crate::{
    kosmos::{FeitAard, WeekFeit},
    mandaat::Beleid,
    opslag::Opslag,
    proef::{Revisie, Spoor},
    zoek::Bm25Index,
    *,
};
use openos_kern::{
    AmsterdamWeek, Envelop, Register, Relatie, Werking, amsterdam_iso_week, canonieke_hash,
};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaakVerzoek {
    pub soort_id: String,
    pub partitie: PartitieId,
    pub invoer: Value,
    pub spoor_id: Option<String>,
    pub op_id: Option<String>,
    pub tijd_us: i64,
}

#[derive(Serialize, Deserialize)]
struct Event {
    spoor: String,
    tijd_us: i64,
    op: Option<Operatie>,
    actie: Actie,
}
#[derive(Clone, Serialize, Deserialize)]
struct Operatie {
    id: String,
    invoer_hash: String,
}
#[derive(Serialize, Deserialize)]
enum Actie {
    Maak(Box<Revisie>),
    Verbind(Box<Revisie>),
    Cursor {
        naar: String,
        redo: bool,
    },
    Uitbreng {
        revisie: String,
        gegevens: VrijgaveGegevens,
    },
}
#[derive(Clone)]
enum Antwoord {
    Maak(Box<AtoomWeergave>),
    Detail(Box<AtoomDetail>),
    Uitbreng(Box<UitbrengAntwoord>),
}
#[derive(Default)]
pub(crate) struct Partitie {
    pub sporen: BTreeMap<String, Spoor>,
    index: Bm25Index,
    antwoorden: BTreeMap<String, (String, Antwoord)>,
    pub feiten: BTreeMap<AmsterdamWeek, Vec<WeekFeit>>,
}
impl Partitie {
    fn eerder(&self, op: &Option<Operatie>) -> Resultaat<Option<Antwoord>> {
        let Some(op) = op else { return Ok(None) };
        match self.antwoorden.get(&op.id) {
            Some((hash, a)) if hash == &op.invoer_hash => Ok(Some(a.clone())),
            Some(_) => Err(MembraanFout::Conflict),
            None => Ok(None),
        }
    }
    fn speel(&mut self, p: &PartitieId, e: Event) -> Resultaat<Antwoord> {
        let id = e.spoor;
        let (aard, antwoord) = match e.actie {
            Actie::Maak(r) | Actie::Verbind(r) if r.envelop.spoor_id != id => {
                return Err(MembraanFout::Corrupt("spoor in event wijkt af".into()));
            }
            Actie::Maak(r) => {
                let spoor = self.sporen.entry(id.clone()).or_default();
                spoor.voeg_toe(*r)?;
                (
                    FeitAard::Maak,
                    Antwoord::Maak(Box::new(spoor.nu().weergave(p))),
                )
            }
            Actie::Verbind(r) => {
                let spoor = self.sporen.get_mut(&id).ok_or(MembraanFout::NietGevonden)?;
                spoor.voeg_toe(*r)?;
                (
                    FeitAard::Verbind,
                    Antwoord::Detail(Box::new(spoor.detail(p))),
                )
            }
            Actie::Cursor { naar, redo } => {
                let spoor = self.sporen.get_mut(&id).ok_or(MembraanFout::NietGevonden)?;
                if spoor.stap(redo)? != naar {
                    return Err(MembraanFout::Corrupt("cursor buiten tak".into()));
                }
                spoor
                    .takken
                    .get_mut(&spoor.actief)
                    .expect("actieve tak")
                    .cursor = naar;
                (
                    FeitAard::Terugkijk,
                    Antwoord::Detail(Box::new(spoor.detail(p))),
                )
            }
            Actie::Uitbreng { revisie, gegevens } => {
                let r = self
                    .sporen
                    .get(&id)
                    .and_then(|s| s.revisies.get(&revisie))
                    .ok_or(MembraanFout::NietGevonden)?;
                (
                    FeitAard::Uitbreng,
                    Antwoord::Uitbreng(Box::new(vrijgave::verpak(p, r, gegevens)?)),
                )
            }
        };
        let r = self.sporen[&id].nu();
        if aard != FeitAard::Uitbreng {
            self.index
                .zet(&id, &format!("{} {}", r.envelop.titel, r.inhoud.zoektekst));
        }
        self.feiten
            .entry(amsterdam_iso_week(e.tijd_us))
            .or_default()
            .push(WeekFeit {
                tijd: e.tijd_us,
                aard,
                stand: r.envelop.stand,
                spoor: id,
                revisie: r.envelop.revisie_hash.clone(),
            });
        if let Some(op) = e.op
            && self
                .antwoorden
                .insert(op.id, (op.invoer_hash, antwoord.clone()))
                .is_some()
        {
            return Err(MembraanFout::Corrupt("dubbele operatie".into()));
        }
        Ok(antwoord)
    }
}
pub(crate) struct Binnen {
    pub partities: BTreeMap<PartitieId, Partitie>,
    opslag: Opslag,
    beleid: Beleid,
    vrijgaven: BTreeSet<String>,
}
fn boek_vrijgave(vrijgaven: &mut BTreeSet<String>, p: &PartitieId, a: &Antwoord) {
    if matches!(p, PartitieId::Open | PartitieId::Eigen)
        && let Antwoord::Uitbreng(uit) = a
        && let UitbrengAntwoord::Publiek(v) = uit.as_ref()
    {
        vrijgaven.insert(v.gegevens().referentie.clone());
    }
}
impl Binnen {
    fn eerder(&self, p: &PartitieId, op: &Option<Operatie>) -> Resultaat<Option<Antwoord>> {
        self.partities
            .get(p)
            .map(|part| part.eerder(op))
            .transpose()
            .map(Option::flatten)
    }
    fn vind(&self, z: &Zicht, id: &str) -> Resultaat<(&PartitieId, &Spoor)> {
        z.partities()
            .iter()
            .find_map(|p| {
                let (id_part, part) = self.partities.get_key_value(p)?;
                Some((id_part, part.sporen.get(id)?))
            })
            .ok_or(MembraanFout::NietGevonden)
    }
    fn schrijf(&mut self, p: &PartitieId, event: Event, b: Beleid) -> Resultaat<Antwoord> {
        let tx = event
            .op
            .as_ref()
            .map(|op| hash(&json!([p.map().ok().map(|m| m.to_string_lossy().into_owned()), op.id])))
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        self.opslag
            .commit(tx, &b, Some((p, serde_json::to_value(&event)?)), false)?;
        self.beleid = b;
        let a = self
            .partities
            .entry(p.clone())
            .or_default()
            .speel(p, event)?;
        boek_vrijgave(&mut self.vrijgaven, p, &a);
        Ok(a)
    }
    fn beleid(&mut self, b: Beleid) -> Resultaat<()> {
        self.opslag.commit(
            Uuid::new_v4().to_string(),
            &b,
            None,
            b.stop != self.beleid.stop,
        )?;
        self.beleid = b;
        Ok(())
    }
}
pub struct OpenOSOpslag {
    pub(crate) binnen: RwLock<Binnen>,
    register: Register,
}
fn hash(v: &Value) -> String {
    hex::encode(canonieke_hash(v))
}
fn operatie(id: Option<&str>, invoer: &Value) -> Option<Operatie> {
    id.map(|id| Operatie {
        id: id.into(),
        invoer_hash: hash(invoer),
    })
}
fn revisiehash(r: &mut Revisie, p: &PartitieId) {
    r.envelop.revisie_hash.clear();
    r.envelop.revisie_hash = hash(&json!([p, r]));
}
impl OpenOSOpslag {
    pub fn open(data_dir: &Path, register: Register) -> Resultaat<Self> {
        let mut partities = BTreeMap::<PartitieId, Partitie>::new();
        let mut vrijgaven = BTreeSet::new();
        let (opslag, beleid) = Opslag::open(data_dir, |p, v| {
            let e: Event = serde_json::from_value(v)?;
            let a = partities.entry(p.clone()).or_default().speel(&p, e)?;
            boek_vrijgave(&mut vrijgaven, &p, &a);
            Ok(())
        })?;
        Ok(Self {
            binnen: RwLock::new(Binnen {
                partities,
                opslag,
                beleid,
                vrijgaven,
            }),
            register,
        })
    }
    pub fn register(&self) -> &Register {
        &self.register
    }
    pub fn maken(&self, zicht: &Zicht, mut req: MaakVerzoek) -> Resultaat<AtoomWeergave> {
        req.partitie = req.partitie.normaal()?;
        let p = &req.partitie;
        if !zicht.mag_schrijven(p) {
            return Err(MembraanFout::GeenMandaat);
        }
        let soort = self.register.vind(&req.soort_id)?;
        let meta = soort.meta();
        if meta.klasse != p.klasse() {
            return Err(MembraanFout::GeenMandaat);
        }
        let mut s = self.binnen.write();
        let part = s.partities.get(p);
        // P2: Hash uitsluitend de stabiele semantische invoer zonder de kloktijd `tijd_us`.
        let op = operatie(
            req.op_id.as_deref(),
            &json!(["maken", req.soort_id, req.partitie, req.invoer, req.spoor_id]),
        );
        if let Some(Antwoord::Maak(a)) = s.eerder(p, &op)? {
            return Ok(*a);
        }
        s.beleid.vrij()?;
        let inhoud = soort.normaliseer(&req.invoer, req.tijd_us)?;
        if !inhoud.gat_ernst.is_finite() {
            return Err(MembraanFout::Corrupt(
                "ongeldige ernst uit normalisatie".into(),
            ));
        }
        let (id, vorige, relaties) = if let Some(id) = &req.spoor_id {
            let spoor = part
                .and_then(|part| part.sporen.get(id))
                .ok_or(MembraanFout::NietGevonden)?;
            let e = &spoor.nu().envelop;
            if e.soort_id != req.soort_id {
                return Err(MembraanFout::GeenMandaat);
            }
            (id.clone(), Some(e.revisie_hash.clone()), e.relaties.clone())
        } else {
            // Alleen de eigen partitieteller draagt bij aan de identiteit.
            let nummer = part.map_or(0, |part| part.sporen.len());
            (hash(&json!(["spoor", req, nummer])), None, Vec::new())
        };
        let envelop = Envelop {
            spoor_id: id.clone(),
            revisie_hash: String::new(),
            vorige,
            soort_id: req.soort_id,
            schema_versie: meta.schema_versie,
            bron_hash: hash(&req.invoer),
            tijd_us: req.tijd_us,
            stand: inhoud.stand,
            titel: inhoud.titel.clone(),
            werking: Werking::Omkeerbaar,
            relaties,
        };
        let mut r = Revisie { envelop, inhoud };
        revisiehash(&mut r, p);
        let b = s.beleid.gezien(req.tijd_us);
        match s.schrijf(
            p,
            Event {
                spoor: id,
                tijd_us: req.tijd_us,
                op,
                actie: Actie::Maak(Box::new(r)),
            },
            b,
        )? {
            Antwoord::Maak(a) => Ok(*a),
            _ => unreachable!(),
        }
    }
    pub fn snede(
        &self,
        z: &Zicht,
        tekst: &str,
        soort_id: Option<&str>,
        op_id: Option<&str>,
        tijd_us: i64,
    ) -> Resultaat<AtoomWeergave> {
        let id = soort_id.unwrap_or("substrate");
        let klasse = self.register.vind(id)?.meta().klasse;
        let p = z
            .partities()
            .iter()
            .find(|p| p.klasse() == klasse && z.mag_schrijven(p))
            .ok_or(MembraanFout::GeenMandaat)?;
        self.maken(
            z,
            MaakVerzoek {
                soort_id: id.into(),
                partitie: p.clone(),
                invoer: json!({"tekst":tekst}),
                spoor_id: None,
                op_id: op_id.map(str::to_owned),
                tijd_us,
            },
        )
    }
    pub fn openen(&self, z: &Zicht, id: &str) -> Resultaat<AtoomDetail> {
        let s = self.binnen.read();
        let (p, spoor) = s.vind(z, id)?;
        Ok(spoor.detail(p))
    }
    pub fn open_atoom<K: Klasse>(&self, z: &Zicht, id: &str) -> Resultaat<Atoom<K>> {
        let s = self.binnen.read();
        let (p, spoor) = s.vind(z, id)?;
        let r = spoor.nu();
        Atoom::lees(p, &r.envelop, &r.inhoud)
    }
    pub fn lijst(&self, z: &Zicht, soort_filter: Option<&str>) -> Vec<AtoomWeergave> {
        let s = self.binnen.read();
        let mut uit = Vec::new();
        for p in z.partities() {
            if let Some(part) = s.partities.get(p) {
                for spoor in part.sporen.values() {
                    let r = spoor.nu();
                    if soort_filter.is_none_or(|id| id == r.envelop.soort_id) {
                        uit.push(r.weergave(p))
                    }
                }
            }
        }
        uit.sort_by(|a, b| {
            b.envelop
                .tijd_us
                .cmp(&a.envelop.tijd_us)
                .then_with(|| a.envelop.spoor_id.cmp(&b.envelop.spoor_id))
        });
        uit
    }
    pub fn zoeken(&self, z: &Zicht, query: &str, limiet: usize) -> Vec<ZoekTreffer> {
        let s = self.binnen.read();
        let mut hits = Vec::new();
        for p in z.partities() {
            if let Some(part) = s.partities.get(p) {
                for (id, score) in part.index.zoek(z, p, query) {
                    hits.push((score, id, p, part))
                }
            }
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        hits.into_iter()
            .take(limiet)
            .map(|(score, id, p, part)| ZoekTreffer {
                score,
                atoom: part.sporen[&id].nu().weergave(p),
            })
            .collect()
    }
    pub fn verbinden(
        &self,
        z: &Zicht,
        bron_spoor: &str,
        doel_spoor: &str,
        aard: &str,
        op_id: Option<&str>,
        tijd_us: i64,
    ) -> Resultaat<AtoomDetail> {
        let mut s = self.binnen.write();
        let (p, _) = s.vind(z, bron_spoor)?;
        if matches!(p, PartitieId::Muur(_)) && s.vrijgaven.contains(doel_spoor) {
            let p = p.clone();
            return Self::link(
                &mut s,
                &p,
                bron_spoor,
                Relatie {
                    doel_spoor: doel_spoor.into(),
                    aard: aard.into(),
                },
                op_id,
                tijd_us,
            );
        }
        let (doel, _) = s.vind(z, doel_spoor)?;
        // Alleen relaties naar hetzelfde of een ruimer leesbare partitie.
        if !z.mag_schrijven(p)
            || !(p == doel
                || matches!(
                    (p, doel),
                    (PartitieId::Eigen, PartitieId::Open)
                        | (PartitieId::Kluis, PartitieId::Eigen | PartitieId::Open)
                ))
        {
            return Err(MembraanFout::GeenMandaat);
        }
        let p = p.clone();
        Self::link(
            &mut s,
            &p,
            bron_spoor,
            Relatie {
                doel_spoor: doel_spoor.into(),
                aard: aard.into(),
            },
            op_id,
            tijd_us,
        )
    }
    /// Een klantspoor kan verwijzen naar de vrijgave van een specifieke bronrevisie.
    pub fn verbinden_vrijgave(
        &self,
        z: &Zicht,
        bron_spoor: &str,
        doel: &PubliekZicht<VrijgaveGegevens>,
        aard: &str,
        op_id: Option<&str>,
        tijd_us: i64,
    ) -> Resultaat<AtoomDetail> {
        let mut s = self.binnen.write();
        let (p, _) = s.vind(z, bron_spoor)?;
        if !matches!(p, PartitieId::Muur(_)) || !s.vrijgaven.contains(&doel.gegevens().referentie) {
            return Err(MembraanFout::GeenMandaat);
        }
        let p = p.clone();
        Self::link(
            &mut s,
            &p,
            bron_spoor,
            Relatie {
                doel_spoor: doel.gegevens().referentie.clone(),
                aard: aard.into(),
            },
            op_id,
            tijd_us,
        )
    }
    fn link(
        s: &mut Binnen,
        p: &PartitieId,
        id: &str,
        relatie: Relatie,
        op_id: Option<&str>,
        tijd_us: i64,
    ) -> Resultaat<AtoomDetail> {
        let op = operatie(op_id, &json!(["verbind", id, relatie]));
        if let Some(Antwoord::Detail(a)) = s.eerder(p, &op)? {
            return Ok(*a);
        }
        s.beleid.vrij()?;
        let mut r = s.partities[p].sporen[id].nu().clone();
        r.envelop.vorige = Some(r.envelop.revisie_hash.clone());
        r.envelop.tijd_us = tijd_us;
        if !r.envelop.relaties.contains(&relatie) {
            r.envelop.relaties.push(relatie)
        }
        revisiehash(&mut r, p);
        let b = s.beleid.gezien(tijd_us);
        match s.schrijf(
            p,
            Event {
                spoor: id.into(),
                tijd_us,
                op,
                actie: Actie::Verbind(Box::new(r)),
            },
            b,
        )? {
            Antwoord::Detail(a) => Ok(*a),
            _ => unreachable!(),
        }
    }
    fn stap(&self, z: &Zicht, id: &str, tijd_us: i64, redo: bool) -> Resultaat<AtoomDetail> {
        let mut s = self.binnen.write();
        let (p, spoor) = s.vind(z, id)?;
        if !z.mag_schrijven(p) {
            return Err(MembraanFout::GeenMandaat);
        }
        s.beleid.vrij()?;
        let naar = spoor.stap(redo)?;
        let p = p.clone();
        let b = s.beleid.gezien(tijd_us);
        match s.schrijf(
            &p,
            Event {
                spoor: id.into(),
                tijd_us,
                op: None,
                actie: Actie::Cursor { naar, redo },
            },
            b,
        )? {
            Antwoord::Detail(a) => Ok(*a),
            _ => unreachable!(),
        }
    }
    pub fn terugkijken_undo(&self, z: &Zicht, id: &str, tijd_us: i64) -> Resultaat<AtoomDetail> {
        self.stap(z, id, tijd_us, false)
    }
    pub fn terugkijken_redo(&self, z: &Zicht, id: &str, tijd_us: i64) -> Resultaat<AtoomDetail> {
        self.stap(z, id, tijd_us, true)
    }
    pub fn vergelijk_ab(&self, z: &Zicht, id: &str) -> Resultaat<AbVergelijk> {
        let s = self.binnen.read();
        let (p, spoor) = s.vind(z, id)?;
        spoor.vergelijk(p)
    }
    pub fn uitbrengen(
        &self,
        z: &Zicht,
        id: &str,
        op_id: Option<&str>,
        tijd_us: i64,
    ) -> Resultaat<UitbrengAntwoord> {
        let mut s = self.binnen.write();
        let (p, spoor) = s.vind(z, id)?;
        if !z.mag_schrijven(p) {
            return Err(MembraanFout::GeenMandaat);
        }
        s.beleid.vrij()?;
        let op = operatie(op_id, &json!(["uitbreng", id]));
        if let Some(Antwoord::Uitbreng(a)) = s.eerder(p, &op)? {
            return Ok(*a);
        }
        let r = spoor.nu();
        let soort = self.register.vind(&r.envelop.soort_id)?;
        let gegevens = vrijgave::bereid(p, r, soort.as_ref(), tijd_us)?;
        let mut b = s.beleid.gezien(tijd_us);
        if gegevens.artefact.telt_voor_weekbudget {
            b.verbruik(tijd_us)?
        }
        let actie = Actie::Uitbreng {
            revisie: r.envelop.revisie_hash.clone(),
            gegevens,
        };
        let p = p.clone();
        match s.schrijf(
            &p,
            Event {
                spoor: id.into(),
                tijd_us,
                op,
                actie,
            },
            b,
        )? {
            Antwoord::Uitbreng(a) => Ok(*a),
            _ => unreachable!(),
        }
    }
    pub fn zet_stop(&self, actief: bool, reden: &str, tijd_us: i64) -> Resultaat<BeleidStand> {
        let mut s = self.binnen.write();
        let mut b = s.beleid.gezien(tijd_us);
        b.stop = actief;
        b.reden = reden.into();
        s.beleid(b)?;
        Ok(s.beleid.stand(tijd_us))
    }
    pub fn hef_stop_op(&self) -> Resultaat<BeleidStand> {
        self.zet_stop(false, "", chrono::Utc::now().timestamp_micros())
    }
    pub fn zet_beschermde_week(&self, actief: bool, tijd_us: i64) -> Resultaat<BeleidStand> {
        let mut s = self.binnen.write();
        let mut b = s.beleid.gezien(tijd_us);
        b.beschermde_week = if actief { b.laatste_week } else { None };
        s.beleid(b)?;
        Ok(s.beleid.stand(tijd_us))
    }
    /// Het waarnemen van een latere beleidsweek maakt ook een klokterugloop na herstart veilig.
    pub fn probeer_beleid_stand(&self, tijd_us: i64) -> Resultaat<BeleidStand> {
        let s = self.binnen.read();
        let nieuw = s.beleid.gezien(tijd_us);
        if nieuw == s.beleid {
            return Ok(nieuw.stand(tijd_us));
        }
        drop(s);
        let mut s = self.binnen.write();
        let nieuw = s.beleid.gezien(tijd_us);
        if nieuw != s.beleid {
            s.beleid(nieuw)?
        }
        Ok(s.beleid.stand(tijd_us))
    }
    pub fn beleid_stand(&self, tijd_us: i64) -> BeleidStand {
        self.probeer_beleid_stand(tijd_us).unwrap_or_else(|fout| {
            let mut stand = self.binnen.read().beleid.stand(tijd_us);
            stand.stop = true;
            stand.resterend = 0;
            stand.reden = format!("Beleidsweek kon niet worden vastgelegd: {fout}");
            stand
        })
    }
}
