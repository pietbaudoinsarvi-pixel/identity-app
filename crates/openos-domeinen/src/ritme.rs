#![forbid(unsafe_code)]
//! Ritme: I Tjing met drie munten, het Amsterdamse dagritme en de Wanneertje-peiling.
//!
//! Alles is echte rekenkunde: de King Wen-tabel is volledig (64 tekens, 6-bit patroon van
//! onder naar boven), een worp geeft begin- en verander-hexagram, en de peiling vervangt
//! eerdere stemmen en rangschikt exact op `(kan desc, misschien desc, slot asc)`.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij, amsterdam_dagblok, amsterdam_dagnaam,
    amsterdam_iso_week, naar_amsterdam_lokaal,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

const SOORT_ID: &str = "ritme";
const MAX_OPTIES: usize = 200;
const MAX_STEMMEN: usize = 5000;

// Trigrammen als 3 bits, bit 0 is de onderste lijn, 1 is yang.
const QIAN: u8 = 0b111; // Hemel
const KUN: u8 = 0b000; // Aarde
const ZHEN: u8 = 0b001; // Donder
const KAN: u8 = 0b010; // Water
const GEN: u8 = 0b100; // Berg
const XUN: u8 = 0b110; // Wind
const LI: u8 = 0b101; // Vuur
const DUI: u8 = 0b011; // Meer

/// Eén teken uit de King Wen-reeks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hexagram {
    pub nummer: u8,
    pub naam: &'static str,
    pub kern: &'static str,
    /// 6 bits, bit 0 is de onderste lijn, 1 is yang.
    pub patroon: u8,
}

const fn hx(nummer: u8, naam: &'static str, kern: &'static str, onder: u8, boven: u8) -> Hexagram {
    Hexagram {
        nummer,
        naam,
        kern,
        patroon: onder | (boven << 3),
    }
}

