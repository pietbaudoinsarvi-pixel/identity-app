#![forbid(unsafe_code)]
//! Nada: rein gestemde klank, volledig in Rust gesynthetiseerd.
//!
//! Elke toon is een exacte breuk boven Sa (`f = sa_hz * teller / noemer`) uit de
//! versievaste tabel van 22 shruti's. `uitbrengen()` schrijft een echte, beluisterbare
//! 16-bit PCM mono 44100 Hz RIFF/WAVE, met desgewenst een rein gestemde tanpura eronder.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, STANDAARD_SA_HZ, Soort, SoortMeta,
    Stand, UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

const SOORT_ID: &str = "nada";
const LEVENDE_KLEUR: &str = "#e5b567";

/// Samplefrequentie van elke uitgebrachte klank.
pub const SAMPLEFREQUENTIE: u32 = 44_100;
const NYQUIST_HZ: f64 = SAMPLEFREQUENTIE as f64 / 2.0;
pub const STANDAARD_DUUR_MS: u32 = 1500;
pub const MIN_DUUR_MS: u32 = 100;
pub const MAX_DUUR_MS: u32 = 6000;
const MIN_SA_HZ: f64 = 30.0;
const MAX_SA_HZ: f64 = 1000.0;
const MIN_TOON_HZ: f64 = 20.0;
const MAX_TOON_HZ: f64 = 16_000.0;
const MAX_TONEN: usize = 32;
/// Aanzet van elke toon en elke tanpurasnaar.
const AANZET_S: f64 = 0.008;

/// Versievaste tabel van de 22 shruti's als exacte breuken boven Sa (versie 1).
pub const SHRUTI_TABEL: [(&str, u32, u32); 22] = [
    ("Sa", 1, 1),
    ("Re ati-komal", 256, 243),
    ("Re komal", 16, 15),
    ("Re shuddha", 10, 9),
    ("Re tivra", 9, 8),
    ("Ga ati-komal", 32, 27),
    ("Ga komal", 6, 5),
    ("Ga shuddha", 5, 4),
    ("Ga tivra", 81, 64),
    ("Ma shuddha", 4, 3),
    ("Ma ekashruti", 27, 20),
    ("Ma tivra", 45, 32),
    ("Ma tivratara", 729, 512),
    ("Pa", 3, 2),
    ("Dha ati-komal", 128, 81),
    ("Dha komal", 8, 5),
    ("Dha shuddha", 5, 3),
    ("Dha tivra", 27, 16),
    ("Ni ati-komal", 16, 9),
    ("Ni komal", 9, 5),
    ("Ni shuddha", 15, 8),
    ("Ni tivra", 243, 128),
];

/// De vier snaren van de rein gestemde tanpura: Pa onder Sa, twee keer Sa op 0 cent, Kharaj Sa.
pub const TANPURA_SNAREN: [(&str, u32, u32); 4] = [
    ("Pa mandra", 3, 4),
    ("Sa", 1, 1),
    ("Sa", 1, 1),
    ("Kharaj Sa", 1, 2),
];

/// Kleine, versievaste raga-tabel (aaroha als shruti-indices) voor losse tekstinvoer.
const RAGA_TABEL: [(&str, &[usize]); 6] = [
    ("yaman", &[0, 4, 7, 11, 13, 16, 20]),
    ("bhupali", &[0, 4, 7, 13, 16]),
    ("bhairav", &[0, 1, 7, 9, 13, 14, 20]),
    ("kafi", &[0, 4, 6, 9, 13, 16, 19]),
    ("bilawal", &[0, 4, 7, 9, 13, 16, 20]),
    ("durga", &[0, 4, 9, 13, 16]),
];

static HZ_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*hz\b").expect("geldige regex"));
static BREUK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\d{1,4})\s*/\s*(\d{1,4})\b").expect("geldige regex"));
static MS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(\d{1,6})\s*ms\b").expect("geldige regex"));

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

fn ggd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { ggd(b, a % b) }
}

fn rond(x: f64, decimalen: i32) -> f64 {
    let f = 10f64.powi(decimalen);
    (x * f).round() / f
}

