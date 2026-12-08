#![forbid(unsafe_code)]

use crate::mnemos::{markdown_tekst, weergavetekst};
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use chrono::{DateTime, Utc};
use quick_xml::{
    Reader, XmlVersion,
    encoding::Decoder,
    escape::resolve_xml_entity,
    events::{BytesStart, Event},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{Display, Write as _};

pub struct LeesfeedSoort;

#[derive(Deserialize)]
#[serde(default)]
struct Feed {
    titel: String,
    xml: String,
    tekst: String,
    limiet: usize,
    gelezen: Vec<String>,
}

impl Default for Feed {
    fn default() -> Self {
        Self {
            titel: String::new(),
            xml: String::new(),
            tekst: String::new(),
            limiet: 5,
            gelezen: Vec::new(),
        }
    }
}

#[derive(Default)]
struct RuwItem {
    id: String,
    titel: String,
    link: String,
    datum: String,
    samenvatting: String,
}

#[derive(Serialize)]
struct Item {
    id: String,
    titel: String,
    link: String,
    datum: Option<DateTime<Utc>>,
    samenvatting: String,
    gelezen: bool,
}

impl From<RuwItem> for Item {
    fn from(item: RuwItem) -> Self {
        let link = item.link.trim().to_owned();
        let datum = DateTime::parse_from_rfc3339(item.datum.trim())
            .or_else(|_| DateTime::parse_from_rfc2822(item.datum.trim()))
            .ok()
            .map(|datum| datum.with_timezone(&Utc));
        let titel = item.titel.trim().to_owned();
        let samenvatting = item.samenvatting.trim().to_owned();
        let id = match (item.id.trim(), link.as_str()) {
            ("", "") => {
                let inhoud = json!([titel, samenvatting, datum]);
                let hash = openos_kern::canonieke_hash(&inhoud);
                format!("item-{}", hex::encode(hash))
            }
            ("", link) => link.into(),
            (id, _) => id.into(),
        };
        Self {
            id,
            titel,
            link,
            datum,
            samenvatting,
            gelezen: false,
        }
    }
}

impl Item {
    fn titel(&self) -> &str {
        if self.titel.is_empty() {
            "Signaal"
        } else {
            &self.titel
        }
    }
}

#[derive(Clone, Copy)]
enum Veld {
    Id,
    Titel,
    Link,
    Datum,
    Samenvatting,
}

impl Veld {
    fn tekst(self, item: &mut RuwItem) -> &mut String {
        match self {
            Self::Id => &mut item.id,
            Self::Titel => &mut item.titel,
            Self::Link => &mut item.link,
            Self::Datum => &mut item.datum,
            Self::Samenvatting => &mut item.samenvatting,
        }
    }
}

fn invoerfout(reden: impl Display) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: "leesfeed".into(),
        reden: reden.to_string(),
    }
}

fn lees_feed(invoer: &Value) -> Result<Feed, KernFout> {
    if let Some(tekst) = invoer.as_str() {
        return Ok(Feed {
            tekst: tekst.into(),
            ..Feed::default()
        });
    }
    serde_json::from_value(invoer.clone()).map_err(invoerfout)
}

fn atom_link(element: &BytesStart<'_>, decoder: Decoder) -> Result<Option<String>, KernFout> {
    let mut href = None;
    let mut alternatief = true;
    for attribuut in element.attributes() {
        let attribuut = attribuut.map_err(invoerfout)?;
        match attribuut.key.as_ref() {
            b"href" => {
                href = Some(
                    attribuut
                        .decoded_and_normalized_value(XmlVersion::Implicit1_0, decoder)
                        .map_err(invoerfout)?
                        .into_owned(),
                )
            }
            b"rel" => {
                alternatief = attribuut
                    .decoded_and_normalized_value(XmlVersion::Implicit1_0, decoder)
                    .map_err(invoerfout)?
                    == "alternate"
            }
            _ => {}
        }
    }
    Ok(if alternatief { href } else { None })
}