/// De volledige King Wen-tabel (versie 1), patroon opgebouwd uit onder- en boventrigram.
pub const KING_WEN: [Hexagram; 64] = [
    hx(1, "De Scheppende", "Sterke, onvermoeibare scheppingskracht.", QIAN, QIAN),
    hx(2, "De Ontvangende", "Toegewijd ontvangen en dragen.", KUN, KUN),
    hx(3, "De Aanvangsmoeilijkheid", "Chaos bij het begin vraagt geduld en helpers.", ZHEN, KAN),
    hx(4, "De Jeugdige Dwaasheid", "Wie leert, vraagt zelf om onderricht.", KAN, GEN),
    hx(5, "Het Wachten", "Vertrouwend wachten tot het moment rijp is.", QIAN, KAN),
    hx(6, "Het Twisten", "Ga een conflict niet tot het einde aan.", KAN, QIAN),
    hx(7, "Het Leger", "Discipline onder een goede leiding.", KAN, KUN),
    hx(8, "Het Samenhouden", "Zoek verbinding rond een middelpunt.", KUN, KAN),
    hx(9, "De Temmende Kracht van het Kleine", "Kleine stappen houden het grote in toom.", QIAN, XUN),
    hx(10, "Het Optreden", "Behoedzaam stappen, ook op de staart van de tijger.", DUI, QIAN),
    hx(11, "De Vrede", "Hemel en aarde ontmoeten elkaar.", QIAN, KUN),
    hx(12, "De Stilstand", "Hemel en aarde wijken uiteen; trek je terug.", KUN, QIAN),
    hx(13, "Gemeenschap met Mensen", "Open gemeenschap in het licht.", LI, QIAN),
    hx(14, "Bezit van het Grote", "Overvloed die bescheiden gedragen wordt.", QIAN, LI),
    hx(15, "De Bescheidenheid", "Wat hoog is buigt, wat laag is wordt verheven.", GEN, KUN),
    hx(16, "De Geestdrift", "Enthousiasme dat anderen meebeweegt.", KUN, ZHEN),
    hx(17, "Het Navolgen", "Volg wat de tijd vraagt.", ZHEN, DUI),
    hx(18, "Het Werk aan het Bedorvene", "Herstel wat bedorven is.", XUN, GEN),
    hx(19, "De Toenadering", "Het goede nadert; maak er gebruik van.", DUI, KUN),
    hx(20, "De Beschouwing", "Kijk rustig rond en word zelf gezien.", KUN, XUN),
    hx(21, "Het Doorbijten", "Bijt met helderheid door het obstakel heen.", ZHEN, LI),
    hx(22, "De Bekoorlijkheid", "Vorm en schoonheid op hun plek.", LI, GEN),
    hx(23, "De Versplintering", "Niet handelen terwijl het afbrokkelt.", KUN, GEN),
    hx(24, "De Terugkeer", "Het licht keert terug.", ZHEN, KUN),
    hx(25, "De Onschuld", "Handelen zonder bijbedoeling.", ZHEN, QIAN),
    hx(26, "De Temmende Kracht van het Grote", "Kracht verzamelen en vasthouden.", QIAN, GEN),
    hx(27, "De Mondhoeken", "Let op wat je voedt en wat je zegt.", ZHEN, GEN),
    hx(28, "Het Overwicht van het Grote", "De nokbalk buigt; handel nu.", XUN, DUI),
    hx(29, "Het Afgrondelijke", "Herhaald gevaar; blijf trouw aan je kern.", KAN, KAN),
    hx(30, "Het Zich Hechtende", "Helder licht dat zich ergens aan hecht.", LI, LI),
    hx(31, "De Inwerking", "Wederzijdse aantrekking.", GEN, DUI),
    hx(32, "De Duur", "Volhouden in beweging.", XUN, ZHEN),
    hx(33, "De Terugtocht", "Op tijd terugtrekken is kracht.", GEN, QIAN),
    hx(34, "De Macht van het Grote", "Kracht die juistheid nodig heeft.", QIAN, ZHEN),
    hx(35, "De Vooruitgang", "Snel vooruitgaan in het licht.", KUN, LI),
    hx(36, "Verduistering van het Licht", "Het licht verbergen in een moeilijke tijd.", LI, KUN),
    hx(37, "De Familie", "Ieder op zijn plek in huis.", LI, XUN),
    hx(38, "De Tegenstelling", "In kleine dingen samen, in grote apart.", DUI, LI),
    hx(39, "De Belemmering", "Het obstakel wijst de weg naar binnen.", GEN, KAN),
    hx(40, "De Bevrijding", "De spanning lost op; vergeef en ga door.", KAN, ZHEN),
    hx(41, "De Vermindering", "Minder maakt ruimte.", DUI, GEN),
    hx(42, "De Vermeerdering", "Groei die gedeeld wordt.", ZHEN, XUN),
    hx(43, "De Doorbraak", "Vastberaden de waarheid uitspreken.", QIAN, DUI),
    hx(44, "Het Tegemoetkomen", "Een onverwachte ontmoeting; blijf waakzaam.", XUN, QIAN),
    hx(45, "De Verzameling", "Samenkomen rond een gedeelde kern.", KUN, DUI),
    hx(46, "Het Opdringen", "Gestaag omhoog groeien.", XUN, KUN),
    hx(47, "De Benauwenis", "Uitputting; blijf innerlijk vrij.", KAN, DUI),
    hx(48, "De Waterput", "De bron die iedereen voedt.", XUN, KAN),
    hx(49, "De Omwenteling", "Verandering op het juiste moment.", LI, DUI),
    hx(50, "De Smeltkroes", "Voeding voor het hogere.", XUN, LI),
    hx(51, "Het Opwindende", "De donder schrikt, daarna lach je.", ZHEN, ZHEN),
    hx(52, "Het Stillehouden", "Stil als een berg.", GEN, GEN),
    hx(53, "De Ontwikkeling", "Geleidelijke groei, stap voor stap.", GEN, XUN),
    hx(54, "Het Huwende Meisje", "Ken je plaats in wat je niet kiest.", DUI, ZHEN),
    hx(55, "De Overvloed", "Het hoogtepunt; wees als de middagzon.", LI, ZHEN),
    hx(56, "De Zwerver", "Reizen met lichte bagage.", GEN, LI),
    hx(57, "Het Zachte", "Doordringend als de wind.", XUN, XUN),
    hx(58, "Het Blijmoedige", "Vreugde die gedeeld wordt.", DUI, DUI),
    hx(59, "De Oplossing", "Verstarring lost op.", KAN, XUN),
    hx(60, "De Beperking", "Grenzen die vrij maken.", DUI, KAN),
    hx(61, "Innerlijke Waarheid", "Waarheid die ook het onbereikbare bereikt.", DUI, XUN),
    hx(62, "Het Overwicht van het Kleine", "Kleine dingen goed doen.", GEN, ZHEN),
    hx(63, "Na de Voltooiing", "Het werk is af; blijf alert.", LI, KAN),
    hx(64, "Voor de Voltooiing", "Bijna af, nog niet over het water.", KAN, LI),
];

/// Zoekt het King Wen-teken bij een 6-bit patroon (bit 0 onderaan).
pub fn hexagram_bij_patroon(patroon: u8) -> &'static Hexagram {
    KING_WEN
        .iter()
        .find(|h| h.patroon == patroon & 0b11_1111)
        .expect("de King Wen-tabel dekt alle 64 patronen")
}

/// Uitkomst van een worp van zes lijnen (van onder naar boven).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worp {
    /// Lijnwaarden 6, 7, 8 of 9, van onder naar boven.
    pub lijnen: [u8; 6],
    pub begin: &'static Hexagram,
    pub wordt: Option<&'static Hexagram>,
    /// Posities 1..=6 (van onder) van de veranderende lijnen.
    pub veranderend: Vec<u8>,
}