/// Eén klinkende toon met zijn exacte verhouding boven Sa.
#[derive(Debug, Clone, PartialEq)]
pub struct Toon {
    pub naam: String,
    pub shruti: Option<usize>,
    pub teller: u32,
    pub noemer: u32,
}

impl Toon {
    fn uit_shruti(i: usize) -> Result<Self, KernFout> {
        let (naam, teller, noemer) = SHRUTI_TABEL.get(i).copied().ok_or_else(|| {
            fout(format!("shruti-index {i} bestaat niet; geldig is 0 tot en met 21"))
        })?;
        Ok(Toon {
            naam: naam.into(),
            shruti: Some(i),
            teller,
            noemer,
        })
    }

    fn uit_verhouding(teller: u64, noemer: u64) -> Result<Self, KernFout> {
        if teller == 0 || noemer == 0 || teller > 4096 || noemer > 4096 {
            return Err(fout(
                "verhouding moet twee gehele getallen van 1 tot en met 4096 zijn",
            ));
        }
        let (t, n) = (teller as u32, noemer as u32);
        let g = ggd(t, n);
        let (t, n) = (t / g, n / g);
        let r = f64::from(t) / f64::from(n);
        if !(0.125..=8.0).contains(&r) {
            return Err(fout(format!(
                "verhouding {t}/{n} ligt buiten drie octaven rond Sa"
            )));
        }
        let naam = SHRUTI_TABEL
            .iter()
            .find(|(_, st, sn)| *st == t && *sn == n)
            .map(|(nm, _, _)| (*nm).to_string())
            .unwrap_or_else(|| format!("verhouding {t}/{n}"));
        let shruti = SHRUTI_TABEL
            .iter()
            .position(|(_, st, sn)| *st == t && *sn == n);
        Ok(Toon {
            naam,
            shruti,
            teller: t,
            noemer: n,
        })
    }

    pub fn hz(&self, sa_hz: f64) -> f64 {
        sa_hz * f64::from(self.teller) / f64::from(self.noemer)
    }

    pub fn cents(&self) -> f64 {
        1200.0 * (f64::from(self.teller) / f64::from(self.noemer)).log2()
    }
}

/// Volledig gevalideerde synthese-opdracht; bron van waarheid voor zowel lading als WAV.
#[derive(Debug, Clone, PartialEq)]
pub struct Klank {
    pub sa_hz: f64,
    pub tonen: Vec<Toon>,
    pub tanpura: bool,
    pub solo_sinus: bool,
    pub samenklank: bool,
    pub duur_ms: u32,
}

impl Klank {
    fn valideer(&self) -> Result<(), KernFout> {
        if !self.sa_hz.is_finite() || !(MIN_SA_HZ..=MAX_SA_HZ).contains(&self.sa_hz) {
            return Err(fout(format!(
                "sa_hz moet tussen {MIN_SA_HZ} en {MAX_SA_HZ} Hz liggen"
            )));
        }
        if !(MIN_DUUR_MS..=MAX_DUUR_MS).contains(&self.duur_ms) {
            return Err(fout(format!(
                "duur_ms moet tussen {MIN_DUUR_MS} en {MAX_DUUR_MS} liggen"
            )));
        }
        if self.tonen.is_empty() {
            return Err(fout("er moet minstens een toon klinken"));
        }
        if self.tonen.len() > MAX_TONEN {
            return Err(fout(format!("hoogstens {MAX_TONEN} tonen tegelijk")));
        }
        for t in &self.tonen {
            let f = t.hz(self.sa_hz);
            if !(MIN_TOON_HZ..=MAX_TOON_HZ).contains(&f) {
                return Err(fout(format!(
                    "{} valt op {f:.2} Hz, buiten {MIN_TOON_HZ} tot {MAX_TOON_HZ} Hz",
                    t.naam
                )));
            }
        }
        Ok(())
    }

