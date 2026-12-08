#![forbid(unsafe_code)]

use crate::klasse::{KlasseNaam, Stand};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Standaard Sa-grondtoon in Hz (Opus Ronde 2: 136.10 Hz, rein gestemd).
pub const STANDAARD_SA_HZ: f64 = 136.10;

/// De 6 vaste harmonische plekken waarop een open Gat zacht tegen de tanpura mag zweven.
/// Formule: elke stem ligt op een echte boventoon van de Sa/Pa-drone (0,5 tot 1,2 Hz zweving).
pub const GAT_HARMONIEKEN: [(&str, f64, f64); 6] = [
    ("Sa'", 2.0, 5.1),         // 272.20 Hz (2e van Sa), +5.1 cent ~ 0.80 Hz zweving
    ("Re'", 9.0 / 4.0, 4.5),   // 306.23 Hz (3e van Pa), +4.5 cent ~ 0.80 Hz zweving
    ("Pa'", 3.0, 3.4),         // 408.30 Hz (3e van Sa), +3.4 cent ~ 0.80 Hz zweving
    ("Ni'", 15.0 / 4.0, 2.7),  // 510.38 Hz (5e van Pa), +2.7 cent ~ 0.80 Hz zweving
    ("Sa''", 4.0, 2.5),        // 544.40 Hz (4e van Sa), +2.5 cent ~ 0.79 Hz zweving
    ("Ga''", 5.0, 2.0),        // 680.50 Hz (5e van Sa), +2.0 cent ~ 0.79 Hz zweving
];

/// Eén ringzone van een Fresnel-zoneplaat (`r_n = R * sqrt((n + delta) / N)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    pub n: u8,
    pub fase: bool,
}

/// Het centrale punt van de Fresnel-zoneplaat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Punt {
    pub gevuld: bool,
    /// Alleen `Some("#rrggbb")` wanneer er in dit punt iets leeft (klank, kunst, live signaal).
    pub kleur: Option<String>,
}

/// De rand van de zoneplaat: enkel = privé/open, dubbel = achter de Muur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rand {
    Enkel,
    Dubbel,
}

/// Een opening (kerf) in de ring voor een open `Gat`. Minimaal 20 graden breed zodat hij op 16 px leest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kerf {
    pub start_graden: u16,
    pub breedte_graden: u16,
}

/// Eén hoorbare zwevingsstem voor een open `Gat` in de gestemde tanpura.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GatStem {
    pub plek: u8,
    pub naam: String,
    pub basis_hz: f64,
    pub cents: f64,
    pub zweving_hz: f64,
}

/// Groks verenigende zuivere spanningsfunctie: één waarheid voor oog (kerf), oor (zweving) en Muur (ringen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spanning {
    pub ringen: u8,
    pub kerf_graden: Option<u16>,
    pub kerf_breedte: u16,
    pub cents_afwijking: f64,
    pub ernst: f32,
}

/// De schaalonafhankelijke, zuiver in Rust berekende Fresnel-zoneplaatbeschrijving.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Beeld {
    pub zones: Vec<Zone>,
    pub delta: f32,
    pub punt: Punt,
    pub rand: Rand,
    pub kerven: Vec<Kerf>,
    pub stemmen: Vec<GatStem>,
    pub zichtbare_kinderen: usize,
    pub signatuur_hex: String,
}

/// Invoer voor de zuivere functie `bereken_beeld()`.
#[derive(Debug, Clone)]
pub struct BeeldInvoer<'a> {
    pub inhoud_hash: &'a [u8; 32],
    pub stand: Stand,
    pub klasse: KlasseNaam,
    pub levende_kleur: Option<String>,
    pub kind_hashes: &'a [[u8; 32]],
    pub open_gaten: &'a [(u16, f32)], // (hoek_graden, ernst 0.0..=1.0)
    pub sa_hz: f64,
}

/// Berekent de zuivere spanning van één atoom voor oog, oor en rand.
pub fn bereken_spanning(
    inhoud_hash: &[u8; 32],
    stand: Stand,
    klasse: KlasseNaam,
    ernst: f32,
) -> Spanning {
    let ringen = if klasse == KlasseNaam::Muur { 2 } else { 1 };
    if stand != Stand::Gat {
        return Spanning {
            ringen,
            kerf_graden: None,
            kerf_breedte: 0,
            cents_afwijking: 0.0,
            ernst: 0.0,
        };
    }
    let e = ernst.clamp(0.15, 1.0);
    let raw = u16::from_be_bytes([inhoud_hash[0], inhoud_hash[1]]);
    let hoek = raw % 360;
    let breedte = (20.0 + e * 28.0).round() as u16;
    let plek = (inhoud_hash[2] as usize) % GAT_HARMONIEKEN.len();
    let (_, _, max_cents) = GAT_HARMONIEKEN[plek];
    // 0.5 Hz tot 1.2 Hz zweving: schaal tussen 0.625x en 1.5x van de 0.8 Hz basis-cents
    let cents = ((max_cents * (0.625 + 0.875 * f64::from(e))) * 100.0).round() / 100.0;
    Spanning {
        ringen,
        kerf_graden: Some(hoek),
        kerf_breedte: breedte.max(20),
        cents_afwijking: cents,
        ernst: e,
    }
}

