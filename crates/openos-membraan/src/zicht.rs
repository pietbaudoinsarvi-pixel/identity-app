#![forbid(unsafe_code)]
use crate::{MembraanFout, Resultaat};
use openos_kern::KlasseNaam;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitieId {
    Open,
    Eigen,
    Kluis,
    Muur(#[serde(deserialize_with = "lees_scope", serialize_with = "schrijf_scope")] String),
}

fn lees_scope<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    normaliseer_scope(&String::deserialize(d)?).map_err(serde::de::Error::custom)
}
fn schrijf_scope<S: serde::Serializer>(scope: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&normaliseer_scope(scope).map_err(serde::ser::Error::custom)?)
}
fn normaliseer_scope(scope: &str) -> Resultaat<String> {
    let s = scope.trim().to_ascii_lowercase();
    if !(1..=32).contains(&s.len())
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
    {
        return Err(MembraanFout::OnveiligPad);
    }
    Ok(s)
}
impl PartitieId {
    pub fn muur(scope: &str) -> Resultaat<Self> {
        normaliseer_scope(scope).map(Self::Muur)
    }
    pub(crate) fn normaal(&self) -> Resultaat<Self> {
        match self {
            Self::Muur(s) => Self::muur(s),
            p => Ok(p.clone()),
        }
    }
    pub fn klasse(&self) -> KlasseNaam {
        match self {
            Self::Open => KlasseNaam::Open,
            Self::Eigen => KlasseNaam::Eigen,
            Self::Kluis => KlasseNaam::Kluis,
            Self::Muur(_) => KlasseNaam::Muur,
        }
    }
    pub(crate) fn map(&self) -> Resultaat<PathBuf> {
        Ok(match self.normaal()? {
            Self::Open => "open".into(),
            Self::Eigen => "eigen".into(),
            Self::Kluis => "kluis".into(),
            Self::Muur(s) => PathBuf::from("muur").join(hex::encode(Sha256::digest(s.as_bytes()))),
        })
    }
}

/// Een gesloten selectie. Een rand kiest het zicht na authenticatie.
#[derive(Clone, Debug)]
pub struct Zicht {
    partities: Vec<PartitieId>,
}
impl Zicht {
    pub fn voor_partitie(partitie: PartitieId) -> Resultaat<Self> {
        match partitie {
            PartitieId::Open => Ok(Self {
                partities: vec![PartitieId::Open],
            }),
            PartitieId::Eigen => Ok(Self::prive_basis()),
            PartitieId::Kluis => Ok(Self::met_kluis()),
            PartitieId::Muur(s) => Self::muur(&s),
        }
    }
    pub fn prive_basis() -> Self {
        Self {
            partities: vec![PartitieId::Open, PartitieId::Eigen],
        }
    }
    pub fn met_kluis() -> Self {
        Self {
            partities: vec![PartitieId::Open, PartitieId::Eigen, PartitieId::Kluis],
        }
    }
    pub fn muur(scope: &str) -> Resultaat<Self> {
        Ok(Self {
            partities: vec![PartitieId::Open, PartitieId::muur(scope)?],
        })
    }
    pub fn staat_toe(&self, p: &PartitieId) -> bool {
        self.partities.contains(p)
    }
    pub fn partities(&self) -> &[PartitieId] {
        &self.partities
    }
    // Open is leesbaar vanaf de klantzijde. Schrijven in Open zou een terugkanaal vormen.
    pub(crate) fn mag_schrijven(&self, p: &PartitieId) -> bool {
        self.staat_toe(p)
            && !(p == &PartitieId::Open
                && self
                    .partities
                    .iter()
                    .any(|id| matches!(id, PartitieId::Muur(_))))
    }
}