/// Rekent zes lijnwaarden om naar begin- en verander-hexagram.
/// 6 = oud yin (wordt yang), 7 = jong yang, 8 = jong yin, 9 = oud yang (wordt yin).
pub fn lees_worp(lijnen: [u8; 6]) -> Result<Worp, String> {
    let mut begin = 0u8;
    let mut wordt = 0u8;
    let mut veranderend = Vec::new();
    for (i, &l) in lijnen.iter().enumerate() {
        let (yang_nu, yang_straks) = match l {
            6 => (false, true),
            7 => (true, true),
            8 => (false, false),
            9 => (true, false),
            _ => return Err(format!("lijn {} heeft waarde {l}; alleen 6 tot en met 9 kan", i + 1)),
        };
        if yang_nu {
            begin |= 1 << i;
        }
        if yang_straks {
            wordt |= 1 << i;
        }
        if yang_nu != yang_straks {
            veranderend.push(i as u8 + 1);
        }
    }
    Ok(Worp {
        lijnen,
        begin: hexagram_bij_patroon(begin),
        wordt: (begin != wordt).then(|| hexagram_bij_patroon(wordt)),
        veranderend,
    })
}

/// Telt drie munten (2 = kop/yin-zijde, 3 = munt/yang-zijde) per lijn op.
pub fn lijnen_uit_munten(munten: &[[u8; 3]; 6]) -> Result<[u8; 6], String> {
    let mut lijnen = [0u8; 6];
    for (i, worp) in munten.iter().enumerate() {
        for &m in worp {
            if m != 2 && m != 3 {
                return Err(format!("munt in worp {} is {m}; een munt telt 2 of 3", i + 1));
            }
        }
        lijnen[i] = worp.iter().sum();
    }
    Ok(lijnen)
}

/// Afleidbare worp uit een zaadtekst: elke munt is een bit uit SHA-256(zaad).
pub fn munten_uit_zaad(zaad: &str) -> [[u8; 3]; 6] {
    let digest = Sha256::digest(format!("openos-ritme-worp-v1:{zaad}").as_bytes());
    let mut munten = [[0u8; 3]; 6];
    for (i, worp) in munten.iter_mut().enumerate() {
        for (j, m) in worp.iter_mut().enumerate() {
            let bit = i * 3 + j;
            *m = if (digest[bit / 8] >> (bit % 8)) & 1 == 1 { 3 } else { 2 };
        }
    }
    munten
}

/// Eén geldige keuze in de Wanneertje-peiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Keuze {
    Kan,
    Misschien,
    Nee,
}

impl Keuze {
    fn lees(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "kan" | "ja" => Some(Keuze::Kan),
            "misschien" => Some(Keuze::Misschien),
            "nee" => Some(Keuze::Nee),
            _ => None,
        }
    }
}

/// Geteld slot in de peiling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotTelling {
    pub slot: String,
    pub kan: usize,
    pub misschien: usize,
    pub nee: usize,
    pub wie_kan: Vec<String>,
}

/// Uitkomst van de Wanneertje-peiling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peiling {
    pub rangorde: Vec<SlotTelling>,
    pub deelnemers: usize,
    pub vervangen: usize,
}

/// Telt stemmen: een latere stem van dezelfde deelnemer voor hetzelfde slot vervangt de eerdere.
/// Rangorde: meeste `kan`, dan meeste `misschien`, dan slot-ID oplopend.
pub fn tel_peiling(opties: &[String], stemmen: &[(String, String, Keuze)]) -> Peiling {
    // (deelnemer-sleutel, slot) -> (weergavenaam, keuze)
    let mut laatste: BTreeMap<(String, String), (String, Keuze)> = BTreeMap::new();
    let mut vervangen = 0;
    for (deelnemer, slot, keuze) in stemmen {
        let sleutel = (deelnemer.trim().to_lowercase(), slot.clone());
        let naam = deelnemer.trim().to_string();
        if laatste.insert(sleutel, (naam, *keuze)).is_some() {
            vervangen += 1;
        }
    }
    let deelnemers = laatste
        .keys()
        .map(|(d, _)| d.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let mut rangorde: Vec<SlotTelling> = opties
        .iter()
        .map(|slot| {
            let mut t = SlotTelling {
                slot: slot.clone(),
                kan: 0,
                misschien: 0,
                nee: 0,
                wie_kan: Vec::new(),
            };
            for ((_, s), (naam, keuze)) in &laatste {
                if s != slot {
                    continue;
                }
                match keuze {
                    Keuze::Kan => {
                        t.kan += 1;
                        t.wie_kan.push(naam.clone());
                    }
                    Keuze::Misschien => t.misschien += 1,
                    Keuze::Nee => t.nee += 1,
                }
            }
            t
        })
        .collect();
    rangorde.sort_by(|a, b| {
        b.kan
            .cmp(&a.kan)
            .then(b.misschien.cmp(&a.misschien))
            .then(a.slot.cmp(&b.slot))
    });
    Peiling {
        rangorde,
        deelnemers,
        vervangen,
    }
}

static LOSSE_LIJN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[6-9]\b").expect("geldige regex"));

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

fn als_object(invoer: &Value) -> Result<Map<String, Value>, KernFout> {
    match invoer {
        Value::Object(m) => Ok(m.clone()),
        Value::String(s) => {
            let mut m = Map::new();
            m.insert("tekst".into(), Value::String(s.clone()));
            Ok(m)
        }
        _ => Err(fout("invoer moet een object of een losse tekst zijn")),
    }
}

fn tekst_veld<'a>(obj: &'a Map<String, Value>, sleutel: &str) -> Result<Option<&'a str>, KernFout> {
    match obj.get(sleutel) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(fout(format!("{sleutel} moet een tekenreeks zijn"))),
    }
}

