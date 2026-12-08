#![forbid(unsafe_code)]
//! Yantra: heilige meetkunde, deterministisch in Rust berekend en als SVG uitgebracht.
//!
//! - Fresnel: ringstralen `r_n = R * sqrt((n + delta) / N)`, delta uit de octaafpositie van de toon.
//! - Vesica: de exacte snijpunten van twee cirkels met straal R op afstand R.
//! - Sefirot: 10 knopen plus het verborgen Da'at, en de 22 paden.
//! - Sri Yantra: 9 in elkaar grijpende driehoeken; de kleine driehoeken worden geteld als
//!   de vlakken van hun echte lijnenarrangement, niet opgesomd.
//! - Q6: de 6-dimensionale hyperkubus van de I Tjing, 64 hoekpunten en 192 ribben.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, STANDAARD_SA_HZ, Soort, SoortMeta,
    Stand, UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::sync::LazyLock;

const SOORT_ID: &str = "yantra";
const LEVENDE_KLEUR: &str = "#b794f4";
pub const STANDAARD_STRAAL: f64 = 200.0;
pub const FRESNEL_ZONES: u32 = 12;

static HZ_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*hz\b").expect("geldige regex"));
static HEX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)hexagram\s*(\d{1,2})\b").expect("geldige regex"));
static STRAAL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)straal\s*[:=]?\s*(\d+(?:[.,]\d+)?)").expect("geldige regex"));

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT_ID.into(),
        reden: reden.into(),
    }
}

fn rond(x: f64) -> f64 {
    let r = (x * 10_000.0).round() / 10_000.0;
    if r == 0.0 { 0.0 } else { r }
}

/// Een punt in het vlak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

// ---------------------------------------------------------------- vormen

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vorm {
    Fresnel,
    Vesica,
    Sefirot,
    SriYantra,
    Q6,
}

impl Vorm {
    fn lees(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().replace([' ', '-', '_'], "").as_str() {
            "fresnel" => Some(Vorm::Fresnel),
            "vesica" | "vesicapiscis" => Some(Vorm::Vesica),
            "sefirot" | "sefiroth" | "etzchaim" => Some(Vorm::Sefirot),
            "sriyantra" | "sri" | "shriyantra" => Some(Vorm::SriYantra),
            "q6" | "hyperkubus" => Some(Vorm::Q6),
            _ => None,
        }
    }

    fn sleutel(self) -> &'static str {
        match self {
            Vorm::Fresnel => "fresnel",
            Vorm::Vesica => "vesica",
            Vorm::Sefirot => "sefirot",
            Vorm::SriYantra => "sriyantra",
            Vorm::Q6 => "q6",
        }
    }

    fn naam(self) -> &'static str {
        match self {
            Vorm::Fresnel => "Fresnel-zoneplaat",
            Vorm::Vesica => "Vesica piscis",
            Vorm::Sefirot => "Boom van de Sefirot",
            Vorm::SriYantra => "Sri Yantra",
            Vorm::Q6 => "I Tjing-hyperkubus Q6",
        }
    }
}

// ---------------------------------------------------------------- Fresnel

/// Octaafpositie van een toon ten opzichte van Sa 136.10 Hz, in `[0, 1)`.
pub fn octaafpositie(frequentie_hz: f64) -> f64 {
    (frequentie_hz / STANDAARD_SA_HZ).log2().rem_euclid(1.0)
}

/// Ringstralen `r_n = R * sqrt((n + delta) / N)` voor alle n met `0 < n + delta <= N`.
pub fn fresnel_stralen(r: f64, delta: f64, n_zones: u32) -> Vec<f64> {
    (0..=n_zones)
        .map(|n| f64::from(n) + delta)
        .filter(|&k| k > 0.0 && k <= f64::from(n_zones))
        .map(|k| r * (k / f64::from(n_zones)).sqrt())
        .collect()
}

// ---------------------------------------------------------------- Vesica

/// Snijpunten van twee cirkels (middelpunt, straal); leeg als ze elkaar niet raken.
pub fn cirkel_snijpunten(c1: Pt, r1: f64, c2: Pt, r2: f64) -> Vec<Pt> {
    let dx = c2.x - c1.x;
    let dy = c2.y - c1.y;
    let d = dx.hypot(dy);
    if d == 0.0 || d > r1 + r2 || d < (r1 - r2).abs() {
        return Vec::new();
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let mx = c1.x + a * dx / d;
    let my = c1.y + a * dy / d;
    let p1 = pt(mx - h * dy / d, my + h * dx / d);
    let p2 = pt(mx + h * dy / d, my - h * dx / d);
    if h == 0.0 { vec![p1] } else { vec![p1, p2] }
}

// ---------------------------------------------------------------- Sefirot

/// Knopen van de Boom: naam, x (pilaar), hoogte in eenheden van `1/sqrt(3)`, verborgen.
pub const SEFIROT_KNOPEN: [(&str, f64, f64, bool); 11] = [
    ("Keter", 0.0, 0.0, false),
    ("Chokhmah", 1.0, 1.0, false),
    ("Binah", -1.0, 1.0, false),
    ("Da'at", 0.0, 2.0, true),
    ("Chesed", 1.0, 3.0, false),
    ("Gevurah", -1.0, 3.0, false),
    ("Tiferet", 0.0, 4.0, false),
    ("Netzach", 1.0, 5.0, false),
    ("Hod", -1.0, 5.0, false),
    ("Yesod", 0.0, 6.0, false),
    ("Malkuth", 0.0, 8.0, false),
];

/// De 22 paden met hun Hebreeuwse letter, als knoopnamen.
pub const SEFIROT_PADEN: [(&str, &str, &str); 22] = [
    ("Aleph", "Keter", "Chokhmah"),
    ("Beth", "Keter", "Binah"),
    ("Gimel", "Keter", "Tiferet"),
    ("Daleth", "Chokhmah", "Binah"),
    ("Heh", "Chokhmah", "Tiferet"),
    ("Vav", "Chokhmah", "Chesed"),
    ("Zayin", "Binah", "Tiferet"),
    ("Cheth", "Binah", "Gevurah"),
    ("Teth", "Chesed", "Gevurah"),
    ("Yod", "Chesed", "Tiferet"),
    ("Kaph", "Chesed", "Netzach"),
    ("Lamed", "Gevurah", "Tiferet"),
    ("Mem", "Gevurah", "Hod"),
    ("Nun", "Tiferet", "Netzach"),
    ("Samekh", "Tiferet", "Yesod"),
    ("Ayin", "Tiferet", "Hod"),
    ("Peh", "Netzach", "Hod"),
    ("Tzaddi", "Netzach", "Yesod"),
    ("Qoph", "Netzach", "Malkuth"),
    ("Resh", "Hod", "Yesod"),
    ("Shin", "Hod", "Malkuth"),
    ("Tav", "Yesod", "Malkuth"),
];

/// Plaatst de knopen in een cirkel met straal `r` rond de oorsprong (y naar beneden).
pub fn sefirot_posities(r: f64) -> Vec<(&'static str, Pt, bool)> {
    let hoogte = 8.0 / 3f64.sqrt();
    let schaal = 1.8 * r / hoogte;
    SEFIROT_KNOPEN
        .iter()
        .map(|&(naam, x, m, verborgen)| {
            let y = m / 3f64.sqrt();
            (naam, pt(x * schaal, -0.9 * r + y * schaal), verborgen)
        })
        .collect()
}

// ---------------------------------------------------------------- Q6

/// Alle 192 ribben van Q6: `a < b` en `(a ^ b).count_ones() == 1`.
pub fn q6_ribben() -> Vec<(u8, u8)> {
    let mut r = Vec::with_capacity(192);
    for a in 0u8..64 {
        for b in (a + 1)..64 {
            if (a ^ b).count_ones() == 1 {
                r.push((a, b));
            }
        }
    }
    r
}

/// Projecteert Q6 naar 2D: bit i is een vector onder hoek `90 + 30 i` graden met
/// licht oplopende lengte, zodat geen twee hoekpunten samenvallen.
pub fn q6_projectie(r: f64) -> Vec<Pt> {
    let vectoren: Vec<Pt> = (0..6)
        .map(|i| {
            let hoek = PI / 2.0 + f64::from(i) * PI / 6.0;
            let lengte = 1.0 + 0.137 * f64::from(i);
            pt(lengte * hoek.cos(), -lengte * hoek.sin())
        })
        .collect();
    let totaal: f64 = vectoren.iter().map(|v| v.x.hypot(v.y)).sum();
    let schaal = 0.9 * r / (totaal / 2.0);
    (0u8..64)
        .map(|h| {
            let mut p = pt(0.0, 0.0);
            for (i, v) in vectoren.iter().enumerate() {
                let teken = if (h >> i) & 1 == 1 { 0.5 } else { -0.5 };
                p.x += teken * v.x * schaal;
                p.y += teken * v.y * schaal;
            }
            p
        })
        .collect()
}

// ---------------------------------------------------------------- Sri Yantra

/// Een hoofddriehoek van de Sri Yantra in eenheden van de verticale middellijn (48 delen,
/// 0 bovenaan, 48 onderaan, cirkelstraal 24): basishoogte, tophoogte, halve basisbreedte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SriDriehoek {
    pub naam: &'static str,
    /// Shakti wijst omlaag, Shiva omhoog.
    pub shakti: bool,
    pub basis: f64,
    pub top: f64,
    pub halve_breedte: f64,
}

