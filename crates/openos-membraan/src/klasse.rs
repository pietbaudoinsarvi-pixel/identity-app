#![forbid(unsafe_code)]
use crate::{MembraanFout, PartitieId, Resultaat};
use openos_kern::{Envelop, NormalisatieUitkomst, WeergaveRij};
use serde_json::Value;
use std::{collections::BTreeMap, marker::PhantomData};

mod verzegeld {
    #![forbid(unsafe_code)]
    pub trait Zegel {}
}
pub trait Klasse: verzegeld::Zegel {
    #[doc(hidden)]
    const NAAM: openos_kern::KlasseNaam;
}
macro_rules! klassen { ($($k:ident),+) => {$(
    #[derive(Debug)] pub enum $k {}
    impl verzegeld::Zegel for $k {}
    impl Klasse for $k {const NAAM: openos_kern::KlasseNaam = openos_kern::KlasseNaam::$k;}
)+}; }
klassen!(Open, Eigen, Kluis, Muur);

pub struct Atoom<K: Klasse> {
    envelop: Envelop,
    lading: Value,
    samenvatting: String,
    levende_kleur: Option<String>,
    gat_ernst: f32,
    vrijgeefbaar: BTreeMap<String, Value>,
    weergave_rijen: Vec<WeergaveRij>,
    klasse: PhantomData<K>,
}
impl<K: Klasse> Atoom<K> {
    pub(crate) fn lees(p: &PartitieId, e: &Envelop, n: &NormalisatieUitkomst) -> Resultaat<Self> {
        if p.klasse() != K::NAAM {
            return Err(MembraanFout::GeenMandaat);
        }
        Ok(Self {
            envelop: e.clone(),
            lading: n.lading.clone(),
            samenvatting: n.samenvatting.clone(),
            levende_kleur: n.levende_kleur.clone(),
            gat_ernst: n.gat_ernst,
            vrijgeefbaar: n.vrijgeefbare_velden.clone(),
            weergave_rijen: n.weergave_rijen.clone(),
            klasse: PhantomData,
        })
    }
    pub fn envelop(&self) -> &Envelop {
        &self.envelop
    }
    pub fn lading(&self) -> &Value {
        &self.lading
    }
    pub fn samenvatting(&self) -> &str {
        &self.samenvatting
    }
    pub fn levende_kleur(&self) -> Option<&str> {
        self.levende_kleur.as_deref()
    }
    pub fn gat_ernst(&self) -> f32 {
        self.gat_ernst
    }
    pub fn vrijgeefbaar(&self) -> &BTreeMap<String, Value> {
        &self.vrijgeefbaar
    }
    pub fn weergave_rijen(&self) -> &[WeergaveRij] {
        &self.weergave_rijen
    }
}
