#![forbid(unsafe_code)]
//! Fightloop: lokaal trainingslogboek, trainingsbelasting en offline rondekaarten.

use chrono::{Datelike, NaiveDate, TimeDelta};
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij, naar_amsterdam_lokaal,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::LazyLock;

const SOORT_ID: &str = "fightloop";
const RAMP_VENSTER: i64 = 56;
const RAMP_STAP: u32 = 8;
const RAMP_MAX: u32 = 6;
const PIEK_DREMPEL: f64 = 1.5;
const MONOTONIE_DREMPEL: f64 = 2.0;
// Vangt afrondingsruis op bij procenten berekend uit decimale gewichten.
const GEWICHT_MARGE: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Discipline {
    Striking,
    Grappling,
    Wrestling,
    Sparring,
    Strength,
    Conditioning,
    Mobility,
}

impl Discipline {
    fn id(self) -> &'static str {
        match self {
            Self::Striking => "striking",
            Self::Grappling => "grappling",
            Self::Wrestling => "wrestling",
            Self::Sparring => "sparring",
            Self::Strength => "strength",
            Self::Conditioning => "conditioning",
            Self::Mobility => "mobility",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sessie {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(alias = "date")]
    pub datum: NaiveDate,
    pub discipline: Discipline,
    #[serde(alias = "minutes")]
    pub minuten: u32,
    pub rpe: u32,
    #[serde(alias = "rounds", skip_serializing_if = "Option::is_none")]
    pub rondes: Option<u32>,
    #[serde(alias = "protocolId", skip_serializing_if = "Option::is_none")]
    pub protocol_id: Option<String>,
    #[serde(default, alias = "techniqueIds", skip_serializing_if = "Vec::is_empty")]
    pub techniek_ids: Vec<String>,
    #[serde(alias = "notes", skip_serializing_if = "Option::is_none")]
    pub notitie: Option<String>,
}

/// Foster sRPE in belastingseenheden (AU).
pub fn sessie_belasting(rpe: u32, minuten: u32) -> u32 {
    rpe.saturating_mul(minuten)
}

impl Sessie {
    fn belasting(&self) -> u64 {
        u64::from(sessie_belasting(self.rpe, self.minuten))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AcwrUitkomst {
    pub acuut: u64,
    pub chronisch: f64,
    pub verhouding: Option<f64>,
    pub piek_waarschuwing: bool,
}

/// Beschrijft een belastingspiek. De verhouding voorspelt geen blessures.
/// Acuut is de som van 7 dagen, chronisch de som van 28 dagen gedeeld door 4.
pub fn acwr(sessies: &[Sessie], vandaag: NaiveDate) -> AcwrUitkomst {
    let mut acuut = 0;
    let mut chronisch_totaal = 0;
    let mut genoeg_historie = false;
    for sessie in sessies {
        let dagen = (vandaag - sessie.datum).num_days();
        genoeg_historie |= dagen >= 14;
        if (0..7).contains(&dagen) {
            acuut += sessie.belasting();
        }
        if (0..28).contains(&dagen) {
            chronisch_totaal += sessie.belasting();
        }
    }
    let chronisch = chronisch_totaal as f64 / 4.0;
    let verhouding = (genoeg_historie && chronisch > 0.0).then(|| acuut as f64 / chronisch);
    AcwrUitkomst {
        acuut,
        chronisch,
        verhouding,
        piek_waarschuwing: verhouding.is_some_and(|ratio| ratio > PIEK_DREMPEL),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampUitkomst {
    pub dagen: u32,
    pub niveau: u32,
    pub schaal: f64,
    pub naar_volgende: Option<u32>,
}

pub fn opbouw_ramp(sessies: &[Sessie], vandaag: NaiveDate) -> RampUitkomst {
    let dagen = sessies
        .iter()
        .filter(|s| s.minuten > 0 && (0..RAMP_VENSTER).contains(&(vandaag - s.datum).num_days()))
        .map(|s| s.datum)
        .collect::<BTreeSet<_>>()
        .len() as u32;
    let niveau = (dagen / RAMP_STAP).min(RAMP_MAX);
    RampUitkomst {
        dagen,
        niveau,
        schaal: f64::from(100 + 6 * niveau) / 100.0,
        naar_volgende: (niveau < RAMP_MAX).then(|| (niveau + 1) * RAMP_STAP - dagen),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeekSamenvatting {
    pub start: NaiveDate,
    pub belasting: u64,
    pub minuten: u64,
    pub aantal: usize,
    pub per_discipline: BTreeMap<Discipline, u64>,
}

pub fn weekoverzicht(sessies: &[Sessie], vandaag: NaiveDate, weken: u32) -> Vec<WeekSamenvatting> {
    let weekdag = i64::from(vandaag.weekday().num_days_from_monday());
    let mut overzicht: Vec<_> = (0..weken)
        .map_while(|week| {
            vandaag.checked_sub_signed(TimeDelta::days(weekdag + 7 * i64::from(week)))
        })
        .map(|start| WeekSamenvatting {
            start,
            belasting: 0,
            minuten: 0,
            aantal: 0,
            per_discipline: BTreeMap::new(),
        })
        .collect();
    for s in sessies.iter().filter(|s| s.datum <= vandaag) {
        let terug = (vandaag - s.datum).num_days() + 6 - weekdag;
        if let Some(week) = overzicht.get_mut((terug / 7) as usize) {
            let minuten = u64::from(s.minuten);
            week.belasting += s.belasting();
            week.minuten += minuten;
            week.aantal += 1;
            *week.per_discipline.entry(s.discipline).or_default() += minuten;
        }
    }
    overzicht.reverse();
    overzicht
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonotonieUitkomst {
    pub monotonie: Option<f64>,
    pub strain: Option<f64>,
    pub waarschuwing: bool,
}

pub fn monotonie(sessies: &[Sessie], vandaag: NaiveDate) -> MonotonieUitkomst {
    let mut per_dag = [0; 7];
    for sessie in sessies {
        let dagen = (vandaag - sessie.datum).num_days();
        if (0..7).contains(&dagen) {
            per_dag[dagen as usize] += sessie.belasting();
        }
    }
    let totaal = per_dag.iter().sum::<u64>() as f64;
    let gemiddelde = totaal / 7.0;
    let spreiding = (per_dag
        .iter()
        .map(|belasting| (*belasting as f64 - gemiddelde).powi(2))
        .sum::<f64>()
        / 7.0)
        .sqrt();
    let monotonie = (spreiding > 0.0).then(|| gemiddelde / spreiding);
    MonotonieUitkomst {
        monotonie,
        strain: monotonie.map(|m| m * totaal),
        waarschuwing: monotonie.map_or(totaal > 0.0, |m| m > MONOTONIE_DREMPEL),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Materiaal {
    None,
    Minimal,
    Gym,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerPreset {
    pub work_sec: u32,
    pub rest_sec: u32,
    pub rounds: u32,
    pub prep_sec: u32,
}

impl TimerPreset {
    const fn new(work_sec: u32, rest_sec: u32, rounds: u32, prep_sec: u32) -> Self {
        Self {
            work_sec,
            rest_sec,
            rounds,
            prep_sec,
        }
    }

    fn geldig(self) -> bool {
        (1..=7200).contains(&self.work_sec)
            && self.rest_sec <= 3600
            && (1..=100).contains(&self.rounds)
            && self.prep_sec <= 600
    }

    fn omschrijving(self) -> String {
        format!(
            "{} × {} s werk, {} s rust, {} s voorbereiding",
            self.rounds, self.work_sec, self.rest_sec, self.prep_sec
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Protocol {
    pub id: &'static str,
    pub name: &'static str,
    pub system: &'static str,
    pub goal: &'static str,
    pub prescription: &'static str,
    pub intensity: &'static str,
    pub frequency: &'static str,
    pub equipment: Materiaal,
    pub science: &'static str,
    pub timer: Option<TimerPreset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VechterMethode {
    pub title: &'static str,
    pub detail: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VechterDag {
    pub day: &'static str,
    pub am: &'static str,
    pub pm: Option<&'static str>,
    pub intensity: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VechterStijl {
    pub id: &'static str,
    pub name: &'static str,
    pub nickname: &'static str,
    pub tagline: &'static str,
    pub philosophy: &'static str,
    pub methods: &'static [VechterMethode],
    pub week: &'static [VechterDag],
    pub warning: Option<&'static str>,
    pub sources_note: &'static str,
}

pub fn alle_protocollen() -> Vec<Protocol> {
    PROTOCOLLEN.to_vec()
}

pub fn alle_vechters() -> Vec<VechterStijl> {
    VECHTERS.to_vec()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KampFase {
    #[serde(alias = "offcamp")]
    BaseBuild,
    #[serde(alias = "camp-early")]
    Intensification,
    #[serde(alias = "camp-late")]
    FightSpecific,
    #[serde(alias = "fight-week")]
    Taper,
}

impl KampFase {
    fn label(self) -> &'static str {
        match self {
            Self::BaseBuild => "Basisopbouw",
            Self::Intensification => "Intensivering",
            Self::FightSpecific => "Wedstrijdspecifiek",
            Self::Taper => "Afbouw",
        }
    }
}

pub fn kamp_fase(dagen_tot_gevecht: Option<i64>) -> KampFase {
    match dagen_tot_gevecht {
        Some(-1..=7) => KampFase::Taper,
        Some(8..=28) => KampFase::FightSpecific,
        Some(29..=56) => KampFase::Intensification,
        _ => KampFase::BaseBuild,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TechniekStatus {
    #[default]
    Learning,
    Drilling,
    #[serde(alias = "ready")]
    FightReady,
}

impl TechniekStatus {
    pub fn volgende(self) -> Self {
        match self {
            Self::Learning => Self::Drilling,
            Self::Drilling | Self::FightReady => Self::FightReady,
        }
    }

    fn interval(self) -> i64 {
        match self {
            Self::Learning => 2,
            Self::Drilling => 5,
            Self::FightReady => 12,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Learning => "Aanleren",
            Self::Drilling => "Herhalen",
            Self::FightReady => "Wedstrijdklaar",
        }
    }
}

pub fn volgende_drill(laatste: NaiveDate, status: TechniekStatus) -> Option<NaiveDate> {
    laatste.checked_add_signed(TimeDelta::days(status.interval()))
}

const GEWICHT_BRON: &str = "ISSN position stand (2025), doi:10.1080/15502783.2025.2467909";
const GEWICHT_ADVIES: &str = "Plan geleidelijk gewichtsverlies met voldoende voeding voor herstel en training. Laat een sportdiëtist of arts het tempo, de gewichtsklasse en de tijd tussen weging en wedstrijd beoordelen. Vermijd uitdroging.";

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

fn schone_tekst(tekst: &str) -> String {
    tekst.trim().replace('\u{2014}', "-")
}

fn lees<T: serde::de::DeserializeOwned>(waarde: Value, veld: &str) -> Result<T, KernFout> {
    serde_json::from_value(waarde).map_err(|_| fout(format!("Ongeldige waarde voor {veld}.")))
}

struct Invoer {
    velden: Map<String, Value>,
    tekst: String,
}

impl Invoer {
    fn nieuw(invoer: &Value) -> Result<Self, KernFout> {
        let velden = match invoer {
            Value::Object(obj) => obj.clone(),
            Value::String(tekst) => Map::from_iter([("tekst".into(), json!(tekst))]),
            _ => return Err(fout("Geef een JSON-object of een tekstregel op.")),
        };
        let mut invoer = Self {
            velden,
            tekst: String::new(),
        };
        // Accepteer ook de veldnamen uit bestaande Fightloop-records.
        for (sleutel, bron) in [
            ("datum", "date"),
            ("minuten", "minutes"),
            ("rondes", "rounds"),
            ("protocol_id", "protocolId"),
            ("techniek_ids", "techniqueIds"),
            ("notitie", "notes"),
            ("vechtdatum", "fightDate"),
            ("vechtdatum", "fight_date"),
            ("doel_kg", "targetWeightKg"),
            ("huidig_kg", "currentWeightKg"),
            ("naam", "name"),
            ("aangemaakt", "createdAt"),
            ("laatst_gedrild", "lastDrilled"),
            ("aantal_drills", "drillCount"),
            ("slaap", "sleep"),
            ("frisheid", "soreness"),
            ("energie", "energy"),
            ("stemming", "mood"),
        ] {
            if let Some(waarde) = invoer.veld(bron).cloned() {
                invoer.vul_aan(sleutel, waarde);
            }
        }
        invoer.tekst = invoer.tekstveld("tekst")?.unwrap_or_default();
        invoer.verrijk_uit_tekst()?;
        Ok(invoer)
    }

    fn veld(&self, sleutel: &str) -> Option<&Value> {
        self.velden.get(sleutel).filter(|v| !v.is_null())
    }

    fn lees<T: serde::de::DeserializeOwned>(&self, sleutel: &str) -> Result<Option<T>, KernFout> {
        self.veld(sleutel)
            .map(|v| lees(v.clone(), sleutel))
            .transpose()
    }

    fn tekstveld(&self, sleutel: &str) -> Result<Option<String>, KernFout> {
        Ok(self
            .lees::<String>(sleutel)?
            .map(|s| schone_tekst(&s))
            .filter(|s| !s.is_empty()))
    }

    fn getal(&self, sleutel: &str, min: u32, max: u32) -> Result<Option<u32>, KernFout> {
        self.veld(sleutel)
            .map(|waarde| {
                waarde
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .or_else(|| waarde.as_str().and_then(|s| s.trim().parse::<u32>().ok()))
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| {
                        fout(format!(
                            "{sleutel} moet een geheel getal van {min} tot {max} zijn."
                        ))
                    })
            })
            .transpose()
    }

    fn vereist_getal(&self, sleutel: &str, min: u32, max: u32) -> Result<u32, KernFout> {
        self.getal(sleutel, min, max)?
            .ok_or_else(|| fout(format!("Geef {sleutel} op.")))
    }

    fn decimaal(&self, sleutel: &str, min: f64, max: f64) -> Result<Option<f64>, KernFout> {
        self.veld(sleutel)
            .map(|v| {
                v.as_f64()
                    .or_else(|| {
                        v.as_str()
                            .and_then(|s| s.trim().replace(',', ".").parse().ok())
                    })
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| fout(format!("{sleutel} moet tussen {min} en {max} liggen.")))
            })
            .transpose()
    }

    fn sessies(&self, vandaag: NaiveDate) -> Result<Vec<Sessie>, KernFout> {
        let mut sessies = self.lees::<Vec<Sessie>>("sessies")?.unwrap_or_default();
        for s in &mut sessies {
            valideer_sessie(s, vandaag)?;
            s.notitie = s.notitie.as_deref().map(schone_tekst);
        }
        Ok(sessies)
    }

    fn actie(&self) -> Result<String, KernFout> {
        Ok(self
            .tekstveld("actie")?
            .unwrap_or_else(|| "sessie".into())
            .to_lowercase())
    }

    fn vul_aan(&mut self, veld: &str, waarde: Value) {
        if self.veld(veld).is_none() {
            self.velden.insert(veld.into(), waarde);
        }
    }

    fn verrijk_uit_tekst(&mut self) -> Result<(), KernFout> {
        let tekst = self.tekst.to_lowercase();
        let (commando, _) = tekst
            .split_once(char::is_whitespace)
            .unwrap_or((&tekst, ""));
        let actie = match commando {
            "check-in" | "checkin" => "check_in",
            "protocollen" | "vechters" | "programma" | "techniek" | "kamp" | "check_in"
            | "mobiliteit" | "timer" => commando,
            _ => "sessie",
        };
        self.vul_aan("actie", json!(actie));
        let rest = if commando == actie || matches!(commando, "check-in" | "checkin") {
            tekst[commando.len()..].trim()
        } else {
            &tekst
        };
        match self.actie()?.as_str() {
            "sessie" => {
                if let Some(d) = DISCIPLINE_RE.find(rest) {
                    self.vul_aan(
                        "discipline",
                        json!(match d.as_str() {
                            "boksen" => "striking",
                            "bjj" => "grappling",
                            "worstelen" => "wrestling",
                            "kracht" => "strength",
                            "cardio" | "conditie" => "conditioning",
                            "mobiliteit" => "mobility",
                            discipline => discipline,
                        }),
                    );
                }
                self.onderschep(rest, SESSIE_VELDEN.as_slice());
            }
            "check_in" => self.onderschep(rest, CHECK_IN_VELDEN.as_slice()),
            "programma" | "kamp" => {
                self.onderschep(rest, PROGRAMMA_VELDEN.as_slice());
                if let Some(materiaal) = rest
                    .split_whitespace()
                    .find(|m| matches!(*m, "none" | "minimal" | "gym"))
                {
                    self.vul_aan("materiaal", json!(materiaal));
                }
                if let Some(fase) = rest.split_whitespace().find(|m| {
                    matches!(
                        *m,
                        "base_build" | "intensification" | "fight_specific" | "taper"
                    )
                }) {
                    self.vul_aan("kamp_fase", json!(fase));
                }
            }
            "techniek" if !rest.is_empty() => {
                let naam = if commando == "techniek" {
                    self.tekst["techniek".len()..].trim()
                } else {
                    &self.tekst
                };
                self.vul_aan("naam", json!(naam));
            }
            "protocollen" | "vechters" | "timer" if !rest.is_empty() => {
                let sleutel = match self.actie()?.as_str() {
                    "protocollen" => "protocol_id",
                    "vechters" => "vechter_id",
                    _ => "preset",
                };
                let waarde = match rest {
                    "mma 3" => "mma3",
                    "mma 5" => "mma5",
                    _ => rest,
                };
                self.vul_aan(sleutel, json!(waarde));
            }
            _ => {}
        }
        Ok(())
    }

    fn onderschep(&mut self, tekst: &str, velden: &[(&str, Regex)]) {
        for (sleutel, patroon) in velden {
            if let Some(m) = patroon.captures(tekst).and_then(|c| c.get(1)) {
                self.vul_aan(sleutel, json!(m.as_str()));
            }
        }
    }
}

static DISCIPLINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    patroon(
        r"\b(striking|grappling|wrestling|sparring|strength|conditioning|mobility|boksen|bjj|worstelen|kracht|cardio|conditie|mobiliteit)\b",
    )
});

fn patroon(bron: &str) -> Regex {
    Regex::new(bron).expect("Fightloop-regex is geldig")
}

static SESSIE_VELDEN: LazyLock<[(&str, Regex); 4]> = LazyLock::new(|| {
    [
        (
            "minuten",
            patroon(r"(?:^|\s)([0-9]+)\s*(?:minuten|min|m)\b"),
        ),
        (
            "rpe",
            patroon(r"\brpe\s*[:=]?\s*([0-9]+)(?:$|\s|[,;](?:$|\s))"),
        ),
        (
            "rondes",
            patroon(r"(?:^|\s)([0-9]+)\s*(?:rondes?|rounds?)\b"),
        ),
        ("datum", patroon(r"\b([0-9]{4}-[0-9]{2}-[0-9]{2})\b")),
    ]
});

static CHECK_IN_VELDEN: LazyLock<[(&str, Regex); 4]> = LazyLock::new(|| {
    ["slaap", "frisheid", "energie", "stemming"].map(|veld| {
        (
            veld,
            patroon(&format!(
                r"\b{veld}\s*[:=]?\s*([0-9]+)(?:$|\s|[,;](?:$|\s))"
            )),
        )
    })
});

static PROGRAMMA_VELDEN: LazyLock<[(&str, Regex); 2]> = LazyLock::new(|| {
    [
        ("dagen_per_week", patroon(r"(?:^|\s)([0-9]+)\s*dagen?\b")),
        ("vechtdatum", patroon(r"\b([0-9]{4}-[0-9]{2}-[0-9]{2})\b")),
    ]
});

fn valideer_sessie(sessie: &Sessie, vandaag: NaiveDate) -> Result<(), KernFout> {
    if !(1..=10).contains(&sessie.rpe) || !(1..=1440).contains(&sessie.minuten) {
        return Err(fout(
            "Een sessie heeft 1 tot 1440 minuten en een RPE van 1 tot 10.",
        ));
    }
    if sessie.datum > vandaag {
        return Err(fout("Een gelogde sessie kan niet in de toekomst liggen."));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct PlanBlok {
    titel: &'static str,
    minuten: u32,
    detail: &'static str,
    protocol_id: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Plandag {
    datum: NaiveDate,
    fase: KampFase,
    intensiteit: &'static str,
    blokken: Vec<PlanBlok>,
}

fn protocol(id: &str) -> Option<Protocol> {
    PROTOCOLLEN.iter().copied().find(|p| p.id == id)
}

fn dagen_tot(datum: Option<NaiveDate>, vandaag: NaiveDate) -> Option<i64> {
    datum.map(|d| (d - vandaag).num_days())
}

fn planblok(
    titel: &'static str,
    minuten: u32,
    detail: &'static str,
    protocol_id: Option<&'static str>,
) -> PlanBlok {
    PlanBlok {
        titel,
        minuten,
        detail,
        protocol_id,
    }
}

fn tapersessie(dagen: Option<i64>) -> (&'static str, PlanBlok) {
    match dagen {
        Some(0) => (
            "wedstrijd",
            planblok(
                "Wedstrijddag",
                40,
                "Reserveer voldoende tijd voor je gebruikelijke warming-up.",
                None,
            ),
        ),
        Some(1) => (
            "licht",
            planblok(
                "Los bewegen",
                15,
                "Korte, lichte beweging en een paar ontspannen techniekherhalingen.",
                None,
            ),
        ),
        Some(2) => (
            "herstel",
            planblok("Rustig bewegen", 15, "Wandel en adem rustig.", None),
        ),
        Some(..=-1) => (
            "herstel",
            planblok(
                "Herstel na de wedstrijd",
                20,
                "Rustig wandelen als dat goed voelt.",
                None,
            ),
        ),
        _ => (
            "licht",
            planblok(
                "Lichte techniek",
                20,
                "Korte technische herhalingen met ruime rust.",
                None,
            ),
        ),
    }
}

fn trainingsdag(dag: usize, fase: KampFase, materiaal: Materiaal) -> (&'static str, PlanBlok) {
    let kracht = match materiaal {
        Materiaal::Gym if fase == KampFase::FightSpecific => planblok(
            "Explosieve kracht",
            35,
            "Korte sets met ruime rust.",
            Some("contrast"),
        ),
        Materiaal::Gym => planblok(
            "Kracht, hele lichaam",
            45,
            "Houd elke herhaling beheerst en stop ruim voor falen.",
            Some("strength-a"),
        ),
        Materiaal::Minimal => planblok(
            "Kracht met eigen gewicht en band",
            35,
            "Split squats, push-ups en rows met band of handdoek.",
            Some("home-strength"),
        ),
        Materiaal::None => planblok(
            "Kracht met eigen gewicht",
            35,
            "Split squats, push-ups, heupscharnieren en zijplank.",
            Some("home-strength"),
        ),
    };
    match dag {
        0 => (
            "matig",
            planblok(
                "Techniek",
                45,
                "Herhaal de technieken uit je logboek op een beheerst tempo.",
                None,
            ),
        ),
        1 => ("matig", kracht),
        2 => (
            "licht",
            planblok(
                "Tempo",
                25,
                "Ontspannen bewegen met korte technische intervallen.",
                Some("tempo"),
            ),
        ),
        3 | 5 => match (dag, fase, materiaal) {
            (5, KampFase::BaseBuild, _) => (
                "licht",
                planblok(
                    "Aerobe basis",
                    45,
                    "Loop, fiets of beweeg op praattempo.",
                    Some("zone2"),
                ),
            ),
            (_, KampFase::BaseBuild, _) => (
                "licht",
                planblok(
                    "Aerobe basis",
                    35,
                    "Loop, fiets of beweeg op praattempo.",
                    Some("zone2"),
                ),
            ),
            (3, KampFase::Intensification, _) => (
                "zwaar",
                planblok(
                    "4×4 intervallen",
                    40,
                    "Vier werkblokken met actief herstel.",
                    Some("hiit4x4"),
                ),
            ),
            (_, KampFase::Intensification, Materiaal::Gym | Materiaal::Minimal) => (
                "zwaar",
                planblok(
                    "Cardiac power",
                    40,
                    "Korte intervallen met volledig herstel in de kampfase.",
                    Some("cardiac-power"),
                ),
            ),
            (_, KampFase::Intensification, Materiaal::None) => (
                "zwaar",
                planblok(
                    "MAS-intervallen",
                    40,
                    "Wissel korte loopintervallen af met rustig herstel.",
                    Some("mas3030"),
                ),
            ),
            (_, KampFase::FightSpecific, Materiaal::Gym | Materiaal::Minimal) => (
                "zwaar",
                planblok(
                    "Wedstrijdrondes",
                    40,
                    "Gebruik wedstrijdduur en neem tussen de rondes rust.",
                    Some("fight-rounds"),
                ),
            ),
            (_, KampFase::FightSpecific, Materiaal::None) => (
                "zwaar",
                planblok(
                    "Herhaalde inspanning",
                    35,
                    "Wissel korte inspanningen op de loopbaan af met rustig herstel.",
                    Some("buffering"),
                ),
            ),
            (_, KampFase::Taper, _) => tapersessie(None),
        },
        _ => (
            "licht",
            planblok(
                "Flow en techniek",
                35,
                "Herhaal recente techniek ontspannen, met voldoende pauze.",
                None,
            ),
        ),
    }
}

fn maak_week(
    vandaag: NaiveDate,
    vechtdatum: Option<NaiveDate>,
    fase: KampFase,
    materiaal: Materiaal,
    dagen_per_week: u32,
    sessies: &[Sessie],
) -> Result<Vec<Plandag>, KernFout> {
    // Dinsdag en zaterdag blijven staan wanneer er minder dagen beschikbaar zijn.
    let gekozen = &[1, 5, 0, 3, 2, 4][..dagen_per_week as usize];
    let ramp = opbouw_ramp(sessies, vandaag);
    let recent_zwaar = sessies
        .iter()
        .any(|s| (0..=1).contains(&(vandaag - s.datum).num_days()) && s.rpe >= 8);
    (0..7)
        .map(|offset| {
            let datum = vandaag
                .checked_add_signed(TimeDelta::days(offset))
                .ok_or_else(|| fout("Week valt buiten het datumbereik."))?;
            let dag = datum.weekday().num_days_from_monday() as usize;
            let resterend = dagen_tot(vechtdatum, datum);
            let dagfase = if vechtdatum.is_some() {
                kamp_fase(resterend)
            } else {
                fase
            };
            let gepland = gekozen.contains(&dag);
            let na_wedstrijd = fase == KampFase::Taper && resterend.is_some_and(|d| d < 0);
            let afbouwblok = matches!(resterend, Some(-1..=0))
                || (gepland && (dagfase == KampFase::Taper || na_wedstrijd));
            let (intensiteit, blokken) = if afbouwblok {
                let (intensiteit, blok) = tapersessie(resterend);
                (intensiteit, vec![blok])
            } else if gepland {
                let (mut intensiteit, mut blok) = trainingsdag(dag, dagfase, materiaal);
                if offset == 0 && recent_zwaar && intensiteit == "zwaar" {
                    intensiteit = "licht";
                    blok = planblok(
                        "Rustige aerobe sessie",
                        25,
                        "Je laatste zware sessie was minder dan twee dagen geleden.",
                        Some("zone2"),
                    );
                }
                // Laat vaste intervalpresets en hersteldagen hun eigen duur houden.
                if blok
                    .protocol_id
                    .and_then(protocol)
                    .and_then(|p| p.timer)
                    .is_none()
                {
                    blok.minuten = (f64::from(blok.minuten) * ramp.schaal).round() as u32;
                }
                let blokken = if dag == 1 {
                    vec![
                        planblok(
                            "Techniekdrills",
                            20,
                            "Herhaal één techniek uit het journaal terwijl je nog fris bent.",
                            None,
                        ),
                        blok,
                    ]
                } else {
                    vec![blok]
                };
                (intensiteit, blokken)
            } else {
                ("herstel", Vec::new())
            };
            Ok(Plandag {
                datum,
                fase: dagfase,
                intensiteit,
                blokken,
            })
        })
        .collect()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Techniek {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(alias = "name")]
    naam: String,
    discipline: Option<String>,
    #[serde(alias = "position")]
    positie: Option<String>,
    #[serde(default)]
    status: TechniekStatus,
    #[serde(alias = "createdAt")]
    aangemaakt: NaiveDate,
    #[serde(alias = "lastDrilled")]
    laatst_gedrild: Option<NaiveDate>,
    #[serde(default, alias = "drillCount")]
    aantal_drills: u32,
    #[serde(alias = "notes")]
    notitie: Option<String>,
}

impl Techniek {
    fn valideer(&mut self, vandaag: NaiveDate) -> Result<(), KernFout> {
        self.naam = schone_tekst(&self.naam);
        self.positie = self.positie.as_deref().map(schone_tekst);
        self.notitie = self.notitie.as_deref().map(schone_tekst);
        if self.naam.is_empty() {
            return Err(fout("Geef de techniek een naam."));
        }
        if self.aangemaakt > vandaag
            || self
                .laatst_gedrild
                .is_some_and(|d| d < self.aangemaakt || d > vandaag)
        {
            return Err(fout(
                "De drilldatum moet tussen de aanmaakdatum en vandaag liggen.",
            ));
        }
        if self.discipline.as_deref().is_some_and(|d| {
            !matches!(
                d,
                "striking" | "grappling" | "wrestling" | "clinch" | "defense" | "other"
            )
        }) {
            return Err(fout(
                "Kies voor een techniek striking, grappling, wrestling, clinch, defense of other.",
            ));
        }
        Ok(())
    }

    fn volgende(&self) -> Result<NaiveDate, KernFout> {
        volgende_drill(self.laatst_gedrild.unwrap_or(self.aangemaakt), self.status)
            .ok_or_else(|| fout("De volgende drill valt buiten het datumbereik."))
    }
}

#[derive(Serialize, Deserialize)]
struct KaartSectie {
    kop: String,
    regels: Vec<(String, String)>,
}

struct ActieUitkomst {
    titel: String,
    samenvatting: String,
    gegevens: Value,
    rijen: Vec<WeergaveRij>,
    secties: Vec<KaartSectie>,
    timer: Option<TimerPreset>,
    waarschuwingen: Vec<String>,
}

impl ActieUitkomst {
    fn nieuw(titel: impl Into<String>, samenvatting: impl Into<String>, gegevens: Value) -> Self {
        Self {
            titel: titel.into(),
            samenvatting: samenvatting.into(),
            gegevens,
            rijen: Vec::new(),
            secties: Vec::new(),
            timer: None,
            waarschuwingen: Vec::new(),
        }
    }

    fn rij(&mut self, sleutel: impl Into<String>, waarde: impl Into<String>, stand: Stand) {
        self.rijen.push(WeergaveRij {
            sleutel: sleutel.into(),
            waarde: waarde.into(),
            stand,
        });
    }

    fn sectie(
        &mut self,
        kop: impl Into<String>,
        regels: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) {
        self.secties.push(KaartSectie {
            kop: kop.into(),
            regels: regels
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        });
    }

    fn waarschuwing(&mut self, tekst: impl Into<String>) {
        let tekst = tekst.into();
        self.rij("Waarschuwing", tekst.clone(), Stand::Gat);
        self.waarschuwingen.push(tekst);
    }
}

fn sessie_actie(invoer: &Invoer, vandaag: NaiveDate) -> Result<ActieUitkomst, KernFout> {
    let sessie = Sessie {
        id: invoer.tekstveld("id")?,
        datum: invoer.lees("datum")?.unwrap_or(vandaag),
        discipline: invoer
            .lees("discipline")?
            .ok_or_else(|| fout("Geef een trainingsdiscipline op, bijvoorbeeld sparring."))?,
        minuten: invoer.vereist_getal("minuten", 1, 1440)?,
        rpe: invoer.vereist_getal("rpe", 1, 10)?,
        rondes: invoer.getal("rondes", 0, 1440)?,
        protocol_id: invoer.tekstveld("protocol_id")?,
        techniek_ids: invoer.lees("techniek_ids")?.unwrap_or_default(),
        notitie: invoer.tekstveld("notitie")?,
    };
    valideer_sessie(&sessie, vandaag)?;
    let gekozen_protocol = sessie
        .protocol_id
        .as_deref()
        .map(|id| protocol(id).ok_or_else(|| fout("Onbekend trainingsprotocol.")))
        .transpose()?;
    let mut sessies = invoer.sessies(vandaag)?;
    if let Some(id) = &sessie.id {
        sessies.retain(|oud| oud.id.as_ref() != Some(id));
    }
    sessies.push(sessie.clone());
    let weken = weekoverzicht(
        &sessies,
        vandaag,
        invoer.getal("weken", 1, 12)?.unwrap_or(4),
    );
    let belasting = sessie.belasting();
    let acwr = acwr(&sessies, vandaag);
    let ramp = opbouw_ramp(&sessies, vandaag);
    let monotonie = monotonie(&sessies, vandaag);
    let discipline = sessie.discipline.id();
    let mut uit = ActieUitkomst::nieuw(
        format!("Fightloop · {discipline}"),
        format!(
            "{discipline}, {} min, RPE {}. Belasting {belasting} AU.",
            sessie.minuten, sessie.rpe
        ),
        json!({"sessie": sessie, "belasting": belasting, "acwr": acwr, "ramp": ramp, "weken": weken, "monotonie": monotonie}),
    );
    uit.rij("Datum", sessie.datum.to_string(), Stand::Waarde);
    uit.rij("Belasting", format!("{belasting} AU"), Stand::Waarde);
    if let Some(rondes) = sessie.rondes {
        uit.rij("Rondes", rondes.to_string(), Stand::Waarde);
    }
    uit.rij("ACWR", acwr.verhouding.map_or_else(|| format!("{} AU acuut, {:.1} AU chronisch. Voor de verhouding zijn 14 dagen historie en een positieve chronische belasting nodig.", acwr.acuut, acwr.chronisch), |ratio| format!("{ratio:.2} ({} AU acuut / {:.1} AU chronisch). Beschrijft alleen belasting.", acwr.acuut, acwr.chronisch)), acwr.verhouding.map_or(Stand::Stilte, |_| Stand::Waarde));
    uit.rij(
        "Opbouw",
        format!(
            "Niveau {} · {} trainingsdagen · ×{:.2}",
            ramp.niveau, ramp.dagen, ramp.schaal
        ),
        Stand::Waarde,
    );
    if let Some(waarde) = monotonie.monotonie {
        uit.rij("Monotonie", format!("{waarde:.2}"), Stand::Waarde);
    }
    if let Some(notitie) = &sessie.notitie {
        uit.rij("Notitie", notitie.clone(), Stand::Waarde);
    }
    if let Some(p) = gekozen_protocol {
        uit.rij("Protocol", p.name, Stand::Waarde);
        uit.timer = p.timer;
    }
    if acwr.piek_waarschuwing {
        uit.waarschuwing("De belasting van de laatste 7 dagen ligt boven 1,5 keer het gemiddelde van de laatste 28 dagen.");
    }
    if monotonie.waarschuwing {
        uit.waarschuwing("De dagelijkse belasting varieerde weinig in de laatste 7 dagen. Wissel zware en lichte dagen af.");
    }
    uit.sectie(
        "Weekoverzicht",
        weken.into_iter().map(|w| {
            let verdeling = w
                .per_discipline
                .into_iter()
                .map(|(d, m)| format!("{} {m} min", d.id()))
                .collect::<Vec<_>>()
                .join(", ");
            (
                w.start.to_string(),
                format!(
                    "{} sessies · {} min · {} AU. {verdeling}",
                    w.aantal, w.minuten, w.belasting
                ),
            )
        }),
    );
    Ok(uit)
}

fn protocollen_actie(invoer: &Invoer) -> Result<ActieUitkomst, KernFout> {
    let mut lijst = alle_protocollen();
    if let Some(id) = invoer.tekstveld("protocol_id")? {
        lijst.retain(|p| p.id.eq_ignore_ascii_case(&id));
        if lijst.is_empty() {
            return Err(fout("Onbekend trainingsprotocol."));
        }
    }
    let mut uit = ActieUitkomst::nieuw(
        "Fightloop · Protocollen",
        format!("{} trainingsprotocollen.", lijst.len()),
        json!({"protocollen": lijst}),
    );
    for p in &lijst {
        let materiaal = match p.equipment {
            Materiaal::None => "Geen",
            Materiaal::Minimal => "Beperkt",
            Materiaal::Gym => "Sportschool",
        };
        let mut regels = vec![
            ("Energiesysteem", p.system.to_string()),
            ("Doel", p.goal.into()),
            ("Uitvoering", p.prescription.into()),
            ("Intensiteit", p.intensity.into()),
            ("Frequentie", p.frequency.into()),
            ("Materiaal", materiaal.into()),
            ("Onderbouwing", p.science.into()),
        ];
        if let Some(timer) = p.timer {
            regels.push(("Timer", timer.omschrijving()));
        }
        uit.rij(
            p.name,
            if lijst.len() == 1 {
                p.prescription
            } else {
                p.goal
            },
            Stand::Waarde,
        );
        uit.sectie(p.name, regels);
    }
    if let [p] = lijst.as_slice() {
        uit.timer = p.timer;
    }
    Ok(uit)
}

fn vechters_actie(invoer: &Invoer) -> Result<ActieUitkomst, KernFout> {
    let mut lijst = alle_vechters();
    if let Some(id) = invoer.tekstveld("vechter_id")? {
        lijst.retain(|v| v.id.eq_ignore_ascii_case(&id) || v.name.eq_ignore_ascii_case(&id));
        if lijst.is_empty() {
            return Err(fout("Onbekende vechtersstijl."));
        }
    }
    let mut uit = ActieUitkomst::nieuw(
        "Fightloop · Vechters",
        format!(
            "{} vechtersstijlen met gereconstrueerde trainingsweken.",
            lijst.len()
        ),
        json!({"vechters": lijst}),
    );
    for v in lijst {
        uit.rij(v.name, v.tagline, Stand::Waarde);
        let mut regels = vec![
            (v.nickname, v.tagline.into()),
            ("Filosofie", v.philosophy.into()),
        ];
        regels.extend(v.methods.iter().map(|m| (m.title, m.detail.to_string())));
        regels.extend(v.week.iter().map(|d| {
            let middag =
                d.pm.map_or_else(String::new, |pm| format!(" · Later: {pm}"));
            (d.day, format!("{} · {}{middag}", d.intensity, d.am))
        }));
        if let Some(waarschuwing) = v.warning {
            regels.push(("Waarschuwing", waarschuwing.into()));
        }
        regels.push(("Bronnotitie", v.sources_note.into()));
        uit.sectie(v.name, regels);
    }
    Ok(uit)
}

fn programma_actie(invoer: &Invoer, vandaag: NaiveDate) -> Result<ActieUitkomst, KernFout> {
    let vechtdatum = invoer.lees("vechtdatum")?;
    let handmatige_fase = invoer.lees("kamp_fase")?.unwrap_or(KampFase::BaseBuild);
    let fase = vechtdatum.map_or(handmatige_fase, |d| kamp_fase(dagen_tot(Some(d), vandaag)));
    let materiaal = invoer.lees("materiaal")?.unwrap_or(Materiaal::Minimal);
    let dagen = invoer.getal("dagen_per_week", 2, 6)?.unwrap_or(5);
    let sessies = invoer.sessies(vandaag)?;
    let week = maak_week(vandaag, vechtdatum, fase, materiaal, dagen, &sessies)?;
    let trainingen = week
        .iter()
        .filter(|d| matches!(d.intensiteit, "licht" | "matig" | "zwaar"))
        .count();
    let mut uit = ActieUitkomst::nieuw(
        "Fightloop · Weekprogramma",
        format!("{} met {trainingen} trainingsdagen.", fase.label()),
        json!({"materiaal": materiaal, "dagen_per_week": dagen, "kamp_fase": fase, "vechtdatum": vechtdatum, "week": week, "ramp": opbouw_ramp(&sessies, vandaag)}),
    );
    for dag in week {
        let datum = dag.datum.to_string();
        if dag.blokken.is_empty() {
            uit.rij(datum, "Herstel", Stand::Stilte);
        } else {
            for blok in dag.blokken {
                uit.rij(
                    datum.clone(),
                    format!(
                        "{} · {} min · {}",
                        blok.titel, blok.minuten, dag.intensiteit
                    ),
                    Stand::Waarde,
                );
                let mut regels = vec![("Uitvoering", blok.detail)];
                if let Some(p) = blok.protocol_id.and_then(protocol) {
                    regels.push(("Protocol", p.name));
                }
                uit.sectie(format!("{datum} · {}", blok.titel), regels);
            }
        }
    }
    Ok(uit)
}

fn techniek_actie(invoer: &Invoer, vandaag: NaiveDate) -> Result<ActieUitkomst, KernFout> {
    if let Some(lijst) = invoer.lees::<Vec<Techniek>>("technieken")? {
        let mut drills = Vec::new();
        for mut techniek in lijst {
            techniek.valideer(vandaag)?;
            drills.push((techniek.volgende()?, techniek));
        }
        drills.sort_by_key(|(datum, _)| *datum);
        let verlopen = drills
            .iter()
            .take_while(|(datum, _)| *datum <= vandaag)
            .count();
        let planning: Vec<_> = drills.iter().map(|(datum, t)| json!({"techniek": t, "volgende_drill": datum, "aan_de_beurt": *datum <= vandaag})).collect();
        let mut uit = ActieUitkomst::nieuw(
            "Fightloop · Techniekjournaal",
            format!(
                "{verlopen} van {} technieken zijn aan de beurt.",
                drills.len()
            ),
            json!({"planning": planning}),
        );
        for (datum, techniek) in drills {
            uit.rij(
                techniek.naam,
                format!("{} · drill {datum}", techniek.status.label()),
                Stand::Waarde,
            );
        }
        return Ok(uit);
    }
    let laatst_gedrild = invoer.lees("laatst_gedrild")?;
    let mut techniek = Techniek {
        id: invoer.tekstveld("id")?,
        naam: invoer
            .tekstveld("naam")?
            .ok_or_else(|| fout("Geef de techniek een naam."))?,
        discipline: invoer.tekstveld("discipline")?,
        positie: invoer.tekstveld("positie")?,
        status: invoer.lees("status")?.unwrap_or_default(),
        aangemaakt: invoer
            .lees("aangemaakt")?
            .or(laatst_gedrild)
            .unwrap_or(vandaag),
        laatst_gedrild,
        aantal_drills: invoer
            .getal("aantal_drills", 0, u32::MAX)?
            .unwrap_or_default(),
        notitie: invoer.tekstveld("notitie")?,
    };
    techniek.valideer(vandaag)?;
    if invoer.lees("bevorder")?.unwrap_or(false) {
        techniek.status = techniek.status.volgende();
    }
    if invoer.lees("gedrild")?.unwrap_or(false) {
        techniek.laatst_gedrild = Some(vandaag);
        techniek.aantal_drills = techniek
            .aantal_drills
            .checked_add(1)
            .ok_or_else(|| fout("Het maximumaantal drills is bereikt."))?;
    }
    let volgende = techniek.volgende()?;
    let mut uit = ActieUitkomst::nieuw(
        format!("Fightloop · {}", techniek.naam),
        format!("{}: volgende drill op {volgende}.", techniek.status.label()),
        json!({"techniek": techniek, "volgende_drill": volgende, "aan_de_beurt": volgende <= vandaag}),
    );
    uit.rij("Status", techniek.status.label(), Stand::Waarde);
    uit.rij("Volgende drill", volgende.to_string(), Stand::Waarde);
    uit.rij(
        "Aantal drills",
        techniek.aantal_drills.to_string(),
        Stand::Waarde,
    );
    if let Some(positie) = techniek.positie {
        uit.rij("Positie", positie, Stand::Waarde);
    }
    if let Some(notitie) = techniek.notitie {
        uit.rij("Notitie", notitie, Stand::Waarde);
    }
    Ok(uit)
}

fn kamp_actie(invoer: &Invoer, vandaag: NaiveDate) -> Result<ActieUitkomst, KernFout> {
    let vechtdatum = invoer.lees("vechtdatum")?;
    let dagen = dagen_tot(vechtdatum, vandaag);
    let fase = kamp_fase(dagen);
    let tegenstander = invoer.tekstveld("tegenstander")?;
    let gewicht = invoer.decimaal("huidig_kg", 1.0, 1000.0)?;
    let doel = invoer.decimaal("doel_kg", 1.0, 1000.0)?;
    let voor_acute_cut = invoer.decimaal("voor_cut_kg", 1.0, 1000.0)?;
    let geplande_weekdaling = invoer.decimaal("weekdaling_pct", 0.0, 100.0)?;
    let geplande_acute_cut = invoer.decimaal("acute_cut_pct", 0.0, 100.0)?;
    if voor_acute_cut.is_some() && doel.is_none() {
        return Err(fout("Geef doel_kg op bij voor_cut_kg."));
    }
    if gewicht
        .zip(voor_acute_cut)
        .is_some_and(|(nu, voor)| voor > nu)
        || voor_acute_cut
            .zip(doel)
            .is_some_and(|(voor, doel)| voor < doel)
    {
        return Err(fout(
            "Het gewicht vóór de cut moet tussen het huidige gewicht en het doelgewicht liggen.",
        ));
    }
    let chronisch_doel = voor_acute_cut.or(doel);
    let chronisch_verschil = gewicht
        .zip(chronisch_doel)
        .map(|(nu, doel)| (nu - doel).max(0.0));
    let week_kg = chronisch_verschil
        .zip(dagen.filter(|d| *d > 0))
        .map(|(kg, dagen)| kg * 7.0 / dagen as f64);
    let afgeleide_weekdaling = week_kg
        .zip(gewicht)
        .map(|(per_week, nu)| per_week / nu * 100.0);
    let afgeleide_acute_cut = voor_acute_cut
        .zip(doel)
        .map(|(voor, doel)| (voor - doel) / voor * 100.0);
    let week_pct = geplande_weekdaling
        .into_iter()
        .chain(afgeleide_weekdaling)
        .reduce(f64::max);
    let acute_pct = geplande_acute_cut
        .into_iter()
        .chain(afgeleide_acute_cut)
        .reduce(f64::max);
    let mut uit = ActieUitkomst::nieuw(
        "Fightloop · Kamp",
        dagen.map_or_else(
            || fase.label().into(),
            |d| match d {
                ..=-1 => format!("{} · Wedstrijd {} dagen geleden.", fase.label(), -d),
                0 => format!("{} · Wedstrijd vandaag.", fase.label()),
                _ => format!("{} · {d} dagen tot de wedstrijd.", fase.label()),
            },
        ),
        json!({"vechtdatum": vechtdatum, "dagen_tot_gevecht": dagen, "kamp_fase": fase, "tegenstander": tegenstander,
            "huidig_kg": gewicht, "doel_kg": doel, "voor_cut_kg": voor_acute_cut, "nodig_kg_per_week": week_kg,
            "weekdaling_pct": week_pct, "acute_cut_pct": acute_pct, "advies": GEWICHT_ADVIES, "bron": GEWICHT_BRON}),
    );
    if let Some(naam) = tegenstander {
        uit.rij("Tegenstander", naam, Stand::Waarde);
    }
    if let Some(datum) = vechtdatum {
        uit.rij("Wedstrijd", datum.to_string(), Stand::Waarde);
    }
    if let Some(percentage) = week_pct {
        uit.rij(
            "Wekelijkse daling",
            format!("{percentage:.2}% lichaamsgewicht per week"),
            Stand::Waarde,
        );
        if percentage > 1.5 + GEWICHT_MARGE {
            uit.waarschuwing("De geplande wekelijkse daling overschrijdt de Fightloop-grens van 1,5% lichaamsgewicht. Herzie het plan met een sportdiëtist of arts.");
        }
    }
    if let Some(percentage) = acute_pct {
        uit.rij(
            "Acute cut",
            format!("{percentage:.2}% lichaamsgewicht"),
            Stand::Waarde,
        );
        if percentage > 5.0 + GEWICHT_MARGE {
            uit.waarschuwing("De geplande acute cut overschrijdt de Fightloop-grens van 5% lichaamsgewicht. Herzie de gewichtsklasse of het plan met een sportdiëtist of arts.");
        }
    }
    if dagen == Some(0) && gewicht.zip(doel).is_some_and(|(nu, doel)| nu > doel) {
        uit.waarschuwing("Op de wedstrijddag ligt het opgegeven gewicht boven het doelgewicht. Bespreek dit met de wedstrijdarts of je begeleiding.");
    }
    uit.rij("Gewichtsplanning", GEWICHT_ADVIES, Stand::Waarde);
    uit.sectie("Richtlijn", [("Geleidelijke daling", "De ISSN bespreekt voor een kamp van acht weken een geleidelijke daling van 0,5 tot 1% lichaamsgewicht per week. De hersteltijd na de weging telt mee bij de individuele beoordeling."), ("Bron", GEWICHT_BRON)]);
    Ok(uit)
}

fn check_in_actie(invoer: &Invoer, vandaag: NaiveDate) -> Result<ActieUitkomst, KernFout> {
    let datum = invoer.lees("datum")?.unwrap_or(vandaag);
    if datum > vandaag {
        return Err(fout("Een check-in kan niet in de toekomst liggen."));
    }
    let slaap = invoer.vereist_getal("slaap", 1, 5)?;
    let frisheid = invoer.vereist_getal("frisheid", 1, 5)?;
    let energie = invoer.vereist_getal("energie", 1, 5)?;
    let stemming = invoer.vereist_getal("stemming", 1, 5)?;
    let totaal = slaap + frisheid + energie + stemming;
    let score = totaal * 5;
    let mut uit = ActieUitkomst::nieuw(
        "Fightloop · Ochtendcheck-in",
        format!("Trainingsgereedheid {score}% op {datum}."),
        json!({"datum": datum, "slaap": slaap, "frisheid": frisheid, "energie": energie, "stemming": stemming, "totaal": totaal, "score": score}),
    );
    for (label, waarde) in [
        ("Slaap", slaap),
        ("Frisheid", frisheid),
        ("Energie", energie),
        ("Stemming", stemming),
    ] {
        uit.rij(label, format!("{waarde}/5"), Stand::Waarde);
    }
    Ok(uit)
}

const MOBILITEIT: [(&str, u32, &str); 8] = [
    (
        "Nek",
        60,
        "Maak drie langzame, comfortabele cirkels per kant. Laat de schouders zakken.",
    ),
    (
        "Schouders",
        60,
        "Draai per arm drie rustige cirkels. Houd de romp stil.",
    ),
    (
        "Cat-cow en romprotatie",
        90,
        "Maak zes cat-cows. Draai op handen en knieën zes keer per kant je elleboog naar het plafond.",
    ),
    (
        "Lunge met romprotatie",
        90,
        "Zet beide handen aan de binnenkant van je voorste voet. Breng je elleboog omlaag en draai dan omhoog. Vier keer per kant.",
    ),
    (
        "90/90-heupwissels",
        120,
        "Draai beide gebogen knieën acht keer rustig van kant. Houd daarna dertig seconden per kant aan.",
    ),
    (
        "Diepe squat",
        60,
        "Laat de hielen staan en verplaats je gewicht rustig tussen links en rechts.",
    ),
    (
        "Couch stretch",
        90,
        "Plaats je achterste knie tegen een muur of bank. Span je bil licht aan en houd 45 seconden per kant vast.",
    ),
    (
        "Hamstring sweeps",
        30,
        "Zet één hiel voor je neer en scharnier met vlakke rug naar voren. Maak acht vloeiende bewegingen per kant.",
    ),
];

fn mobiliteit_actie() -> ActieUitkomst {
    let oefeningen: Vec<_> = MOBILITEIT.iter().map(|(naam, seconden, uitvoering)| json!({"naam": naam, "seconden": seconden, "uitvoering": uitvoering})).collect();
    let mut uit = ActieUitkomst::nieuw(
        "Fightloop · Dagelijkse mobiliteit",
        "Tien minuten voor nek, schouders, wervelkolom en heupen.",
        json!({"minuten": 10, "oefeningen": oefeningen}),
    );
    uit.sectie(
        "Dagelijkse routine",
        MOBILITEIT.map(|(naam, seconden, uitleg)| (format!("{naam} · {seconden} s"), uitleg)),
    );
    for (naam, seconden, _) in MOBILITEIT {
        uit.rij(naam, format!("{seconden} s"), Stand::Waarde);
    }
    uit
}

const TIMER_PRESETS: [(&str, &str, TimerPreset); 3] = [
    ("mma3", "MMA · 3 rondes", TimerPreset::new(300, 60, 3, 10)),
    ("mma5", "MMA · 5 rondes", TimerPreset::new(300, 60, 5, 10)),
    (
        "boxing",
        "Boksen · 6 rondes",
        TimerPreset::new(180, 60, 6, 10),
    ),
];

fn timer_actie(invoer: &Invoer) -> Result<ActieUitkomst, KernFout> {
    let preset = invoer
        .tekstveld("preset")?
        .unwrap_or_else(|| {
            if invoer.veld("work_sec").is_some() {
                "custom".into()
            } else {
                "mma3".into()
            }
        })
        .to_lowercase();
    let (label, timer) = match preset.as_str() {
        "custom" => (
            "Eigen rondetimer",
            TimerPreset::new(
                invoer.vereist_getal("work_sec", 1, 7200)?,
                invoer.getal("rest_sec", 0, 3600)?.unwrap_or(0),
                invoer.vereist_getal("rounds", 1, 100)?,
                invoer.getal("prep_sec", 0, 600)?.unwrap_or(0),
            ),
        ),
        id => TIMER_PRESETS
            .iter()
            .find(|(sleutel, _, _)| *sleutel == id)
            .map(|(_, label, timer)| (*label, *timer))
            .or_else(|| protocol(id).and_then(|p| p.timer.map(|t| (p.name, t))))
            .ok_or_else(|| fout("Kies mma3, mma5, boxing, custom of een protocol met timer."))?,
    };
    let presets: Vec<_> = TIMER_PRESETS
        .iter()
        .map(|(id, naam, timer)| json!({"id": id, "naam": naam, "timer": timer}))
        .collect();
    let mut uit = ActieUitkomst::nieuw(
        format!("Fightloop · {label}"),
        timer.omschrijving(),
        json!({"preset": preset, "presets": presets, "timer": timer}),
    );
    uit.timer = Some(timer);
    uit.rij("Timer", timer.omschrijving(), Stand::Waarde);
    Ok(uit)
}

#[derive(Serialize, Deserialize)]
struct Kaart {
    samenvatting: String,
    rijen: Vec<WeergaveRij>,
    secties: Vec<KaartSectie>,
    timer: Option<TimerPreset>,
}

pub struct FightloopSoort;

impl Soort for FightloopSoort {
    fn meta(&self) -> SoortMeta {
        use VeldType::{Getal, Json, LangeTekst, Tekst};
        let velden = [
            ("actie", "Actie", Tekst, "sessie, protocollen, vechters, programma, techniek, kamp, check_in, mobiliteit of timer"),
            ("tekst", "In woorden", LangeTekst, "sparring 45m rpe 8 5 rondes"),
            ("titel", "Titel", Tekst, "Trainingslogboek"),
            ("datum", "Sessie- of check-indatum", Tekst, "2026-12-08"),
            ("discipline", "Discipline", Tekst, "sparring"),
            ("minuten", "Duur in minuten", Getal, "45"),
            ("rpe", "Ervaren inspanning van 1 tot 10", Getal, "8"),
            ("rondes", "Getrainde rondes", Getal, "5"),
            ("notitie", "Notitie", LangeTekst, "Wat ging goed?"),
            ("sessies", "Sessies uit het logboek", Json, "[]"),
            ("protocol_id", "Protocol-ID", Tekst, "hiit4x4"),
            ("vechter_id", "Vechters-ID", Tekst, "khabib"),
            ("materiaal", "Materiaal", Tekst, "none, minimal of gym"),
            ("dagen_per_week", "Trainingsdagen per week", Getal, "5"),
            ("kamp_fase", "Kampfase", Tekst, "base_build, intensification, fight_specific of taper"),
            ("vechtdatum", "Wedstrijddatum", Tekst, "2027-01-16"),
            ("tegenstander", "Tegenstander", Tekst, ""),
            ("huidig_kg", "Huidig gewicht in kg", Getal, "75"),
            ("doel_kg", "Doelgewicht in kg", Getal, "72"),
            ("voor_cut_kg", "Gewicht vóór de acute cut in kg", Getal, "73"),
            ("weekdaling_pct", "Geplande wekelijkse daling in procenten", Getal, "1"),
            ("acute_cut_pct", "Geplande acute cut in procenten", Getal, "0"),
            ("naam", "Technieknaam", Tekst, "Guard pass"),
            ("positie", "Uitgangspositie", Tekst, "Half guard"),
            ("status", "Techniekstatus", Tekst, "learning, drilling of fight_ready"),
            ("aangemaakt", "Aanmaakdatum van de techniek", Tekst, "2026-12-08"),
            ("laatst_gedrild", "Datum laatste drill", Tekst, "2026-12-08"),
            ("aantal_drills", "Aantal drills", Getal, "3"),
            ("gedrild", "Vandaag gedrild", Json, "true"),
            ("bevorder", "Techniekstatus verhogen", Json, "true"),
            ("technieken", "Techniekjournaal", Json, "[]"),
            ("slaap", "Slaap van 1 tot 5", Getal, "4"),
            ("frisheid", "Frisheid van 1 tot 5", Getal, "4"),
            ("energie", "Energie van 1 tot 5", Getal, "4"),
            ("stemming", "Stemming van 1 tot 5", Getal, "4"),
            ("preset", "Timerpreset", Tekst, "mma3, mma5, boxing of custom"),
            ("work_sec", "Werkduur in seconden", Getal, "300"),
            ("rest_sec", "Rustduur in seconden", Getal, "60"),
            ("rounds", "Aantal rondes op de timer", Getal, "3"),
            ("prep_sec", "Voorbereiding in seconden", Getal, "10"),
        ].into_iter().map(|(sleutel, label, soort, voorbeeld)| VeldSchema {
            sleutel: sleutel.into(), label: label.into(), soort, verplicht: false, voorbeeld: voorbeeld.into(),
        }).collect();
        SoortMeta {
            id: SOORT_ID.into(),
            naam: "Fightloop".into(),
            korte_zin: "Houd MMA-training bij en neem een offline rondekaart mee.".into(),
            richting: Richting::Gevolg,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden,
        }
    }

    fn normaliseer(&self, invoer: &Value, tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let invoer = Invoer::nieuw(invoer)?;
        let vandaag = naar_amsterdam_lokaal(tijd_us).date();
        let actie = invoer.actie()?;
        let uit = match actie.as_str() {
            "sessie" => sessie_actie(&invoer, vandaag)?,
            "protocollen" => protocollen_actie(&invoer)?,
            "vechters" => vechters_actie(&invoer)?,
            "programma" => programma_actie(&invoer, vandaag)?,
            "techniek" => techniek_actie(&invoer, vandaag)?,
            "kamp" => kamp_actie(&invoer, vandaag)?,
            "check_in" => check_in_actie(&invoer, vandaag)?,
            "mobiliteit" => mobiliteit_actie(),
            "timer" => timer_actie(&invoer)?,
            _ => return Err(fout("Onbekende Fightloop-actie.")),
        };
        let titel = invoer.tekstveld("titel")?.unwrap_or(uit.titel);
        let is_gat = !uit.waarschuwingen.is_empty();
        let zoektekst = std::iter::once(titel.as_str())
            .chain(std::iter::once(uit.samenvatting.as_str()))
            .chain(uit.rijen.iter().map(|r| r.waarde.as_str()))
            .collect::<Vec<_>>()
            .join(" ");
        let kaart = Kaart {
            samenvatting: uit.samenvatting.clone(),
            rijen: uit.rijen.clone(),
            secties: uit.secties,
            timer: uit.timer,
        };
        let mut lading = uit.gegevens;
        lading["versie"] = json!(1);
        lading["actie"] = json!(actie);
        lading["vandaag"] = json!(vandaag);
        lading["waarschuwingen"] = json!(uit.waarschuwingen);
        lading["kaart"] = json!(kaart);
        Ok(NormalisatieUitkomst {
            titel,
            stand: if is_gat { Stand::Gat } else { Stand::Waarde },
            lading,
            zoektekst,
            samenvatting: uit.samenvatting,
            levende_kleur: None,
            gat_ernst: if is_gat { 0.6 } else { 0.0 },
            vrijgeefbare_velden: BTreeMap::new(),
            weergave_rijen: uit.rijen,
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let geweigerd = || {
            KernFout::UitbrengGeweigerd("Het Fightloop-kaartblad ontbreekt of is ongeldig.".into())
        };
        let kaart: Kaart =
            serde_json::from_value(lading.get("kaart").ok_or_else(geweigerd)?.clone())
                .map_err(|_| geweigerd())?;
        if kaart.timer.is_some_and(|timer| !timer.geldig()) {
            return Err(geweigerd());
        }
        Ok(UitbrengResultaat {
            bestandsnaam: "fightloop.html".into(),
            mime_type: "text/html".into(),
            bytes: kaart_html(titel, &kaart).into_bytes(),
            samenvatting: "Offline Fightloop-kaart.".into(),
            telt_voor_weekbudget: false,
        })
    }
}

fn html_tekst(tekst: &str) -> String {
    schone_tekst(tekst)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn kaart_html(titel: &str, kaart: &Kaart) -> String {
    let titel = html_tekst(titel);
    let samenvatting = html_tekst(&kaart.samenvatting);
    let mut html = format!(
        r#"<!doctype html>
<html lang="nl"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>{titel}</title><style>{KAART_CSS}</style></head>
<body><main><header><h1>{titel}</h1><p>{samenvatting}</p></header>"#
    );
    if let Some(t) = kaart.timer {
        let _ = write!(
            html,
            r#"<section class="timer" id="timer" data-work="{}" data-rest="{}" data-rounds="{}" data-prep="{}" aria-labelledby="timer-heading">
<h2 id="timer-heading">Rondetimer</h2><p id="status" role="status">Gereed</p>
<p id="clock" role="timer" aria-label="Resterende tijd">{:02}:{:02}</p>
<div class="controls"><button type="button" id="toggle">Start</button><button type="button" id="reset">Herstart</button><label><input id="sound" type="checkbox"> Rondesignaal</label></div>
<noscript>Schakel JavaScript in voor de rondetimer.</noscript></section>"#,
            t.work_sec,
            t.rest_sec,
            t.rounds,
            t.prep_sec,
            t.work_sec / 60,
            t.work_sec % 60
        );
    }
    if !kaart.rijen.is_empty() {
        html.push_str("<section aria-label=\"Overzicht\"><dl>");
        for r in &kaart.rijen {
            schrijf_regel(&mut html, &r.sleutel, &r.waarde, r.stand == Stand::Gat);
        }
        html.push_str("</dl></section>");
    }
    for sectie in &kaart.secties {
        let _ = write!(html, "<section><h2>{}</h2><dl>", html_tekst(&sectie.kop));
        for (sleutel, waarde) in &sectie.regels {
            schrijf_regel(&mut html, sleutel, waarde, false);
        }
        html.push_str("</dl></section>");
    }
    html.push_str("</main>");
    if kaart.timer.is_some() {
        let _ = write!(html, "<script>{TIMER_JS}</script>");
    }
    html.push_str("</body></html>");
    html
}

fn schrijf_regel(html: &mut String, sleutel: &str, waarde: &str, waarschuwing: bool) {
    let klasse = if waarschuwing {
        " class=\"warning\""
    } else {
        ""
    };
    let _ = write!(
        html,
        "<div{klasse}><dt>{}</dt><dd>{}</dd></div>",
        html_tekst(sleutel),
        html_tekst(waarde)
    );
}

const KAART_CSS: &str = r#"
:root { color-scheme: dark; font: 16px/1.6 system-ui, sans-serif; background: #171d21; color: #ecf1ee; }
* { box-sizing: border-box; }
body { margin: 0; }
main { max-width: 46rem; margin: auto; padding: 2rem clamp(1rem, 5vw, 2rem) 4rem; overflow-wrap: anywhere; }
header { margin-bottom: 1.5rem; }
h1, h2, p { margin: 0; }
h1 { font-size: clamp(1.7rem, 5vw, 2.5rem); line-height: 1.15; }
h2 { font-size: 1.15rem; }
header p { color: #b6c8c0; margin-top: .65rem; }
section { background: #21292d; border: 1px solid #43524f; border-radius: .75rem; padding: 1rem 1.2rem; margin: 1rem 0; }
dl { margin: 0; }
h2 + dl { margin-top: .6rem; }
dl > div { display: grid; grid-template-columns: minmax(7rem, 1fr) 2fr; gap: .75rem; padding: .5rem 0; }
dl > div + div { border-top: 1px solid #43524f; }
dt { color: #b6c8c0; }
dd { margin: 0; white-space: pre-wrap; }
.warning, .warning dt { color: #ffd18b; }
.timer { text-align: center; }
#status { color: #b6c8c0; margin-top: .5rem; }
#clock { font-size: clamp(3rem, 16vw, 6rem); font-variant-numeric: tabular-nums; line-height: 1.15; }
.controls { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: .75rem; margin-top: 1rem; }
button { font: inherit; font-weight: 650; color: #17241e; background: #a9dec4; border: 1px solid #a9dec4; border-radius: .45rem; padding: .4rem .85rem; cursor: pointer; }
#reset { color: #ecf1ee; background: transparent; }
button:focus-visible, input:focus-visible { outline: 2px solid #fff; outline-offset: 3px; }
@media (max-width: 32rem) { dl > div { grid-template-columns: 1fr; gap: .15rem; } }
@media print { :root, section { background: white; color: black; } dt, header p, #status, .warning, .warning dt { color: #333; } .controls { display: none; } }
"#;

const TIMER_JS: &str = r#"
(() => {
  'use strict';
  const timer = document.getElementById('timer');
  const status = document.getElementById('status');
  const clock = document.getElementById('clock');
  const toggle = document.getElementById('toggle');
  const reset = document.getElementById('reset');
  const sound = document.getElementById('sound');
  const { work, rest, rounds, prep } = timer.dataset;
  const phases = [];
  if (+prep > 0) phases.push(['Voorbereiding', +prep]);
  for (let round = 1; round <= +rounds; round += 1) {
    phases.push([`Ronde ${round} van ${rounds}`, +work]);
    if (+rest > 0 && round < +rounds) phases.push([`Rust na ronde ${round}`, +rest]);
  }
  let audio;
  function enableAudio() {
    if (!sound.checked || !window.AudioContext) return;
    try {
      audio ??= new window.AudioContext();
      if (audio.state === 'suspended') audio.resume().catch(() => {});
    } catch { audio = undefined; }
  }
  function cue() {
    if (!sound.checked || audio?.state !== 'running') return;
    const now = audio.currentTime;
    const tone = audio.createOscillator();
    const volume = audio.createGain();
    tone.type = 'triangle';
    tone.frequency.setValueAtTime(460, now);
    tone.frequency.exponentialRampToValueAtTime(220, now + 0.14);
    volume.gain.setValueAtTime(0.18, now);
    volume.gain.exponentialRampToValueAtTime(0.001, now + 0.17);
    tone.connect(volume).connect(audio.destination);
    tone.start(now);
    tone.stop(now + 0.18);
  }
  let phase = 0;
  let remaining = phases[0][1] * 1000;
  let deadline = 0;
  let running = false;
  let handle;
  function render(label) {
    if (status.textContent !== label) status.textContent = label;
    const total = Math.ceil(remaining / 1000);
    const digits = (n) => String(n).padStart(2, '0');
    clock.textContent = `${digits(Math.floor(total / 60))}:${digits(total % 60)}`;
  }
  function stop() {
    running = false;
    window.clearInterval(handle);
  }
  function tick() {
    const now = performance.now();
    const previous = phase;
    while (phase < phases.length && now >= deadline) {
      phase += 1;
      if (phase < phases.length) deadline += phases[phase][1] * 1000;
    }
    if (previous !== phase) cue();
    if (phase === phases.length) {
      stop();
      remaining = 0;
      toggle.textContent = 'Opnieuw starten';
      render('Klaar');
      return;
    }
    remaining = deadline - now;
    render(phases[phase][0]);
  }
  function prepare() {
    stop();
    phase = 0;
    remaining = phases[0][1] * 1000;
    toggle.textContent = 'Start';
    render('Gereed');
  }
  toggle.addEventListener('click', () => {
    if (running) {
      tick();
      if (!running) return;
      stop();
      toggle.textContent = 'Hervat';
      render(`Gepauzeerd · ${phases[phase][0]}`);
      return;
    }
    if (phase === phases.length) prepare();
    enableAudio();
    running = true;
    deadline = performance.now() + remaining;
    toggle.textContent = 'Pauze';
    handle = window.setInterval(tick, 100);
    tick();
  });
  reset.addEventListener('click', prepare);
  sound.addEventListener('change', enableAudio);
  prepare();
})();
"#;

// Catalogi overgenomen uit Fightloop. De weekroosters zijn reconstructies.
const PROTOCOLLEN: [Protocol; 18] = [
    Protocol {
        id: "zone2",
        name: "Cardiac output / Zone 2",
        system: "aerobic",
        goal: "Build the aerobic engine. MMA is ~70–80% aerobic over 5-min rounds, and the aerobic system is the rate-limiter on recovering your explosiveness between bursts.",
        prescription: "30–90 min continuous at a strictly held easy pace: run, bike, skipping, shadowboxing flow or \"roadwork 2.0\" light circuits. Nasal breathing, conversational.",
        intensity: "HR 130–150 bpm (60–70% HRmax)",
        frequency: "2–4x/week, year-round",
        equipment: Materiaal::None,
        science: "Jamieson's cardiac output method: eccentric cardiac adaptation, capillarization and parasympathetic recovery. A bigger base = faster phosphocreatine resynthesis between exchanges.",
        timer: None,
    },
    Protocol {
        id: "hiit4x4",
        name: "Norwegian 4×4 intervals",
        system: "aerobic",
        goal: "Raise your VO2max ceiling with the best-validated interval protocol in existence.",
        prescription: "10 min easy warm-up → 4 rounds of 4 min hard (run, airbike, bag) + 3 min easy active recovery → cooldown.",
        intensity: "90–95% HRmax on work bouts, 60–70% on recovery",
        frequency: "1–2x/week",
        equipment: Materiaal::None,
        science: "Helgerud et al. 2007: +7.2% VO2max in 8 weeks in trained men, superior to threshold, LSD and matched-work protocols, and to sprint intervals in well-trained subjects (2023 replication).",
        timer: Some(TimerPreset::new(240, 180, 4, 10)),
    },
    Protocol {
        id: "mas3030",
        name: "MAS 30-30s",
        system: "aerobic",
        goal: "Maximum time at ~VO2max with less suffering per session than the 4×4. Great runner-free option on a small space.",
        prescription: "30 s at 100–110% of your max aerobic speed / 30 s easy jog. 6–10 min per set, 2–3 sets, 3–4 min between sets. Find MAS with a 1200 m time trial (distance ÷ time).",
        intensity: "100–110% MAS on work reps",
        frequency: "2x/week (alternates with 4×4)",
        equipment: Materiaal::None,
        science: "Buchheit & Laursen interval literature: 30-30s accumulate large time >90% VO2max; standard in pro team sport conditioning.",
        timer: Some(TimerPreset::new(30, 30, 12, 10)),
    },
    Protocol {
        id: "tempo",
        name: "Tempo intervals (bag/shadow)",
        system: "aerobic",
        goal: "Aerobic power in the exact fast-twitch muscles that throw strikes: doubles as active recovery between hard days.",
        prescription: "8–16+ rounds: 12–15 s smooth technical output (bag or shadowboxing) + 60 s easy movement. 15–20 min for recovery, 20–30 min to build.",
        intensity: "70–75% of max speed: crisp but relaxed; HR recovers to 130–140 between reps",
        frequency: "1–3x/week",
        equipment: Materiaal::None,
        science: "Jamieson tempo method: aerobic development of fast-twitch fibers without CNS or glycolytic cost. At least one session/week done sport-specific.",
        timer: Some(TimerPreset::new(15, 60, 14, 10)),
    },
    Protocol {
        id: "hict",
        name: "HICT: legs that never die",
        system: "durability",
        goal: "Oxidative capacity of fast-twitch leg fibers: endurance for shots, sprawls and cage wrestling late in fights.",
        prescription: "One high-force rep (KB swing, sled push, jump squat, step-up under load) every 3–5 s, continuously for 7–20 min per set. Never sprint, never stop.",
        intensity: "HR held ~150 bpm (progress to 160); legs burn, breathing stays calm",
        frequency: "1–2x/week",
        equipment: Materiaal::Minimal,
        science: "Jamieson/Robertson high-intensity continuous training: high force + low frequency drives mitochondrial development in fast-twitch fibers without fatigue accumulation.",
        timer: None,
    },
    Protocol {
        id: "cardiac-power",
        name: "Cardiac power intervals",
        system: "aerobic",
        goal: "Push stroke volume at near-max heart rate: the top end of the engine. Expensive; use in camp only.",
        prescription: "3–5 rounds: 2–3 min driving HR toward max (bike, rower, bag) + 3–4 min full recovery.",
        intensity: "~95%+ HRmax by the end of each rep",
        frequency: "Max 1x/week, in camp",
        equipment: Materiaal::Minimal,
        science: "Jamieson cardiac power method: maximal stroke volume under near-maximal HR. High cost, high ceiling.",
        timer: Some(TimerPreset::new(150, 210, 4, 10)),
    },
    Protocol {
        id: "alactic-power",
        name: "Alactic power bursts",
        system: "alactic",
        goal: "The fight-ending burst: takedown shots, blitzes, scramble explosions.",
        prescription: "8–12 efforts: 6–10 s ALL-OUT (hill sprint, sled, airbike, med-ball throw, heavy bag blitz) + 60–90 s full recovery. Stop the session the moment output drops.",
        intensity: "100% effort, always done fresh: never after conditioning",
        frequency: "1–2x/week",
        equipment: Materiaal::None,
        science: "Short maximal efforts + long rest train ATP-PCr power without acidosis. Pro MMA Wingate data: peak power correlates r=0.84 with fatigue index. Pair power work with aerobic work, never trade one for the other.",
        timer: Some(TimerPreset::new(10, 75, 10, 10)),
    },
    Protocol {
        id: "buffering",
        name: "Buffering 12:48s",
        system: "glycolytic",
        goal: "Tolerate and clear the burn of repeated hard exchanges without fading.",
        prescription: "15–20 reps: 12 s hard (run, bag, sprawl-burpees) + 48 s easy recovery.",
        intensity: "Hard but repeatable: the last rep should match the first",
        frequency: "2–3x/week in the final 8 weeks of camp only",
        equipment: Materiaal::None,
        science: "Boxing Science muscle-buffering protocol (Sheffield Hallam): raises lactate buffering with controlled accumulation; used as an 8-week pre-fight block.",
        timer: Some(TimerPreset::new(12, 48, 18, 10)),
    },
    Protocol {
        id: "sit",
        name: "Sprint intervals (SIT)",
        system: "glycolytic",
        goal: "Acidosis tolerance and raw glycolytic power for the worst minute of the fight.",
        prescription: "4–6 reps: 30 s all-out (bike, hill, track) + 3 min full recovery.",
        intensity: "True all-out: blood lactate exceeds 19 mmol/L in testing",
        frequency: "1–2x/week, camp phase only",
        equipment: Materiaal::Minimal,
        science: "Boxing Science SIT block: glycolytic adaptations arrive fast (4–6 weeks) and fade fast, so concentrate this close to competition, never year-round.",
        timer: Some(TimerPreset::new(30, 180, 5, 10)),
    },
    Protocol {
        id: "bag-hiit",
        name: "Heavy bag HIIT blocks",
        system: "glycolytic",
        goal: "Sport-specific conditioning at fight heart rates, on the bag.",
        prescription: "3 blocks of [5 × 30 s all-out punching + 6 s rest], 1 min between blocks.",
        intensity: "Verified at 88–92% HRmax in trials",
        frequency: "2–3x/week in camp",
        equipment: Materiaal::Minimal,
        science: "Validated boxing HIIT trial protocol: specific muscular endurance + aerobic power in the striking muscles.",
        timer: Some(TimerPreset::new(30, 6, 5, 10)),
    },
    Protocol {
        id: "fight-rounds",
        name: "Fight-simulation rounds",
        system: "glycolytic",
        goal: "Condition the exact effort:pause structure of a fight.",
        prescription: "3–5 rounds of 5 min, 1 min rest: alternate ~30 s max output (takedown entries, sprawl-to-sprint, bag blitz) with 30–60 s technical work. Push round 1 hardest: that's where fights are most glycolytic.",
        intensity: "Fight pace: >90% HRmax by mid-round",
        frequency: "1–2x/week in the last 4 weeks of camp",
        equipment: Materiaal::Minimal,
        science: "Built from MMA time-motion analysis (Del Vecchio 2011, Kirk): effort:pause 1:2–1:4, high-intensity actions cluster in grappling exchanges, glycolytic load peaks in round 1.",
        timer: Some(TimerPreset::new(300, 60, 5, 10)),
    },
    Protocol {
        id: "tabata",
        name: "Tabata (real one)",
        system: "glycolytic",
        goal: "Anaerobic capacity + VO2max in 4 brutal minutes. A spice, not a staple.",
        prescription: "8 rounds: 20 s at ~170% VO2max + 10 s rest, on an airbike or ergometer. One block.",
        intensity: "Genuinely supramaximal: bodyweight \"tabata circuits\" are not this",
        frequency: "Max 1x/week, camp only",
        equipment: Materiaal::Minimal,
        science: "Tabata 1996: +28% anaerobic capacity, +14% VO2max in 6 weeks: but only at the true prescribed intensity.",
        timer: Some(TimerPreset::new(20, 10, 8, 10)),
    },
    Protocol {
        id: "strength-a",
        name: "Max strength: full body",
        system: "strength",
        goal: "Relative strength wins in a weight class. Targets: deadlift 2.5×BW, squat 2×BW, bench 1.5×BW, chin-up +40–50% BW.",
        prescription: "A: Deadlift or squat 4×4–6 · B: Weighted pull-up 4×4–6 · C: Push press or bench 4×4–6 · D: Loaded carry 3×40 m. 2–3 min rest. Bar speed crisp: cap velocity loss ~10–15%, never grind.",
        intensity: "75–85% 1RM building to 85–90% in camp (3–5 reps)",
        frequency: "3x/week off-camp → 2x/week mid-camp → 1–2 short power sessions final weeks → none fight week",
        equipment: Materiaal::Gym,
        science: "Max strength in deadlift, squat and push press correlates significantly with striking power and takedown ability. Keep ≥6 h between lifting and conditioning to dodge the interference effect.",
        timer: None,
    },
    Protocol {
        id: "contrast",
        name: "Contrast power pairs",
        system: "power",
        goal: "Convert strength into fight-speed explosiveness.",
        prescription: "3–4 rounds: heavy lift 2–3 reps at 70–85% 1RM → rest 90 s → matched explosive move ×5 (squat→box jump, bench→plyo push-up or med-ball punch throw) → rest 2–3 min. Plyos: 2x/week, 80–120 foot contacts, always fresh.",
        intensity: "Heavy + maximal intent on every explosive rep",
        frequency: "1–2x/week, weeks 8–4 out",
        equipment: Materiaal::Gym,
        science: "Post-activation performance enhancement meta-analyses (combat sports) + a 4-week contrast block enhancing punch performance; 8 weeks of plyometrics: +25% punch impact force vs +5% control.",
        timer: None,
    },
    Protocol {
        id: "home-strength",
        name: "Home strength circuit",
        system: "strength",
        goal: "No-gym strength: unilateral load keeps bodyweight work heavy enough to hold strength.",
        prescription: "4 rounds: pistol or rear-foot-elevated split squat ×6/leg · single-leg hip hinge ×8/leg · feet-elevated or loaded push-up ×8–12 · towel row / pull-up ×6–10 · side plank 30 s/side. 90 s rest between rounds.",
        intensity: "Hard sets, 1–2 reps in reserve, slow 3–4 s eccentrics",
        frequency: "2–3x/week when no gym access",
        equipment: Materiaal::None,
        science: "Slow eccentrics and unilateral loading raise the per-limb demand of bodyweight movements toward the strength-retention threshold.",
        timer: None,
    },
    Protocol {
        id: "neck",
        name: "Neck armor",
        system: "durability",
        goal: "A stronger neck measurably reduces head acceleration on impact: one of the few trainable KO/concussion-resistance factors.",
        prescription: "3 sets × 8–12 reps with a 5 s isometric hold, in all four planes (flexion, extension, both sides) + rotation. Manual/hand resistance is enough; add band or harness to progress.",
        intensity: "Controlled, zero pain, build gradually",
        frequency: "2–4x/week, 10 min after practice",
        equipment: Materiaal::None,
        science: "Systematic review (PMC7838928): neck training reliably increases strength and reduces head kinematics; direct concussion-incidence evidence still emerging.",
        timer: None,
    },
    Protocol {
        id: "grip",
        name: "Grip endurance",
        system: "durability",
        goal: "Win the grip fight: collar ties, wrist control, chokes. Grip endurance separates elite from non-elite grapplers.",
        prescription: "After grappling or lifting: towel/gi dead hangs 3–5 × max hold (build to 60–90 s, 2 min rest) · towel pull-ups 5×5 · thick farmer carry 4×40 m.",
        intensity: "Holds to near-failure",
        frequency: "2–3x/week",
        equipment: Materiaal::Minimal,
        science: "Judogi grip-endurance tests discriminate elite from non-elite judoka; endurance (not max squeeze) is what transfers to the mat.",
        timer: None,
    },
    Protocol {
        id: "sprawl-emom",
        name: "Sprawl & shot EMOM",
        system: "glycolytic",
        goal: "Wrestling-specific: repeated explosive level changes under fatigue, exactly like a scramble-heavy round.",
        prescription: "Every minute on the minute for 10–12 min: 4 sprawls + 2 shot penetrations + 2 jump squats, rest the remainder of the minute.",
        intensity: "Explosive every rep; scale reps to keep ~25–30 s rest each minute",
        frequency: "1x/week",
        equipment: Materiaal::None,
        science: "Grappling work:rest in competition runs ~3:1 with ~35 s work phases: EMOM structure mirrors the repeat-burst demand with self-regulating rest.",
        timer: Some(TimerPreset::new(60, 0, 12, 10)),
    },
];

const VECHTERS: [VechterStijl; 6] = [
    VechterStijl {
        id: "khabib",
        name: "Khabib Nurmagomedov",
        nickname: "The Eagle",
        tagline: "Grappling volume, mountain roadwork, iron discipline.",
        philosophy: "The Dagestani system: strength and cardio come from grappling itself, not from machines. Enormous drilling volume, live rounds against fresh (and bigger) partners, near-daily running, altitude pre-camps, and a gym culture of total focus: no music, no talking, work from the moment you step on the mat. Base-stacking: wrestling first, then judo grips, then sambo, then MMA.",
        methods: &[
            VechterMethode {
                title: "Hard sparring Mon / Wed / Fri",
                detail: "Coach Javier Mendez on record: live MMA or wrestling three fixed days per week; the other days are drilling and mixed practice.",
            },
            VechterMethode {
                title: "Fresh-partner rounds",
                detail: "A new, rested opponent every round with no buffer between them. Every round feels like a new fight (Belal Muhammad on training there).",
            },
            VechterMethode {
                title: "Near-daily roadwork",
                detail: "Runs outside almost every day (Mendez). In pre-camp: hill runs at 1,500 to 2,000 m altitude in Dagestan.",
            },
            VechterMethode {
                title: "Grappling as conditioning",
                detail: "Two 2-hour sessions per day in team camp: AM technical MMA, PM wrestling-cardio or boxing-cardio (Islam Makhachev describing the shared system).",
            },
            VechterMethode {
                title: "Oversized partners",
                detail: "Control work against Cormier, Velasquez and Rockhold: heavier men to make championship-weight opponents feel light.",
            },
            VechterMethode {
                title: "Calisthenics and stone work",
                detail: "No documented barbell program. Push-up variants, carries, stone lifting, upstream river swims for conditioning and mental work.",
            },
        ],
        week: &[
            VechterDag {
                day: "Mon",
                am: "Roadwork (easy run)",
                pm: Some("HARD sparring / live MMA, fresh partners"),
                intensity: "hard",
            },
            VechterDag {
                day: "Tue",
                am: "Run + chain-wrestling drilling",
                pm: Some("Grappling or striking practice"),
                intensity: "medium",
            },
            VechterDag {
                day: "Wed",
                am: "Roadwork",
                pm: Some("HARD live wrestling rounds"),
                intensity: "hard",
            },
            VechterDag {
                day: "Thu",
                am: "Run + positional drilling",
                pm: Some("Grappling / striking practice"),
                intensity: "medium",
            },
            VechterDag {
                day: "Fri",
                am: "Roadwork",
                pm: Some("HARD sparring"),
                intensity: "hard",
            },
            VechterDag {
                day: "Sat",
                am: "Wrestling-cardio or boxing-cardio",
                pm: Some("Light technique or rest"),
                intensity: "medium",
            },
            VechterDag {
                day: "Sun",
                am: "Full rest",
                pm: None,
                intensity: "recovery",
            },
        ],
        warning: Some(
            "Do not copy: his weight cuts (hospitalized in 2017, near-fatal by his own account) and the never-miss-practice culture of training through injuries. Cut chronic and small, rest when hurt.",
        ),
        sources_note: "Structure verified via Javier Mendez, Islam Makhachev and Belal Muhammad interviews; day placement reconstructed.",
    },
    VechterStijl {
        id: "mcgregor",
        name: "Conor McGregor",
        nickname: "The Notorious",
        tagline: "Precision striking, movement flow, heart-rate zones.",
        philosophy: "Precision beats power, timing beats speed. A counter-striker's system built on range control and the straight left, trained through opponent-pattern pad work and SBG flow sparring (full-speed decisions, pulled shots). After gassing against Diaz, conditioning became structured: heart-rate-zoned cardio (the FAST system) and 3-days-on 1-day-off camps. Movement training keeps the hardware intact.",
        methods: &[
            VechterMethode {
                title: "FAST 3-zone cardio",
                detail: "Zones set from a ramp test: Green = long aerobic base rides/runs, Orange = hard-but-sustainable threshold, Red = short anaerobic bursts. Long HR-capped bike sessions of 50 to 60 min are a staple.",
            },
            VechterMethode {
                title: "Opponent-pattern pads",
                detail: "Owen Roddy choreographs pad rounds to the exact patterns the next opponent shows. Precision first, roughly 30 min sessions.",
            },
            VechterMethode {
                title: "Flow sparring",
                detail: "SBG doctrine: full-speed decision-making with shots pulled on contact. Hard rounds are saved for boxing camps only.",
            },
            VechterMethode {
                title: "Movement menu (Ido Portal)",
                detail: "Animal locomotion crawls, capoeira flows, partner touch-reaction games, slow staff-evasion after pads. Used as warm-up, prep and recovery-day work.",
            },
            VechterMethode {
                title: "3-on / 1-off rhythm",
                detail: "Documented Portugal camp: 3 days on, 1 day off; 3 weeks on, then a deload week of climbing, yoga and light pads.",
            },
            VechterMethode {
                title: "Visualization",
                detail: "Pre-scripted outcomes rehearsed daily. Kavanagh framing: there is no opponent, only your own execution.",
            },
        ],
        week: &[
            VechterDag {
                day: "Day 1",
                am: "Boxing / striking + pattern pads",
                pm: Some("Green-zone bike 50-60 min (HR-capped)"),
                intensity: "medium",
            },
            VechterDag {
                day: "Day 2",
                am: "Wrestling + flow sparring",
                pm: Some("S&C or Red-zone intervals"),
                intensity: "hard",
            },
            VechterDag {
                day: "Day 3",
                am: "BJJ / grappling + movement prep",
                pm: Some("Orange-zone cardio or strength"),
                intensity: "medium",
            },
            VechterDag {
                day: "Day 4",
                am: "OFF (3-on / 1-off cycle)",
                pm: None,
                intensity: "recovery",
            },
            VechterDag {
                day: "Repeat",
                am: "Cycle repeats; every 4th week is a deload",
                pm: Some("Yoga, climbing, movement, light pads"),
                intensity: "easy",
            },
        ],
        warning: Some(
            "The famous all-hours \"train when I feel like it\" era is the thing his own team fixed. Copy the structured version (post-2016), not the chaos.",
        ),
        sources_note: "FAST structure, Portugal camp cycle and SBG methods verified; exact routines published by fitness sites are reconstructions.",
    },
    VechterStijl {
        id: "gsp",
        name: "Georges St-Pierre",
        nickname: "Rush",
        tagline: "Olympic lifts, gymnastics, sprints, never to failure.",
        philosophy: "The most professionally documented camp in MMA history. A specialist for everything, periodized S&C since 2007, and Firas Zahabi's golden rule: never train to failure, never train sore. Six days at 70 percent beats three days at 100. Master something new every camp.",
        methods: &[
            VechterMethode {
                title: "Olympic lifting, no machines",
                detail: "Power cleans around 5 reps, front squats 3x5, deadlifts, clean and press, weighted squat jumps. Explosive intent always.",
            },
            VechterMethode {
                title: "Sprint protocol (Chaimberg)",
                detail: "Alternate weeks. Week A: 4x200 m with 90 s rest plus a 30 m dash. Week B: 3x200 m plus 2x30 m, 90 s rest.",
            },
            VechterMethode {
                title: "Gymnastics strength",
                detail: "Ring muscle-ups, handstand work, isometric core holds, 1-2x/week with a gymnastics coach.",
            },
            VechterMethode {
                title: "Volume over intensity",
                detail: "Zahabi: stay around 70-85% intensity, accumulate more total quality rounds per week than anyone else, recover fully between sessions.",
            },
            VechterMethode {
                title: "Bag intervals",
                detail: "3-5 min on, 1 min off. Fight-structure conditioning on the bag.",
            },
        ],
        week: &[
            VechterDag {
                day: "Mon",
                am: "Wrestling",
                pm: Some("S&C: Oly lifts + plyo, then boxing"),
                intensity: "medium",
            },
            VechterDag {
                day: "Tue",
                am: "BJJ",
                pm: Some("Gymnastics, then Muay Thai"),
                intensity: "medium",
            },
            VechterDag {
                day: "Wed",
                am: "MMA sparring (moderate pace)",
                pm: Some("Sprint session (200 m protocol)"),
                intensity: "hard",
            },
            VechterDag {
                day: "Thu",
                am: "BJJ",
                pm: Some("S&C: deadlift / front squat / cleans, then boxing"),
                intensity: "medium",
            },
            VechterDag {
                day: "Fri",
                am: "Flow sparring",
                pm: Some("Muay Thai / clinch"),
                intensity: "medium",
            },
            VechterDag {
                day: "Sat",
                am: "Explosive upper + med-ball or sprints",
                pm: Some("Light drilling"),
                intensity: "hard",
            },
            VechterDag {
                day: "Sun",
                am: "Full rest",
                pm: None,
                intensity: "recovery",
            },
        ],
        warning: None,
        sources_note: "Lifts, sprint protocol and no-failure philosophy verified in print (Chaimberg, Zahabi); weekly grid reconstructed.",
    },
    VechterStijl {
        id: "dj",
        name: "Demetrious Johnson",
        nickname: "Mighty Mouse",
        tagline: "Flow drilling, swim conditioning, double days.",
        philosophy: "The transition king. Two sessions a day in camp: conditioning in the morning, skills at night, with swimming as joint-friendly engine work and endless low-intensity flow drilling to chain striking into takedowns into submissions. Auto-regulation over ego: listen to your body and your coaches.",
        methods: &[
            VechterMethode {
                title: "Swim conditioning",
                detail: "Documented protocol: 3 rounds. Rounds 1 and 3 steady freestyle-breaststroke, round 2 explosive intervals, finish with underwater lengths for breath control.",
            },
            VechterMethode {
                title: "Flow drilling",
                detail: "Continuous relaxed chains: strike to clinch to takedown to ground to stand-up, for long low-intensity rounds. His trademark method.",
            },
            VechterMethode {
                title: "Seven-round sparring",
                detail: "Documented Muay Thai structure: 5x5 min + 2x3 min with coaches pushing pace, then jump rope and a full hour of technique drilling.",
            },
            VechterMethode {
                title: "Auto-regulation",
                detail: "Daily workload adjusted by feel and coach's eye rather than a fixed prescription.",
            },
            VechterMethode {
                title: "Real recovery",
                detail: "Gaming and family time as deliberate mental recovery. Off is off.",
            },
        ],
        week: &[
            VechterDag {
                day: "Mon",
                am: "S&C / conditioning",
                pm: Some("MMA technique + grappling"),
                intensity: "medium",
            },
            VechterDag {
                day: "Tue",
                am: "Swim protocol (3 rounds)",
                pm: Some("Muay Thai sparring 7 rounds + 1 h drilling"),
                intensity: "hard",
            },
            VechterDag {
                day: "Wed",
                am: "Bike / track conditioning",
                pm: Some("Wrestling + positional MMA"),
                intensity: "medium",
            },
            VechterDag {
                day: "Thu",
                am: "Swim or S&C",
                pm: Some("BJJ / submission grappling"),
                intensity: "medium",
            },
            VechterDag {
                day: "Fri",
                am: "Conditioning",
                pm: Some("MMA sparring / flow rounds"),
                intensity: "hard",
            },
            VechterDag {
                day: "Sat",
                am: "Light cardio",
                pm: Some("Flow drilling"),
                intensity: "easy",
            },
            VechterDag {
                day: "Sun",
                am: "Rest (family day)",
                pm: None,
                intensity: "recovery",
            },
        ],
        warning: None,
        sources_note: "Tuesday timeline, swim and sparring structure verified (ONE Championship feature); full week reconstructed.",
    },
    VechterStijl {
        id: "adesanya",
        name: "Israel Adesanya",
        nickname: "The Last Stylebender",
        tagline: "Readiness-gated striking volume, shadowboxing, long runs.",
        philosophy: "City Kickboxing championship-era system: huge technical striking volume with a stable of pro teammates, camps built around one tactical theme (ten straight weeks of in-pocket exchanges before the Pereira rematch), long runs for the base, and intensity gated day-to-day by a readiness tracker instead of a fixed plan.",
        methods: &[
            VechterMethode {
                title: "Readiness-gated sessions",
                detail: "Omega Wave readiness data decides how hard today gets. Train the athlete you are today.",
            },
            VechterMethode {
                title: "Thematic camps",
                detail: "One tactical problem per camp, drilled for the full 10 weeks with sparring built around it.",
            },
            VechterMethode {
                title: "Constant shadowboxing",
                detail: "Self-described unconscious habit: pattern rehearsal and visualization everywhere, all day.",
            },
            VechterMethode {
                title: "Technical sparring volume",
                detail: "High-volume, controlled sparring with elite teammates rather than gym wars.",
            },
            VechterMethode {
                title: "Long runs",
                detail: "Aerobic base from steady roadwork; S&C is supplementary and explosiveness-oriented (jumps, dot drills).",
            },
        ],
        week: &[
            VechterDag {
                day: "Mon",
                am: "Run (aerobic base)",
                pm: Some("Pro session: technical striking + pads"),
                intensity: "medium",
            },
            VechterDag {
                day: "Tue",
                am: "S&C (explosive, readiness-gated)",
                pm: Some("Technical sparring, high volume"),
                intensity: "medium",
            },
            VechterDag {
                day: "Wed",
                am: "Run or recovery",
                pm: Some("Wrestling / MMA rounds"),
                intensity: "medium",
            },
            VechterDag {
                day: "Thu",
                am: "S&C",
                pm: Some("Tactical drilling (camp theme)"),
                intensity: "medium",
            },
            VechterDag {
                day: "Fri",
                am: "Shadowbox / movement",
                pm: Some("Hard sparring"),
                intensity: "hard",
            },
            VechterDag {
                day: "Sat",
                am: "Long run",
                pm: Some("Bag work + mitts"),
                intensity: "medium",
            },
            VechterDag {
                day: "Sun",
                am: "Rest",
                pm: None,
                intensity: "recovery",
            },
        ],
        warning: None,
        sources_note: "CKB era (2019-2023) profiled: coaches, camp themes and readiness tracking verified; published gym routines are aggregator reconstructions.",
    },
    VechterStijl {
        id: "pereira",
        name: "Alex Pereira",
        nickname: "Poatan",
        tagline: "Kickboxing volume, posterior-chain power, 2-a-days.",
        philosophy: "Two sessions a day, six days a week, Sunday off. Kickboxing volume in the morning against rotating fresh partners, technical striking in the afternoon, conditioning circuits at night, and a strength program built almost entirely on explosive posterior-chain work: the engine behind the calf kick and the left hook.",
        methods: &[
            VechterMethode {
                title: "2-a-days, 6 days",
                detail: "AM sparring/bag/grappling + core, PM technical striking, evening conditioning. A third session appears fight week.",
            },
            VechterMethode {
                title: "Posterior-chain power",
                detail: "Trap-bar deadlifts with explosive intent, sled push/pull, RDLs and single-leg RDLs, Nordic curls, heavy med-ball throws.",
            },
            VechterMethode {
                title: "Rotational KO power",
                detail: "Landmine rotations, cable punch simulations, med-ball wall throws: hip rotation under load.",
            },
            VechterMethode {
                title: "Rotating fresh partners",
                detail: "Multiple sparring partners in succession each morning session.",
            },
            VechterMethode {
                title: "Conditioning circuits",
                detail: "Assault-bike sprints, rowing, HIIT circuits of burpees, sprawls, box jumps, battle ropes.",
            },
        ],
        week: &[
            VechterDag {
                day: "Mon",
                am: "Sparring + bag + core",
                pm: Some("Technical striking, then airbike intervals"),
                intensity: "hard",
            },
            VechterDag {
                day: "Tue",
                am: "Grappling / wrestling drills",
                pm: Some("S&C: trap-bar DL, sled, landmine"),
                intensity: "medium",
            },
            VechterDag {
                day: "Wed",
                am: "Sparring",
                pm: Some("Clinch + BJJ, then rowing / HIIT"),
                intensity: "hard",
            },
            VechterDag {
                day: "Thu",
                am: "Bag work + core",
                pm: Some("S&C: RDL, Nordics, med-ball throws"),
                intensity: "medium",
            },
            VechterDag {
                day: "Fri",
                am: "Sparring (multiple partners)",
                pm: Some("Technical striking + conditioning circuit"),
                intensity: "hard",
            },
            VechterDag {
                day: "Sat",
                am: "Grappling",
                pm: Some("Light technique + sauna"),
                intensity: "easy",
            },
            VechterDag {
                day: "Sun",
                am: "Rest",
                pm: None,
                intensity: "recovery",
            },
        ],
        warning: Some(
            "His famously fast sauna weight cuts are professional, supervised and dangerous. Not a feature to copy.",
        ),
        sources_note: "Structure and exercise selection corroborated across video and written sources; set/rep numbers are reconstructions.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn vandaag() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    }

    fn datum(terug: i64) -> NaiveDate {
        vandaag() - TimeDelta::days(terug)
    }

    fn sessie(terug: i64, rpe: u32, minuten: u32) -> Sessie {
        Sessie {
            id: None,
            datum: datum(terug),
            discipline: Discipline::Sparring,
            rpe,
            minuten,
            rondes: None,
            protocol_id: None,
            techniek_ids: Vec::new(),
            notitie: None,
        }
    }

    fn normaal(invoer: Value) -> Result<NormalisatieUitkomst, KernFout> {
        let tijd = vandaag()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_micros();
        FightloopSoort.normaliseer(&invoer, tijd)
    }

    #[test]
    fn foster_en_natuurlijke_tekst() {
        assert_eq!(sessie_belasting(8, 45), 360);
        let u = normaal(json!("sparring 45m rpe 8 5 rondes")).unwrap();
        assert_eq!(u.lading["sessie"]["discipline"], "sparring");
        assert_eq!(u.lading["sessie"]["minuten"], 45);
        assert_eq!(u.lading["sessie"]["rpe"], 8);
        assert_eq!(u.lading["sessie"]["rondes"], 5);
        assert_eq!(u.lading["sessie"]["datum"], "2026-12-08");
        assert_eq!(u.lading["belasting"], 360);
        assert_eq!(u.stand, Stand::Waarde);
        let u = normaal(json!({"tekst":"BJJ 60 minuten RPE: 7", "rpe":5})).unwrap();
        assert_eq!(u.lading["sessie"]["discipline"], "grappling");
        assert_eq!(u.lading["belasting"], 300);
        for fout in [
            "sparring 45m rpe 11",
            "sparring 0 min rpe 8",
            "sparring 4.5m rpe 8",
            "sparring 45m rpe 8,5",
        ] {
            assert!(normaal(json!(fout)).is_err(), "{fout}");
        }
    }

    #[test]
    fn acwr_werkt_pas_vanaf_veertien_dagen_en_signaleert_piek() {
        let recente_sessies = [sessie(0, 8, 60), sessie(13, 5, 24), sessie(-1, 10, 100)];
        let zonder_historie = acwr(&recente_sessies, vandaag());
        assert_eq!(zonder_historie.acuut, 480);
        assert_eq!(zonder_historie.chronisch, 150.0);
        assert_eq!(zonder_historie.verhouding, None);
        assert!(!zonder_historie.piek_waarschuwing);
        let uitslag = acwr(
            &[
                sessie(0, 8, 60),
                sessie(14, 5, 24),
                sessie(27, 4, 10),
                sessie(28, 10, 100),
            ],
            vandaag(),
        );
        assert_eq!(uitslag.acuut, 480);
        assert_eq!(uitslag.chronisch, 160.0);
        assert_eq!(uitslag.verhouding, Some(3.0));
        assert!(uitslag.piek_waarschuwing);
        assert_eq!(acwr(&[sessie(30, 8, 60)], vandaag()).verhouding, None);
        let op_de_grens = acwr(&[sessie(0, 3, 10), sessie(14, 5, 10)], vandaag());
        assert_eq!(op_de_grens.verhouding, Some(1.5));
        assert!(!op_de_grens.piek_waarschuwing);
    }

    #[test]
    fn ramp_telt_unieke_dagen_en_loopt_terug() {
        let mut sessies: Vec<_> = (48..=55).map(|terug| sessie(terug, 6, 30)).collect();
        sessies.extend([
            sessie(55, 6, 30),
            sessie(56, 6, 30),
            sessie(0, 6, 0),
            sessie(-1, 6, 30),
        ]);
        assert_eq!(
            opbouw_ramp(&sessies, vandaag()),
            RampUitkomst {
                dagen: 8,
                niveau: 1,
                schaal: 1.06,
                naar_volgende: Some(8)
            }
        );
        assert_eq!(opbouw_ramp(&sessies[..8], datum(-1)).niveau, 0);
        let sessies: Vec<_> = (0..56).map(|terug| sessie(terug, 6, 30)).collect();
        assert_eq!(
            opbouw_ramp(&sessies, vandaag()),
            RampUitkomst {
                dagen: 56,
                niveau: 6,
                schaal: 1.36,
                naar_volgende: None
            }
        );
    }

    #[test]
    fn weekoverzicht_en_monotonie() {
        let sessies: Vec<_> = (0..7).map(|terug| sessie(terug, 4, 20)).collect();
        let weken = weekoverzicht(&sessies, vandaag(), 2);
        assert_eq!(weken[0].start.to_string(), "2026-11-30");
        assert_eq!(weken[0].belasting, 400);
        assert_eq!(weken[1].start.to_string(), "2026-12-07");
        assert_eq!(weken[1].per_discipline[&Discipline::Sparring], 40);
        let uniform = monotonie(&sessies, vandaag());
        assert!(uniform.waarschuwing);
        assert_eq!(uniform.monotonie, None);
        assert!(!monotonie(&sessies[..1], vandaag()).waarschuwing);
        let bijna_uniform = [sessies, vec![sessie(0, 1, 1)]].concat();
        assert!(monotonie(&bijna_uniform, vandaag()).strain.unwrap() > 0.0);
    }

    #[test]
    fn catalogi_bevatten_alle_brongegevens() {
        let meta = FightloopSoort.meta();
        assert_eq!(meta.id, "fightloop");
        assert_eq!(meta.klasse, KlasseNaam::Eigen);
        assert_eq!(meta.richting, Richting::Gevolg);
        let protocollen = alle_protocollen();
        assert_eq!(
            protocollen.iter().map(|p| p.id).collect::<Vec<_>>(),
            [
                "zone2",
                "hiit4x4",
                "mas3030",
                "tempo",
                "hict",
                "cardiac-power",
                "alactic-power",
                "buffering",
                "sit",
                "bag-hiit",
                "fight-rounds",
                "tabata",
                "strength-a",
                "contrast",
                "home-strength",
                "neck",
                "grip",
                "sprawl-emom",
            ]
        );
        assert!(
            protocollen
                .iter()
                .all(|p| !p.science.is_empty() && p.timer.is_none_or(TimerPreset::geldig))
        );
        assert_eq!(protocol("hiit4x4").unwrap().name, "Norwegian 4×4 intervals");
        assert_eq!(
            protocol("buffering").unwrap().timer,
            Some(TimerPreset::new(12, 48, 18, 10))
        );
        let vechters = alle_vechters();
        assert_eq!(
            vechters.iter().map(|v| v.name).collect::<Vec<_>>(),
            [
                "Khabib Nurmagomedov",
                "Conor McGregor",
                "Georges St-Pierre",
                "Demetrious Johnson",
                "Israel Adesanya",
                "Alex Pereira",
            ]
        );
        assert!(
            vechters
                .iter()
                .all(|v| !v.methods.is_empty() && !v.week.is_empty())
        );
        assert_eq!(vechters[1].week.len(), 5);
        assert!(vechters[5].warning.is_some());
        assert_eq!(
            normaal(json!("protocollen buffering")).unwrap().lading["protocollen"][0]["id"],
            "buffering"
        );
        assert_eq!(
            normaal(json!("vechters Alex Pereira")).unwrap().lading["vechters"][0]["id"],
            "pereira"
        );
    }

    #[test]
    fn weekprogramma_past_dagen_materiaal_en_kampfase_aan() {
        for materiaal in [Materiaal::None, Materiaal::Minimal, Materiaal::Gym] {
            for dagen in 2..=6 {
                for fase in [
                    KampFase::BaseBuild,
                    KampFase::Intensification,
                    KampFase::FightSpecific,
                    KampFase::Taper,
                ] {
                    let week = maak_week(vandaag(), None, fase, materiaal, dagen, &[]).unwrap();
                    assert_eq!(week.len(), 7);
                    assert_eq!(
                        week.iter().filter(|d| !d.blokken.is_empty()).count(),
                        dagen as usize
                    );
                    assert!(week.iter().flat_map(|d| &d.blokken).all(|b| {
                        b.protocol_id
                            .and_then(protocol)
                            .is_none_or(|p| p.equipment <= materiaal)
                    }));
                }
            }
        }
        for (dagen, verwacht) in [
            (7, KampFase::Taper),
            (8, KampFase::FightSpecific),
            (28, KampFase::FightSpecific),
            (29, KampFase::Intensification),
            (56, KampFase::Intensification),
            (57, KampFase::BaseBuild),
            (-2, KampFase::BaseBuild),
        ] {
            assert_eq!(kamp_fase(Some(dagen)), verwacht);
        }
        let taper = normaal(json!({"actie":"programma", "materiaal":"gym", "kamp_fase":"base_build", "vechtdatum":"2026-12-10"})).unwrap();
        assert_eq!(taper.lading["kamp_fase"], "taper");
        assert_eq!(taper.lading["week"][2]["intensiteit"], "wedstrijd");
        assert!(
            taper.lading["week"]
                .as_array()
                .unwrap()
                .iter()
                .all(|dag| dag["intensiteit"] != "zwaar")
        );
        assert!(normaal(json!({"actie":"programma", "dagen_per_week":7})).is_err());
        let basis = normaal(json!("programma none 2 dagen")).unwrap();
        assert_eq!(
            basis.lading["week"][0]["blokken"][0]["titel"],
            "Techniekdrills"
        );
    }

    #[test]
    fn techniek_plant_2_5_en_12_dagen_en_bevordert() {
        for (status, verwacht) in [
            ("learning", "2026-12-07"),
            ("drilling", "2026-12-10"),
            ("fight_ready", "2026-12-17"),
            ("ready", "2026-12-17"),
        ] {
            let u = normaal(json!({"actie":"techniek", "naam":"Guard pass", "status":status, "laatst_gedrild":"2026-12-05"})).unwrap();
            assert_eq!(u.lading["volgende_drill"], verwacht);
        }
        let nieuw = normaal(json!("techniek Guard Pass")).unwrap();
        assert_eq!(nieuw.lading["techniek"]["naam"], "Guard Pass");
        let bijgewerkt = normaal(json!({"actie":"techniek", "naam":"Guard pass", "bevorder":true, "gedrild":true, "aantal_drills":1})).unwrap();
        assert_eq!(bijgewerkt.lading["techniek"]["status"], "drilling");
        assert_eq!(bijgewerkt.lading["techniek"]["aantal_drills"], 2);
        assert_eq!(bijgewerkt.lading["volgende_drill"], "2026-12-13");
        let journaal = normaal(json!({"actie":"techniek", "technieken":[
            {"name":"Newer", "createdAt":"2026-12-07"},
            {"name":"Older", "createdAt":"2026-12-01", "status":"drilling"},
        ]}))
        .unwrap();
        assert_eq!(journaal.lading["planning"][0]["techniek"]["naam"], "Older");
        assert_eq!(journaal.lading["planning"][0]["aan_de_beurt"], true);
    }

    #[test]
    fn kamp_signaleert_weekdaling_en_acute_cut() {
        let grens =
            normaal(json!({"actie":"kamp", "weekdaling_pct":1.5, "acute_cut_pct":5})).unwrap();
        assert_eq!(grens.stand, Stand::Waarde);
        for (week, acuut) in [(1.51, 0.0), (0.0, 5.01)] {
            let u = normaal(json!({"actie":"kamp", "weekdaling_pct":week, "acute_cut_pct":acuut}))
                .unwrap();
            assert_eq!(u.stand, Stand::Gat);
            assert_eq!(u.lading["waarschuwingen"].as_array().unwrap().len(), 1);
        }
        let berekend = normaal(json!({"actie":"kamp", "vechtdatum":"2026-12-15", "huidig_kg":80, "voor_cut_kg":77, "doel_kg":72})).unwrap();
        assert_eq!(berekend.stand, Stand::Gat);
        assert_eq!(berekend.lading["weekdaling_pct"], 3.75);
        assert_eq!(
            berekend.lading["waarschuwingen"].as_array().unwrap().len(),
            2
        );
        let berekende_grens = normaal(json!({"actie":"kamp", "fightDate":"2026-12-15", "huidig_kg":80, "voor_cut_kg":78.8, "doel_kg":74.86})).unwrap();
        assert_eq!(berekende_grens.stand, Stand::Waarde);
    }

    #[test]
    fn ochtendcheck_en_mobiliteit() {
        let u = normaal(json!("check-in slaap 4 frisheid 3 energie 2 stemming 5")).unwrap();
        assert_eq!(u.lading["score"], 70);
        assert!(normaal(json!("check_in slaap 6 frisheid 3 energie 2 stemming 5")).is_err());
        let u = normaal(json!("mobiliteit")).unwrap();
        let totaal: u64 = u.lading["oefeningen"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["seconden"].as_u64().unwrap())
            .sum();
        assert_eq!(totaal, 600);
    }

    #[test]
    fn html_is_lokaal_en_ontsnapt_invoer() {
        let titel = "<img src=x onerror=alert(1)> & \u{2014}";
        let u = normaal(json!({"actie":"timer", "preset":"custom", "work_sec":45, "rest_sec":0, "rounds":2, "prep_sec":0, "titel":titel})).unwrap();
        assert!(u.vrijgeefbare_velden.is_empty());
        let artefact = FightloopSoort
            .uitbrengen(titel, &u.lading, &u.vrijgeefbare_velden)
            .unwrap();
        assert_eq!(artefact.bestandsnaam, "fightloop.html");
        assert_eq!(artefact.mime_type, "text/html");
        assert!(!artefact.telt_voor_weekbudget);
        let html = String::from_utf8(artefact.bytes).unwrap();
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt; &amp; -"));
        assert!(
            html.contains("data-work=\"45\" data-rest=\"0\" data-rounds=\"2\" data-prep=\"0\"")
        );
        assert!(html.contains("textContent"));
        for verboden in ["<img", "innerHTML", "http://", "https://", "\u{2014}"] {
            assert!(!html.contains(verboden));
        }
        let u = normaal(json!("timer mma 5")).unwrap();
        assert_eq!(u.lading["timer"]["rounds"], 5);
        assert_eq!(u.lading["presets"][2]["timer"]["work_sec"], 180);
        let u = normaal(
            json!({"tekst":"striking 45m rpe 8", "notitie":"</dd><script>alert(1)</script>"}),
        )
        .unwrap();
        let html = String::from_utf8(
            FightloopSoort
                .uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden)
                .unwrap()
                .bytes,
        )
        .unwrap();
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn gestructureerde_sessies_behouden_historie_uit_fightloop() {
        let u = normaal(json!({"discipline":"wrestling", "minuten":30, "rpe":8, "id":"nieuw", "sessies":[
            {"id":"bestaand", "date":"2026-11-24", "discipline":"grappling", "minutes":30, "rpe":4},
            {"id":"nieuw", "date":"2026-12-08", "discipline":"wrestling", "minutes":45, "rpe":8},
        ]})).unwrap();
        assert_eq!(u.lading["acwr"]["acuut"], 240);
        assert_eq!(u.lading["ramp"]["dagen"], 2);
        assert_eq!(u.lading["acwr"]["piek_waarschuwing"], true);
    }
}