    fn aantal_samples(&self) -> usize {
        (u64::from(self.duur_ms) * u64::from(SAMPLEFREQUENTIE) / 1000) as usize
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

fn lees_bool(obj: &Map<String, Value>, sleutel: &str) -> Result<Option<bool>, KernFout> {
    match obj.get(sleutel) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(fout(format!("{sleutel} moet true of false zijn"))),
    }
}

fn lees_u64(v: &Value, wat: &str) -> Result<u64, KernFout> {
    v.as_u64()
        .ok_or_else(|| fout(format!("{wat} moet een geheel getal van 0 of meer zijn")))
}

/// Wat losse tekst als "Yaman op Sa 136.1 Hz" oplevert.
#[derive(Debug, Default)]
struct TekstLezing {
    sa_hz: Option<f64>,
    verhouding: Option<(u64, u64)>,
    raga: Option<&'static str>,
    duur_ms: Option<u64>,
    zonder_tanpura: bool,
    sinus: bool,
}

fn lees_tekst(tekst: &str) -> TekstLezing {
    let klein = tekst.to_lowercase();
    let mut l = TekstLezing {
        sa_hz: HZ_RE
            .captures(tekst)
            .and_then(|c| c[1].replace(',', ".").parse::<f64>().ok()),
        verhouding: BREUK_RE
            .captures(tekst)
            .and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?))),
        duur_ms: MS_RE.captures(tekst).and_then(|c| c[1].parse().ok()),
        zonder_tanpura: klein.contains("zonder tanpura"),
        sinus: klein.contains("sinus"),
        ..TekstLezing::default()
    };
    for (naam, _) in RAGA_TABEL {
        if klein.split(|c: char| !c.is_alphanumeric()).any(|w| w == naam) {
            l.raga = Some(naam);
            break;
        }
    }
    l
}

fn hoofdletter(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

struct Lezing {
    titel: Option<String>,
    raga: Option<&'static str>,
    klank: Klank,
}

fn lees_invoer(invoer: &Value) -> Result<Lezing, KernFout> {
    let obj = als_object(invoer)?;
    let tekst = match obj.get("tekst") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => return Err(fout("tekst moet een tekenreeks zijn")),
    };
    let tl = tekst.map(lees_tekst).unwrap_or_default();

    let sa_hz = match obj.get("sa_hz") {
        None | Some(Value::Null) => tl.sa_hz.unwrap_or(STANDAARD_SA_HZ),
        Some(v) => v.as_f64().ok_or_else(|| fout("sa_hz moet een getal zijn"))?,
    };

    let mut tonen = Vec::new();
    if let Some(v) = obj.get("shruti_indices").filter(|v| !v.is_null()) {
        let lijst = v
            .as_array()
            .ok_or_else(|| fout("shruti_indices moet een lijst zijn, bijvoorbeeld [0, 13]"))?;
        for item in lijst {
            let i = lees_u64(item, "elke shruti-index")?;
            tonen.push(Toon::uit_shruti(usize::try_from(i).unwrap_or(usize::MAX))?);
        }
    }
    if let Some(v) = obj.get("verhouding").filter(|v| !v.is_null()) {
        let paar = v
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or_else(|| fout("verhouding moet [teller, noemer] zijn, bijvoorbeeld [3, 2]"))?;
        tonen.push(Toon::uit_verhouding(
            lees_u64(&paar[0], "teller")?,
            lees_u64(&paar[1], "noemer")?,
        )?);
    }
    let mut raga = None;
    if tonen.is_empty() {
        if let Some(naam) = tl.raga {
            raga = Some(naam);
            let (_, indices) = RAGA_TABEL
                .iter()
                .find(|(n, _)| *n == naam)
                .copied()
                .expect("raga komt uit de eigen tabel");
            for &i in indices {
                tonen.push(Toon::uit_shruti(i)?);
            }
        } else if let Some((t, n)) = tl.verhouding {
            tonen.push(Toon::uit_verhouding(t, n)?);
        } else {
            tonen.push(Toon::uit_shruti(0)?);
        }
    }

    let solo_sinus = lees_bool(&obj, "solo_sinus")?.unwrap_or(tl.sinus);
    // Een solo-sinus is per definitie kaal: geen tanpura, zodat de piek meetbaar zuiver is.
    let tanpura = !solo_sinus && lees_bool(&obj, "tanpura")?.unwrap_or(!tl.zonder_tanpura);
    let samenklank = lees_bool(&obj, "samenklank")?.unwrap_or(raga.is_none());
    let duur = match obj.get("duur_ms") {
        None | Some(Value::Null) => tl.duur_ms.unwrap_or(u64::from(STANDAARD_DUUR_MS)),
        Some(v) => lees_u64(v, "duur_ms")?,
    };
    let duur_ms = u32::try_from(duur).unwrap_or(u32::MAX);

    let titel = match obj.get("titel") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => Some(s.trim().chars().take(200).collect()),
        Some(_) => return Err(fout("titel moet een tekenreeks zijn")),
    };

    let klank = Klank {
        sa_hz,
        tonen,
        tanpura,
        solo_sinus,
        samenklank,
        duur_ms,
    };
    klank.valideer()?;
    Ok(Lezing { titel, raga, klank })
}

