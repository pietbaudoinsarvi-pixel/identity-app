#![forbid(unsafe_code)]

//! Toetsen voor een vrijgegeven uiting. De kenmerkentoets verzamelt alle breuken.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Breuk {
    BeweegtZonderOorzaak(String),
    KostInSchaduw(String),
    UitgangDuurderDanIngang(String),
    NeeKleinerDanJa(String),
    MeerdereBrandpunten(String),
    SchijnOfTeller(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UitvoerKenmerk {
    pub beweegt_zonder_oorzaak: bool,
    pub heeft_teller_of_tracker: bool,
    pub heeft_merk_watermerk: bool,
    pub kost_en_onzekerheid_gelijkwaardig: bool,
    pub ingang_stappen: u8,
    pub uitgang_stappen: u8,
    pub ja_knop_gewicht: u8,
    pub nee_knop_gewicht: u8,
    pub heeft_keuze: bool,
    pub aantal_brandpunten: u8,
    pub bevat_em_dash: bool,
}

pub fn handproof(uit: &UitvoerKenmerk) -> Result<(), Vec<Breuk>> {
    let mut breuken = Vec::new();
    if uit.beweegt_zonder_oorzaak {
        breuken.push(Breuk::BeweegtZonderOorzaak(
            "Beweging zonder aanleiding.".into(),
        ));
    }
    if !uit.kost_en_onzekerheid_gelijkwaardig {
        breuken.push(Breuk::KostInSchaduw(
            "Geef kosten en onzekerheden hetzelfde gewicht als baten.".into(),
        ));
    }
    if uit.uitgang_stappen > uit.ingang_stappen {
        breuken.push(Breuk::UitgangDuurderDanIngang(
            "Teruggaan vraagt extra handelingen.".into(),
        ));
    }
    if uit.heeft_keuze && (uit.nee_knop_gewicht == 0 || uit.nee_knop_gewicht < uit.ja_knop_gewicht)
    {
        breuken.push(Breuk::NeeKleinerDanJa(
            "Geef weigeren of uitstellen een gelijkwaardige plek.".into(),
        ));
    }
    if uit.aantal_brandpunten != 1 {
        breuken.push(Breuk::MeerdereBrandpunten(
            "De uiting vraagt om precies één brandpunt.".into(),
        ));
    }
    if uit.heeft_teller_of_tracker || uit.heeft_merk_watermerk {
        breuken.push(Breuk::SchijnOfTeller(
            "De uiting bevat een teller, tracker of watermerk.".into(),
        ));
    }
    if uit.bevat_em_dash {
        breuken.push(streepbreuk());
    }
    if breuken.is_empty() {
        Ok(())
    } else {
        Err(breuken)
    }
}

fn streepbreuk() -> Breuk {
    Breuk::SchijnOfTeller("De uiting bevat een lange gedachtestreep.".into())
}

/// Lokale observatie over een artefact of handeling. Gebruik voor `onderwerp`
/// de naam van dat werk. De beoordeling heeft bewust geen Serde-implementatie.
#[derive(Debug, Clone)]
pub struct InterneBeoordeling {
    pub onderwerp: String,
    pub waarneming: String,
    pub grond: String,
    pub tegenspreekbaar: bool,
}

// Een beperkt, hoofdletterongevoelig patroonfilter voor de uitgaande weergave.
// Onbetrouwbare veldinhoud wordt bij het bouwen apart als tekst gecodeerd.
pub(crate) const SPOREN: &[&str] = &[
    "analytics",
    "gtag",
    "fbq",
    "powered by openos",
    "tracking-pixel",
    "tracking_pixel",
    "sendbeacon",
    "tracker.js",
    "tracking.js",
    "new image(",
    "googletagmanager",
    "share-counter",
    "?utm_",
    "&utm_",
    "&amp;utm_",
    "utm_source=",
    "utm_campaign=",
    "?ref=",
    "&ref=",
    "&amp;ref=",
];

pub fn toets_html_tekst(html: &str) -> Result<(), Vec<Breuk>> {
    let tekst = html.to_ascii_lowercase();
    let mut breuken = Vec::new();
    if html.contains('\u{2014}')
        || ["&mdash;", "&#8212;", "&#x2014;"]
            .iter()
            .any(|s| tekst.contains(s))
    {
        breuken.push(streepbreuk());
    }
    if SPOREN.iter().any(|s| tekst.contains(s)) {
        breuken.push(Breuk::SchijnOfTeller(
            "Volgcode, verwijsteller of merkvermelding.".into(),
        ));
    }
    let mut rest = tekst.as_str();
    while let Some((_, tag)) = rest.split_once('<') {
        let naam_einde = tag
            .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
            .unwrap_or(tag.len());
        let naam = &tag[..naam_einde];
        rest = &tag[naam_einde..];
        if !matches!(naam, "script" | "img") {
            continue;
        }
        let mut externe_bron = false;
        let mut pixel = false;
        while let Some((sleutel, waarde, over)) = attribuut(rest) {
            rest = over;
            match sleutel {
                "src" | "srcset" => {
                    let url = waarde.trim();
                    externe_bron |= url.split([',', ' ', '\t', '\r', '\n']).any(|bron| {
                        bron.starts_with("//")
                            || bron.starts_with("https:")
                            || bron.starts_with("http:")
                    });
                    pixel |= naam == "img"
                        && (url.contains("pixel")
                            || url.contains("beacon")
                            || url.contains("/track")
                            || url.starts_with("track"));
                }
                "width" | "height" => {
                    pixel |= naam == "img" && matches!(waarde, "0" | "1" | "1px" | "0px")
                }
                "hidden" => pixel |= naam == "img",
                "style" if naam == "img" => {
                    pixel |= waarde
                        .split(';')
                        .filter_map(|regel| regel.split_once(':'))
                        .any(|(k, v)| {
                            matches!(
                                (k.trim(), v.trim()),
                                ("display", "none")
                                    | ("visibility", "hidden")
                                    | ("width" | "height", "0" | "0px" | "1px")
                            )
                        });
                }
                _ => {}
            }
        }
        if externe_bron || pixel {
            breuken.push(Breuk::SchijnOfTeller(format!(
                "Externe bron of meetpixel in <{naam}>."
            )));
        }
        if naam == "script"
            && let Some((_, na_script)) = rest.split_once("</script")
        {
            rest = na_script;
        }
    }
    if breuken.is_empty() {
        Ok(())
    } else {
        Err(breuken)
    }
}

fn attribuut(tekst: &str) -> Option<(&str, &str, &str)> {
    let tekst = tekst.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
    let grens = tekst
        .find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '>' | '/'))
        .unwrap_or(tekst.len());
    if grens == 0 {
        return None;
    }
    let naam = &tekst[..grens];
    let rest = tekst[grens..].trim_start();
    let Some(rest) = rest.strip_prefix('=') else {
        return Some((naam, "", rest));
    };
    let rest = rest.trim_start();
    if let Some(quote @ ('\'' | '"')) = rest.chars().next() {
        let (waarde, na) = rest[1..].split_once(quote).unwrap_or((&rest[1..], ""));
        return Some((naam, waarde, na));
    }
    let grens = rest
        .find(|c: char| c.is_ascii_whitespace() || c == '>')
        .unwrap_or(rest.len());
    Some((naam, &rest[..grens], &rest[grens..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rustig() -> UitvoerKenmerk {
        UitvoerKenmerk {
            beweegt_zonder_oorzaak: false,
            heeft_teller_of_tracker: false,
            heeft_merk_watermerk: false,
            kost_en_onzekerheid_gelijkwaardig: true,
            ingang_stappen: 1,
            uitgang_stappen: 1,
            ja_knop_gewicht: 1,
            nee_knop_gewicht: 1,
            heeft_keuze: true,
            aantal_brandpunten: 1,
            bevat_em_dash: false,
        }
    }

    #[test]
    fn alle_breuken_in_een_keer() {
        let uit = UitvoerKenmerk {
            beweegt_zonder_oorzaak: true,
            heeft_teller_of_tracker: true,
            kost_en_onzekerheid_gelijkwaardig: false,
            uitgang_stappen: 2,
            nee_knop_gewicht: 0,
            aantal_brandpunten: 2,
            bevat_em_dash: true,
            ..rustig()
        };
        assert_eq!(handproof(&uit).unwrap_err().len(), 7);
        assert!(handproof(&rustig()).is_ok());
        assert!(
            handproof(&UitvoerKenmerk {
                heeft_keuze: false,
                nee_knop_gewicht: 0,
                ..rustig()
            })
            .is_ok()
        );
        for uit in [
            UitvoerKenmerk {
                ja_knop_gewicht: 2,
                ..rustig()
            },
            UitvoerKenmerk {
                ja_knop_gewicht: 0,
                nee_knop_gewicht: 0,
                ..rustig()
            },
            UitvoerKenmerk {
                heeft_merk_watermerk: true,
                ..rustig()
            },
            UitvoerKenmerk {
                aantal_brandpunten: 0,
                ..rustig()
            },
        ] {
            assert!(handproof(&uit).is_err());
        }
    }

    #[test]
    fn htmlpoort() {
        for tekst in [
            "\u{2014}",
            "&#x2014;",
            "&mdash;",
            "ANALYTICS",
            "gtag",
            "fbq(",
            "Powered by OpenOS",
            "<SCRIPT async SRC = 'HTTPS://voorbeeld.nl/x'>",
            "<script\nsrc=//voorbeeld.nl/x>",
            "<img alt='>' height=1 src=/open>",
            "<img src='/pixel.gif'>",
            "<img style='width: 1px; height: 1px' src='/open'>",
            "<img hidden src='open.gif'>",
            "<script>navigator.sendBeacon('/meting')</script>",
            "<img src='https://voorbeeld.nl/open'>",
            "<a href='/?ref=x'>delen</a>",
            "<a href='/?keuze=1&amp;ref=afzender'>delen</a>",
            "<a href='/?utm_medium=bijlage'>delen</a>",
        ] {
            assert!(toets_html_tekst(tekst).is_err(), "{tekst}");
        }
        assert!(
            toets_html_tekst("<h1>Een vraag?</h1><script type='application/json'>{}</script>")
                .is_ok()
        );
    }

    // Een tweede passende trait-implementatie maakt de type-inferentie ambigu
    // zodra iemand per ongeluk een Serde-trait toevoegt.
    #[test]
    fn beoordeling_blijft_lokaal() {
        trait ZonderSerialize<A> {
            fn toets() {}
        }
        impl<T> ZonderSerialize<()> for T {}
        impl<T: Serialize> ZonderSerialize<u8> for T {}
        trait ZonderDeserialize<A> {
            fn toets() {}
        }
        impl<T> ZonderDeserialize<()> for T {}
        impl<T: Deserialize<'static>> ZonderDeserialize<u8> for T {}
        <InterneBeoordeling as ZonderSerialize<_>>::toets();
        <InterneBeoordeling as ZonderDeserialize<_>>::toets();
    }
}