/// Zuivere functie `beeld(invoer) -> Beeld`.
/// Garandeert P3:
/// - Gelijke inhoud + kinderen -> gelijk beeld.
/// - Ongelijke inhoud of gemuteerd kind -> andere `delta` en/of `zones`.
/// - Scherfproef: stand, rand en fasebits zijn radiaal; elke kerf >= 20 graden.
pub fn bereken_beeld(invoer: &BeeldInvoer<'_>) -> Beeld {
    let mut hasher = Sha256::new();
    hasher.update(b"openos-beeld-v1:");
    hasher.update(invoer.inhoud_hash);
    hasher.update([match invoer.stand {
        Stand::Waarde => 1u8,
        Stand::Stilte => 2u8,
        Stand::Gat => 3u8,
    }]);
    hasher.update([match invoer.klasse {
        KlasseNaam::Open => 1u8,
        KlasseNaam::Eigen => 2u8,
        KlasseNaam::Kluis => 3u8,
        KlasseNaam::Muur => 4u8,
    }]);
    // Sorteer kindhashes zodat herordening zonder inhoudswijziging stabiel blijft,
    // terwijl iedere kind-mutatie of verwijdering de gecombineerde hash verandert.
    let mut gesorteerd: Vec<[u8; 32]> = invoer.kind_hashes.to_vec();
    gesorteerd.sort();
    for h in &gesorteerd {
        hasher.update(h);
    }
    let digest: [u8; 32] = hasher.finalize().into();

    // N = min(3 + floor(log2(1 + kinderen)), 24)
    let k = invoer.kind_hashes.len();
    let extra = if k == 0 {
        0usize
    } else {
        (usize::BITS - (k + 1).leading_zeros() - 1) as usize
    };
    let n_zones = (3 + extra).min(24);

    let mut zones = Vec::with_capacity(n_zones);
    for i in 0..n_zones {
        let byte = digest[i / 8];
        let bit = (byte >> (i % 8)) & 1 == 1;
        zones.push(Zone {
            n: (i + 1) as u8,
            fase: bit,
        });
    }

    // delta in [0.0, 1.0) uit bytes 28..32 -> elke diepe mutatie verschuift de ringen zichtbaar
    let raw_delta = u32::from_be_bytes([digest[28], digest[29], digest[30], digest[31]]);
    let delta = ((raw_delta as f64 / (u32::MAX as f64 + 1.0)) * 10_000.0).round() as f32 / 10_000.0;

    let mut kerven = Vec::new();
    let mut stemmen = Vec::new();
    let sa = if invoer.sa_hz > 20.0 {
        invoer.sa_hz
    } else {
        STANDAARD_SA_HZ
    };

    if invoer.stand == Stand::Gat {
        let ernst_eigen = invoer
            .open_gaten
            .first()
            .map(|(_, e)| *e)
            .unwrap_or(0.65);
        let sp = bereken_spanning(invoer.inhoud_hash, Stand::Gat, invoer.klasse, ernst_eigen);
        if let Some(h) = sp.kerf_graden {
            kerven.push(Kerf {
                start_graden: h,
                breedte_graden: sp.kerf_breedte,
            });
        }
    }
    let mut gebruikte_plekken = [false; 6];
    for (hoek, ernst) in invoer.open_gaten {
        let e = ernst.clamp(0.15, 1.0);
        let breedte = (20.0 + e * 28.0).round() as u16;
        kerven.push(Kerf {
            start_graden: hoek % 360,
            breedte_graden: breedte.max(20),
        });
        if stemmen.len() < 3 {
            // P3/Opus: hash-gebonden harmonische plek (uit de hoek), zodat het sluiten van Gat 1
            // nooit de toonhoogte van Gat 2 verschuift.
            let mut plek = (*hoek as usize) % GAT_HARMONIEKEN.len();
            for _ in 0..GAT_HARMONIEKEN.len() {
                if !gebruikte_plekken[plek] {
                    break;
                }
                plek = (plek + 1) % GAT_HARMONIEKEN.len();
            }
            if !gebruikte_plekken[plek] {
                gebruikte_plekken[plek] = true;
                let (naam, ratio, base_cents) = GAT_HARMONIEKEN[plek];
                let basis_hz = (sa * ratio * 100.0).round() / 100.0;
                let cents = ((base_cents * (0.625 + 0.875 * f64::from(e))) * 100.0).round() / 100.0;
                let f_detuned = basis_hz * 2.0_f64.powf(cents / 1200.0);
                let zweving_hz = ((f_detuned - basis_hz).abs() * 100.0).round() / 100.0;
                stemmen.push(GatStem {
                    plek: (plek + 1) as u8,
                    naam: naam.to_string(),
                    basis_hz,
                    cents,
                    zweving_hz,
                });
            }
        }
    }

    // Beperk kerven tot max 6 zodat het beeld altijd leesbaar blijft
    kerven.truncate(6);

    Beeld {
        zones,
        delta,
        punt: Punt {
            gevuld: invoer.stand == Stand::Waarde,
            kleur: invoer.levende_kleur.clone(),
        },
        rand: if invoer.klasse == KlasseNaam::Muur {
            Rand::Dubbel
        } else {
            Rand::Enkel
        },
        kerven,
        stemmen,
        zichtbare_kinderen: k,
        signatuur_hex: hex::encode(&digest[..12]),
    }
}