fn toon_json(t: &Toon, sa_hz: f64) -> Value {
    json!({
        "naam": t.naam,
        "shruti": t.shruti,
        "teller": t.teller,
        "noemer": t.noemer,
        "hz": rond(t.hz(sa_hz), 4),
        "cents": rond(t.cents(), 2),
    })
}

fn klank_uit_lading(lading: &Value) -> Result<Klank, KernFout> {
    let sa_hz = lading
        .get("sa_hz")
        .and_then(Value::as_f64)
        .ok_or_else(|| KernFout::UitbrengGeweigerd("lading mist sa_hz".into()))?;
    let tonen_v = lading
        .get("tonen")
        .and_then(Value::as_array)
        .ok_or_else(|| KernFout::UitbrengGeweigerd("lading mist tonen".into()))?;
    let mut tonen = Vec::with_capacity(tonen_v.len());
    for t in tonen_v {
        let teller = t.get("teller").and_then(Value::as_u64).unwrap_or(0);
        let noemer = t.get("noemer").and_then(Value::as_u64).unwrap_or(0);
        let toon = Toon::uit_verhouding(teller, noemer)
            .map_err(|e| KernFout::UitbrengGeweigerd(e.to_string()))?;
        tonen.push(Toon {
            naam: t
                .get("naam")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or(toon.naam),
            shruti: toon.shruti,
            teller: toon.teller,
            noemer: toon.noemer,
        });
    }
    let b = |k: &str| lading.get(k).and_then(Value::as_bool).unwrap_or(false);
    let klank = Klank {
        sa_hz,
        tonen,
        tanpura: b("tanpura"),
        solo_sinus: b("solo_sinus"),
        samenklank: b("samenklank"),
        duur_ms: lading
            .get("duur_ms")
            .and_then(Value::as_u64)
            .and_then(|d| u32::try_from(d).ok())
            .unwrap_or(0),
    };
    klank
        .valideer()
        .map_err(|e| KernFout::UitbrengGeweigerd(e.to_string()))?;
    Ok(klank)
}

/// Aanzet- en uitklinkomhullende voor een toon van `len` samples.
fn omhulling(i: usize, len: usize, uitklink_s: f64) -> f64 {
    let sr = f64::from(SAMPLEFREQUENTIE);
    let t = i as f64 / sr;
    let rest = (len - i) as f64 / sr;
    let aan = (t / AANZET_S).min(1.0);
    let uit = (rest / uitklink_s).min(1.0);
    aan * uit
}

