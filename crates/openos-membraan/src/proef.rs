#![forbid(unsafe_code)]
use crate::{MembraanFout, PartitieId, Resultaat};
use openos_kern::{
    Beeld, BeeldInvoer, Envelop, NormalisatieUitkomst, Relatie, STANDAARD_SA_HZ, Spanning,
    WeergaveRij, bereken_beeld, bereken_spanning,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct AtoomWeergave {
    pub partitie: PartitieId,
    pub envelop: Envelop,
    pub samenvatting: String,
    pub weergave_rijen: Vec<WeergaveRij>,
    pub beeld: Beeld,
    pub spanning: Spanning,
}
#[derive(Clone, Debug, Serialize)]
pub struct AtoomDetail {
    pub atoom: AtoomWeergave,
    pub lading: Value,
    pub actieve_tak: String,
    pub takken: BTreeMap<String, Tak>,
    pub geschiedenis: Vec<Envelop>,
    pub herkomstlinks: Vec<Relatie>,
}
#[derive(Debug, Clone, Serialize)]
pub struct AbVergelijk {
    pub oud: AtoomWeergave,
    pub nieuw: AtoomWeergave,
}
#[derive(Debug, Clone, Serialize)]
pub struct Tak {
    pub kop: String,
    pub cursor: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Revisie {
    pub envelop: Envelop,
    pub inhoud: NormalisatieUitkomst,
}
impl Revisie {
    pub fn hash(&self) -> [u8; 32] {
        let mut hash = [0; 32];
        hex::decode_to_slice(&self.envelop.revisie_hash, &mut hash).expect("interne revisiehash");
        hash
    }
    pub fn weergave(&self, p: &PartitieId) -> AtoomWeergave {
        let hash = self.hash();
        let klasse = p.klasse();
        let stand = self.envelop.stand;
        let sp = bereken_spanning(&hash, stand, klasse, self.inhoud.gat_ernst);
        let eigen_gat: Vec<(u16, f32)> = sp
            .kerf_graden
            .map(|h| vec![(h, sp.ernst)])
            .unwrap_or_default();
        AtoomWeergave {
            partitie: p.clone(),
            envelop: self.envelop.clone(),
            samenvatting: self.inhoud.samenvatting.clone(),
            weergave_rijen: self.inhoud.weergave_rijen.clone(),
            spanning: sp,
            beeld: bereken_beeld(&BeeldInvoer {
                inhoud_hash: &hash,
                stand,
                klasse,
                levende_kleur: self.inhoud.levende_kleur.clone(),
                kind_hashes: &[],
                open_gaten: &eigen_gat,
                sa_hz: STANDAARD_SA_HZ,
            }),
        }
    }
}
pub(crate) struct Spoor {
    pub revisies: BTreeMap<String, Revisie>,
    pub takken: BTreeMap<String, Tak>,
    pub actief: String,
    vergelijk_met: Option<String>,
}
impl Default for Spoor {
    fn default() -> Self {
        Self {
            revisies: BTreeMap::new(),
            takken: BTreeMap::new(),
            actief: "hoofd".into(),
            vergelijk_met: None,
        }
    }
}
impl Spoor {
    pub fn nu(&self) -> &Revisie {
        &self.revisies[&self.takken[&self.actief].cursor]
    }
    pub fn voeg_toe(&mut self, r: Revisie) -> Resultaat<()> {
        let tak = self.takken.get(&self.actief);
        if r.envelop.vorige.as_ref() != tak.map(|t| &t.cursor)
            || r.envelop.revisie_hash.len() != 64
            || hex::decode(&r.envelop.revisie_hash).is_err()
        {
            return Err(MembraanFout::Corrupt("ongeldige revisieketen".into()));
        }
        if tak.is_some_and(|t| t.kop != t.cursor) {
            self.vergelijk_met = Some(self.actief.clone());
            self.actief = format!("proef-{}", self.takken.len());
        }
        let hash = r.envelop.revisie_hash.clone();
        self.revisies.insert(hash.clone(), r);
        self.takken.insert(
            self.actief.clone(),
            Tak {
                kop: hash.clone(),
                cursor: hash,
            },
        );
        Ok(())
    }
    pub fn stap(&self, redo: bool) -> Resultaat<String> {
        if !redo {
            return self
                .nu()
                .envelop
                .vorige
                .clone()
                .ok_or(MembraanFout::GeenStap);
        }
        let Tak { kop, cursor } = &self.takken[&self.actief];
        let mut h = kop;
        while h != cursor {
            let ouder = self.revisies[h]
                .envelop
                .vorige
                .as_ref()
                .ok_or(MembraanFout::GeenStap)?;
            if ouder == cursor {
                return Ok(h.clone());
            }
            h = ouder;
        }
        Err(MembraanFout::GeenStap)
    }
    pub fn vergelijk(&self, p: &PartitieId) -> Resultaat<AbVergelijk> {
        let oud = if let Some(tak) = &self.vergelijk_met {
            &self.takken[tak].kop
        } else {
            self.nu()
                .envelop
                .vorige
                .as_ref()
                .ok_or(MembraanFout::GeenStap)?
        };
        Ok(AbVergelijk {
            oud: self.revisies[oud].weergave(p),
            nieuw: self.nu().weergave(p),
        })
    }
    pub fn detail(&self, p: &PartitieId) -> AtoomDetail {
        let r = self.nu();
        let mut geschiedenis: Vec<_> = self.revisies.values().map(|r| r.envelop.clone()).collect();
        geschiedenis
            .sort_by(|a, b| (a.tijd_us, &a.revisie_hash).cmp(&(b.tijd_us, &b.revisie_hash)));
        AtoomDetail {
            atoom: r.weergave(p),
            lading: r.inhoud.lading.clone(),
            actieve_tak: self.actief.clone(),
            takken: self.takken.clone(),
            geschiedenis,
            herkomstlinks: r.envelop.relaties.clone(),
        }
    }
}
