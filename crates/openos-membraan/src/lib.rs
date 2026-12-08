#![forbid(unsafe_code)]
//! Partitionering, duurzame bewerkingen en zichtgebonden projecties voor OpenOS.

pub mod dienst;
pub mod klasse;
mod kluis;
mod kosmos;
pub mod mandaat;
mod opslag;
pub mod proef;
pub mod vrijgave;
pub mod zicht;
pub mod zoek;

pub use dienst::*;
pub use klasse::*;
pub use kosmos::{Dagstaat, KosmosStand, MoireLink};
pub use mandaat::BeleidStand;
pub use proef::{AbVergelijk, AtoomDetail, AtoomWeergave, Tak};
pub use vrijgave::{KlantVrijgave, PubliekZicht, UitbrengAntwoord, VrijgaveGegevens};
pub use zicht::{PartitieId, Zicht};
pub use zoek::ZoekTreffer;

#[derive(Debug, thiserror::Error)]
pub enum MembraanFout {
    #[error("Deze bewerking valt buiten het zicht of mandaat")]
    GeenMandaat,
    #[error("Spoor of revisie niet gevonden")]
    NietGevonden,
    #[error("Het operatie-ID is al gebruikt met andere invoer")]
    Conflict,
    #[error("STOP is actief")]
    Gestopt,
    #[error("Het Amsterdamse weekbudget is verbruikt")]
    Weekbudget,
    #[error("Geen volgende stap op deze tak")]
    GeenStap,
    #[error("Ongeldige scope of onveilig opslagpad")]
    OnveiligPad,
    #[error("De opslag heeft al een schrijver")]
    Bezet,
    #[error("Beschadigde opslag: {0}")]
    Corrupt(String),
    #[error(transparent)]
    Kern(#[from] openos_kern::KernFout),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
pub(crate) type Resultaat<T> = Result<T, MembraanFout>;