fn parse_xml(xml: &str) -> Result<Vec<Item>, KernFout> {
    let mut lezer = Reader::from_str(xml);
    lezer.config_mut().expand_empty_elements = true;
    let mut pad: Vec<Vec<u8>> = Vec::new();
    let mut wortel_gezien = false;
    let mut actief: Option<(usize, RuwItem)> = None;
    let mut veld: Option<(usize, Veld)> = None;
    let mut items = Vec::new();

    loop {
        match lezer.read_event().map_err(invoerfout)? {
            Event::Start(element) => {
                let naam = element.local_name();
                let naam = naam.as_ref();
                if pad.is_empty() {
                    if wortel_gezien || !matches!(naam, b"rss" | b"feed") {
                        return Err(invoerfout("Verwacht één RSS- of Atom-feed."));
                    }
                    wortel_gezien = true;
                }
                let rss_item = naam == b"item"
                    && matches!(pad.as_slice(), [rss, kanaal] if rss == b"rss" && kanaal == b"channel");
                let atom_item =
                    naam == b"entry" && matches!(pad.as_slice(), [feed] if feed == b"feed");
                pad.push(naam.to_vec());
                let diepte = pad.len();
                if rss_item || atom_item {
                    actief = Some((diepte, RuwItem::default()));
                } else if let Some((itemdiepte, item)) = &mut actief
                    && diepte == *itemdiepte + 1
                {
                    let is_atom = pad[0] == b"feed";
                    let nieuw_veld = match (is_atom, naam) {
                        (_, b"title") => Some(Veld::Titel),
                        (false, b"guid") | (true, b"id") => Some(Veld::Id),
                        (false, b"pubDate") | (true, b"updated") => Some(Veld::Datum),
                        (false, b"description") | (true, b"summary") => Some(Veld::Samenvatting),
                        (false, b"link") => Some(Veld::Link),
                        (true, b"link") => {
                            if item.link.trim().is_empty()
                                && let Some(href) = atom_link(&element, lezer.decoder())?
                            {
                                item.link = href;
                            }
                            None
                        }
                        _ => None,
                    };
                    if let Some(nieuw_veld) = nieuw_veld {
                        veld = Some((diepte, nieuw_veld));
                    }
                }
            }
            Event::End(_) => {
                let diepte = pad.len();
                if veld.is_some_and(|(velddiepte, _)| velddiepte == diepte) {
                    veld = None;
                }
                if actief
                    .as_ref()
                    .is_some_and(|(itemdiepte, _)| *itemdiepte == diepte)
                    && let Some((_, item)) = actief.take()
                {
                    items.push(item.into());
                }
                pad.pop();
            }
            Event::Text(tekst) => {
                let tekst = tekst.xml10_content().map_err(invoerfout)?;
                if let (Some((_, veld)), Some((_, item))) = (veld, &mut actief) {
                    veld.tekst(item).push_str(&tekst);
                } else if pad.is_empty() && !tekst.trim().is_empty() {
                    return Err(invoerfout("Er staat tekst buiten de feed."));
                }
            }
            Event::CData(tekst) => {
                if let (Some((_, veld)), Some((_, item))) = (veld, &mut actief) {
                    veld.tekst(item)
                        .push_str(&tekst.xml10_content().map_err(invoerfout)?);
                }
            }
            Event::GeneralRef(referentie) => {
                let teken = referentie.resolve_char_ref().map_err(invoerfout)?;
                let entity = referentie.decode().map_err(invoerfout)?;
                let mut buffer = [0; 4];
                let tekst = if let Some(teken) = teken {
                    teken.encode_utf8(&mut buffer)
                } else {
                    resolve_xml_entity(&entity)
                        .ok_or_else(|| invoerfout("Onbekende XML-entiteit."))?
                };
                if let (Some((_, veld)), Some((_, item))) = (veld, &mut actief) {
                    veld.tekst(item).push_str(tekst);
                }
            }
            Event::DocType(_) => {
                return Err(invoerfout(
                    "De feed bevat een niet-ondersteunde documenttypedeclaratie.",
                ));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !wortel_gezien || !pad.is_empty() {
        return Err(invoerfout("De RSS- of Atom-feed is onvolledig."));
    }
    Ok(items)
}

fn canonieke_link(link: &str) -> String {
    let Some((schema, rest)) = link.trim().split_once("://") else {
        return link.trim().into();
    };
    let schema = schema.to_ascii_lowercase();
    if !matches!(schema.as_str(), "http" | "https") {
        return link.trim().into();
    }
    let grens = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, pad) = rest.split_at(grens);
    let pad = if pad.is_empty() { "/" } else { pad };
    format!("{schema}://{}{pad}", host.to_ascii_lowercase())
}

fn wortel(groepen: &mut [usize], mut index: usize) -> usize {
    while groepen[index] != index {
        groepen[index] = groepen[groepen[index]];
        index = groepen[index];
    }
    index
}

fn ontdubbel(items: &mut Vec<Item>, gelezen: &[String]) {
    items.sort_by(|links, rechts| {
        rechts
            .datum
            .cmp(&links.datum)
            .then_with(|| links.id.cmp(&rechts.id))
    });
    let gelezen_ids: HashSet<_> = gelezen.iter().map(|id| id.trim()).collect();
    let gelezen_links: HashSet<_> = gelezen.iter().map(|link| canonieke_link(link)).collect();
    let mut groepen: Vec<_> = (0..items.len()).collect();
    let mut ids = HashMap::new();
    let mut links = HashMap::new();
    let canonieke_links: Vec<_> = items
        .iter()
        .map(|item| canonieke_link(&item.link))
        .collect();
    for (index, item) in items.iter().enumerate() {
        let link = &canonieke_links[index];
        let op_id = ids.insert(item.id.as_str(), index);
        let op_link = if link.is_empty() {
            None
        } else {
            links.insert(link.as_str(), index)
        };
        for eerder in [op_id, op_link].into_iter().flatten() {
            let een = wortel(&mut groepen, eerder);
            let ander = wortel(&mut groepen, index);
            groepen[een.max(ander)] = een.min(ander);
        }
    }
    let mut gelezen_groepen = vec![false; items.len()];
    for (index, item) in items.iter().enumerate() {
        if gelezen_ids.contains(item.id.as_str())
            || (!canonieke_links[index].is_empty()
                && gelezen_links.contains(&canonieke_links[index]))
        {
            gelezen_groepen[wortel(&mut groepen, index)] = true;
        }
    }
    let mut index = 0;
    items.retain_mut(|item| {
        let behoud = wortel(&mut groepen, index) == index;
        item.gelezen = gelezen_groepen[index];
        index += 1;
        behoud
    });
}

fn signalen(feed: &Feed) -> Result<Vec<Item>, KernFout> {
    let mut items = if !feed.xml.trim().is_empty() {
        parse_xml(feed.xml.trim().trim_start_matches('\u{feff}'))?
    } else if !feed.tekst.trim().is_empty() {
        let id = format!(
            "notitie-{}",
            hex::encode(Sha256::digest(feed.tekst.trim().as_bytes()))
        );
        vec![
            RuwItem {
                id,
                titel: "Signaalnotitie".into(),
                samenvatting: feed.tekst.trim().into(),
                ..RuwItem::default()
            }
            .into(),
        ]
    } else {
        Vec::new()
    };
    ontdubbel(&mut items, &feed.gelezen);
    items.truncate(feed.limiet);
    Ok(items)
}

impl Soort for LeesfeedSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "leesfeed".into(),
            naam: "Leesfeed".into(),
            korte_zin: "Lees lokale RSS- en Atom-signalen en houd bij wat nog openstaat.".into(),
            richting: Richting::Bron,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                ("titel", "Titel", VeldType::Tekst, "Mijn Leeslamp"),
                (
                    "xml",
                    "RSS of Atom",
                    VeldType::LangeTekst,
                    "<rss version=\"2.0\"><channel></channel></rss>",
                ),
                ("limiet", "Aantal signalen", VeldType::Getal, "5"),
                ("gelezen", "Gelezen item-ID's", VeldType::Lijst, "[]"),
                (
                    "tekst",
                    "Signaalnotitie",
                    VeldType::LangeTekst,
                    "Artikel over archiveren bewaren.",
                ),
            ]
            .into_iter()
            .map(|(sleutel, label, soort, voorbeeld)| VeldSchema {
                sleutel: sleutel.into(),
                label: label.into(),
                soort,
                verplicht: false,
                voorbeeld: voorbeeld.into(),
            })
            .collect(),
        }
    }

    fn normaliseer(&self, invoer: &Value, _: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let feed = lees_feed(invoer)?;
        let items = signalen(&feed)?;
        let ongelezen = items.iter().filter(|item| !item.gelezen).count();
        let stand = if ongelezen > 0 {
            Stand::Gat
        } else {
            Stand::Stilte
        };
        let titel = weergavetekst(if feed.titel.trim().is_empty() {
            "Leeslamp"
        } else {
            feed.titel.trim()
        })
        .into_owned();
        let weergave_rijen = items
            .iter()
            .map(|item| WeergaveRij {
                sleutel: weergavetekst(item.titel()).into_owned(),
                waarde: if item.gelezen {
                    "Gelezen".into()
                } else {
                    weergavetekst(&item.samenvatting).into_owned()
                },
                stand: if item.gelezen {
                    Stand::Stilte
                } else {
                    Stand::Gat
                },
            })
            .collect();
        let zoektekst =
            std::iter::once(titel.as_str())
                .chain(items.iter().flat_map(|item| {
                    [item.titel(), item.samenvatting.as_str(), item.link.as_str()]
                }))
                .collect::<Vec<_>>()
                .join("\n");
        Ok(NormalisatieUitkomst {
            stand,
            zoektekst,
            lading: json!({
                "titel": titel, "xml": feed.xml, "tekst": feed.tekst, "limiet": feed.limiet,
                "gelezen": feed.gelezen, "items": items, "aantal_ongelezen": ongelezen,
            }),
            titel,
            samenvatting: format!("{ongelezen} ongelezen signalen."),
            levende_kleur: (ongelezen > 0).then(|| "#6cb4ee".into()),
            gat_ernst: (ongelezen as f32 * 0.1).min(0.5),
            vrijgeefbare_velden: BTreeMap::new(),
            weergave_rijen,
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let feed = lees_feed(lading)?;
        let items = signalen(&feed)?;
        let titel = markdown_tekst(&titel.split_whitespace().collect::<Vec<_>>().join(" "));
        let mut blad = format!("# {titel}\n");
        if items.is_empty() {
            blad.push_str("\nGeen signalen in dit uittreksel.\n");
        }
        for item in &items {
            let kop = markdown_tekst(
                &item
                    .titel()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            let _ = write!(blad, "\n## {kop}\n\n");
            if let Some(datum) = item.datum {
                let _ = writeln!(blad, "{}\n", datum.format("%Y-%m-%d"));
            }
            if !item.samenvatting.is_empty() {
                let _ = writeln!(blad, "{}\n", markdown_tekst(&item.samenvatting));
            }
            let link = item.link.as_str();
            let http = link.split_once("://").is_some_and(|(schema, rest)| {
                !rest.is_empty()
                    && (schema.eq_ignore_ascii_case("https") || schema.eq_ignore_ascii_case("http"))
            });
            if http
                && !link.contains(|c: char| {
                    c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '\\')
                })
            {
                let _ = writeln!(blad, "[Bron](<{}>)\n", link.replace('&', "&amp;"));
            } else if !item.link.is_empty() {
                let _ = writeln!(blad, "{}\n", markdown_tekst(&item.link));
            }
        }
        Ok(UitbrengResultaat {
            bestandsnaam: "leeslamp.md".into(),
            mime_type: "text/markdown".into(),
            bytes: blad.into_bytes(),
            samenvatting: "Leeslamp-uittreksel.".into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rss_datum_id_en_link_ontdubbelen_voor_limiet() {
        let xml = r#"<rss version="2.0"><channel>
          <title>Kanaal</title><link>https://voorbeeld.nl/</link>
          <item><guid>oud</guid><link>https://VOORBEELD.nl/nieuw</link><title>Oud</title></item>
          <item><guid>c</guid><title>C</title><pubDate>Tue, 08 Dec 2026 12:00:00 +0100</pubDate></item>
          <item><guid> b </guid><link>https://voorbeeld.nl/nieuw</link><title>Nieuw &amp; echt</title>
            <pubDate>Tue, 08 Dec 2026 11:00:00 GMT</pubDate><description><![CDATA[Een <b>bron</b>.]]></description></item>
          <item><guid>b</guid><title>Dubbel op ID</title><pubDate>Mon, 07 Dec 2026 11:00:00 GMT</pubDate></item>
        </channel></rss>"#;
        let uit = LeesfeedSoort
            .normaliseer(&json!({"xml":xml,"limiet":2,"gelezen":["oud"]}), 0)
            .unwrap();
        assert_eq!(uit.stand, Stand::Gat);
        assert_eq!(uit.levende_kleur.as_deref(), Some("#6cb4ee"));
        assert_eq!(uit.lading["aantal_ongelezen"], 1);
        assert_eq!(uit.lading["items"].as_array().unwrap().len(), 2);
        assert_eq!(uit.lading["items"][0]["id"], "b");
        assert_eq!(uit.lading["items"][0]["titel"], "Nieuw & echt");
        assert_eq!(uit.lading["items"][0]["gelezen"], true);
        assert_eq!(uit.lading["items"][0]["samenvatting"], "Een <b>bron</b>.");
        assert_eq!(uit.lading["items"][1]["id"], "c");
        let artefact = LeesfeedSoort
            .uitbrengen(&uit.titel, &uit.lading, &BTreeMap::new())
            .unwrap();
        assert_eq!(artefact.bestandsnaam, "leeslamp.md");
        assert_eq!(artefact.mime_type, "text/markdown");
        assert!(!artefact.telt_voor_weekbudget);
        let tekst = String::from_utf8(artefact.bytes).unwrap();
        assert!(tekst.contains("[Bron](<https://voorbeeld.nl/nieuw>)"));
        assert!(tekst.contains("\\<b\\>bron\\</b\\>"));
        assert!(!tekst.contains("Dubbel op ID"));
    }

    #[test]
    fn atom_namespace_href_entiteiten_en_gelezen_alias() {
        let xml = r#"<a:feed xmlns:a="http://www.w3.org/2005/Atom">
          <a:entry><a:id>nieuw</a:id><a:title>Licht &#38; kleur</a:title><a:updated>2026-12-08T10:00:00Z</a:updated>
            <a:link rel="self" href="https://voorbeeld.nl/feed"/><a:link href="https://voorbeeld.nl/licht?a=1&amp;b=2"/>
            <a:summary type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml">Nieuwe <strong>lezing</strong>.</div></a:summary>
          </a:entry>
          <a:entry><a:id>oud</a:id><a:title>Ouder</a:title><a:updated>2026-12-07T10:00:00Z</a:updated>
            <a:link rel="alternate" href="https://voorbeeld.nl/licht?a=1&amp;b=2"/>
          </a:entry>
        </a:feed>"#;
        let uit = LeesfeedSoort
            .normaliseer(&json!({"xml":xml,"gelezen":["oud"]}), 0)
            .unwrap();
        assert_eq!(uit.stand, Stand::Stilte);
        assert_eq!(uit.levende_kleur, None);
        assert_eq!(uit.lading["items"].as_array().unwrap().len(), 1);
        assert_eq!(uit.lading["items"][0]["id"], "nieuw");
        assert_eq!(uit.lading["items"][0]["titel"], "Licht & kleur");
        assert_eq!(
            uit.lading["items"][0]["link"],
            "https://voorbeeld.nl/licht?a=1&b=2"
        );
        assert_eq!(uit.lading["items"][0]["samenvatting"], "Nieuwe lezing.");
    }

    #[test]
    fn notitie_heeft_stabiele_id_en_kapotte_xml_wordt_geweigerd() {
        let notitie = LeesfeedSoort
            .normaliseer(&json!("Bewaar dit artikel."), 0)
            .unwrap();
        assert_eq!(notitie.stand, Stand::Gat);
        assert_eq!(notitie.lading["limiet"], 5);
        let mut gemarkeerd = notitie.lading;
        gemarkeerd["gelezen"] = json!([gemarkeerd["items"][0]["id"]]);
        let gelezen = LeesfeedSoort.normaliseer(&gemarkeerd, 1).unwrap();
        assert_eq!(gelezen.stand, Stand::Stilte);
        assert!(
            LeesfeedSoort
                .normaliseer(&json!({"xml":"<rss><channel>"}), 0)
                .is_err()
        );
    }
}