/// Synthetiseert de klank als genormaliseerde mono-samples in `[-1, 1]`.
pub fn synthetiseer(k: &Klank) -> Vec<f64> {
    let n = k.aantal_samples();
    let sr = f64::from(SAMPLEFREQUENTIE);
    let mut buf = vec![0.0f64; n];

    // Melodie of samenklank.
    let stukken = if k.samenklank { 1 } else { k.tonen.len() };
    let stuk_len = n / stukken.max(1);
    for (idx, toon) in k.tonen.iter().enumerate() {
        let (start, len) = if k.samenklank {
            (0, n)
        } else {
            let start = idx * stuk_len;
            let len = if idx + 1 == stukken { n - start } else { stuk_len };
            (start, len)
        };
        let f = toon.hz(k.sa_hz);
        let uitklink = if k.solo_sinus { 0.02 } else { 0.08 };
        for i in 0..len {
            let t = i as f64 / sr;
            let env = omhulling(i, len, uitklink);
            let s = if k.solo_sinus {
                (2.0 * PI * f * t).sin()
            } else {
                // Zachte stem: boventonen 1/h^1.5, alles onder Nyquist.
                let mut acc = 0.0;
                for h in 1..=8u32 {
                    let fh = f * f64::from(h);
                    if fh >= NYQUIST_HZ * 0.95 {
                        break;
                    }
                    acc += (2.0 * PI * fh * t).sin() / f64::from(h).powf(1.5);
                }
                acc
            };
            buf[start + i] += s * env;
        }
    }

    // Rein gestemde tanpura: vier snaren, na elkaar aangeslagen, boventonen 1/n^0.8.
    if k.tanpura {
        let stap = (n / 4).min((0.35 * sr) as usize);
        let tau = 1.8;
        for (s_idx, (_, teller, noemer)) in TANPURA_SNAREN.iter().enumerate() {
            let f0 = k.sa_hz * f64::from(*teller) / f64::from(*noemer);
            let start = s_idx * stap;
            for i in 0..(n - start) {
                let t = i as f64 / sr;
                let aan = (t / AANZET_S).min(1.0);
                let mut acc = 0.0;
                for h in 1..=24u32 {
                    let fh = f0 * f64::from(h);
                    if fh >= NYQUIST_HZ * 0.95 {
                        break;
                    }
                    let tau_h = tau / (1.0 + 0.12 * f64::from(h - 1));
                    acc += (2.0 * PI * fh * t).sin() / f64::from(h).powf(0.8)
                        * (-t / tau_h).exp();
                }
                buf[start + i] += 0.45 * aan * acc;
            }
        }
    }

    // Zachte algemene uitsterving in de laatste 40 ms zodat de WAV klikvrij eindigt.
    let staart = ((0.04 * sr) as usize).min(n);
    for i in 0..staart {
        buf[n - 1 - i] *= i as f64 / staart as f64;
    }

    let piek = buf.iter().fold(0.0f64, |m, &x| m.max(x.abs()));
    if piek > 0.0 {
        let schaal = 0.89 / piek;
        for x in &mut buf {
            *x *= schaal;
        }
    }
    buf
}