/// De 9 hoofddriehoeken (versie 1): 5 Shakti (omlaag) en 4 Shiva (omhoog).
pub const SRI_DRIEHOEKEN: [SriDriehoek; 9] = [
    SriDriehoek { naam: "Shakti 1", shakti: true, basis: 6.0, top: 48.0, halve_breedte: 15.874_507_866_387_544 },
    SriDriehoek { naam: "Shiva 1", shakti: false, basis: 42.0, top: 0.0, halve_breedte: 15.874_507_866_387_544 },
    SriDriehoek { naam: "Shakti 2", shakti: true, basis: 12.0, top: 42.0, halve_breedte: 17.0 },
    SriDriehoek { naam: "Shiva 2", shakti: false, basis: 36.0, top: 6.0, halve_breedte: 17.0 },
    SriDriehoek { naam: "Shakti 3", shakti: true, basis: 17.0, top: 36.0, halve_breedte: 13.0 },
    SriDriehoek { naam: "Shiva 3", shakti: false, basis: 30.0, top: 12.0, halve_breedte: 13.0 },
    SriDriehoek { naam: "Shakti 4", shakti: true, basis: 20.0, top: 30.0, halve_breedte: 9.0 },
    SriDriehoek { naam: "Shiva 4", shakti: false, basis: 27.0, top: 17.0, halve_breedte: 9.0 },
    SriDriehoek { naam: "Shakti 5", shakti: true, basis: 23.0, top: 27.0, halve_breedte: 5.0 },
];

/// Snaptolerantie (in 48-delen) waarbinnen bijna samenvallende snijpunten een punt worden.
pub const SRI_TOLERANTIE: f64 = 0.45;

/// True zolang `SRI_DRIEHOEKEN` geen exacte Sri Yantra is. De ideale figuur heeft precies
/// 43 driehoekige vlakken en geen andere; deze maten (hoogtes uit de traditionele indeling
/// in 48 delen, breedtes op het oog) halen dat niet. Vervang de tabel door gepubliceerde
/// referentiecoördinaten (bijvoorbeeld Huet 2002) en zet dit dan op false: de test eist
/// vanaf dat moment 43 en 0.
pub const SRI_IS_BENADERING: bool = true;

impl SriDriehoek {
    /// Hoekpunten in wiskundige coördinaten (y omhoog, middelpunt van de cirkel in de oorsprong).
    pub fn hoeken(&self) -> [Pt; 3] {
        [
            pt(-self.halve_breedte, 24.0 - self.basis),
            pt(self.halve_breedte, 24.0 - self.basis),
            pt(0.0, 24.0 - self.top),
        ]
    }
}

/// Eén begrensd vlak van een lijnenarrangement.
#[derive(Debug, Clone, PartialEq)]
pub struct Vlak {
    /// Echte hoekpunten (punten waar de rand van richting verandert).
    pub hoeken: Vec<Pt>,
    pub oppervlak: f64,
}

fn segment_snijpunt(a: Pt, b: Pt, c: Pt, d: Pt, tol: f64) -> Option<Pt> {
    let r = (b.x - a.x, b.y - a.y);
    let s = (d.x - c.x, d.y - c.y);
    let noemer = r.0 * s.1 - r.1 * s.0;
    if noemer.abs() < 1e-12 {
        return None;
    }
    let qp = (c.x - a.x, c.y - a.y);
    let t = (qp.0 * s.1 - qp.1 * s.0) / noemer;
    let u = (qp.0 * r.1 - qp.1 * r.0) / noemer;
    let et = tol / r.0.hypot(r.1);
    let eu = tol / s.0.hypot(s.1);
    if t < -et || t > 1.0 + et || u < -eu || u > 1.0 + eu {
        return None;
    }
    Some(pt(a.x + t * r.0, a.y + t * r.1))
}

