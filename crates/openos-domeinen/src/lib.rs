#![forbid(unsafe_code)]

pub mod agents;
pub mod fightloop;
pub mod identity;
pub mod kunst;
pub mod leesfeed;
pub mod leeslamp;
pub mod mnemos;
pub mod modernpeople;
pub mod nada;
pub mod offerte;
pub mod openos;
pub mod ritme;
pub mod substrate;
pub mod taal;
pub mod wanneertje;
pub mod yantra;

use openos_kern::Register;
use std::sync::Arc;

/// Registreert alle 16 echte domeinen op een open `Register` zonder dat `openos-kern` ze kent.
pub fn registreer_alle_domeinen(reg: &mut Register) {
    reg.registreer(Arc::new(substrate::SubstrateSoort));
    reg.registreer(Arc::new(agents::AgentSSoort));
    reg.registreer(Arc::new(mnemos::MnemosSoort));
    reg.registreer(Arc::new(leesfeed::LeesfeedSoort));
    reg.registreer(Arc::new(leeslamp::LeeslampSoort));
    reg.registreer(Arc::new(fightloop::FightloopSoort));
    reg.registreer(Arc::new(offerte::OfferteSoort));
    reg.registreer(Arc::new(wanneertje::WanneertjeSoort));
    reg.registreer(Arc::new(taal::TaalSoort));
    reg.registreer(Arc::new(kunst::KunstSoort));
    reg.registreer(Arc::new(nada::NadaSoort));
    reg.registreer(Arc::new(yantra::YantraSoort));
    reg.registreer(Arc::new(ritme::RitmeSoort));
    reg.registreer(Arc::new(identity::IdentitySoort));
    reg.registreer(Arc::new(modernpeople::ModernPeopleSoort));
    reg.registreer(Arc::new(openos::OpenOsSoort));
}