/// Verpakt mono-samples als 16-bit PCM RIFF/WAVE op 44100 Hz.
pub fn wav_bytes(samples: &[f64]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLEFREQUENTIE.to_le_bytes());
    out.extend_from_slice(&(SAMPLEFREQUENTIE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &x in samples {
        let v = (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub struct NadaSoort;

impl Soort for NadaSoort {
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
            naam: "Nada".into(),
            korte_zin: "Rein gestemde klank op exacte shruti-breuken, met tanpura eronder.".into(),
            richting: Richting::Midden,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![
                veld("titel", "Titel", VeldType::Tekst, "Avondstemming"),
                veld("sa_hz", "Sa in Hz", VeldType::Getal, "136.10"),
                veld("shruti_indices", "Shruti's (0 tot en met 21)", VeldType::Lijst, "[0, 13]"),
                veld("verhouding", "Losse verhouding", VeldType::Lijst, "[3, 2]"),
                veld("tanpura", "Tanpura eronder", VeldType::Keuze, "true"),
                veld("duur_ms", "Duur in ms", VeldType::Getal, "1500"),
                veld("solo_sinus", "Kale sinus", VeldType::Keuze, "false"),
                veld("tekst", "Of in woorden", VeldType::LangeTekst, "Yaman op Sa 136.1 Hz"),
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let Lezing { titel, raga, klank } = lees_invoer(invoer)?;
        let sa = klank.sa_hz;
        let titel = titel.unwrap_or_else(|| match raga {
            Some(r) => format!("{} op Sa {sa:.2} Hz", hoofdletter(r)),
            None => format!("Nada op Sa {sa:.2} Hz"),
        });

        let tonen_json: Vec<Value> = klank.tonen.iter().map(|t| toon_json(t, sa)).collect();
        let snaren_json: Vec<Value> = if klank.tanpura {
            TANPURA_SNAREN
                .iter()
                .map(|(naam, t, n)| {
                    json!({
                        "naam": naam,
                        "teller": t,
                        "noemer": n,
                        "hz": rond(sa * f64::from(*t) / f64::from(*n), 4),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let lading = json!({
            "versie": 1,
            "titel": titel,
            "sa_hz": sa,
            "tonen": tonen_json,
            "raga": raga,
            "tanpura": klank.tanpura,
            "tanpura_snaren": snaren_json,
            "solo_sinus": klank.solo_sinus,
            "samenklank": klank.samenklank,
            "duur_ms": klank.duur_ms,
            "samplefrequentie": SAMPLEFREQUENTIE,
            "bits": 16,
            "kanalen": 1,
        });

        let toonnamen: Vec<String> = klank
            .tonen
            .iter()
            .map(|t| format!("{} {}/{}", t.naam, t.teller, t.noemer))
            .collect();
        let begeleiding = if klank.solo_sinus {
            "als kale sinus"
        } else if klank.tanpura {
            "met tanpura"
        } else {
            "zonder tanpura"
        };
        let duur_s = f64::from(klank.duur_ms) / 1000.0;
        let samenvatting = if klank.tonen.len() == 1 {
            let t = &klank.tonen[0];
            format!(
                "{} ({}/{}) op {:.2} Hz boven Sa {sa:.2} Hz, {begeleiding}, {duur_s:.1} s.",
                t.naam,
                t.teller,
                t.noemer,
                t.hz(sa)
            )
        } else {
            let wijze = if klank.samenklank { "samen" } else { "na elkaar" };
            format!(
                "{} tonen {wijze} boven Sa {sa:.2} Hz, {begeleiding}, {duur_s:.1} s.",
                klank.tonen.len()
            )
        };

        let mut zoektekst = format!("nada klank {titel} sa {sa:.2} hz {}", toonnamen.join(" "));
        if let Some(r) = raga {
            zoektekst.push_str(&format!(" raga {r}"));
        }

        let mut rijen = vec![WeergaveRij {
            sleutel: "Sa".into(),
            waarde: format!("{sa:.2} Hz"),
            stand: Stand::Waarde,
        }];
        for t in &klank.tonen {
            rijen.push(WeergaveRij {
                sleutel: t.naam.clone(),
                waarde: format!(
                    "{}/{} = {:.3} Hz ({:+.2} cent)",
                    t.teller,
                    t.noemer,
                    t.hz(sa),
                    t.cents()
                ),
                stand: Stand::Waarde,
            });
        }
        rijen.push(WeergaveRij {
            sleutel: "Begeleiding".into(),
            waarde: begeleiding.into(),
            stand: Stand::Waarde,
        });
        rijen.push(WeergaveRij {
            sleutel: "Duur".into(),
            waarde: format!("{} ms", klank.duur_ms),
            stand: Stand::Waarde,
        });

        let mut vrij = BTreeMap::new();
        vrij.insert("titel".into(), Value::String(titel.clone()));
        vrij.insert("sa_hz".into(), json!(sa));
        vrij.insert(
            "tonen".into(),
            Value::Array(toonnamen.into_iter().map(Value::String).collect()),
        );

        Ok(NormalisatieUitkomst {
            titel,
            stand: Stand::Waarde,
            lading,
            zoektekst,
            samenvatting,
            levende_kleur: Some(LEVENDE_KLEUR.into()),
            gat_ernst: 0.0,
            vrijgeefbare_velden: vrij,
            weergave_rijen: rijen,
        })
    }

    fn uitbrengen(
        &self,
        _titel: &str,
        lading: &Value,
        _vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let klank = klank_uit_lading(lading)?;
        let samples = synthetiseer(&klank);
        let bytes = wav_bytes(&samples);
        let samenvatting = format!(
            "16-bit PCM mono {} Hz, {} ms, {} tonen{}, {} bytes.",
            SAMPLEFREQUENTIE,
            klank.duur_ms,
            klank.tonen.len(),
            if klank.tanpura { " met tanpura" } else { "" },
            bytes.len()
        );
        Ok(UitbrengResultaat {
            bestandsnaam: "klank.wav".into(),
            mime_type: "audio/wav".into(),
            bytes,
            samenvatting,
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn breng_uit(invoer: Value) -> (NormalisatieUitkomst, Vec<u8>) {
        let s = NadaSoort;
        let u = s.normaliseer(&invoer, 0).expect("geldige invoer");
        let r = s
            .uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden)
            .expect("uitbrengen lukt");
        assert_eq!(r.bestandsnaam, "klank.wav");
        assert_eq!(r.mime_type, "audio/wav");
        assert!(!r.telt_voor_weekbudget);
        (u, r.bytes)
    }

    fn samples_uit_wav(bytes: &[u8]) -> Vec<f64> {
        bytes[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| f64::from(i16::from_le_bytes(*c)) / 32768.0)
            .collect()
    }

    /// Hann-venster plus DFT-magnitude op een willekeurige frequentie (zoom-DFT via faserotatie).
    fn dft_magnitude(x: &[f64], f: f64) -> f64 {
        let n = x.len() as f64;
        let w = 2.0 * PI * f / f64::from(SAMPLEFREQUENTIE);
        let (c, s) = (w.cos(), -w.sin());
        let (mut zr, mut zi) = (1.0f64, 0.0f64);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in x.iter().enumerate() {
            let hann = 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1.0)).cos();
            re += v * hann * zr;
            im += v * hann * zi;
            let nr = zr * c - zi * s;
            zi = zr * s + zi * c;
            zr = nr;
        }
        re.hypot(im)
    }

    fn piek(x: &[f64], van: f64, tot: f64, stap: f64) -> (f64, f64) {
        let mut beste = (van, 0.0);
        let mut f = van;
        while f <= tot {
            let m = dft_magnitude(x, f);
            if m > beste.1 {
                beste = (f, m);
            }
            f += stap;
        }
        beste
    }

    #[test]
    fn shruti_tabel_is_volledig_rein_en_oplopend() {
        assert_eq!(SHRUTI_TABEL.len(), 22);
        assert_eq!(SHRUTI_TABEL[0], ("Sa", 1, 1));
        assert_eq!(SHRUTI_TABEL[4], ("Re tivra", 9, 8));
        assert_eq!(SHRUTI_TABEL[7], ("Ga shuddha", 5, 4));
        assert_eq!(SHRUTI_TABEL[9], ("Ma shuddha", 4, 3));
        assert_eq!(SHRUTI_TABEL[13], ("Pa", 3, 2));
        assert_eq!(SHRUTI_TABEL[20], ("Ni shuddha", 15, 8));
        let mut vorige = 0.0;
        for (naam, t, n) in SHRUTI_TABEL {
            assert_eq!(ggd(t, n), 1, "{naam} is niet vereenvoudigd");
            let r = f64::from(t) / f64::from(n);
            assert!((1.0..2.0).contains(&r), "{naam} valt buiten het octaaf");
            assert!(r > vorige, "{naam} staat niet oplopend");
            vorige = r;
        }
    }

    #[test]
    fn meta_klopt() {
        let m = NadaSoort.meta();
        assert_eq!(m.id, "nada");
        assert_eq!(m.richting, Richting::Midden);
        assert_eq!(m.klasse, KlasseNaam::Eigen);
    }

    #[test]
    fn sa_240_maal_3_2_geeft_dft_piek_op_360_hz() {
        let (u, bytes) = breng_uit(json!({
            "sa_hz": 240.0,
            "verhouding": [3, 2],
            "solo_sinus": true,
            "duur_ms": 1000,
        }));
        assert_eq!(u.stand, Stand::Waarde);
        assert_eq!(u.levende_kleur.as_deref(), Some("#e5b567"));
        assert_eq!(u.lading["tonen"][0]["naam"], "Pa");
        assert_eq!(u.lading["tanpura"], false);
        let x = samples_uit_wav(&bytes);
        assert_eq!(x.len(), 44_100);
        // Grof over het hele hoorbare middengebied, daarna fijn rond de gevonden piek.
        let (grof, _) = piek(&x[..11_025], 40.0, 2000.0, 1.0);
        assert!((grof - 360.0).abs() <= 4.0, "grove piek op {grof} Hz");
        let (fijn, mag) = piek(&x, grof - 5.0, grof + 5.0, 0.05);
        assert!((fijn - 360.0).abs() < 0.5, "fijne piek op {fijn} Hz");
        // Kale sinus: niets op Sa of op de Kharaj.
        assert!(dft_magnitude(&x, 240.0) < mag * 0.01);
        assert!(dft_magnitude(&x, 120.0) < mag * 0.01);
    }

    #[test]
    fn tanpura_klinkt_op_kharaj_en_pa_mandra() {
        let (u, bytes) = breng_uit(json!({
            "sa_hz": 240.0,
            "shruti_indices": [13],
            "tanpura": true,
            "duur_ms": 1500,
        }));
        assert_eq!(u.lading["tanpura_snaren"].as_array().unwrap().len(), 4);
        let x = samples_uit_wav(&bytes);
        let hoofd = dft_magnitude(&x, 360.0);
        let kharaj = dft_magnitude(&x, 120.0);
        let pa_mandra = dft_magnitude(&x, 180.0);
        let leeg = dft_magnitude(&x, 150.0);
        assert!(kharaj > hoofd * 0.05, "kharaj={kharaj} hoofd={hoofd}");
        assert!(pa_mandra > hoofd * 0.05, "pa_mandra={pa_mandra} hoofd={hoofd}");
        assert!(leeg < kharaj * 0.05, "leeg={leeg} kharaj={kharaj}");
    }

    #[test]
    fn wav_kop_is_16_bit_pcm_mono_44100() {
        let (_, b) = breng_uit(json!({"shruti_indices": [0, 13]}));
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..12], b"WAVE");
        assert_eq!(&b[12..16], b"fmt ");
        assert_eq!(u16::from_le_bytes([b[20], b[21]]), 1);
        assert_eq!(u16::from_le_bytes([b[22], b[23]]), 1);
        assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), 44_100);
        assert_eq!(u16::from_le_bytes([b[34], b[35]]), 16);
        assert_eq!(&b[36..40], b"data");
        let data = u32::from_le_bytes([b[40], b[41], b[42], b[43]]) as usize;
        assert_eq!(data, 44_100 * 3 / 2 * 2);
        assert_eq!(b.len(), 44 + data);
        let riff = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
        assert_eq!(riff, b.len() - 8);
        // Klikvrij einde en echt geluid.
        assert_eq!(i16::from_le_bytes([b[b.len() - 2], b[b.len() - 1]]), 0);
        assert!(samples_uit_wav(&b).iter().any(|x| x.abs() > 0.5));
    }

    #[test]
    fn uitbrengen_is_deterministisch() {
        let (_, a) = breng_uit(json!({"shruti_indices": [0, 7, 13], "duur_ms": 400}));
        let (_, b) = breng_uit(json!({"shruti_indices": [0, 7, 13], "duur_ms": 400}));
        assert_eq!(a, b);
    }

    #[test]
    fn losse_tekst_yaman_op_sa() {
        let u = NadaSoort
            .normaliseer(&json!("Yaman op Sa 136.1 Hz"), 0)
            .unwrap();
        assert_eq!(u.lading["sa_hz"], 136.1);
        assert_eq!(u.lading["raga"], "yaman");
        assert_eq!(u.lading["samenklank"], false);
        let tonen = u.lading["tonen"].as_array().unwrap();
        assert_eq!(tonen.len(), 7);
        assert!(tonen.iter().any(|t| t["teller"] == 45 && t["noemer"] == 32));
        assert_eq!(u.titel, "Yaman op Sa 136.10 Hz");
        assert!(!u.samenvatting.contains('\u{2014}') && !u.samenvatting.contains('\u{2013}'));
    }

    #[test]
    fn ongeldige_invoer_wordt_geweigerd() {
        let s = NadaSoort;
        for slecht in [
            json!({"shruti_indices": [22]}),
            json!({"shruti_indices": [-1]}),
            json!({"shruti_indices": "Pa"}),
            json!({"verhouding": [0, 2]}),
            json!({"verhouding": [3]}),
            json!({"duur_ms": 7000}),
            json!({"duur_ms": 10}),
            json!({"sa_hz": 5.0}),
            json!({"sa_hz": 900.0, "verhouding": [32, 1]}),
            json!({"tanpura": "ja"}),
            json!(42),
        ] {
            match s.normaliseer(&slecht, 0) {
                Err(KernFout::OngeldigeInvoer { soort, .. }) => assert_eq!(soort, "nada"),
                anders => panic!("{slecht} gaf {anders:?}"),
            }
        }
    }
}