/// Berekent alle begrensde vlakken van een verzameling lijnstukken.
/// Snijpunten binnen `tol` van elkaar worden een punt (een drievoudig snijpunt blijft er een).
pub fn arrangement_vlakken(segmenten: &[(Pt, Pt)], tol: f64) -> Vec<Vlak> {
    // 1. Alle ruwe punten: eindpunten en paarsgewijze snijpunten, met hun lijnstukken.
    let mut ruw: Vec<(Pt, Vec<usize>)> = Vec::new();
    for (i, &(a, b)) in segmenten.iter().enumerate() {
        ruw.push((a, vec![i]));
        ruw.push((b, vec![i]));
    }
    for i in 0..segmenten.len() {
        for j in (i + 1)..segmenten.len() {
            let (a, b) = segmenten[i];
            let (c, d) = segmenten[j];
            if let Some(p) = segment_snijpunt(a, b, c, d, tol) {
                ruw.push((p, vec![i, j]));
            }
        }
    }
    // 2. Volgorde-onafhankelijk samenvoegen: alles binnen `tol` van elkaar (transitief) is
    //    een punt, op het zwaartepunt. Zo blijft een spiegelsymmetrische figuur symmetrisch.
    let mut ouder: Vec<usize> = (0..ruw.len()).collect();
    fn wortel(ouder: &mut [usize], mut i: usize) -> usize {
        while ouder[i] != i {
            ouder[i] = ouder[ouder[i]];
            i = ouder[i];
        }
        i
    }
    for i in 0..ruw.len() {
        for j in (i + 1)..ruw.len() {
            let (p, q) = (ruw[i].0, ruw[j].0);
            if (p.x - q.x).hypot(p.y - q.y) < tol {
                let (a, b) = (wortel(&mut ouder, i), wortel(&mut ouder, j));
                if a != b {
                    ouder[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut cluster_van: BTreeMap<usize, usize> = BTreeMap::new();
    let mut sommen: Vec<(f64, f64, f64)> = Vec::new();
    let mut punt_van_ruw = vec![0usize; ruw.len()];
    for i in 0..ruw.len() {
        let w = wortel(&mut ouder, i);
        let k = *cluster_van.entry(w).or_insert_with(|| {
            sommen.push((0.0, 0.0, 0.0));
            sommen.len() - 1
        });
        sommen[k].0 += ruw[i].0.x;
        sommen[k].1 += ruw[i].0.y;
        sommen[k].2 += 1.0;
        punt_van_ruw[i] = k;
    }
    let punten: Vec<Pt> = sommen.iter().map(|s| pt(s.0 / s.2, s.1 / s.2)).collect();
    let mut op_segment: Vec<Vec<usize>> = vec![Vec::new(); segmenten.len()];
    for (i, (_, segs)) in ruw.iter().enumerate() {
        for &s in segs {
            op_segment[s].push(punt_van_ruw[i]);
        }
    }
    let mut randen: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (i, lijst) in op_segment.iter().enumerate() {
        let (a, b) = segmenten[i];
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let mut l: Vec<(f64, usize)> = lijst
            .iter()
            .map(|&k| ((punten[k].x - a.x) * dx + (punten[k].y - a.y) * dy, k))
            .collect();
        l.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)));
        l.dedup_by_key(|p| p.1);
        for w in l.windows(2) {
            if w[0].1 != w[1].1 {
                randen.insert((w[0].1.min(w[1].1), w[0].1.max(w[1].1)));
            }
        }
    }
    let mut buren: Vec<Vec<usize>> = vec![Vec::new(); punten.len()];
    for &(a, b) in &randen {
        buren[a].push(b);
        buren[b].push(a);
    }
    for (v, lijst) in buren.iter_mut().enumerate() {
        let c = punten[v];
        lijst.sort_by(|&p, &q| {
            let hp = (punten[p].y - c.y).atan2(punten[p].x - c.x);
            let hq = (punten[q].y - c.y).atan2(punten[q].x - c.x);
            hp.total_cmp(&hq)
        });
    }
    // Loop elk gericht randstuk af met het vlak links; tegen de klok in is een begrensd vlak.
    let mut bezocht: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut vlakken = Vec::new();
    for &(a, b) in &randen {
        for (u0, v0) in [(a, b), (b, a)] {
            if bezocht.contains(&(u0, v0)) {
                continue;
            }
            let mut ronde = Vec::new();
            let (mut u, mut v) = (u0, v0);
            loop {
                bezocht.insert((u, v));
                ronde.push(u);
                let l = &buren[v];
                let i = l.iter().position(|&x| x == u).unwrap_or(0);
                let w = l[(i + l.len() - 1) % l.len()];
                u = v;
                v = w;
                if (u, v) == (u0, v0) || ronde.len() > 4 * randen.len() {
                    break;
                }
            }
            let m = ronde.len();
            let mut dubbel_opp = 0.0;
            for i in 0..m {
                let p = punten[ronde[i]];
                let q = punten[ronde[(i + 1) % m]];
                dubbel_opp += p.x * q.y - q.x * p.y;
            }
            if dubbel_opp <= 1e-9 {
                continue;
            }
            let hoeken: Vec<Pt> = (0..m)
                .filter(|&i| {
                    let p = punten[ronde[(i + m - 1) % m]];
                    let c = punten[ronde[i]];
                    let q = punten[ronde[(i + 1) % m]];
                    let a1 = (c.x - p.x, c.y - p.y);
                    let a2 = (q.x - c.x, q.y - c.y);
                    let kruis = a1.0 * a2.1 - a1.1 * a2.0;
                    kruis.abs() / (a1.0.hypot(a1.1) * a2.0.hypot(a2.1)) > 0.06
                })
                .map(|i| punten[ronde[i]])
                .collect();
            vlakken.push(Vlak {
                hoeken,
                oppervlak: dubbel_opp / 2.0,
            });
        }
    }
    vlakken
}

/// De Sri Yantra-telling: alle vlakken van de 9 hoofddriehoeken samen.
pub fn sri_vlakken() -> Vec<Vlak> {
    let mut segmenten = Vec::with_capacity(27);
    for d in &SRI_DRIEHOEKEN {
        let [l, r, t] = d.hoeken();
        segmenten.extend([(l, r), (r, t), (t, l)]);
    }
    arrangement_vlakken(&segmenten, SRI_TOLERANTIE)
}

// ---------------------------------------------------------------- invoer

#[derive(Debug, Clone, PartialEq)]
struct Parameters {
    titel: Option<String>,
    vorm: Vorm,
    straal: f64,
    frequentie_hz: f64,
    actief: u8,
    stand: Stand,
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

fn lees_stand(s: &str) -> Option<Stand> {
    match s.trim().to_lowercase().as_str() {
        "waarde" => Some(Stand::Waarde),
        "stilte" => Some(Stand::Stilte),
        "gat" => Some(Stand::Gat),
        _ => None,
    }
}

fn stand_sleutel(s: Stand) -> &'static str {
    match s {
        Stand::Waarde => "waarde",
        Stand::Stilte => "stilte",
        Stand::Gat => "gat",
    }
}

fn lees_parameters(invoer: &Value) -> Result<Parameters, KernFout> {
    let obj = als_object(invoer)?;
    let tekst = match obj.get("tekst") {
        None | Some(Value::Null) => "",
        Some(Value::String(s)) => s.as_str(),
        Some(_) => return Err(fout("tekst moet een tekenreeks zijn")),
    };
    let klein = tekst.to_lowercase();
    let woorden: Vec<&str> = klein
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let heeft = |w: &str| woorden.contains(&w);

    let vorm = match obj.get("vorm") {
        None | Some(Value::Null) => {
            if heeft("vesica") {
                Vorm::Vesica
            } else if heeft("sefirot") || heeft("sefira") || heeft("boom") || heeft("etz") {
                Vorm::Sefirot
            } else if heeft("sri") || heeft("sriyantra") {
                Vorm::SriYantra
            } else if heeft("q6") || heeft("hexagram") || heeft("hyperkubus") || heeft("tjing") {
                Vorm::Q6
            } else {
                Vorm::Fresnel
            }
        }
        Some(Value::String(s)) => Vorm::lees(s).ok_or_else(|| {
            fout(format!(
                "onbekende vorm {s}; kies fresnel, vesica, sefirot, sriyantra of q6"
            ))
        })?,
        Some(_) => return Err(fout("vorm moet een tekenreeks zijn")),
    };

    let getal = |sleutel: &str, uit_tekst: Option<f64>, standaard: f64| -> Result<f64, KernFout> {
        match obj.get(sleutel) {
            None | Some(Value::Null) => Ok(uit_tekst.unwrap_or(standaard)),
            Some(v) => v
                .as_f64()
                .ok_or_else(|| fout(format!("{sleutel} moet een getal zijn"))),
        }
    };
    let tekstgetal = |re: &Regex| {
        re.captures(tekst)
            .and_then(|c| c[1].replace(',', ".").parse::<f64>().ok())
    };
    let straal = getal("straal", tekstgetal(&STRAAL_RE), STANDAARD_STRAAL)?;
    if !straal.is_finite() || !(10.0..=5000.0).contains(&straal) {
        return Err(fout("straal moet tussen 10 en 5000 liggen"));
    }
    let frequentie_hz = getal("frequentie_hz", tekstgetal(&HZ_RE), STANDAARD_SA_HZ)?;
    if !frequentie_hz.is_finite() || !(20.0..=20_000.0).contains(&frequentie_hz) {
        return Err(fout("frequentie_hz moet tussen 20 en 20000 Hz liggen"));
    }
    let actief = match obj.get("actief_hexagram") {
        None | Some(Value::Null) => HEX_RE
            .captures(tekst)
            .and_then(|c| c[1].parse::<u64>().ok())
            .unwrap_or(0),
        Some(v) => v
            .as_u64()
            .ok_or_else(|| fout("actief_hexagram moet een geheel getal van 0 tot en met 63 zijn"))?,
    };
    if actief > 63 {
        return Err(fout("actief_hexagram moet een geheel getal van 0 tot en met 63 zijn"));
    }
    let stand = match obj.get("stand_naam") {
        None | Some(Value::Null) => {
            if heeft("gat") {
                Stand::Gat
            } else if heeft("stilte") {
                Stand::Stilte
            } else {
                Stand::Waarde
            }
        }
        Some(Value::String(s)) => {
            lees_stand(s).ok_or_else(|| fout("stand_naam is waarde, stilte of gat"))?
        }
        Some(_) => return Err(fout("stand_naam moet een tekenreeks zijn")),
    };
    let titel = match obj.get("titel") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => Some(s.trim().chars().take(200).collect()),
        Some(_) => return Err(fout("titel moet een tekenreeks zijn")),
    };
    Ok(Parameters {
        titel,
        vorm,
        straal,
        frequentie_hz,
        actief: actief as u8,
        stand,
    })
}

// ---------------------------------------------------------------- meetkunde als JSON

fn p_json(p: Pt) -> Value {
    json!([rond(p.x), rond(p.y)])
}

fn hexagram_lijnen(h: u8) -> String {
    (0..6)
        .map(|i| if (h >> i) & 1 == 1 { '1' } else { '0' })
        .collect()
}

fn meetkunde(p: &Parameters) -> (Value, Vec<WeergaveRij>, String) {
    let r = p.straal;
    let rij = |k: &str, w: String| WeergaveRij {
        sleutel: k.into(),
        waarde: w,
        stand: Stand::Waarde,
    };
    match p.vorm {
        Vorm::Fresnel => {
            let delta = octaafpositie(p.frequentie_hz);
            let stralen = fresnel_stralen(r, delta, FRESNEL_ZONES);
            let samen = format!("{} ringen, delta {:.4}", stralen.len(), delta);
            (
                json!({
                    "zones": FRESNEL_ZONES,
                    "delta": rond(delta),
                    "ringstralen": stralen.iter().map(|&x| rond(x)).collect::<Vec<_>>(),
                }),
                vec![
                    rij("Ringen", stralen.len().to_string()),
                    rij("Delta (octaafpositie)", format!("{delta:.4}")),
                ],
                samen,
            )
        }
        Vorm::Vesica => {
            let c1 = pt(-r / 2.0, 0.0);
            let c2 = pt(r / 2.0, 0.0);
            let s = cirkel_snijpunten(c1, r, c2, r);
            let hoogte = s.first().map(|p| 2.0 * p.y.abs()).unwrap_or(0.0);
            let breedte = r; // lens van x = -r/2 tot x = r/2
            (
                json!({
                    "middelpunten": [p_json(c1), p_json(c2)],
                    "snijpunten": s.iter().map(|&q| p_json(q)).collect::<Vec<_>>(),
                    "lens_hoogte": rond(hoogte),
                    "lens_breedte": rond(breedte),
                    "verhouding": rond(hoogte / breedte),
                }),
                vec![
                    rij("Snijpunten", format!("{} op hoogte +/- {:.3}", s.len(), hoogte / 2.0)),
                    rij("Hoogte : breedte", format!("{:.6} (wortel 3)", hoogte / breedte)),
                ],
                format!("lens {:.3} : 1", hoogte / breedte),
            )
        }
        Vorm::Sefirot => {
            let pos = sefirot_posities(r);
            let zichtbaar = pos.iter().filter(|k| !k.2).count();
            (
                json!({
                    "knopen": pos.iter().map(|(n, q, v)| json!({
                        "naam": n, "punt": p_json(*q), "verborgen": v,
                    })).collect::<Vec<_>>(),
                    "aantal_sefirot": zichtbaar,
                    "paden": SEFIROT_PADEN.iter().map(|(l, a, b)| json!({
                        "letter": l, "van": a, "naar": b,
                    })).collect::<Vec<_>>(),
                }),
                vec![
                    rij("Sefirot", format!("{zichtbaar} plus Da'at")),
                    rij("Paden", SEFIROT_PADEN.len().to_string()),
                ],
                format!("{zichtbaar} sefirot en {} paden", SEFIROT_PADEN.len()),
            )
        }
        Vorm::SriYantra => {
            let vlakken = sri_vlakken();
            let driehoeken = vlakken.iter().filter(|v| v.hoeken.len() == 3).count();
            let overige = vlakken.len() - driehoeken;
            let schaal = 0.95 * r / 24.0;
            (
                json!({
                    "hoofddriehoeken": SRI_DRIEHOEKEN.iter().map(|d| json!({
                        "naam": d.naam,
                        "richting": if d.shakti { "omlaag" } else { "omhoog" },
                        "hoeken": d.hoeken().iter().map(|q| p_json(pt(q.x * schaal, -q.y * schaal))).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "shakti": SRI_DRIEHOEKEN.iter().filter(|d| d.shakti).count(),
                    "shiva": SRI_DRIEHOEKEN.iter().filter(|d| !d.shakti).count(),
                    "driehoeken": driehoeken,
                    "overige_vlakken": overige,
                    "snaptolerantie_48e": SRI_TOLERANTIE,
                    // Eerlijk label: deze maten zijn nog geen exacte Sri Yantra.
                    "benadering": SRI_IS_BENADERING,
                    "ideaal": {"driehoeken": 43, "overige_vlakken": 0},
                }),
                vec![
                    rij("Hoofddriehoeken", "9 (5 Shakti, 4 Shiva)".into()),
                    WeergaveRij {
                        sleutel: "Vlakken in het arrangement".into(),
                        waarde: format!("{driehoeken} driehoeken en {overige} andere vlakken (ideaal: 43 en 0)"),
                        stand: if driehoeken == 43 && overige == 0 { Stand::Waarde } else { Stand::Gat },
                    },
                ],
                if SRI_IS_BENADERING {
                    format!("benadering met {driehoeken} driehoeken en {overige} andere vlakken uit 9 hoofddriehoeken")
                } else {
                    format!("{driehoeken} driehoeken uit 9 hoofddriehoeken")
                },
            )
        }
        Vorm::Q6 => {
            let ribben = q6_ribben();
            let buren: Vec<u8> = (0..6).map(|i| p.actief ^ (1 << i)).collect();
            (
                json!({
                    "hoekpunten": 64,
                    "ribben": ribben.len(),
                    "actief": p.actief,
                    "actief_lijnen_onder_naar_boven": hexagram_lijnen(p.actief),
                    "buren_van_actief": buren,
                }),
                vec![
                    rij("Hoekpunten en ribben", format!("64 en {}", ribben.len())),
                    rij(
                        "Actief",
                        format!("{} (lijnen {})", p.actief, hexagram_lijnen(p.actief)),
                    ),
                ],
                format!("64 hoekpunten, {} ribben", ribben.len()),
            )
        }
    }
}

// ---------------------------------------------------------------- SVG

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn f(x: f64) -> String {
    let s = format!("{:.3}", rond(x));
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" { "0".into() } else { s }
}

fn openos(svg: &mut String, stand: Stand, r: f64) {
    let br = (r * 0.025).max(2.0);
    match stand {
        Stand::Waarde => {
            let _ = writeln!(svg, r#"  <circle class="openos" cx="0" cy="0" r="{}" fill="{LEVENDE_KLEUR}"/>"#, f(br));
        }
        Stand::Stilte => {
            let _ = writeln!(svg, r#"  <circle class="openos" cx="0" cy="0" r="{}" fill="none" stroke="{LEVENDE_KLEUR}"/>"#, f(br));
        }
        Stand::Gat => {
            // Een ring met een kerf van 40 graden bovenaan.
            let a0 = (-90.0f64 + 20.0).to_radians();
            let a1 = (-90.0f64 - 20.0 + 360.0).to_radians();
            let _ = writeln!(
                svg,
                r#"  <path class="openos" d="M {} {} A {} {} 0 1 1 {} {}" fill="none" stroke="{LEVENDE_KLEUR}" stroke-width="{}"/>"#,
                f(br * a0.cos()),
                f(br * a0.sin()),
                f(br),
                f(br),
                f(br * a1.cos()),
                f(br * a1.sin()),
                f(br * 0.4)
            );
        }
    }
}

fn render_svg(titel: &str, p: &Parameters) -> String {
    let r = p.straal;
    let w = r * 1.15;
    let lijn = f((r / 250.0).max(0.6));
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" width="{}" height="{}">"#,
        f(-w),
        f(-w),
        f(2.0 * w),
        f(2.0 * w),
        f(2.0 * w),
        f(2.0 * w)
    );
    let _ = writeln!(svg, "  <title>{}</title>", xml_escape(titel));
    let _ = writeln!(
        svg,
        r#"  <g fill="none" stroke="{LEVENDE_KLEUR}" stroke-width="{lijn}" stroke-linejoin="round">"#
    );
    match p.vorm {
        Vorm::Fresnel => {
            let stralen = fresnel_stralen(r, octaafpositie(p.frequentie_hz), FRESNEL_ZONES);
            // Vul elke tweede zone (tussen ring 2k en 2k+1) zodat de plaat echt focust.
            for (i, pr) in stralen.chunks(2).enumerate() {
                if let [binnen, buiten] = pr {
                    let _ = writeln!(
                        svg,
                        r#"    <path class="zone" data-zone="{}" d="M {} 0 A {b} {b} 0 1 0 {} 0 A {b} {b} 0 1 0 {} 0 Z M {} 0 A {o} {o} 0 1 1 {} 0 A {o} {o} 0 1 1 {} 0 Z" fill="{LEVENDE_KLEUR}" fill-opacity="0.18" fill-rule="evenodd"/>"#,
                        i,
                        f(*buiten),
                        f(-*buiten),
                        f(*buiten),
                        f(*binnen),
                        f(-*binnen),
                        f(*binnen),
                        b = f(*buiten),
                        o = f(*binnen),
                    );
                }
            }
            for s in &stralen {
                let _ = writeln!(svg, r#"    <circle class="ring" cx="0" cy="0" r="{}"/>"#, f(*s));
            }
        }
        Vorm::Vesica => {
            for c in [-r / 2.0, r / 2.0] {
                let _ = writeln!(svg, r#"    <circle class="cirkel" cx="{}" cy="0" r="{}"/>"#, f(c), f(r));
            }
            let s = cirkel_snijpunten(pt(-r / 2.0, 0.0), r, pt(r / 2.0, 0.0), r);
            if let [a, b] = s.as_slice() {
                let _ = writeln!(svg, r#"    <line class="as" x1="{}" y1="{}" x2="{}" y2="{}"/>"#, f(a.x), f(a.y), f(b.x), f(b.y));
                let _ = writeln!(svg, r#"    <line class="as" x1="{}" y1="0" x2="{}" y2="0"/>"#, f(-r / 2.0), f(r / 2.0));
                for q in [a, b] {
                    let _ = writeln!(svg, r#"    <circle class="snijpunt" cx="{}" cy="{}" r="{}" fill="{LEVENDE_KLEUR}"/>"#, f(q.x), f(q.y), f(r * 0.015));
                }
            }
        }
        Vorm::Sefirot => {
            let pos = sefirot_posities(r);
            let vind = |n: &str| pos.iter().find(|k| k.0 == n).map(|k| k.1).unwrap_or(pt(0.0, 0.0));
            for (letter, a, b) in SEFIROT_PADEN {
                let (pa, pb) = (vind(a), vind(b));
                let _ = writeln!(svg, r#"    <line class="pad" data-letter="{letter}" x1="{}" y1="{}" x2="{}" y2="{}"/>"#, f(pa.x), f(pa.y), f(pb.x), f(pb.y));
            }
            let kr = r * 0.085;
            for (naam, q, verborgen) in &pos {
                let stijl = if *verborgen {
                    r#" stroke-dasharray="3 3""#
                } else {
                    r##" fill="#1a1033""##
                };
                let _ = writeln!(svg, r#"    <circle class="sefira" data-naam="{}" cx="{}" cy="{}" r="{}"{stijl}/>"#, xml_escape(naam), f(q.x), f(q.y), f(kr));
            }
        }
        Vorm::SriYantra => {
            let schaal = 0.95 * r / 24.0;
            let _ = writeln!(svg, r#"    <circle class="cirkel" cx="0" cy="0" r="{}"/>"#, f(24.0 * schaal));
            for v in sri_vlakken().iter().filter(|v| v.hoeken.len() == 3) {
                let punten: Vec<String> = v
                    .hoeken
                    .iter()
                    .map(|q| format!("{},{}", f(q.x * schaal), f(-q.y * schaal)))
                    .collect();
                let _ = writeln!(svg, r#"    <polygon class="klein" points="{}" fill="{LEVENDE_KLEUR}" fill-opacity="0.08" stroke="none"/>"#, punten.join(" "));
            }
            for d in &SRI_DRIEHOEKEN {
                let punten: Vec<String> = d
                    .hoeken()
                    .iter()
                    .map(|q| format!("{},{}", f(q.x * schaal), f(-q.y * schaal)))
                    .collect();
                let _ = writeln!(svg, r#"    <polygon class="{}" points="{}"/>"#, if d.shakti { "shakti" } else { "shiva" }, punten.join(" "));
            }
        }
        Vorm::Q6 => {
            let pos = q6_projectie(r);
            let actief = p.actief;
            for (a, b) in q6_ribben() {
                let licht = a == actief || b == actief;
                let _ = writeln!(
                    svg,
                    r#"    <line class="{}" x1="{}" y1="{}" x2="{}" y2="{}"{}/>"#,
                    if licht { "rib actief" } else { "rib" },
                    f(pos[a as usize].x),
                    f(pos[a as usize].y),
                    f(pos[b as usize].x),
                    f(pos[b as usize].y),
                    if licht { "" } else { r#" stroke-opacity="0.35""# }
                );
            }
            for (h, q) in pos.iter().enumerate() {
                let is_actief = h as u8 == actief;
                let _ = writeln!(
                    svg,
                    r#"    <circle class="hoekpunt" data-hexagram="{h}" cx="{}" cy="{}" r="{}"{}/>"#,
                    f(q.x),
                    f(q.y),
                    f(r * if is_actief { 0.03 } else { 0.012 }),
                    if is_actief { format!(r#" fill="{LEVENDE_KLEUR}""#) } else { String::new() }
                );
            }
        }
    }
    let _ = writeln!(svg, "  </g>");
    openos(&mut svg, p.stand, r);
    let _ = writeln!(svg, "</svg>");
    svg
}

fn parameters_uit_lading(lading: &Value) -> Result<Parameters, KernFout> {
    let weiger = |w: &str| KernFout::UitbrengGeweigerd(format!("lading mist {w}"));
    let vorm = lading
        .get("vorm")
        .and_then(Value::as_str)
        .and_then(Vorm::lees)
        .ok_or_else(|| weiger("vorm"))?;
    let straal = lading.get("straal").and_then(Value::as_f64).ok_or_else(|| weiger("straal"))?;
    let frequentie_hz = lading
        .get("frequentie_hz")
        .and_then(Value::as_f64)
        .ok_or_else(|| weiger("frequentie_hz"))?;
    let actief = lading
        .get("actief_hexagram")
        .and_then(Value::as_u64)
        .filter(|&a| a < 64)
        .ok_or_else(|| weiger("actief_hexagram"))? as u8;
    let stand = lading
        .get("stand_naam")
        .and_then(Value::as_str)
        .and_then(lees_stand)
        .ok_or_else(|| weiger("stand_naam"))?;
    Ok(Parameters {
        titel: None,
        vorm,
        straal,
        frequentie_hz,
        actief,
        stand,
    })
}

pub struct YantraSoort;

impl Soort for YantraSoort {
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
            naam: "Yantra".into(),
            korte_zin: "Fresnel, vesica, Sefirot, Sri Yantra en Q6, exact berekend als SVG.".into(),
            richting: Richting::Midden,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![
                veld("titel", "Titel", VeldType::Tekst, "Avondyantra"),
                veld("vorm", "Vorm", VeldType::Keuze, "fresnel"),
                veld("straal", "Straal", VeldType::Getal, "200"),
                veld("frequentie_hz", "Toon in Hz", VeldType::Getal, "136.10"),
                veld("actief_hexagram", "Actief hexagram (0 tot en met 63)", VeldType::Getal, "0"),
                veld("stand_naam", "Stand", VeldType::Keuze, "waarde"),
                veld("tekst", "Of in woorden", VeldType::LangeTekst, "sri yantra op 136.1 Hz"),
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let p = lees_parameters(invoer)?;
        let titel = p
            .titel
            .clone()
            .unwrap_or_else(|| format!("{} op {:.2} Hz", p.vorm.naam(), p.frequentie_hz));
        let (geo, mut rijen, kern) = meetkunde(&p);
        rijen.insert(
            0,
            WeergaveRij {
                sleutel: "Vorm".into(),
                waarde: p.vorm.naam().into(),
                stand: p.stand,
            },
        );
        let lading = json!({
            "versie": 1,
            "titel": titel,
            "vorm": p.vorm.sleutel(),
            "straal": p.straal,
            "frequentie_hz": p.frequentie_hz,
            "octaafpositie": rond(octaafpositie(p.frequentie_hz)),
            "actief_hexagram": p.actief,
            "stand_naam": stand_sleutel(p.stand),
            "meetkunde": geo,
        });
        let mut vrij = BTreeMap::new();
        vrij.insert("titel".into(), Value::String(titel.clone()));
        vrij.insert("vorm".into(), Value::String(p.vorm.sleutel().into()));
        Ok(NormalisatieUitkomst {
            zoektekst: format!("yantra {} {} {titel}", p.vorm.sleutel(), p.vorm.naam()),
            samenvatting: format!("{}: {kern}.", p.vorm.naam()),
            titel,
            stand: p.stand,
            lading,
            levende_kleur: Some(LEVENDE_KLEUR.into()),
            gat_ernst: if p.stand == Stand::Gat { 0.5 } else { 0.0 },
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
        let p = parameters_uit_lading(lading)?;
        let svg = render_svg(titel, &p);
        Ok(UitbrengResultaat {
            bestandsnaam: "yantra.svg".into(),
            mime_type: "image/svg+xml".into(),
            samenvatting: format!("{} als SVG, straal {}", p.vorm.naam(), f(p.straal)),
            bytes: svg.into_bytes(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::Reader;
    use quick_xml::events::Event;

    fn normaliseer(v: Value) -> NormalisatieUitkomst {
        YantraSoort.normaliseer(&v, 0).expect("geldige invoer")
    }

    fn svg_van(v: Value) -> String {
        let u = normaliseer(v);
        let r = YantraSoort
            .uitbrengen(&u.titel, &u.lading, &u.vrijgeefbare_velden)
            .unwrap();
        assert_eq!(r.bestandsnaam, "yantra.svg");
        assert_eq!(r.mime_type, "image/svg+xml");
        assert!(!r.telt_voor_weekbudget);
        String::from_utf8(r.bytes).unwrap()
    }

    /// Leest de SVG met een echte XML-parser en telt elementen per (naam, class).
    fn tel_elementen(svg: &str) -> BTreeMap<(String, String), usize> {
        let mut reader = Reader::from_str(svg);
        let mut telling = BTreeMap::new();
        loop {
            match reader.read_event().expect("geldige XML") {
                Event::Start(e) | Event::Empty(e) => {
                    let naam = String::from_utf8(e.name().as_ref().to_vec()).unwrap();
                    let class = e
                        .attributes()
                        .filter_map(Result::ok)
                        .find(|a| a.key.as_ref() == b"class")
                        .map(|a| String::from_utf8(a.value.to_vec()).unwrap())
                        .unwrap_or_default();
                    *telling.entry((naam, class)).or_insert(0) += 1;
                }
                Event::Eof => break,
                _ => {}
            }
        }
        telling
    }

    fn aantal(t: &BTreeMap<(String, String), usize>, naam: &str, class: &str) -> usize {
        t.get(&(naam.to_string(), class.to_string())).copied().unwrap_or(0)
    }

    #[test]
    fn fresnel_volgt_de_wortelwet() {
        let st = fresnel_stralen(100.0, 0.0, 12);
        assert_eq!(st.len(), 12);
        for (i, r) in st.iter().enumerate() {
            let n = (i + 1) as f64;
            assert!((r - 100.0 * (n / 12.0).sqrt()).abs() < 1e-12);
        }
        // Gelijke oppervlakte per zone: r_n^2 groeit lineair.
        let st = fresnel_stralen(100.0, 0.25, 12);
        for w in st.windows(2) {
            assert!(((w[1] * w[1] - w[0] * w[0]) - 10_000.0 / 12.0).abs() < 1e-9);
        }
        assert!((octaafpositie(STANDAARD_SA_HZ * 1.5) - 1.5f64.log2()).abs() < 1e-12);
        assert!(octaafpositie(STANDAARD_SA_HZ * 2.0).abs() < 1e-12);
        let svg = svg_van(json!({"vorm": "fresnel"}));
        assert_eq!(aantal(&tel_elementen(&svg), "circle", "ring"), 12);
    }

    #[test]
    fn vesica_snijpunten_zijn_exact() {
        let r = 200.0;
        let s = cirkel_snijpunten(pt(-r / 2.0, 0.0), r, pt(r / 2.0, 0.0), r);
        assert_eq!(s.len(), 2);
        for q in &s {
            assert!(q.x.abs() < 1e-9);
            assert!((q.y.abs() - r * 3f64.sqrt() / 2.0).abs() < 1e-9);
            assert!(((q.x + r / 2.0).hypot(q.y) - r).abs() < 1e-9);
            assert!(((q.x - r / 2.0).hypot(q.y) - r).abs() < 1e-9);
        }
        let u = normaliseer(json!({"vorm": "vesica", "straal": 200.0}));
        let v = u.lading["meetkunde"]["verhouding"].as_f64().unwrap();
        assert!((v - 3f64.sqrt()).abs() < 1e-4);
        assert!(cirkel_snijpunten(pt(0.0, 0.0), 1.0, pt(5.0, 0.0), 1.0).is_empty());
    }

    #[test]
    fn sefirot_heeft_10_knopen_plus_daat_en_22_paden() {
        let u = normaliseer(json!({"vorm": "sefirot"}));
        let g = &u.lading["meetkunde"];
        assert_eq!(g["aantal_sefirot"], 10);
        let knopen = g["knopen"].as_array().unwrap();
        assert_eq!(knopen.len(), 11);
        assert_eq!(knopen.iter().filter(|k| k["verborgen"] == true).count(), 1);
        assert_eq!(knopen[3]["naam"], "Da'at");
        assert_eq!(knopen[0]["naam"], "Keter");
        assert_eq!(knopen[10]["naam"], "Malkuth");
        assert_eq!(g["paden"].as_array().unwrap().len(), 22);

        // Elk pad verbindt twee verschillende zichtbare sefirot, geen pad dubbel, en de boom is samenhangend.
        let zichtbaar: BTreeSet<&str> = SEFIROT_KNOPEN.iter().filter(|k| !k.3).map(|k| k.0).collect();
        let mut paren = BTreeSet::new();
        for (_, a, b) in SEFIROT_PADEN {
            assert!(zichtbaar.contains(a) && zichtbaar.contains(b) && a != b);
            assert!(paren.insert((a.min(b), a.max(b))));
        }
        let mut bereikt = BTreeSet::from(["Keter"]);
        loop {
            let voor = bereikt.len();
            for (_, a, b) in SEFIROT_PADEN {
                if bereikt.contains(a) || bereikt.contains(b) {
                    bereikt.insert(a);
                    bereikt.insert(b);
                }
            }
            if bereikt.len() == voor {
                break;
            }
        }
        assert_eq!(bereikt, zichtbaar);

        let t = tel_elementen(&svg_van(json!({"vorm": "sefirot"})));
        assert_eq!(aantal(&t, "circle", "sefira"), 11);
        assert_eq!(aantal(&t, "line", "pad"), 22);
    }

    #[test]
    fn sri_yantra_telt_de_vlakken_van_9_hoofddriehoeken_eerlijk() {
        assert_eq!(SRI_DRIEHOEKEN.iter().filter(|d| d.shakti).count(), 5);
        assert_eq!(SRI_DRIEHOEKEN.iter().filter(|d| !d.shakti).count(), 4);
        for d in &SRI_DRIEHOEKEN {
            // Shakti wijst omlaag (top onder de basis), Shiva omhoog; alle hoeken in de cirkel.
            assert_eq!(d.shakti, d.top > d.basis, "{}", d.naam);
            for q in d.hoeken() {
                assert!(q.x.hypot(q.y) <= 24.0 + 1e-9, "{} steekt buiten de cirkel", d.naam);
            }
        }
        let vlakken = sri_vlakken();
        let drie = vlakken.iter().filter(|v| v.hoeken.len() == 3).count();
        let overig = vlakken.len() - drie;
        if SRI_IS_BENADERING {
            // Vastgelegde uitkomst van de huidige benadering: verandert de tabel, dan moet dit mee.
            assert_eq!((drie, overig), (29, 57));
        } else {
            assert_eq!((drie, overig), (43, 0), "driehoeken={drie} overige vlakken={overig}");
        }
        // De figuur is spiegelsymmetrisch: de vlakken komen in gelijke paren links en rechts.
        let mut links = 0usize;
        let mut rechts = 0usize;
        for v in &vlakken {
            let zx: f64 = v.hoeken.iter().map(|q| q.x).sum::<f64>() / v.hoeken.len() as f64;
            if zx < -1e-6 {
                links += 1;
            } else if zx > 1e-6 {
                rechts += 1;
            }
        }
        assert_eq!(links, rechts);

        let u = normaliseer(json!({"vorm": "sriyantra"}));
        let g = &u.lading["meetkunde"];
        assert_eq!(g["driehoeken"], drie);
        assert_eq!(g["overige_vlakken"], overig);
        assert_eq!(g["benadering"], SRI_IS_BENADERING);
        assert_eq!(g["shakti"], 5);
        assert_eq!(g["shiva"], 4);
        assert!(u.samenvatting.contains("benadering") == SRI_IS_BENADERING);
        let t = tel_elementen(&svg_van(json!({"vorm": "sriyantra"})));
        assert_eq!(aantal(&t, "polygon", "klein"), drie);
        assert_eq!(aantal(&t, "polygon", "shakti") + aantal(&t, "polygon", "shiva"), 9);
    }

    #[test]
    fn arrangement_van_een_hexagram_heeft_6_punten_en_een_zeshoek() {
        let h = 3f64.sqrt();
        let boven = [pt(-1.0, -h / 3.0), pt(1.0, -h / 3.0), pt(0.0, 2.0 * h / 3.0)];
        let onder = [pt(-1.0, h / 3.0), pt(1.0, h / 3.0), pt(0.0, -2.0 * h / 3.0)];
        let mut seg = Vec::new();
        for t in [boven, onder] {
            seg.extend([(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
        }
        let v = arrangement_vlakken(&seg, 1e-6);
        assert_eq!(v.iter().filter(|x| x.hoeken.len() == 3).count(), 6);
        assert_eq!(v.iter().filter(|x| x.hoeken.len() == 6).count(), 1);
    }

    #[test]
    fn q6_heeft_64_hoekpunten_en_192_ribben() {
        let ribben = q6_ribben();
        assert_eq!(ribben.len(), 192);
        let mut graad = [0u8; 64];
        for (a, b) in &ribben {
            assert_eq!((a ^ b).count_ones(), 1);
            graad[*a as usize] += 1;
            graad[*b as usize] += 1;
        }
        assert!(graad.iter().all(|&g| g == 6));
        // Geen twee hoekpunten vallen in de projectie samen.
        let pos = q6_projectie(200.0);
        assert_eq!(pos.len(), 64);
        for i in 0..64 {
            for j in (i + 1)..64 {
                assert!((pos[i].x - pos[j].x).hypot(pos[i].y - pos[j].y) > 1.0, "{i} en {j}");
            }
        }
        let u = normaliseer(json!({"vorm": "q6", "actief_hexagram": 63}));
        assert_eq!(u.lading["meetkunde"]["hoekpunten"], 64);
        assert_eq!(u.lading["meetkunde"]["ribben"], 192);
        assert_eq!(u.lading["meetkunde"]["actief_lijnen_onder_naar_boven"], "111111");
        let t = tel_elementen(&svg_van(json!({"vorm": "q6", "actief_hexagram": 5})));
        assert_eq!(aantal(&t, "circle", "hoekpunt"), 64);
        assert_eq!(aantal(&t, "line", "rib") + aantal(&t, "line", "rib actief"), 192);
        assert_eq!(aantal(&t, "line", "rib actief"), 6);
    }

    #[test]
    fn tekst_stand_en_titel() {
        let u = normaliseer(json!("sri yantra op 204.15 Hz, gat"));
        assert_eq!(u.lading["vorm"], "sriyantra");
        assert_eq!(u.lading["frequentie_hz"], 204.15);
        assert_eq!(u.stand, Stand::Gat);
        assert_eq!(u.levende_kleur.as_deref(), Some("#b794f4"));
        let u = normaliseer(json!("hexagram 42 in de hyperkubus"));
        assert_eq!(u.lading["vorm"], "q6");
        assert_eq!(u.lading["actief_hexagram"], 42);
        let svg = svg_van(json!({"vorm": "vesica", "titel": "Lens <&> \"twee\""}));
        assert!(svg.contains("<title>Lens &lt;&amp;&gt; &quot;twee&quot;</title>"));
        assert!(!svg.contains('\u{2014}') && !svg.contains('\u{2013}'));
    }

    #[test]
    fn svg_is_deterministisch_en_geldig_voor_elke_vorm() {
        for vorm in ["fresnel", "vesica", "sefirot", "sriyantra", "q6"] {
            for stand in ["waarde", "stilte", "gat"] {
                let v = json!({"vorm": vorm, "stand_naam": stand, "straal": 120.0});
                let a = svg_van(v.clone());
                assert_eq!(a, svg_van(v));
                let t = tel_elementen(&a);
                assert_eq!(aantal(&t, "svg", ""), 1);
                assert!(t.keys().any(|(_, c)| c == "openos"));
                assert!(!a.contains("NaN") && !a.contains("inf"));
            }
        }
    }

    #[test]
    fn ongeldige_invoer_wordt_geweigerd() {
        for slecht in [
            json!({"vorm": "piramide"}),
            json!({"straal": 1.0}),
            json!({"straal": "groot"}),
            json!({"frequentie_hz": 5.0}),
            json!({"actief_hexagram": 64}),
            json!({"actief_hexagram": -1}),
            json!({"stand_naam": "vol"}),
            json!([1, 2]),
        ] {
            assert!(matches!(
                YantraSoort.normaliseer(&slecht, 0),
                Err(KernFout::OngeldigeInvoer { .. })
            ), "{slecht}");
        }
    }

    #[test]
    fn meta_klopt() {
        let m = YantraSoort.meta();
        assert_eq!(m.id, "yantra");
        assert_eq!(m.richting, Richting::Midden);
        assert_eq!(m.klasse, KlasseNaam::Eigen);
    }
}

