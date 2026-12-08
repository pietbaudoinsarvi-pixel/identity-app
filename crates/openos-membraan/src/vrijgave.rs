#![forbid(unsafe_code)]
use crate::{
    Atoom, Eigen, Klasse, Kluis, MembraanFout, Muur, Open, PartitieId, Resultaat, proef::Revisie,
};
use openos_kern::{Soort, UitbrengResultaat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Alleen de vrijgavepoort kan dit bewijs uitgeven.
/// ```compile_fail
/// use openos_membraan::PubliekZicht;
/// let _: PubliekZicht<u8> = serde_json::from_str(r#"{"gegevens":7}"#).unwrap();
/// ```
/// ```compile_fail
/// use openos_membraan::PubliekZicht;
/// let namaak = PubliekZicht { gegevens: 7u8 };
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct PubliekZicht<D> {
    gegevens: D,
}
impl<D> PubliekZicht<D> {
    pub fn gegevens(&self) -> &D {
        &self.gegevens
    }
}
/// Een klantvrijgave draagt de genormaliseerde scope van de offerte.
/// ```compile_fail
/// use openos_membraan::KlantVrijgave;
/// let _: KlantVrijgave<u8> = serde_json::from_str(r#"{"scope":"klant","gegevens":1}"#).unwrap();
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct KlantVrijgave<D> {
    scope: String,
    gegevens: D,
}
impl<D> KlantVrijgave<D> {
    pub fn scope(&self) -> &str {
        &self.scope
    }
    pub fn gegevens(&self) -> &D {
        &self.gegevens
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VrijgaveGegevens {
    pub referentie: String,
    pub velden: BTreeMap<String, Value>,
    pub artefact: UitbrengResultaat,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UitbrengAntwoord {
    Publiek(PubliekZicht<VrijgaveGegevens>),
    Klant(KlantVrijgave<VrijgaveGegevens>),
}

trait PubliekeKlasse: Klasse {}
impl PubliekeKlasse for Open {}
impl PubliekeKlasse for Eigen {}
impl PubliekeKlasse for Kluis {}

fn publiek<K: PubliekeKlasse>(_: Atoom<K>, gegevens: VrijgaveGegevens) -> UitbrengAntwoord {
    UitbrengAntwoord::Publiek(PubliekZicht { gegevens })
}
fn klant(_: Atoom<Muur>, scope: &str, gegevens: VrijgaveGegevens) -> UitbrengAntwoord {
    UitbrengAntwoord::Klant(KlantVrijgave {
        scope: scope.into(),
        gegevens,
    })
}
pub(crate) fn verpak(
    p: &PartitieId,
    r: &Revisie,
    gegevens: VrijgaveGegevens,
) -> Resultaat<UitbrengAntwoord> {
    let e = &r.envelop;
    let n = &r.inhoud;
    Ok(match p {
        PartitieId::Open => publiek(Atoom::<Open>::lees(p, e, n)?, gegevens),
        PartitieId::Eigen => publiek(Atoom::<Eigen>::lees(p, e, n)?, gegevens),
        PartitieId::Muur(scope) => klant(Atoom::<Muur>::lees(p, e, n)?, scope, gegevens),
        PartitieId::Kluis => publiek(Atoom::<Kluis>::lees(p, e, n)?, gegevens),
    })
}
pub(crate) fn bereid(
    p: &PartitieId,
    r: &Revisie,
    soort: &dyn Soort,
    tijd_us: i64,
) -> Resultaat<VrijgaveGegevens> {
    let n = &r.inhoud;
    if soort.meta().klasse != p.klasse()
        || (*p == PartitieId::Kluis && n.vrijgeefbare_velden.is_empty())
    {
        return Err(MembraanFout::GeenMandaat);
    }
    // De geregistreerde Soort valideert het domeinmandaat en bouwt het artefact.
    let velden = &n.vrijgeefbare_velden;

    if n.lading
        .get("mandaat")
        .is_some_and(|v| v == &Value::Bool(false))
        || n.lading
            .get("mandaat_vervalt_us")
            .and_then(Value::as_i64)
            .is_some_and(|grens| tijd_us >= grens)
    {
        return Err(MembraanFout::GeenMandaat);
    }
    let artefact = soort.uitbrengen(&n.titel, &n.lading, velden)?;
    if *p == PartitieId::Kluis {
        // De volledige bron moet door de domeintoets. Bovendien moet het artefact
        // reproduceerbaar zijn met uitsluitend de expliciet vrijgegeven velden.
        let projectie = serde_json::to_value(velden)?;
        let titel = projectie
            .get("titel")
            .and_then(Value::as_str)
            .unwrap_or(&r.envelop.soort_id);
        if soort.uitbrengen(titel, &projectie, velden)? != artefact {
            return Err(MembraanFout::GeenMandaat);
        }
    }
    Ok(VrijgaveGegevens {
        referentie: format!("vrijgave/{}", r.envelop.revisie_hash),
        velden: velden.clone(),
        artefact,
    })
}