fn dagblok_label(blok: &str) -> &'static str {
    match blok {
        "ochtendstilte" => "ochtendstilte (05:00 tot 09:00)",
        "diep_maken" => "diep maken (09:00 tot 13:00)",
        "buiten_en_gesprek" => "buiten en gesprek (13:00 tot 18:00)",
        "avond_klank_en_spel" => "avond, klank en spel (18:00 tot 22:00)",
        _ => "nacht en droom (22:00 tot 05:00)",
    }
}

fn lees_worp_invoer(obj: &Map<String, Value>, tekst: Option<&str>) -> Result<Option<(Worp, String)>, KernFout> {
    if let Some(v) = obj.get("munten").filter(|v| !v.is_null()) {
        let rijen = v
            .as_array()
            .filter(|a| a.len() == 6)
            .ok_or_else(|| fout("munten moet zes worpen van drie munten zijn"))?;
        let mut munten = [[0u8; 3]; 6];
        for (i, rij) in rijen.iter().enumerate() {
            let r = rij
                .as_array()
                .filter(|a| a.len() == 3)
                .ok_or_else(|| fout(format!("worp {} moet precies drie munten hebben", i + 1)))?;
            for (j, m) in r.iter().enumerate() {
                munten[i][j] = m
                    .as_u64()
                    .and_then(|x| u8::try_from(x).ok())
                    .ok_or_else(|| fout("elke munt telt 2 of 3"))?;
            }
        }
        let lijnen = lijnen_uit_munten(&munten).map_err(fout)?;
        return Ok(Some((lees_worp(lijnen).map_err(fout)?, "drie munten".into())));
    }
    if let Some(v) = obj.get("lijnen").filter(|v| !v.is_null()) {
        let a = v
            .as_array()
            .filter(|a| a.len() == 6)
            .ok_or_else(|| fout("lijnen moet zes waarden van 6 tot en met 9 zijn"))?;
        let mut lijnen = [0u8; 6];
        for (i, l) in a.iter().enumerate() {
            lijnen[i] = l
                .as_u64()
                .and_then(|x| u8::try_from(x).ok())
                .ok_or_else(|| fout("elke lijn is 6, 7, 8 of 9"))?;
        }
        return Ok(Some((lees_worp(lijnen).map_err(fout)?, "zes lijnen".into())));
    }
    if let Some(zaad) = tekst_veld(obj, "werp_zaad")? {
        let lijnen = lijnen_uit_munten(&munten_uit_zaad(zaad)).map_err(fout)?;
        return Ok(Some((
            lees_worp(lijnen).map_err(fout)?,
            "drie munten, afgeleid uit zaad (SHA-256)".into(),
        )));
    }
    if let Some(t) = tekst {
        let gevonden: Vec<u8> = LOSSE_LIJN_RE
            .find_iter(t)
            .filter_map(|m| m.as_str().parse().ok())
            .collect();
        if gevonden.len() == 6 {
            let mut lijnen = [0u8; 6];
            lijnen.copy_from_slice(&gevonden);
            return Ok(Some((lees_worp(lijnen).map_err(fout)?, "zes lijnen uit tekst".into())));
        }
    }
    Ok(None)
}

fn lees_peiling(obj: &Map<String, Value>) -> Result<Option<Peiling>, KernFout> {
    let Some(opties_v) = obj.get("opties").filter(|v| !v.is_null()) else {
        if obj.get("stemmen").is_some_and(|v| !v.is_null()) {
            return Err(fout("stemmen zonder opties: geef eerst de slots op"));
        }
        return Ok(None);
    };
    let lijst = opties_v
        .as_array()
        .ok_or_else(|| fout("opties moet een lijst met slot-ID's zijn"))?;
    if lijst.is_empty() || lijst.len() > MAX_OPTIES {
        return Err(fout(format!("een peiling heeft 1 tot {MAX_OPTIES} opties")));
    }
    let mut opties: Vec<String> = Vec::with_capacity(lijst.len());
    for o in lijst {
        let s = o
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| fout("elk slot-ID is een niet-lege tekst"))?;
        if opties.iter().any(|x| x == s) {
            return Err(fout(format!("slot {s} staat dubbel in de opties")));
        }
        opties.push(s.to_string());
    }
    let mut stemmen = Vec::new();
    if let Some(sv) = obj.get("stemmen").filter(|v| !v.is_null()) {
        let a = sv.as_array().ok_or_else(|| fout("stemmen moet een lijst zijn"))?;
        if a.len() > MAX_STEMMEN {
            return Err(fout(format!("hoogstens {MAX_STEMMEN} stemmen")));
        }
        for (i, s) in a.iter().enumerate() {
            let veld = |k: &str| {
                s.get(k)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .ok_or_else(|| fout(format!("stem {} mist {k}", i + 1)))
            };
            let deelnemer = veld("deelnemer")?;
            let slot = veld("slot")?;
            if !opties.iter().any(|o| o == slot) {
                return Err(fout(format!("stem {} noemt onbekend slot {slot}", i + 1)));
            }
            let keuze_tekst = veld("keuze")?;
            let keuze = Keuze::lees(keuze_tekst).ok_or_else(|| {
                fout(format!(
                    "stem {} heeft keuze {keuze_tekst}; kies kan, misschien of nee",
                    i + 1
                ))
            })?;
            stemmen.push((deelnemer.to_string(), slot.to_string(), keuze));
        }
    }
    Ok(Some(tel_peiling(&opties, &stemmen)))
}