/// Constante, volledig informatie-vrije dubbele ring voor een Muur buiten het huidige Zicht (P1 non-interferentie).
/// Bevat exact nul kerven, nul stemmen, vaste zones en vaste delta, ongeacht wat er achter de Muur gebeurt.
pub fn stille_muur_beeld() -> Beeld {
    Beeld {
        zones: vec![
            Zone { n: 1, fase: true },
            Zone { n: 2, fase: false },
            Zone { n: 3, fase: true },
        ],
        delta: 0.25,
        punt: Punt {
            gevuld: false,
            kleur: None,
        },
        rand: Rand::Dubbel,
        kerven: Vec::new(),
        stemmen: Vec::new(),
        zichtbare_kinderen: 0,
        signatuur_hex: "000000000000000000000000".to_string(),
    }
}

/// Schaalregel van Opus: berekent hoeveel zones op een gegeven straal `r_px` en `dpr` zichtbaar blijven.
pub fn zichtbare_zones(totaal: usize, r_px: f32, dpr: f32) -> usize {
    let cap = ((r_px * dpr) / 3.0).floor().max(1.0) as usize;
    totaal.min(cap).min(24)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beeld_is_puur_en_gevoelig_voor_kindmutatie() {
        let h = [7u8; 32];
        let k1 = [1u8; 32];
        let k2 = [2u8; 32];
        let a = bereken_beeld(&BeeldInvoer {
            inhoud_hash: &h,
            stand: Stand::Waarde,
            klasse: KlasseNaam::Eigen,
            levende_kleur: None,
            kind_hashes: &[k1],
            open_gaten: &[],
            sa_hz: STANDAARD_SA_HZ,
        });
        let a_nogmaals = bereken_beeld(&BeeldInvoer {
            inhoud_hash: &h,
            stand: Stand::Waarde,
            klasse: KlasseNaam::Eigen,
            levende_kleur: None,
            kind_hashes: &[k1],
            open_gaten: &[],
            sa_hz: STANDAARD_SA_HZ,
        });
        let b = bereken_beeld(&BeeldInvoer {
            inhoud_hash: &h,
            stand: Stand::Waarde,
            klasse: KlasseNaam::Eigen,
            levende_kleur: None,
            kind_hashes: &[k2],
            open_gaten: &[],
            sa_hz: STANDAARD_SA_HZ,
        });
        assert_eq!(a, a_nogmaals);
        assert_ne!(a.signatuur_hex, b.signatuur_hex);
        assert_ne!(a.delta, b.delta);
    }

    #[test]
    fn stille_muur_is_constant_en_lekvrij() {
        let m = stille_muur_beeld();
        assert_eq!(m.rand, Rand::Dubbel);
        assert!(m.kerven.is_empty());
        assert!(m.stemmen.is_empty());
        assert_eq!(m.zichtbare_kinderen, 0);
    }

    #[test]
    fn gat_stemmen_zweven_tussen_0_4_en_1_3_hz() {
        let h = [42u8; 32];
        let b = bereken_beeld(&BeeldInvoer {
            inhoud_hash: &h,
            stand: Stand::Gat,
            klasse: KlasseNaam::Eigen,
            levende_kleur: None,
            kind_hashes: &[],
            open_gaten: &[(120, 0.5), (240, 1.0)],
            sa_hz: STANDAARD_SA_HZ,
        });
        assert_eq!(b.stemmen.len(), 2);
        for s in &b.stemmen {
            assert!(s.zweving_hz >= 0.4 && s.zweving_hz <= 1.4, "stem={s:?}");
        }
        for k in &b.kerven {
            assert!(k.breedte_graden >= 20);
        }
    }
}