fn hexagram_json(h: &Hexagram) -> Value {
    json!({
        "nummer": h.nummer,
        "naam": h.naam,
        "kern": h.kern,
        "patroon": format!("{:06b}", h.patroon).chars().rev().collect::<String>(),
    })
}

/// Tekent een hexagram van boven naar beneden; veranderende lijnen krijgen een teken.
fn teken_hexagram(lijnen: &[u8]) -> String {
    let mut s = String::new();
    for l in lijnen.iter().rev() {
        let (lijn, merk) = match l {
            6 => ("━━━   ━━━", " x"),
            7 => ("━━━━━━━━━", ""),
            8 => ("━━━   ━━━", ""),
            _ => ("━━━━━━━━━", " o"),
        };
        let _ = writeln!(s, "    {lijn}{merk}");
    }
    s
}

pub struct RitmeSoort;

impl Soort for RitmeSoort {
    fn meta(&self) -> SoortMeta {
        let veld = |sleutel: &str, label: &str, soort, voorbeeld: &str| VeldSchema {
            sleutel: sleutel.into(),
            label: label.into(),
            soort,
            verplicht: false,
            voorbeeld: voorbeeld.into(),
        };
        SoortMeta {
            id: SOORT_ID.into(),
            naam: "Ritme".into(),
            korte_zin: "I Tjing-worp, Amsterdams dagritme en een Wanneertje-peiling.".into(),
            richting: Richting::Gevolg,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![
                veld("titel", "Titel", VeldType::Tekst, "Ritme van vandaag"),
                veld("munten", "Zes worpen van drie munten (2 of 3)", VeldType::Json, "[[2,2,2],[2,2,2],[2,2,2],[2,2,2],[2,2,2],[2,2,2]]"),
                veld("werp_zaad", "Of: worp uit zaadtekst", VeldType::Tekst, "vraag van vanochtend"),
                veld("opties", "Wanneertje: slots", VeldType::Lijst, "[\"di-10\", \"wo-14\"]"),
                veld("stemmen", "Wanneertje: stemmen", VeldType::Json, "[{\"deelnemer\":\"Piet\",\"slot\":\"di-10\",\"keuze\":\"kan\"}]"),
                veld("moment_us", "Moment (UTC, microseconden)", VeldType::Getal, ""),
                veld("tekst", "Of in woorden", VeldType::LangeTekst, "worp 6 6 6 6 6 6"),
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let obj = als_object(&invoer.clone())?;
        let tekst = tekst_veld(&obj, "tekst")?;
        let moment = match obj.get("moment_us") {
            None | Some(Value::Null) => tijd_us,
            Some(v) => v.as_i64().ok_or_else(|| fout("moment_us moet een geheel getal zijn"))?,
        };

        // Dagritme.
        let lokaal = naar_amsterdam_lokaal(moment);
        let dagblok = amsterdam_dagblok(moment);
        let dagnaam = amsterdam_dagnaam(moment);
        let week = amsterdam_iso_week(moment).sleutel();
        let datum = lokaal.format("%Y-%m-%d").to_string();
        let klok = lokaal.format("%H:%M").to_string();

        let worp = lees_worp_invoer(&obj, tekst)?;
        let peiling = lees_peiling(&obj)?;

        let titel = match tekst_veld(&obj, "titel")?.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => t.chars().take(200).collect(),
            None => format!("Ritme van {dagnaam} {datum}"),
        };

        let mut rijen = vec![
            WeergaveRij {
                sleutel: "Moment".into(),
                waarde: format!("{dagnaam} {datum} {klok}, week {week}"),
                stand: Stand::Waarde,
            },
            WeergaveRij {
                sleutel: "Dagblok".into(),
                waarde: dagblok_label(dagblok).into(),
                stand: Stand::Waarde,
            },
        ];
        let mut zoek = vec![
            "ritme".to_string(),
            titel.clone(),
            dagnaam.to_string(),
            dagblok.replace('_', " "),
        ];
        let mut delen = vec![format!("{dagnaam} {klok}: {}", dagblok_label(dagblok))];
        let mut stand = Stand::Waarde;
        let mut gat_ernst = 0.0f32;

        let worp_json = worp.as_ref().map(|(w, bron)| {
            let lijn = match &w.wordt {
                Some(n) => format!(
                    "{} ({}) -> {} ({})",
                    w.begin.nummer, w.begin.naam, n.nummer, n.naam
                ),
                None => format!("{} ({}), zonder veranderende lijnen", w.begin.nummer, w.begin.naam),
            };
            rijen.push(WeergaveRij {
                sleutel: "I Tjing".into(),
                waarde: lijn.clone(),
                stand: Stand::Waarde,
            });
            zoek.push(w.begin.naam.to_string());
            if let Some(n) = &w.wordt {
                zoek.push(n.naam.to_string());
            }
            delen.push(format!("worp {lijn}"));
            json!({
                "bron": bron,
                "lijnen": w.lijnen,
                "begin": hexagram_json(w.begin),
                "wordt": w.wordt.map(hexagram_json),
                "veranderend": w.veranderend,
                "lezing": lijn,
            })
        });

        let peiling_json = peiling.as_ref().map(|p| {
            let beste = p.rangorde.first();
            match beste {
                Some(b) if b.kan > 0 => {
                    rijen.push(WeergaveRij {
                        sleutel: "Wanneertje".into(),
                        waarde: format!(
                            "{} wint met {} kan en {} misschien",
                            b.slot, b.kan, b.misschien
                        ),
                        stand: Stand::Waarde,
                    });
                    delen.push(format!("beste moment {}", b.slot));
                }
                _ => {
                    stand = Stand::Gat;
                    gat_ernst = 0.5;
                    rijen.push(WeergaveRij {
                        sleutel: "Wanneertje".into(),
                        waarde: "nog geen enkel slot waarop iemand kan".into(),
                        stand: Stand::Gat,
                    });
                    delen.push("nog geen moment waarop iemand kan".into());
                }
            }
            for t in &p.rangorde {
                zoek.push(t.slot.clone());
            }
            json!({
                "deelnemers": p.deelnemers,
                "vervangen_stemmen": p.vervangen,
                "beste": beste.filter(|b| b.kan > 0).map(|b| b.slot.clone()),
                "rangorde": p.rangorde.iter().map(|t| json!({
                    "slot": t.slot,
                    "kan": t.kan,
                    "misschien": t.misschien,
                    "nee": t.nee,
                    "wie_kan": t.wie_kan,
                })).collect::<Vec<_>>(),
            })
        });

        let lading = json!({
            "versie": 1,
            "titel": titel,
            "dagritme": {
                "moment_us": moment,
                "datum": datum,
                "klok": klok,
                "dagnaam": dagnaam,
                "dagblok": dagblok,
                "dagblok_label": dagblok_label(dagblok),
                "iso_week": week,
            },
            "worp": worp_json,
            "peiling": peiling_json,
            "notitie": tekst,
        });

        let mut vrij = BTreeMap::new();
        vrij.insert("titel".into(), Value::String(titel.clone()));
        if let Some(p) = &peiling {
            // Alleen het gekozen slot, geen namen of losse stemmen.
            if let Some(b) = p.rangorde.first().filter(|b| b.kan > 0) {
                vrij.insert("beste_moment".into(), Value::String(b.slot.clone()));
            }
        }

        Ok(NormalisatieUitkomst {
            titel,
            stand,
            lading,
            zoektekst: zoek.join(" "),
            samenvatting: format!("{}.", delen.join("; ")),
            levende_kleur: None,
            gat_ernst,
            vrijgeefbare_velden: vrij,
            weergave_rijen: rijen,
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let dag = lading
            .get("dagritme")
            .filter(|d| d.is_object())
            .ok_or_else(|| KernFout::UitbrengGeweigerd("lading mist het dagritme".into()))?;
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let mut md = String::new();
        let _ = writeln!(md, "# {titel}\n");
        let _ = writeln!(md, "## Dagritme in Amsterdam\n");
        let _ = writeln!(
            md,
            "- Moment: {} {} om {} (week {})",
            s(dag, "dagnaam"),
            s(dag, "datum"),
            s(dag, "klok"),
            s(dag, "iso_week")
        );
        let _ = writeln!(md, "- Dagblok: {}\n", s(dag, "dagblok_label"));

        if let Some(w) = lading.get("worp").filter(|w| w.is_object()) {
            let lijnen: Vec<u8> = w
                .get("lijnen")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|v| v as u8)).collect())
                .unwrap_or_default();
            let _ = writeln!(md, "## I Tjing\n");
            let _ = writeln!(
                md,
                "Worp ({}), van onder naar boven: {}\n",
                s(w, "bron"),
                lijnen.iter().map(u8::to_string).collect::<Vec<_>>().join(" ")
            );
            let _ = writeln!(md, "```\n{}```\n", teken_hexagram(&lijnen));
            let b = &w["begin"];
            let _ = writeln!(
                md,
                "- Begin: **{} {}**. {}",
                b["nummer"],
                s(b, "naam"),
                s(b, "kern")
            );
            let veranderend: Vec<String> = w
                .get("veranderend")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|x| x.to_string()).collect())
                .unwrap_or_default();
            match w.get("wordt").filter(|x| x.is_object()) {
                Some(n) => {
                    let _ = writeln!(md, "- Veranderende lijnen: {}", veranderend.join(", "));
                    let _ = writeln!(
                        md,
                        "- Wordt: **{} {}**. {}\n",
                        n["nummer"],
                        s(n, "naam"),
                        s(n, "kern")
                    );
                }
                None => {
                    let _ = writeln!(md, "- Geen veranderende lijnen: het teken staat stil.\n");
                }
            }
        }

        if let Some(p) = lading.get("peiling").filter(|p| p.is_object()) {
            let _ = writeln!(md, "## Wanneertje\n");
            let _ = writeln!(md, "| Plek | Slot | Kan | Misschien | Nee | Wie kan |");
            let _ = writeln!(md, "|---:|---|---:|---:|---:|---|");
            for (i, t) in p["rangorde"].as_array().into_iter().flatten().enumerate() {
                let wie: Vec<&str> = t["wie_kan"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let _ = writeln!(
                    md,
                    "| {} | {} | {} | {} | {} | {} |",
                    i + 1,
                    s(t, "slot"),
                    t["kan"],
                    t["misschien"],
                    t["nee"],
                    wie.join(", ")
                );
            }
            let _ = writeln!(md);
            match p.get("beste").and_then(Value::as_str) {
                Some(b) => {
                    let _ = writeln!(md, "Beste moment: **{b}**.");
                }
                None => {
                    let _ = writeln!(md, "Er is nog geen slot waarop iemand kan.");
                }
            }
            let _ = writeln!(
                md,
                "\n{} deelnemers; {} eerdere stemmen vervangen door een nieuwere.",
                p["deelnemers"], p["vervangen_stemmen"]
            );
        }

        Ok(UitbrengResultaat {
            bestandsnaam: "ritme.md".into(),
            mime_type: "text/markdown".into(),
            samenvatting: format!("Ritmeblad voor {}", s(dag, "datum")),
            bytes: md.into_bytes(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    // Maandag 7 december 2026, 09:30 UTC = 10:30 CET.
    const MAANDAG_10_30: i64 = 1_796_635_800_000_000;

    fn spiegel(p: u8) -> u8 {
        (0..6).fold(0, |acc, i| acc | (((p >> i) & 1) << (5 - i)))
    }

    #[test]
    fn king_wen_dekt_alle_64_patronen_precies_een_keer() {
        let patronen: BTreeSet<u8> = KING_WEN.iter().map(|h| h.patroon).collect();
        assert_eq!(patronen.len(), 64);
        for (i, h) in KING_WEN.iter().enumerate() {
            assert_eq!(h.nummer as usize, i + 1);
            assert!(h.patroon < 64);
            assert!(!h.kern.is_empty());
        }
        assert_eq!(KING_WEN[0].patroon, 0b111111);
        assert_eq!(KING_WEN[1].patroon, 0);
        // 11 De Vrede: Hemel onder, Aarde boven.
        assert_eq!(KING_WEN[10].patroon, 0b000111);
    }

    #[test]
    fn king_wen_paren_zijn_omkering_of_complement() {
        // Elk even teken is het vorige op zijn kop, of het complement als dat symmetrisch is.
        for k in (0..64).step_by(2) {
            let a = KING_WEN[k].patroon;
            let b = KING_WEN[k + 1].patroon;
            let verwacht = if spiegel(a) == a { !a & 0b11_1111 } else { spiegel(a) };
            assert_eq!(b, verwacht, "paar {} en {}", k + 1, k + 2);
        }
    }

    #[test]
    fn zes_zessen_geeft_2_naar_1() {
        let u = RitmeSoort
            .normaliseer(
                &json!({"munten": [[2,2,2],[2,2,2],[2,2,2],[2,2,2],[2,2,2],[2,2,2]]}),
                MAANDAG_10_30,
            )
            .unwrap();
        let w = &u.lading["worp"];
        assert_eq!(w["begin"]["nummer"], 2);
        assert_eq!(w["begin"]["naam"], "De Ontvangende");
        assert_eq!(w["wordt"]["nummer"], 1);
        assert_eq!(w["wordt"]["naam"], "De Scheppende");
        assert_eq!(w["veranderend"], json!([1, 2, 3, 4, 5, 6]));
        assert_eq!(w["lezing"], "2 (De Ontvangende) -> 1 (De Scheppende)");
    }

    #[test]
    fn worp_rekent_lijnen_van_onder_naar_boven() {
        // Onder 9 (oud yang), dan jong yin, de rest jong yang: 44 wordt 1.
        let w = lees_worp([8, 7, 7, 7, 7, 7]).unwrap();
        assert_eq!(w.begin.nummer, 44);
        assert!(w.wordt.is_none());
        let w = lees_worp([9, 7, 7, 8, 8, 8]).unwrap();
        assert_eq!(w.begin.nummer, 11);
        assert_eq!(w.wordt.unwrap().nummer, 46);
        assert_eq!(w.veranderend, vec![1]);
        assert!(lees_worp([5, 7, 7, 7, 7, 7]).is_err());
        assert!(lijnen_uit_munten(&[[2, 2, 4]; 6]).is_err());
    }

    #[test]
    fn zaadworp_is_reproduceerbaar() {
        assert_eq!(munten_uit_zaad("vraag"), munten_uit_zaad("vraag"));
        let a = RitmeSoort.normaliseer(&json!({"werp_zaad": "vraag"}), 0).unwrap();
        let b = RitmeSoort.normaliseer(&json!({"werp_zaad": "vraag"}), 0).unwrap();
        assert_eq!(a.lading["worp"], b.lading["worp"]);
    }

    #[test]
    fn dagritme_volgt_amsterdam() {
        let u = RitmeSoort.normaliseer(&json!({}), MAANDAG_10_30).unwrap();
        let d = &u.lading["dagritme"];
        assert_eq!(d["dagnaam"], "maandag");
        assert_eq!(d["klok"], "10:30");
        assert_eq!(d["dagblok"], "diep_maken");
        assert_eq!(d["iso_week"], "2026-W50");
        assert_eq!(u.titel, "Ritme van maandag 2026-12-07");
        assert_eq!(u.stand, Stand::Waarde);
    }

    #[test]
    fn wanneertje_vervangt_stem_en_rangschikt_exact() {
        let u = RitmeSoort
            .normaliseer(
                &json!({
                    "opties": ["wo-14", "di-10", "do-09"],
                    "stemmen": [
                        {"deelnemer": "Piet", "slot": "wo-14", "keuze": "kan"},
                        {"deelnemer": "Anna", "slot": "wo-14", "keuze": "kan"},
                        {"deelnemer": "Anna", "slot": "di-10", "keuze": "kan"},
                        {"deelnemer": "Piet", "slot": "di-10", "keuze": "misschien"},
                        {"deelnemer": "Bas", "slot": "di-10", "keuze": "kan"},
                        {"deelnemer": "Bas", "slot": "do-09", "keuze": "misschien"},
                        // Piet bedenkt zich: zijn eerdere stem voor wo-14 vervalt.
                        {"deelnemer": "piet ", "slot": "wo-14", "keuze": "nee"},
                    ]
                }),
                MAANDAG_10_30,
            )
            .unwrap();
        let p = &u.lading["peiling"];
        assert_eq!(p["vervangen_stemmen"], 1);
        assert_eq!(p["deelnemers"], 3);
        let r = p["rangorde"].as_array().unwrap();
        // di-10: 2 kan, 1 misschien; wo-14: 1 kan; do-09: 0 kan, 1 misschien.
        assert_eq!(r[0]["slot"], "di-10");
        assert_eq!(r[0]["kan"], 2);
        assert_eq!(r[0]["misschien"], 1);
        assert_eq!(r[1]["slot"], "wo-14");
        assert_eq!(r[1]["kan"], 1);
        assert_eq!(r[1]["nee"], 1);
        assert_eq!(r[2]["slot"], "do-09");
        assert_eq!(p["beste"], "di-10");
        assert_eq!(u.vrijgeefbare_velden["beste_moment"], "di-10");
    }

    #[test]
    fn wanneertje_gelijkspel_valt_op_slot_id() {
        let p = tel_peiling(
            &["b".into(), "a".into(), "c".into()],
            &[
                ("X".into(), "b".into(), Keuze::Kan),
                ("X".into(), "a".into(), Keuze::Kan),
                ("Y".into(), "c".into(), Keuze::Kan),
                ("Y".into(), "c".into(), Keuze::Misschien),
            ],
        );
        let volgorde: Vec<&str> = p.rangorde.iter().map(|t| t.slot.as_str()).collect();
        assert_eq!(volgorde, vec!["a", "b", "c"]);
    }

    #[test]
    fn peiling_zonder_kan_is_een_gat() {
        let u = RitmeSoort
            .normaliseer(
                &json!({"opties": ["a"], "stemmen": [{"deelnemer": "X", "slot": "a", "keuze": "nee"}]}),
                0,
            )
            .unwrap();
        assert_eq!(u.stand, Stand::Gat);
    }

    #[test]
    fn ongeldige_peiling_wordt_geweigerd() {
        for slecht in [
            json!({"opties": ["a"], "stemmen": [{"deelnemer": "X", "slot": "z", "keuze": "kan"}]}),
            json!({"opties": ["a"], "stemmen": [{"deelnemer": "X", "slot": "a", "keuze": "graag"}]}),
            json!({"opties": ["a", "a"]}),
            json!({"stemmen": []}),
            json!({"munten": [[2,2,2]]}),
        ] {
            assert!(matches!(
                RitmeSoort.normaliseer(&slecht, 0),
                Err(KernFout::OngeldigeInvoer { .. })
            ));
        }
    }

    #[test]
    fn tekst_met_zes_lijnen_en_ritmeblad() {
        let s = RitmeSoort;
        let u = s.normaliseer(&json!("worp 6 6 6 6 6 6"), MAANDAG_10_30).unwrap();
        assert_eq!(u.lading["worp"]["wordt"]["nummer"], 1);
        let r = s.uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden).unwrap();
        assert_eq!(r.bestandsnaam, "ritme.md");
        assert_eq!(r.mime_type, "text/markdown");
        assert!(!r.telt_voor_weekbudget);
        let md = String::from_utf8(r.bytes).unwrap();
        assert!(md.contains("**2 De Ontvangende**"));
        assert!(md.contains("**1 De Scheppende**"));
        assert!(md.contains("diep maken"));
        assert!(!md.contains('\u{2014}') && !md.contains('\u{2013}'));
    }

    #[test]
    fn meta_klopt() {
        let m = RitmeSoort.meta();
        assert_eq!(m.id, "ritme");
        assert_eq!(m.richting, Richting::Gevolg);
        assert_eq!(m.klasse, KlasseNaam::Eigen);
    }
}
