#![forbid(unsafe_code)]

//! Leeslamp: een rustige, lokale leesplek. Formaten, de zes leesmaterialen, leesvoortgang,
//! aantekeningen, opzoekcontext, automatische categorieën en het opruimen van dubbele boeken
//! volgen de regels van de echte Leeslamp (`dedupe.js`, `autocat.js`, `ask.js`, `app.js`).
//! Alles werkt zonder netwerk.

use crate::mnemos::weergavetekst;
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

pub struct LeeslampSoort;

const SOORT: &str = "leeslamp";
/// Weergavenaam voor een boek zonder categorie.
pub const GEEN_CATEGORIE: &str = "Geen categorie";
/// Tekens vóór de selectie die meegaan bij Uitleggen (Leeslamp `passageContext`).
pub const CONTEXT_VOOR: usize = 4000;
/// Tekens na de selectie die meegaan bij Uitleggen.
pub const CONTEXT_NA: usize = 1500;
/// Langste selectie die Leeslamp laat opzoeken of uitleggen.
pub const MAX_SELECTIE: usize = 2000;
/// Vanaf deze voortgang staat een boek niet meer onder Nu aan het lezen.
pub const UIT_GRENS_PCT: f32 = 98.0;

const KOPER_LICHT: &str = "#925331";
const KOPER_DONKER: &str = "#d4a080";

fn invoerfout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT.into(),
        reden: reden.into(),
    }
}

// ---------------------------------------------------------------------------
// Formaten
// ---------------------------------------------------------------------------

/// De bestandsformaten die Leeslamp opent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Formaat {
    Epub,
    Mobi,
    Azw,
    Azw3,
    Prc,
    Fb2,
    Fbz,
    Cbz,
    Pdf,
    Txt,
    Md,
    Markdown,
    Html,
    Htm,
    Docx,
}

impl Formaat {
    pub const ALLE: [Self; 15] = [
        Self::Epub,
        Self::Mobi,
        Self::Azw,
        Self::Azw3,
        Self::Prc,
        Self::Fb2,
        Self::Fbz,
        Self::Cbz,
        Self::Pdf,
        Self::Txt,
        Self::Md,
        Self::Markdown,
        Self::Html,
        Self::Htm,
        Self::Docx,
    ];

    pub fn sleutel(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Mobi => "mobi",
            Self::Azw => "azw",
            Self::Azw3 => "azw3",
            Self::Prc => "prc",
            Self::Fb2 => "fb2",
            Self::Fbz => "fbz",
            Self::Cbz => "cbz",
            Self::Pdf => "pdf",
            Self::Txt => "txt",
            Self::Md => "md",
            Self::Markdown => "markdown",
            Self::Html => "html",
            Self::Htm => "htm",
            Self::Docx => "docx",
        }
    }

    /// Herkent een formaat aan zijn naam of extensie. CBR en onbekende formaten worden eerlijk geweigerd.
    pub fn herken(tekst: &str) -> Result<Self, KernFout> {
        let sleutel = tekst.trim().trim_start_matches('.').to_ascii_lowercase();
        if sleutel == "cbr" {
            return Err(invoerfout(
                "CBR wordt niet ondersteund. Zet het stripboek om naar CBZ en kies het dan opnieuw.",
            ));
        }
        Self::ALLE
            .into_iter()
            .find(|formaat| formaat.sleutel() == sleutel)
            .ok_or_else(|| {
                invoerfout(format!(
                    "Leeslamp opent geen {}-bestanden. Wel: {}.",
                    weergavetekst(&sleutel),
                    Self::ALLE.map(Self::sleutel).join(", ")
                ))
            })
    }

    /// Leidt het formaat af uit een bestandsnaam met een gewone extensie.
    pub fn uit_bestandsnaam(naam: &str) -> Option<Result<Self, KernFout>> {
        let (_, extensie) = naam.trim().rsplit_once('.')?;
        let gewoon = (1..=8).contains(&extensie.len())
            && extensie.chars().all(|teken| teken.is_ascii_alphanumeric());
        gewoon.then(|| Self::herken(extensie))
    }

    /// Herschaalbare formaten laten lettergrootte en thema toe; pdf en cbz liggen vast.
    pub fn herschaalbaar(self) -> bool {
        !matches!(self, Self::Pdf | Self::Cbz)
    }
}

// ---------------------------------------------------------------------------
// De zes leesmaterialen en typografie
// ---------------------------------------------------------------------------

/// De zes zelfstandige leesmaterialen van Leeslamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeesThema {
    #[default]
    Dag,
    Sepia,
    Grijs,
    Schemer,
    Nacht,
    Zwart,
}

/// Kleurtokens van één leesmateriaal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemaTokens {
    pub achtergrond: &'static str,
    pub tekst: &'static str,
    pub link: &'static str,
    /// Haarlijn: 18% tekstkleur in de achtergrond, zoals `--rline` in Leeslamp.
    pub haarlijn: &'static str,
    /// Koperen accent voor acties en voortgang.
    pub koper: &'static str,
    pub donker: bool,
}

impl LeesThema {
    pub const ALLE: [Self; 6] = [
        Self::Dag,
        Self::Sepia,
        Self::Grijs,
        Self::Schemer,
        Self::Nacht,
        Self::Zwart,
    ];

    pub fn sleutel(self) -> &'static str {
        match self {
            Self::Dag => "dag",
            Self::Sepia => "sepia",
            Self::Grijs => "grijs",
            Self::Schemer => "schemer",
            Self::Nacht => "nacht",
            Self::Zwart => "zwart",
        }
    }

    pub fn naam(self) -> &'static str {
        match self {
            Self::Dag => "Dag",
            Self::Sepia => "Sepia",
            Self::Grijs => "Grijs",
            Self::Schemer => "Schemer",
            Self::Nacht => "Nacht",
            Self::Zwart => "Zwart",
        }
    }

    /// De kleuren uit `THEMES` in Leeslamp `app.js`, met het koper van de app-chroom.
    pub fn tokens(self) -> ThemaTokens {
        let (achtergrond, tekst, link, haarlijn, donker) = match self {
            Self::Dag => ("#fffffc", "#252b28", "#376455", "#d8d9d6", false),
            Self::Sepia => ("#f1e8d7", "#514333", "#835329", "#d4cab9", false),
            Self::Grijs => ("#e2e6e1", "#303832", "#365f54", "#c2c7c2", false),
            Self::Schemer => ("#303735", "#dce2d9", "#b7cfc2", "#4f5653", true),
            Self::Nacht => ("#181c1a", "#cbd2c9", "#a9c9b9", "#383d3a", true),
            Self::Zwart => ("#000000", "#bdc5bc", "#a9c9b9", "#222322", true),
        };
        ThemaTokens {
            achtergrond,
            tekst,
            link,
            haarlijn,
            koper: if donker { KOPER_DONKER } else { KOPER_LICHT },
            donker,
        }
    }

    /// Onbekende namen vallen terug op Dag, net als in Leeslamp.
    pub fn herken(tekst: &str) -> Self {
        match vouw(tekst).as_str() {
            "sepia" => Self::Sepia,
            "grijs" | "grey" | "gray" => Self::Grijs,
            "schemer" | "dusk" => Self::Schemer,
            "nacht" | "night" => Self::Nacht,
            "zwart" | "black" => Self::Zwart,
            _ => Self::Dag,
        }
    }
}

/// Hoe de tekst over het scherm loopt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PaginaModus {
    #[serde(rename = "pagina_1")]
    Pagina1,
    #[default]
    #[serde(rename = "pagina_2")]
    Pagina2,
    #[serde(rename = "scroll")]
    Scroll,
}

impl PaginaModus {
    pub fn sleutel(self) -> &'static str {
        match self {
            Self::Pagina1 => "pagina_1",
            Self::Pagina2 => "pagina_2",
            Self::Scroll => "scroll",
        }
    }

    pub fn naam(self) -> &'static str {
        match self {
            Self::Pagina1 => "1 pagina",
            Self::Pagina2 => "2 pagina's",
            Self::Scroll => "scrollen",
        }
    }

    pub fn herken(tekst: &str) -> Self {
        match vouw(tekst).as_str() {
            "pagina_1" | "1" | "een" => Self::Pagina1,
            "scroll" | "scrollen" | "scrolled" => Self::Scroll,
            _ => Self::Pagina2,
        }
    }
}

/// Leesvoorkeuren uit het Aa-paneel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Typografie {
    /// 12 tot en met 32 px, standaard 18 (Leeslamp `defaults.size`).
    pub lettergrootte_px: u8,
    /// Regelbreedte in tekens, 40 tot en met 90.
    pub tekstbreedte_ch: u8,
    pub pagina_modus: PaginaModus,
}

impl Default for Typografie {
    fn default() -> Self {
        Self {
            lettergrootte_px: 18,
            tekstbreedte_ch: 66,
            pagina_modus: PaginaModus::Pagina2,
        }
    }
}

impl Typografie {
    fn begrensd(lettergrootte: Option<f64>, breedte: Option<f64>, modus: &str) -> Self {
        let standaard = Self::default();
        let begrens = |waarde: Option<f64>, laag: f64, hoog: f64, anders: u8| {
            waarde.map_or(anders, |w| w.round().clamp(laag, hoog) as u8)
        };
        Self {
            lettergrootte_px: begrens(lettergrootte, 12.0, 32.0, standaard.lettergrootte_px),
            tekstbreedte_ch: begrens(breedte, 40.0, 90.0, standaard.tekstbreedte_ch),
            pagina_modus: PaginaModus::herken(modus),
        }
    }
}

// ---------------------------------------------------------------------------
// Boek
// ---------------------------------------------------------------------------

/// Waar het bestand van een boek vandaan komt; bepaalt wie wint bij dubbele boeken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bron {
    /// Uit een gekoppelde map op dit apparaat.
    Gekoppeld,
    /// Het bestand staat in de cloud.
    Cloud,
    /// Geïmporteerd in de app-opslag.
    #[default]
    #[serde(alias = "geïmporteerd", alias = "import")]
    Geimporteerd,
}

impl Bron {
    fn prioriteit(self) -> u8 {
        match self {
            Self::Gekoppeld => 2,
            Self::Cloud => 1,
            Self::Geimporteerd => 0,
        }
    }

    fn sleutel(self) -> &'static str {
        match self {
            Self::Gekoppeld => "gekoppeld",
            Self::Cloud => "cloud",
            Self::Geimporteerd => "geimporteerd",
        }
    }
}

/// Een markering of citaat met een eigen notitie.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Aantekening {
    pub citaat: String,
    pub notitie: String,
    pub positie: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum AantekeningInvoer {
    Tekst(String),
    Vol(Aantekening),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct BoekInvoer {
    id: String,
    titel: String,
    auteur: String,
    formaat: Option<String>,
    bestandsnaam: String,
    grootte_bytes: Option<u64>,
    categorie: String,
    categorie_handmatig: bool,
    categorie_bron: String,
    onderwerpen: Vec<String>,
    bestaande_categorieen: Vec<String>,
    thema: String,
    lettergrootte_px: Option<f64>,
    tekstbreedte_ch: Option<f64>,
    pagina_modus: String,
    voortgang_pct: Option<f64>,
    positie: String,
    gelezen: bool,
    inhoud: String,
    aantekeningen: Vec<AantekeningInvoer>,
    actie: String,
    selectie: String,
    bron: Bron,
    titel_uit_metadata: Option<bool>,
    omslag: Option<String>,
    bijgewerkt: i64,
    verborgen: bool,
    boeken: Vec<Value>,
}

/// Een gevalideerd boek in de bibliotheek.
#[derive(Debug, Clone, PartialEq)]
pub struct Boek {
    pub id: String,
    pub titel: String,
    pub auteur: String,
    pub formaat: Option<Formaat>,
    pub bestandsnaam: String,
    pub grootte_bytes: Option<u64>,
    pub categorie: String,
    pub categorie_handmatig: bool,
    /// `handmatig`, `map` of `automatisch`.
    pub categorie_bron: String,
    pub onderwerpen: Vec<String>,
    pub thema: LeesThema,
    pub typografie: Typografie,
    /// 0.0 tot en met 100.0.
    pub voortgang_pct: f32,
    /// Hoofdstuk, offset of EPUB-CFI.
    pub positie: String,
    pub gelezen: bool,
    pub inhoud: String,
    pub aantekeningen: Vec<Aantekening>,
    pub bron: Bron,
    /// Of de titel uit de metadata komt en niet uit de bestandsnaam is afgeleid.
    pub titel_uit_metadata: bool,
    pub omslag: Option<String>,
    pub bijgewerkt: i64,
    pub verborgen: bool,
}

/// De exacte regel van Leeslamp: begonnen, nog niet bijna uit en niet als gelezen gemarkeerd.
pub fn nu_aan_het_lezen(voortgang_pct: f32, gelezen: bool) -> bool {
    voortgang_pct > 0.0 && voortgang_pct < UIT_GRENS_PCT && !gelezen
}

fn een_decimaal(waarde: f32) -> f64 {
    (f64::from(waarde) * 10.0).round() / 10.0
}

fn procent(waarde: f32) -> String {
    let waarde = een_decimaal(waarde);
    if waarde.fract() == 0.0 {
        format!("{waarde:.0}%")
    } else {
        format!("{waarde:.1}%").replace('.', ",")
    }
}

impl Boek {
    pub fn nu_aan_het_lezen(&self) -> bool {
        nu_aan_het_lezen(self.voortgang_pct, self.gelezen)
    }

    /// Titel, anders de bestandsnaam zonder extensie, anders een neutrale naam.
    pub fn weergavetitel(&self) -> String {
        if !self.titel.is_empty() {
            return self.titel.clone();
        }
        let naam = self
            .bestandsnaam
            .rsplit_once('.')
            .map_or(self.bestandsnaam.as_str(), |(stam, _)| stam)
            .trim();
        if naam.is_empty() {
            "Naamloos boek".into()
        } else {
            naam.into()
        }
    }

    fn naar_lading(&self) -> Value {
        json!({
            "actie": "lezen",
            "id": self.id,
            "titel": self.titel,
            "auteur": self.auteur,
            "formaat": self.formaat.map(Formaat::sleutel),
            "bestandsnaam": self.bestandsnaam,
            "grootte_bytes": self.grootte_bytes,
            "categorie": self.categorie,
            "categorie_handmatig": self.categorie_handmatig,
            "categorie_bron": self.categorie_bron,
            "onderwerpen": self.onderwerpen,
            "thema": self.thema.sleutel(),
            "lettergrootte_px": self.typografie.lettergrootte_px,
            "tekstbreedte_ch": self.typografie.tekstbreedte_ch,
            "pagina_modus": self.typografie.pagina_modus.sleutel(),
            "voortgang_pct": een_decimaal(self.voortgang_pct),
            "positie": self.positie,
            "gelezen": self.gelezen,
            "nu_aan_het_lezen": self.nu_aan_het_lezen(),
            "inhoud": self.inhoud,
            "aantekeningen": self.aantekeningen,
            "bron": self.bron.sleutel(),
            "titel_uit_metadata": self.titel_uit_metadata,
            "omslag": self.omslag,
            "bijgewerkt": self.bijgewerkt,
            "verborgen": self.verborgen,
        })
    }
}

fn lees_invoer(invoer: &Value) -> Result<BoekInvoer, KernFout> {
    if let Some(tekst) = invoer.as_str() {
        return uit_tekst(tekst);
    }
    if !invoer.is_object() {
        return Err(invoerfout(
            "Geef een boektitel, een stukje tekst of een JSON-object met boekgegevens.",
        ));
    }
    serde_json::from_value(invoer.clone()).map_err(|fout| invoerfout(fout.to_string()))
}

/// Natuurlijke invoer: één korte regel is een titel, meer regels zijn een tekstfragment.
fn uit_tekst(tekst: &str) -> Result<BoekInvoer, KernFout> {
    let tekst = tekst.trim_start_matches('\u{feff}').trim();
    let mut regels = tekst
        .lines()
        .map(str::trim)
        .filter(|regel| !regel.is_empty());
    let Some(eerste) = regels.next() else {
        return Err(invoerfout("Geef een titel of een stukje tekst."));
    };
    let markdown = eerste.starts_with('#');
    if regels.next().is_none() && !markdown && eerste.chars().count() <= 200 {
        return Ok(BoekInvoer {
            titel: eerste.into(),
            ..BoekInvoer::default()
        });
    }
    let kop = eerste.trim_start_matches('#').trim();
    let titel = if kop.chars().count() > 80 {
        let mut kort: String = kop.chars().take(80).collect();
        kort.push('\u{2026}');
        kort
    } else {
        kop.into()
    };
    Ok(BoekInvoer {
        titel,
        formaat: Some(if markdown { "md" } else { "txt" }.into()),
        inhoud: tekst.into(),
        ..BoekInvoer::default()
    })
}

fn schone_regel(tekst: &str) -> String {
    tekst.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn boek_uit(invoer: BoekInvoer, index: usize, strikt: bool) -> Result<Boek, KernFout> {
    let titel = schone_regel(&invoer.titel);
    let bestandsnaam = invoer.bestandsnaam.trim().to_owned();
    let inhoud = invoer
        .inhoud
        .trim_start_matches('\u{feff}')
        .trim()
        .to_owned();
    let opgegeven = invoer.formaat.as_deref().unwrap_or_default().trim();
    let formaat = if !opgegeven.is_empty() {
        Some(Formaat::herken(opgegeven)?)
    } else if let Some(formaat) = Formaat::uit_bestandsnaam(&bestandsnaam) {
        Some(formaat?)
    } else if !inhoud.is_empty() {
        Some(if inhoud.starts_with('#') {
            Formaat::Md
        } else {
            Formaat::Txt
        })
    } else {
        None
    };
    if strikt && invoer.grootte_bytes == Some(0) {
        return Err(invoerfout(
            "Dit bestand is leeg (0 bytes) en wordt niet geopend. Staat het alleen in iCloud of een andere cloud? Download het eerst naar je apparaat en kies het dan opnieuw.",
        ));
    }
    if strikt && titel.is_empty() && bestandsnaam.is_empty() && inhoud.is_empty() {
        return Err(invoerfout(
            "Geef een titel, een bestandsnaam of een stukje tekst.",
        ));
    }
    let aantekeningen = invoer
        .aantekeningen
        .into_iter()
        .map(|aantekening| match aantekening {
            AantekeningInvoer::Tekst(citaat) => Aantekening {
                citaat,
                ..Aantekening::default()
            },
            AantekeningInvoer::Vol(vol) => vol,
        })
        .map(|a| Aantekening {
            citaat: a.citaat.trim().to_owned(),
            notitie: a.notitie.trim().to_owned(),
            positie: a.positie.trim().to_owned(),
        })
        .filter(|a| !a.citaat.is_empty() || !a.notitie.is_empty())
        .collect();
    let id = invoer.id.trim();
    Ok(Boek {
        id: if id.is_empty() {
            format!("boek-{}", index + 1)
        } else {
            id.into()
        },
        titel,
        auteur: schone_regel(&invoer.auteur),
        formaat,
        bestandsnaam,
        grootte_bytes: invoer.grootte_bytes,
        categorie: schone_regel(&invoer.categorie),
        categorie_handmatig: invoer.categorie_handmatig,
        categorie_bron: invoer.categorie_bron.trim().to_owned(),
        onderwerpen: invoer
            .onderwerpen
            .iter()
            .map(|onderwerp| schone_regel(onderwerp))
            .filter(|onderwerp| !onderwerp.is_empty())
            .collect(),
        thema: LeesThema::herken(&invoer.thema),
        typografie: Typografie::begrensd(
            invoer.lettergrootte_px,
            invoer.tekstbreedte_ch,
            &invoer.pagina_modus,
        ),
        voortgang_pct: invoer.voortgang_pct.unwrap_or(0.0).clamp(0.0, 100.0) as f32,
        positie: invoer.positie.trim().to_owned(),
        gelezen: invoer.gelezen,
        inhoud,
        aantekeningen,
        bron: invoer.bron,
        titel_uit_metadata: invoer.titel_uit_metadata.unwrap_or(true),
        omslag: invoer
            .omslag
            .map(|omslag| omslag.trim().to_owned())
            .filter(|omslag| !omslag.is_empty()),
        bijgewerkt: invoer.bijgewerkt,
        verborgen: invoer.verborgen,
    })
}

// ---------------------------------------------------------------------------
// Tekst vergelijken zonder hoofdletters en accenten
// ---------------------------------------------------------------------------

fn zonder_accent(teken: char) -> char {
    match teken {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ť' | 'ţ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        _ => teken,
    }
}

/// Kleine letters, geen accenten, witruimte samengevouwen (Leeslamp `normalizeIdentity`).
fn vouw(tekst: &str) -> String {
    let gevouwen: String = tekst
        .chars()
        .flat_map(char::to_lowercase)
        .map(zonder_accent)
        .collect();
    schone_regel(&gevouwen)
}

/// Bestandsnaam zonder extensie (Leeslamp `normalizeName`).
fn naam_identiteit(naam: &str) -> String {
    let naam = vouw(naam);
    match naam.rfind('.') {
        Some(punt) if punt + 1 < naam.len() => naam[..punt].trim_end().to_owned(),
        _ => naam,
    }
}

// ---------------------------------------------------------------------------
// Automatische categorie, lokaal en zonder netwerk
// ---------------------------------------------------------------------------

const GROEPEN: [(&str, &[&str]); 10] = [
    (
        "Fictie",
        &[
            "fiction",
            "literary",
            "literature",
            "novel",
            "roman",
            "romans",
            "fictie",
            "poetry",
            "poezie",
            "fantasy",
            "thriller",
            "detective",
            "literatuur",
        ],
    ),
    (
        "Biografie",
        &[
            "biography",
            "memoir",
            "memoirs",
            "biografie",
            "biografieen",
            "autobiography",
            "autobiografie",
            "memoires",
        ],
    ),
    (
        "Psychologie",
        &[
            "psychology",
            "psychologie",
            "gedrag",
            "behavior",
            "behaviour",
        ],
    ),
    (
        "Filosofie",
        &[
            "philosophy",
            "filosofie",
            "wijsbegeerte",
            "ethics",
            "ethiek",
            "stoicism",
            "stoicisme",
        ],
    ),
    (
        "Geschiedenis",
        &["history", "geschiedenis", "historical", "historisch"],
    ),
    (
        "Wetenschap",
        &[
            "science",
            "scientific",
            "wetenschap",
            "natuur",
            "nature",
            "physics",
            "natuurkunde",
            "biology",
            "biologie",
        ],
    ),
    (
        "Techniek",
        &[
            "technology",
            "techniek",
            "technologie",
            "engineering",
            "computers",
            "programming",
            "programmeren",
            "software",
        ],
    ),
    (
        "Spiritualiteit",
        &[
            "religion",
            "religious",
            "spirituality",
            "spiritualiteit",
            "religie",
            "religieuze",
            "bible",
            "bijbel",
            "meditation",
            "meditatie",
            "buddhism",
            "boeddhisme",
        ],
    ),
    (
        "Economie",
        &[
            "economics",
            "economie",
            "business",
            "management",
            "finance",
            "financien",
            "ondernemen",
            "ondernemerschap",
        ],
    ),
    (
        "Gezondheid",
        &[
            "health",
            "gezondheid",
            "medicine",
            "geneeskunde",
            "nutrition",
            "voeding",
            "fitness",
        ],
    ),
];

fn is_leesteken(teken: char) -> bool {
    matches!(
        teken,
        '!' | '"'
            | '#'
            | '%'
            | '&'
            | '\''
            | '('
            | ')'
            | '*'
            | ','
            | '-'
            | '.'
            | '/'
            | ':'
            | ';'
            | '?'
            | '@'
            | '['
            | '\\'
            | ']'
            | '_'
            | '{'
            | '}'
            | '\u{00a1}'
            | '\u{00ab}'
            | '\u{00b7}'
            | '\u{00bb}'
            | '\u{00bf}'
            | '\u{2010}'..='\u{2027}'
    )
}

/// Leeslamp `normalizeCategory`: opgeschoond, zonder leestekens aan het eind, met hoofdletter.
fn schone_categorie(waarde: &str) -> String {
    let regel = schone_regel(waarde);
    let tekst = regel.trim_end_matches(|teken: char| teken.is_whitespace() || is_leesteken(teken));
    if !tekst.chars().any(char::is_alphabetic) || tekst.chars().count() > 200 {
        return String::new();
    }
    let mut tekens = tekst.chars();
    tekens.next().map_or_else(String::new, |eerste| {
        eerste.to_uppercase().chain(tekens).collect()
    })
}

fn is_bisac(waarde: &str) -> bool {
    let tekens: Vec<char> = waarde.chars().collect();
    tekens.len() == 9
        && tekens[..3].iter().all(char::is_ascii_alphabetic)
        && tekens[3..].iter().all(char::is_ascii_digit)
}

/// Leeslamp `usable`: geen plaatshouders, codes, toolmarkeringen of te lange waarden.
fn bruikbaar(waarde: &str) -> bool {
    !waarde.is_empty()
        && waarde.chars().count() <= 40
        && waarde.chars().any(char::is_alphabetic)
        && !waarde.contains(':')
        && !is_bisac(waarde)
        && !matches!(
            vouw(waarde).as_str(),
            "unknown"
                | "onbekend"
                | "none"
                | "n/a"
                | "general"
                | "algemeen"
                | "unspecified"
                | "other"
                | "overig"
        )
}

fn verzamel_onderwerpen(onderwerpen: &[String]) -> Vec<String> {
    let mut gezien = HashSet::new();
    onderwerpen
        .iter()
        .filter(|waarde| bruikbaar(&schone_categorie(waarde)))
        .flat_map(|waarde| waarde.split([';', '/', ',']))
        .map(schone_categorie)
        .filter(|waarde| bruikbaar(waarde))
        .filter(|waarde| gezien.insert(waarde.clone()))
        .collect()
}

/// Woorden van een tekst, gevouwen, met spaties eromheen voor een woordgrensvergelijking.
fn woordenrij(tekst: &str) -> String {
    let gevouwen = vouw(tekst);
    let woorden: Vec<&str> = gevouwen
        .split(|teken: char| !teken.is_alphanumeric())
        .filter(|woord| !woord.is_empty())
        .collect();
    format!(" {} ", woorden.join(" "))
}

/// Lokale, netwerkloze categorie uit onderwerpen en tags.
///
/// Eerst een exacte naam uit de bestaande categorieën (ongevoelig voor hoofdletters en accenten),
/// dan Nederlandse en Engelse trefwoorden, dan het eerste bruikbare onderwerp, anders
/// [`GEEN_CATEGORIE`].
pub fn auto_categorie(onderwerpen: &[String], bestaande: &[String]) -> String {
    let bestaande: Vec<&str> = bestaande
        .iter()
        .map(|categorie| categorie.trim())
        .filter(|categorie| !categorie.is_empty())
        .collect();
    let gesplitst = verzamel_onderwerpen(onderwerpen);
    let heel = onderwerpen
        .iter()
        .map(|waarde| schone_categorie(waarde))
        .filter(|waarde| bruikbaar(waarde));
    for onderwerp in heel.chain(gesplitst.iter().cloned()) {
        let sleutel = vouw(&onderwerp);
        if let Some(gevonden) = bestaande
            .iter()
            .find(|categorie| vouw(categorie) == sleutel)
        {
            return (*gevonden).to_owned();
        }
    }
    for onderwerp in &gesplitst {
        let woorden = woordenrij(onderwerp);
        for (naam, trefwoorden) in GROEPEN {
            let Some(treffer) = trefwoorden
                .iter()
                .find(|woord| woorden.contains(&format!(" {woord} ")))
            else {
                continue;
            };
            // Voorkeur voor de categorie met het trefwoord dat echt raakte.
            let bevat = |categorie: &&str, woord: &str| woordenrij(categorie).contains(woord);
            let gevonden = bestaande
                .iter()
                .find(|categorie| bevat(categorie, treffer))
                .or_else(|| {
                    bestaande
                        .iter()
                        .find(|categorie| trefwoorden.iter().any(|woord| bevat(categorie, woord)))
                });
            return gevonden.map_or_else(|| naam.to_owned(), |categorie| (*categorie).to_owned());
        }
    }
    gesplitst
        .into_iter()
        .next()
        .unwrap_or_else(|| GEEN_CATEGORIE.to_owned())
}

/// Bepaalt de categorie en respecteert een handmatige keuze altijd, ook Geen categorie.
fn bepaal_categorie(boek: &mut Boek, bestaande: &[String]) {
    if boek.categorie_handmatig {
        let categorie = schone_categorie(&boek.categorie);
        boek.categorie = if categorie.is_empty() {
            GEEN_CATEGORIE.into()
        } else {
            categorie
        };
        boek.categorie_bron = "handmatig".into();
    } else if !boek.categorie.is_empty() {
        if boek.categorie_bron.is_empty() || boek.categorie_bron == "handmatig" {
            boek.categorie_bron = "map".into();
        }
    } else {
        boek.categorie = auto_categorie(&boek.onderwerpen, bestaande);
        boek.categorie_bron = "automatisch".into();
    }
}

// ---------------------------------------------------------------------------
// Opzoekcontext
// ---------------------------------------------------------------------------

/// De tekst die bij Uitleggen met een selectie meegaat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpzoekContext {
    pub voor: String,
    pub selectie: String,
    pub na: String,
}

fn knip_voor(tekst: &str, budget: usize) -> String {
    let tekens: Vec<char> = tekst.chars().collect();
    if tekens.len() <= budget {
        return tekst.to_owned();
    }
    let grens = tekens.len() - budget;
    let mut binnen = &tekens[grens..];
    // Snijdt de grens door een woord, dan valt dat halve woord weg.
    if !tekens[grens - 1].is_whitespace() && !binnen[0].is_whitespace() {
        let woord = binnen.iter().take_while(|t| !t.is_whitespace()).count();
        binnen = &binnen[woord..];
        let ruimte = binnen.iter().take_while(|t| t.is_whitespace()).count();
        binnen = &binnen[ruimte..];
    }
    binnen.iter().collect()
}

fn knip_na(tekst: &str, budget: usize) -> String {
    let tekens: Vec<char> = tekst.chars().take(budget + 1).collect();
    if tekens.len() <= budget {
        return tekens.into_iter().collect();
    }
    let mut binnen = &tekens[..budget];
    if !tekens[budget].is_whitespace() && !tekens[budget - 1].is_whitespace() {
        let woord = binnen
            .iter()
            .rev()
            .take_while(|t| !t.is_whitespace())
            .count();
        binnen = &binnen[..binnen.len() - woord];
        let ruimte = binnen
            .iter()
            .rev()
            .take_while(|t| t.is_whitespace())
            .count();
        binnen = &binnen[..binnen.len() - ruimte];
    }
    binnen.iter().collect()
}

/// Hoogstens 4000 tekens vóór en 1500 tekens na de selectie, zonder halve woorden aan de rand.
/// Geeft `None` bij een lege selectie, een selectie langer dan 2000 tekens of een selectie die
/// niet in de tekst staat.
pub fn opzoek_context(tekst: &str, selectie: &str) -> Option<OpzoekContext> {
    let selectie = selectie.trim();
    if selectie.is_empty() || selectie.chars().count() > MAX_SELECTIE {
        return None;
    }
    let begin = tekst.find(selectie)?;
    let eind = begin + selectie.len();
    Some(OpzoekContext {
        voor: knip_voor(&tekst[..begin], CONTEXT_VOOR),
        selectie: selectie.to_owned(),
        na: knip_na(&tekst[eind..], CONTEXT_NA),
    })
}

// ---------------------------------------------------------------------------
// Dubbele boeken opruimen
// ---------------------------------------------------------------------------

/// Eén opgeruimde groep: welk boek bleef en welke verdwenen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DubbelGroep {
    pub behouden: String,
    pub verwijderd: Vec<String>,
}

/// De opgeruimde bibliotheek, in de oorspronkelijke volgorde.
#[derive(Debug, Clone, PartialEq)]
pub struct OntdubbelUitkomst {
    pub boeken: Vec<Boek>,
    pub groepen: Vec<DubbelGroep>,
}

fn identiteitssleutels(boek: &Boek) -> Vec<String> {
    let Some(grootte) = boek.grootte_bytes.filter(|grootte| *grootte > 0) else {
        return Vec::new();
    };
    if boek.verborgen {
        return Vec::new();
    }
    let naam = naam_identiteit(&boek.bestandsnaam);
    let titel = vouw(&boek.titel);
    let extensie = boek.formaat.map_or_else(
        || {
            boek.bestandsnaam
                .rsplit_once('.')
                .map(|(_, extensie)| vouw(extensie))
                .unwrap_or_default()
        },
        |formaat| formaat.sleutel().to_owned(),
    );
    // Een epub en een pdf van één titel zijn binnen deze sleutels nooit hetzelfde bestand.
    let bereik = format!("{extensie}:{grootte}");
    // Een titel die uit de bestandsnaam is afgeleid, is geen bewijs.
    let metadata_titel = boek.titel_uit_metadata && !titel.is_empty() && titel != naam;
    let auteur = vouw(&boek.auteur);
    let mut sleutels = Vec::new();
    if !naam.is_empty() {
        sleutels.push(format!("n:{bereik}:{naam}"));
    }
    if !titel.is_empty() {
        sleutels.push(format!("t:{bereik}:{titel}"));
    }
    // Over formaten heen verschillen de bytes; alleen metadatatitel plus echte auteur telt.
    if metadata_titel && !auteur.is_empty() {
        sleutels.push(format!("x:{titel}|{auteur}"));
    }
    sleutels
}

fn wortel(ouders: &mut [usize], mut index: usize) -> usize {
    while ouders[index] != index {
        ouders[index] = ouders[ouders[index]];
        index = ouders[index];
    }
    index
}

fn rangorde(boek: &Boek) -> (bool, u8, i64, Reverse<&str>) {
    (
        boek.formaat.is_none_or(Formaat::herschaalbaar),
        boek.bron.prioriteit(),
        boek.bijgewerkt,
        Reverse(boek.id.as_str()),
    )
}

fn heeft_categorie(boek: &Boek) -> bool {
    !boek.categorie.is_empty() && boek.categorie != GEEN_CATEGORIE
}

fn voeg_samen(groep: &[&Boek]) -> Boek {
    let winnaar = groep
        .iter()
        .copied()
        .reduce(|a, b| if rangorde(b) > rangorde(a) { b } else { a })
        .expect("een groep heeft minstens twee boeken");
    let verste = groep.iter().copied().fold(winnaar, |a, b| {
        if b.voortgang_pct > a.voortgang_pct {
            b
        } else {
            a
        }
    });
    let handmatig = if winnaar.categorie_handmatig {
        Some(winnaar)
    } else {
        groep
            .iter()
            .copied()
            .find(|boek| boek.categorie_handmatig && heeft_categorie(boek))
    };
    let categorie = handmatig.or_else(|| groep.iter().copied().find(|boek| heeft_categorie(boek)));
    let mut gezien = HashSet::new();
    let aantekeningen = std::iter::once(winnaar)
        .chain(groep.iter().copied())
        .flat_map(|boek| boek.aantekeningen.iter().cloned())
        .filter(|aantekening| gezien.insert(aantekening.clone()))
        .collect();
    let mut behouden = winnaar.clone();
    behouden.voortgang_pct = verste.voortgang_pct;
    behouden.positie = verste.positie.clone();
    behouden.gelezen = groep
        .iter()
        .any(|boek| boek.gelezen && boek.voortgang_pct == verste.voortgang_pct);
    if let Some(bron) = categorie {
        behouden.categorie = bron.categorie.clone();
        behouden.categorie_bron = bron.categorie_bron.clone();
    }
    behouden.categorie_handmatig = handmatig.is_some();
    if handmatig.is_some() {
        behouden.categorie_bron = "handmatig".into();
    }
    behouden.omslag = winnaar
        .omslag
        .clone()
        .or_else(|| groep.iter().find_map(|boek| boek.omslag.clone()));
    behouden.aantekeningen = aantekeningen;
    behouden.bijgewerkt = groep.iter().map(|boek| boek.bijgewerkt).max().unwrap_or(0);
    behouden
}

/// Ruimt dubbele boeken op zoals Leeslamp: herschaalbaar wint van vast, dan een gekoppelde map,
/// dan de cloud. Het overgebleven boek krijgt de verste voortgang, een handmatige categorie,
/// een omslag en alle aantekeningen mee. Boeken zonder dubbelganger blijven onaangeroerd.
pub fn ontdubbel(boeken: &[Boek]) -> OntdubbelUitkomst {
    let mut ouders: Vec<usize> = (0..boeken.len()).collect();
    let mut eerder: HashMap<String, usize> = HashMap::new();
    for (index, boek) in boeken.iter().enumerate() {
        for sleutel in identiteitssleutels(boek) {
            match eerder.get(&sleutel) {
                Some(&ander) => {
                    let a = wortel(&mut ouders, ander);
                    let b = wortel(&mut ouders, index);
                    ouders[a.max(b)] = a.min(b);
                }
                None => {
                    eerder.insert(sleutel, index);
                }
            }
        }
    }
    let mut emmers: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..boeken.len() {
        let groep = wortel(&mut ouders, index);
        emmers.entry(groep).or_default().push(index);
    }
    let mut vervanging: HashMap<usize, Boek> = HashMap::new();
    let mut weg: HashSet<usize> = HashSet::new();
    let mut groepen = Vec::new();
    for leden in emmers.values().filter(|leden| leden.len() > 1) {
        let groep: Vec<&Boek> = leden.iter().map(|&index| &boeken[index]).collect();
        let behouden = voeg_samen(&groep);
        let plek = leden
            .iter()
            .copied()
            .find(|&index| boeken[index].id == behouden.id)
            .unwrap_or(leden[0]);
        let verwijderd = leden
            .iter()
            .copied()
            .filter(|&index| index != plek)
            .inspect(|&index| {
                weg.insert(index);
            })
            .map(|index| boeken[index].id.clone())
            .collect();
        groepen.push(DubbelGroep {
            behouden: behouden.id.clone(),
            verwijderd,
        });
        vervanging.insert(plek, behouden);
    }
    let boeken = boeken
        .iter()
        .enumerate()
        .filter(|(index, _)| !weg.contains(index))
        .map(|(index, boek)| vervanging.remove(&index).unwrap_or_else(|| boek.clone()))
        .collect();
    OntdubbelUitkomst { boeken, groepen }
}

// ---------------------------------------------------------------------------
// Soort
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Actie {
    Lezen,
    Opzoeken,
    Gelezen,
    Ongelezen,
    Ontdubbel,
}

impl Actie {
    fn herken(tekst: &str) -> Result<Self, KernFout> {
        match vouw(tekst).as_str() {
            "" | "lezen" | "openen" => Ok(Self::Lezen),
            "opzoeken" | "uitleggen" => Ok(Self::Opzoeken),
            "gelezen" | "markeer_gelezen" => Ok(Self::Gelezen),
            "ongelezen" | "markeer_ongelezen" => Ok(Self::Ongelezen),
            "ontdubbel" | "ontdubbelen" | "opruimen" => Ok(Self::Ontdubbel),
            ander => Err(invoerfout(format!(
                "Onbekende actie {}. Kies lezen, opzoeken, gelezen, ongelezen of ontdubbel.",
                weergavetekst(ander)
            ))),
        }
    }
}

fn rij(sleutel: &str, waarde: impl Into<String>, stand: Stand) -> WeergaveRij {
    WeergaveRij {
        sleutel: sleutel.into(),
        waarde: waarde.into(),
        stand,
    }
}

fn normaliseer_boek(invoer: BoekInvoer, actie: Actie) -> Result<NormalisatieUitkomst, KernFout> {
    let bestaande = invoer.bestaande_categorieen.clone();
    let selectie = invoer.selectie.clone();
    let mut boek = boek_uit(invoer, 0, true)?;
    match actie {
        Actie::Gelezen => boek.gelezen = true,
        Actie::Ongelezen => {
            // Markeren als ongelezen wist voortgang en leespositie.
            boek.gelezen = false;
            boek.voortgang_pct = 0.0;
            boek.positie.clear();
        }
        _ => {}
    }
    bepaal_categorie(&mut boek, &bestaande);
    let context = if actie == Actie::Opzoeken {
        if boek.inhoud.is_empty() {
            return Err(invoerfout(
                "Opzoeken heeft de tekst van het hoofdstuk of de pagina nodig, in het veld inhoud.",
            ));
        }
        Some(opzoek_context(&boek.inhoud, &selectie).ok_or_else(|| {
            invoerfout("De selectie is leeg, langer dan 2000 tekens of staat niet in de tekst.")
        })?)
    } else {
        None
    };

    let titel = weergavetekst(&boek.weergavetitel()).into_owned();
    let pct = procent(boek.voortgang_pct);
    let bijna_uit = boek.voortgang_pct >= UIT_GRENS_PCT;
    let stand = if boek.gelezen || bijna_uit {
        Stand::Waarde
    } else if boek.nu_aan_het_lezen() {
        Stand::Gat
    } else {
        Stand::Stilte
    };
    let mut samenvatting = if boek.gelezen {
        "Gelezen.".to_owned()
    } else if bijna_uit {
        format!("Bijna uit met {pct}; staat niet meer onder Nu aan het lezen.")
    } else if boek.nu_aan_het_lezen() {
        format!("Nu aan het lezen, {pct} gelezen.")
    } else {
        "Nog niet begonnen.".to_owned()
    };
    let tokens = boek.thema.tokens();
    let typografie = boek.typografie;
    let mut weergave_rijen = vec![
        rij(
            "Formaat",
            boek.formaat
                .map_or_else(|| "Onbekend".into(), |f| f.sleutel().to_uppercase()),
            if boek.formaat.is_some() {
                Stand::Waarde
            } else {
                Stand::Stilte
            },
        ),
        rij("Voortgang", pct.clone(), stand),
        rij(
            "Nu aan het lezen",
            if boek.nu_aan_het_lezen() { "Ja" } else { "Nee" },
            Stand::Waarde,
        ),
        rij(
            "Categorie",
            format!(
                "{} ({})",
                weergavetekst(&boek.categorie),
                boek.categorie_bron
            ),
            if boek.categorie == GEEN_CATEGORIE {
                Stand::Stilte
            } else {
                Stand::Waarde
            },
        ),
        rij(
            "Leesmateriaal",
            format!(
                "{}, {} px, regel {} tekens, {}",
                boek.thema.naam(),
                typografie.lettergrootte_px,
                typografie.tekstbreedte_ch,
                typografie.pagina_modus.naam()
            ),
            Stand::Waarde,
        ),
    ];
    if !boek.positie.is_empty() {
        weergave_rijen.push(rij(
            "Positie",
            weergavetekst(&boek.positie).into_owned(),
            Stand::Waarde,
        ));
    }
    if !boek.aantekeningen.is_empty() {
        weergave_rijen.push(rij(
            "Aantekeningen",
            boek.aantekeningen.len().to_string(),
            Stand::Waarde,
        ));
    }
    let mut lading = boek.naar_lading();
    if let Some(context) = &context {
        let _ = write!(
            samenvatting,
            " Opzoekcontext: {} tekens ervoor en {} erna.",
            context.voor.chars().count(),
            context.na.chars().count()
        );
        weergave_rijen.push(rij(
            "Selectie",
            weergavetekst(&context.selectie).into_owned(),
            Stand::Gat,
        ));
        lading["actie"] = json!("opzoeken");
        lading["selectie"] = json!(context.selectie);
        lading["context"] = json!(context);
    }
    let zoektekst = [
        titel.as_str(),
        &boek.auteur,
        &boek.categorie,
        &boek.onderwerpen.join(" "),
        &boek
            .aantekeningen
            .iter()
            .map(|a| format!("{} {}", a.citaat, a.notitie))
            .collect::<Vec<_>>()
            .join("\n"),
        &boek.inhoud,
    ]
    .join("\n");
    Ok(NormalisatieUitkomst {
        titel,
        stand,
        lading,
        zoektekst,
        samenvatting,
        levende_kleur: (stand == Stand::Gat).then(|| tokens.koper.to_owned()),
        gat_ernst: if stand == Stand::Gat { 0.2 } else { 0.0 },
        vrijgeefbare_velden: BTreeMap::new(),
        weergave_rijen,
    })
}

fn normaliseer_ontdubbel(invoer: BoekInvoer) -> Result<NormalisatieUitkomst, KernFout> {
    if invoer.boeken.is_empty() {
        return Err(invoerfout(
            "Geef de bibliotheek mee in het veld boeken om dubbele boeken op te ruimen.",
        ));
    }
    let boeken = invoer
        .boeken
        .into_iter()
        .enumerate()
        .map(|(index, waarde)| {
            let ruw: BoekInvoer = serde_json::from_value(waarde)
                .map_err(|fout| invoerfout(format!("Boek {}: {fout}", index + 1)))?;
            boek_uit(ruw, index, false)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let uitkomst = ontdubbel(&boeken);
    let aantal_weg: usize = uitkomst.groepen.iter().map(|g| g.verwijderd.len()).sum();
    let samenvatting = if aantal_weg == 0 {
        "Geen dubbele boeken gevonden.".to_owned()
    } else {
        format!(
            "{aantal_weg} dubbele {} opgeruimd; {} boeken blijven.",
            if aantal_weg == 1 { "boek" } else { "boeken" },
            uitkomst.boeken.len()
        )
    };
    let weergave_rijen = uitkomst
        .groepen
        .iter()
        .filter_map(|groep| {
            let boek = uitkomst.boeken.iter().find(|b| b.id == groep.behouden)?;
            Some(rij(
                &weergavetekst(&boek.weergavetitel()),
                format!(
                    "Behouden als {}, voortgang {}, {} weg",
                    boek.formaat
                        .map_or_else(|| "onbekend formaat".into(), |f| f.sleutel().to_uppercase()),
                    procent(boek.voortgang_pct),
                    groep.verwijderd.len()
                ),
                Stand::Waarde,
            ))
        })
        .collect();
    let zoektekst = uitkomst
        .boeken
        .iter()
        .map(|boek| format!("{} {}", boek.weergavetitel(), boek.auteur))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(NormalisatieUitkomst {
        titel: "Dubbele boeken".into(),
        stand: Stand::Waarde,
        lading: json!({
            "actie": "ontdubbel",
            "boeken": uitkomst.boeken.iter().map(Boek::naar_lading).collect::<Vec<_>>(),
            "groepen": uitkomst.groepen,
            "aantal_verwijderd": aantal_weg,
        }),
        zoektekst,
        samenvatting,
        levende_kleur: None,
        gat_ernst: 0.0,
        vrijgeefbare_velden: BTreeMap::new(),
        weergave_rijen,
    })
}

// ---------------------------------------------------------------------------
// Uitbrengen: een stille, offline leesweergave
// ---------------------------------------------------------------------------

const STIJL: &str = r#"
*{box-sizing:border-box}
html,body{margin:0;background:var(--bg);color:var(--fg)}
body{font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;-webkit-font-smoothing:antialiased}
header{position:sticky;top:0;z-index:2;display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:8px 24px;padding:12px 24px;background:var(--bg);border-bottom:1px solid var(--lijn)}
.kop h1{margin:0;font-size:14px;font-weight:600;line-height:1.3}
.kop p{margin:0;font-size:12px;opacity:.75}
.bediening{display:flex;flex-wrap:wrap;align-items:center;gap:8px}
.materialen{display:flex;flex-wrap:wrap;gap:4px}
button,summary{font:inherit;font-size:12px;min-height:32px;padding:6px 10px;background:transparent;color:var(--fg);border:1px solid var(--lijn);border-radius:2px;cursor:pointer}
button[aria-pressed="true"]{color:var(--koper);border-color:var(--koper);box-shadow:inset 0 -2px var(--koper)}
button:focus-visible,summary:focus-visible{outline:2px solid var(--koper);outline-offset:2px}
.aa{position:relative}
.aa summary{list-style:none;font-family:Georgia,serif;font-size:15px}
.aa summary::-webkit-details-marker{display:none}
.paneel{position:absolute;right:0;top:calc(100% + 8px);width:280px;padding:16px;background:var(--bg);border:1px solid var(--lijn);border-radius:2px;box-shadow:0 12px 32px rgba(0,0,0,.12)}
.paneel p{display:flex;align-items:center;gap:6px;margin:0 0 12px}
.paneel span{flex:1;font-size:11px;letter-spacing:.06em;text-transform:uppercase;opacity:.75}
.stil{font-size:12px;opacity:.75}
#pct{font-size:11px;letter-spacing:.06em;font-variant-numeric:tabular-nums;color:var(--koper)}
.voortgang{height:3px;background:color-mix(in srgb,var(--koper) 12%,transparent)}
.voortgang span{display:block;width:100%;height:100%;background:var(--koper);transform-origin:left;transform:scaleX(var(--deel,0));transition:transform 150ms ease}
main{padding:40px 24px 96px}
article{max-width:var(--breedte,66ch);margin:0 auto;font-family:Georgia,"Iowan Old Style","Times New Roman",serif;font-size:var(--grootte,18px);line-height:1.5;text-align:justify;hyphens:auto;overflow-wrap:break-word}
article h2{font-size:1.25em;font-weight:600;line-height:1.3;margin:1.4em 0 .6em;text-align:start;break-after:avoid}
article p{margin:0 0 1em}
article a{color:var(--link)}
[data-modus="pagina_1"] article,[data-modus="pagina_2"] article{height:calc(100vh - 190px);overflow-x:auto;overflow-y:hidden;column-gap:64px;column-fill:auto}
[data-modus="pagina_1"] article{column-count:1}
[data-modus="pagina_2"] article{column-count:2;max-width:calc(var(--breedte,66ch) * 2 + 64px)}
aside{max-width:66ch;margin:48px auto 0;padding-top:24px;border-top:1px solid var(--lijn)}
aside h2{margin:0 0 16px;font-size:11px;font-weight:600;letter-spacing:.06em;text-transform:uppercase;opacity:.75}
aside ul{margin:0;padding:0;list-style:none}
aside li{margin:0 0 16px}
blockquote{margin:0;padding-left:12px;border-left:2px solid var(--koper);font-family:Georgia,serif}
aside li p{margin:4px 0 0 14px;font-size:13px}
@media (prefers-reduced-motion:reduce){.voortgang span{transition:none}}
"#;

const SCRIPT: &str = r#"
(() => {
  'use strict';
  const data = JSON.parse(document.getElementById('boek-data').textContent);
  const root = document.documentElement;
  const tekst = document.getElementById('tekst');
  for (const blok of String(data.inhoud || '').split(/\n\s*\n/)) {
    const regel = blok.trim();
    if (!regel) continue;
    const kop = /^#{1,6}\s+/.exec(regel);
    const el = document.createElement(kop ? 'h2' : 'p');
    el.textContent = kop ? regel.slice(kop[0].length) : regel;
    tekst.append(el);
  }
  if (!tekst.childElementCount) {
    const leeg = document.createElement('p');
    leeg.className = 'stil';
    leeg.textContent = 'Van dit boek staat hier geen tekst. Voortgang en aantekeningen staan wel klaar.';
    tekst.append(leeg);
  }
  const lijst = document.getElementById('notitielijst');
  for (const aantekening of data.aantekeningen || []) {
    const li = document.createElement('li');
    if (aantekening.citaat) {
      const citaat = document.createElement('blockquote');
      citaat.textContent = aantekening.citaat;
      li.append(citaat);
    }
    if (aantekening.notitie) {
      const notitie = document.createElement('p');
      notitie.textContent = aantekening.notitie;
      li.append(notitie);
    }
    lijst.append(li);
  }
  document.getElementById('notities').hidden = !lijst.childElementCount;

  const stand = { thema: data.thema, grootte: data.grootte, breedte: data.breedte, modus: data.modus };
  const begrens = (waarde, laag, hoog) => Math.min(hoog, Math.max(laag, waarde));
  const pas = () => {
    root.dataset.thema = stand.thema;
    root.dataset.modus = stand.modus;
    root.style.setProperty('--grootte', stand.grootte + 'px');
    root.style.setProperty('--breedte', stand.breedte + 'ch');
    for (const knop of document.querySelectorAll('[data-zet-thema]')) knop.setAttribute('aria-pressed', String(knop.dataset.zetThema === stand.thema));
    for (const knop of document.querySelectorAll('[data-zet-modus]')) knop.setAttribute('aria-pressed', String(knop.dataset.zetModus === stand.modus));
    document.getElementById('aa-waarde').textContent = stand.grootte + ' px, regel ' + stand.breedte + ' tekens';
  };

  let verste = begrens(Number(data.voortgang) || 0, 0, 100);
  const balk = document.getElementById('balk');
  const label = document.getElementById('pct');
  const toon = () => {
    balk.style.setProperty('--deel', String(verste / 100));
    balk.parentElement.setAttribute('aria-valuenow', String(Math.round(verste)));
    label.textContent = Math.round(verste) + '%';
  };
  const meet = () => {
    const pagina = stand.modus !== 'scroll';
    const bereik = pagina ? tekst.scrollWidth - tekst.clientWidth : root.scrollHeight - innerHeight;
    if (bereik <= 0) return;
    const plek = pagina ? tekst.scrollLeft : scrollY;
    verste = Math.max(verste, begrens(plek / bereik * 100, 0, 100));
    toon();
  };

  document.addEventListener('click', gebeurtenis => {
    const knop = gebeurtenis.target.closest('button');
    if (!knop) return;
    const d = knop.dataset;
    if (d.zetThema) stand.thema = d.zetThema;
    else if (d.zetModus) stand.modus = d.zetModus;
    else if (d.zetGrootte) stand.grootte = begrens(stand.grootte + Number(d.zetGrootte), 12, 32);
    else if (d.zetBreedte) stand.breedte = begrens(stand.breedte + Number(d.zetBreedte), 40, 90);
    else return;
    pas();
  });
  addEventListener('keydown', gebeurtenis => {
    if (stand.modus === 'scroll' || gebeurtenis.altKey || gebeurtenis.ctrlKey || gebeurtenis.metaKey) return;
    if (gebeurtenis.target.closest && gebeurtenis.target.closest('button,summary')) return;
    const vooruit = ['ArrowRight', 'PageDown', ' '].includes(gebeurtenis.key);
    const terug = ['ArrowLeft', 'PageUp'].includes(gebeurtenis.key);
    if (!vooruit && !terug) return;
    gebeurtenis.preventDefault();
    tekst.scrollBy({ left: (vooruit ? 1 : -1) * (tekst.clientWidth + 64), behavior: 'smooth' });
  });
  addEventListener('scroll', meet, { passive: true });
  tekst.addEventListener('scroll', meet, { passive: true });
  pas();
  toon();
})();
"#;

/// JSON die veilig in een `<script type="application/json">` staat.
fn json_eiland(waarde: &Value) -> String {
    serde_json::to_string(waarde)
        .unwrap_or_else(|_| "{}".into())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

fn leesweergave(titel: &str, boek: &Boek) -> String {
    let typografie = boek.typografie;
    let titel = escape(weergavetekst(titel)).into_owned();
    let pct = een_decimaal(boek.voortgang_pct);
    let data = json!({
        "inhoud": weergavetekst(&boek.inhoud),
        "voortgang": pct,
        "thema": boek.thema.sleutel(),
        "grootte": typografie.lettergrootte_px,
        "breedte": typografie.tekstbreedte_ch,
        "modus": typografie.pagina_modus.sleutel(),
        "aantekeningen": boek.aantekeningen.iter().map(|a| json!({
            "citaat": weergavetekst(&a.citaat),
            "notitie": weergavetekst(&a.notitie),
        })).collect::<Vec<_>>(),
    });
    let mut html = String::with_capacity(boek.inhoud.len() + 12_000);
    let _ = write!(
        html,
        "<!doctype html>\n<html lang=\"nl\" data-thema=\"{}\" data-modus=\"{}\" style=\"--grootte:{}px;--breedte:{}ch\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'none'; base-uri 'none'; form-action 'none'\">\n<meta name=\"referrer\" content=\"no-referrer\">\n<title>{titel}</title>\n<style>",
        boek.thema.sleutel(),
        typografie.pagina_modus.sleutel(),
        typografie.lettergrootte_px,
        typografie.tekstbreedte_ch,
    );
    for thema in LeesThema::ALLE {
        let t = thema.tokens();
        let _ = write!(
            html,
            "\n[data-thema=\"{}\"]{{--bg:{};--fg:{};--link:{};--lijn:{};--koper:{};color-scheme:{}}}",
            thema.sleutel(),
            t.achtergrond,
            t.tekst,
            t.link,
            t.haarlijn,
            t.koper,
            if t.donker { "dark" } else { "light" }
        );
    }
    html.push_str(STIJL);
    html.push_str("</style>\n</head>\n<body>\n<header>\n<div class=\"kop\">");
    let _ = write!(html, "<h1>{titel}</h1>");
    if !boek.auteur.is_empty() {
        let _ = write!(html, "<p>{}</p>", escape(weergavetekst(&boek.auteur)));
    }
    html.push_str("</div>\n<div class=\"bediening\">\n<nav class=\"materialen\" aria-label=\"Leesmateriaal\">");
    for thema in LeesThema::ALLE {
        let _ = write!(
            html,
            "<button type=\"button\" data-zet-thema=\"{}\" aria-pressed=\"{}\">{}</button>",
            thema.sleutel(),
            thema == boek.thema,
            thema.naam()
        );
    }
    html.push_str("</nav>\n<details class=\"aa\"><summary aria-label=\"Lettergrootte, regelbreedte en weergave\">Aa</summary><div class=\"paneel\">");
    html.push_str("<p><span>Letters</span><button type=\"button\" data-zet-grootte=\"-1\" aria-label=\"Kleinere letters\">A-</button><button type=\"button\" data-zet-grootte=\"1\" aria-label=\"Grotere letters\">A+</button></p>");
    html.push_str("<p><span>Regel</span><button type=\"button\" data-zet-breedte=\"-4\">Smaller</button><button type=\"button\" data-zet-breedte=\"4\">Breder</button></p>");
    html.push_str("<p><span>Weergave</span>");
    for modus in [
        PaginaModus::Pagina1,
        PaginaModus::Pagina2,
        PaginaModus::Scroll,
    ] {
        let _ = write!(
            html,
            "<button type=\"button\" data-zet-modus=\"{}\" aria-pressed=\"{}\">{}</button>",
            modus.sleutel(),
            modus == typografie.pagina_modus,
            modus.naam()
        );
    }
    let _ = write!(
        html,
        "</p><p id=\"aa-waarde\" class=\"stil\"></p></div></details>\n<span id=\"pct\">{}</span>\n</div>\n</header>\n<div class=\"voortgang\" role=\"progressbar\" aria-label=\"Leesvoortgang\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{}\"><span id=\"balk\" style=\"--deel:{}\"></span></div>\n",
        procent(boek.voortgang_pct),
        pct.round(),
        pct / 100.0
    );
    html.push_str("<main>\n<article id=\"tekst\"></article>\n<aside id=\"notities\" hidden><h2>Aantekeningen</h2><ul id=\"notitielijst\"></ul></aside>\n</main>\n");
    html.push_str("<noscript><p class=\"stil\">Zet JavaScript aan om de tekst te tonen. Dit bestand maakt nooit verbinding met internet.</p></noscript>\n");
    let _ = write!(
        html,
        "<script type=\"application/json\" id=\"boek-data\">{}</script>\n<script>{SCRIPT}</script>\n</body>\n</html>\n",
        json_eiland(&data)
    );
    html
}

impl Soort for LeeslampSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: SOORT.into(),
            naam: "Leeslamp".into(),
            korte_zin: "Lees rustig verder waar je was, met je eigen leesmateriaal en zonder netwerk."
                .into(),
            richting: Richting::Bron,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                ("titel", "Titel", VeldType::Tekst, "Meditaties"),
                ("auteur", "Auteur", VeldType::Tekst, "Marcus Aurelius"),
                (
                    "formaat",
                    "Formaat",
                    VeldType::Keuze,
                    "epub | mobi | azw | azw3 | prc | fb2 | fbz | cbz | pdf | txt | md | markdown | html | htm | docx",
                ),
                ("bestandsnaam", "Bestandsnaam", VeldType::Tekst, "meditaties.epub"),
                ("grootte_bytes", "Grootte in bytes", VeldType::Getal, "482113"),
                ("categorie", "Categorie", VeldType::Tekst, "Filosofie"),
                ("onderwerpen", "Onderwerpen", VeldType::Lijst, r#"["Philosophy","Stoicism"]"#),
                (
                    "thema",
                    "Leesmateriaal",
                    VeldType::Keuze,
                    "dag | sepia | grijs | schemer | nacht | zwart",
                ),
                ("lettergrootte_px", "Lettergrootte", VeldType::Getal, "18"),
                ("tekstbreedte_ch", "Regelbreedte in tekens", VeldType::Getal, "66"),
                (
                    "pagina_modus",
                    "Weergave",
                    VeldType::Keuze,
                    "pagina_1 | pagina_2 | scroll",
                ),
                ("voortgang_pct", "Voortgang", VeldType::Getal, "42"),
                ("positie", "Positie", VeldType::Tekst, "epubcfi(/6/14!/4/2/1:0)"),
                ("gelezen", "Gelezen", VeldType::Json, "false"),
                (
                    "inhoud",
                    "Tekst",
                    VeldType::LangeTekst,
                    "# Boek I\n\nVan mijn grootvader Verus: zachtheid en kalmte.",
                ),
                (
                    "aantekeningen",
                    "Aantekeningen",
                    VeldType::Json,
                    r#"[{"citaat":"zachtheid en kalmte","notitie":"Vanavond terugkomen"}]"#,
                ),
                (
                    "actie",
                    "Actie",
                    VeldType::Keuze,
                    "lezen | opzoeken | gelezen | ongelezen | ontdubbel",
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
        let invoer = lees_invoer(invoer)?;
        match Actie::herken(&invoer.actie)? {
            Actie::Ontdubbel => normaliseer_ontdubbel(invoer),
            actie => normaliseer_boek(invoer, actie),
        }
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let invoer = lees_invoer(lading)?;
        if Actie::herken(&invoer.actie)? == Actie::Ontdubbel {
            return Err(KernFout::UitbrengGeweigerd(
                "Een opruimplan heeft geen leesweergave. Breng een boek uit.".into(),
            ));
        }
        let boek = boek_uit(invoer, 0, true)?;
        let titel = schone_regel(titel);
        let titel = if titel.is_empty() {
            boek.weergavetitel()
        } else {
            titel
        };
        Ok(UitbrengResultaat {
            bestandsnaam: "leesweergave.html".into(),
            mime_type: "text/html; charset=utf-8".into(),
            bytes: leesweergave(&titel, &boek).into_bytes(),
            samenvatting: "Rustige leesweergave om offline te lezen, zonder trackers.".into(),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(kleur: &str) -> [u32; 3] {
        let k = kleur.trim_start_matches('#');
        [0, 2, 4].map(|i| u32::from_str_radix(&k[i..i + 2], 16).unwrap())
    }

    #[test]
    fn zes_leesmaterialen_met_echte_tokens_en_haarlijn_van_achttien_procent() {
        let namen: Vec<_> = LeesThema::ALLE.iter().map(|t| t.naam()).collect();
        assert_eq!(
            namen,
            ["Dag", "Sepia", "Grijs", "Schemer", "Nacht", "Zwart"]
        );
        assert_eq!(LeesThema::Dag.tokens().achtergrond, "#fffffc");
        assert_eq!(LeesThema::Sepia.tokens().tekst, "#514333");
        assert_eq!(LeesThema::Zwart.tokens().achtergrond, "#000000");
        for thema in LeesThema::ALLE {
            let t = thema.tokens();
            for kleur in [t.achtergrond, t.tekst, t.link, t.haarlijn, t.koper] {
                assert!(kleur.len() == 7 && kleur.starts_with('#'), "{kleur}");
            }
            // Haarlijn = color-mix(tekst 18%, achtergrond), zoals --rline in Leeslamp.
            let (tekst, achtergrond) = (hex(t.tekst), hex(t.achtergrond));
            let gemengd: Vec<u32> = (0..3)
                .map(|i| (tekst[i] * 18 + achtergrond[i] * 82 + 50) / 100)
                .collect();
            assert_eq!(hex(t.haarlijn).to_vec(), gemengd, "{}", thema.naam());
            assert_eq!(t.koper, if t.donker { KOPER_DONKER } else { KOPER_LICHT });
            assert_eq!(LeesThema::herken(thema.sleutel()), thema);
            assert_eq!(LeesThema::herken(thema.naam()), thema);
        }
        assert_eq!(LeesThema::herken("onbekend"), LeesThema::Dag);
        let uit = LeeslampSoort
            .normaliseer(
                &json!({"titel":"Licht","thema":"Schemer","lettergrootte_px":99,"tekstbreedte_ch":10,"pagina_modus":"scroll"}),
                0,
            )
            .unwrap();
        assert_eq!(uit.lading["thema"], "schemer");
        assert_eq!(uit.lading["lettergrootte_px"], 32);
        assert_eq!(uit.lading["tekstbreedte_ch"], 40);
        assert_eq!(uit.lading["pagina_modus"], "scroll");
        let standaard = LeeslampSoort.normaliseer(&json!("Licht"), 0).unwrap();
        assert_eq!(standaard.lading["pagina_modus"], "pagina_2");
        assert_eq!(standaard.lading["lettergrootte_px"], 18);
    }

    #[test]
    fn nu_aan_het_lezen_volgt_de_grenzen_van_leeslamp() {
        assert!(!nu_aan_het_lezen(0.0, false));
        assert!(nu_aan_het_lezen(0.1, false));
        assert!(nu_aan_het_lezen(50.0, false));
        assert!(nu_aan_het_lezen(97.9, false));
        assert!(!nu_aan_het_lezen(98.0, false));
        assert!(!nu_aan_het_lezen(100.0, false));
        assert!(!nu_aan_het_lezen(50.0, true));
        for (pct, gelezen, stand, nu) in [
            (0.0, false, Stand::Stilte, false),
            (50.0, false, Stand::Gat, true),
            (98.0, false, Stand::Waarde, false),
            (50.0, true, Stand::Waarde, false),
        ] {
            let uit = LeeslampSoort
                .normaliseer(
                    &json!({"titel":"Boek","voortgang_pct":pct,"gelezen":gelezen}),
                    0,
                )
                .unwrap();
            assert_eq!(uit.stand, stand, "{pct} {gelezen}");
            assert_eq!(uit.lading["nu_aan_het_lezen"], nu);
        }
        let te_ver = LeeslampSoort
            .normaliseer(&json!({"titel":"Boek","voortgang_pct":140}), 0)
            .unwrap();
        assert_eq!(te_ver.lading["voortgang_pct"], 100.0);
    }

    #[test]
    fn automatische_categorie_lokaal_en_handmatig_wint() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        // Exacte naam, ongevoelig voor hoofdletters en accenten.
        assert_eq!(
            auto_categorie(&s(&["ECONOMIE"]), &s(&["Économie"])),
            "Économie"
        );
        assert_eq!(
            auto_categorie(&s(&["filosofie"]), &s(&["Filosofie"])),
            "Filosofie"
        );
        // Trefwoorden in het Engels en Nederlands.
        assert_eq!(auto_categorie(&s(&["Philosophy"]), &[]), "Filosofie");
        assert_eq!(
            auto_categorie(&s(&["Psychologie; Gedrag"]), &[]),
            "Psychologie"
        );
        assert_eq!(auto_categorie(&s(&["Science Fiction"]), &[]), "Fictie");
        assert_eq!(
            auto_categorie(&s(&["Self-Help", "Health"]), &[]),
            "Gezondheid"
        );
        assert_eq!(auto_categorie(&s(&["History"]), &[]), "Geschiedenis");
        assert_eq!(auto_categorie(&s(&["Buddhism"]), &[]), "Spiritualiteit");
        assert_eq!(
            auto_categorie(&s(&["Business & Economics"]), &[]),
            "Economie"
        );
        assert_eq!(auto_categorie(&s(&["Memoir"]), &[]), "Biografie");
        assert_eq!(auto_categorie(&s(&["Computers"]), &[]), "Techniek");
        assert_eq!(auto_categorie(&s(&["Physics"]), &[]), "Wetenschap");
        // Een bestaande categorie met het trefwoord gaat voor de standaardnaam.
        assert_eq!(
            auto_categorie(&s(&["Philosophy"]), &s(&["Filosofie & ethiek"])),
            "Filosofie & ethiek"
        );
        // Codes en plaatshouders vallen weg; daarna het eerste schone onderwerp.
        assert_eq!(
            auto_categorie(&s(&["FIC000000", "General", "tuinieren."]), &[]),
            "Tuinieren"
        );
        assert_eq!(auto_categorie(&s(&["calibre:series"]), &[]), GEEN_CATEGORIE);
        assert_eq!(auto_categorie(&[], &[]), GEEN_CATEGORIE);

        let handmatig = LeeslampSoort
            .normaliseer(
                &json!({"titel":"Dune","onderwerpen":["Fiction"],"categorie":"Avondboeken","categorie_handmatig":true}),
                0,
            )
            .unwrap();
        assert_eq!(handmatig.lading["categorie"], "Avondboeken");
        assert_eq!(handmatig.lading["categorie_bron"], "handmatig");
        let leeg_handmatig = LeeslampSoort
            .normaliseer(
                &json!({"titel":"Dune","onderwerpen":["Fiction"],"categorie_handmatig":true}),
                0,
            )
            .unwrap();
        assert_eq!(leeg_handmatig.lading["categorie"], GEEN_CATEGORIE);
        let automatisch = LeeslampSoort
            .normaliseer(&json!({"titel":"Dune","onderwerpen":["Fiction"]}), 0)
            .unwrap();
        assert_eq!(automatisch.lading["categorie"], "Fictie");
        assert_eq!(automatisch.lading["categorie_bron"], "automatisch");
        // Opnieuw normaliseren laat de automatische keuze staan.
        assert_eq!(
            LeeslampSoort.normaliseer(&automatisch.lading, 0).unwrap(),
            automatisch
        );
    }

    #[test]
    fn epub_wint_van_pdf_en_houdt_de_verste_voortgang() {
        let boeken = json!([
            {"id":"a","titel":"Meditaties","auteur":"Marcus Aurelius","formaat":"pdf","bestandsnaam":"aurelius-scan.pdf",
             "grootte_bytes":900000,"voortgang_pct":64,"positie":"pagina 88","bron":"gekoppeld",
             "categorie":"Avond","categorie_handmatig":true,"omslag":"omslag-a.jpg",
             "aantekeningen":[{"citaat":"Je hebt macht over je geest","notitie":"Ochtend"}]},
            {"id":"b","titel":"Meditaties","auteur":"marcus  aurelius","formaat":"epub","bestandsnaam":"meditations-gutenberg.epub",
             "grootte_bytes":480000,"voortgang_pct":20,"positie":"epubcfi(/6/4)","categorie":"Filosofie",
             "aantekeningen":["Wat in je macht ligt"]},
            {"id":"c","titel":"Walden","auteur":"Thoreau","formaat":"epub","bestandsnaam":"walden.epub","grootte_bytes":300000,"voortgang_pct":5},
            {"id":"d","titel":"Leeg","formaat":"epub","bestandsnaam":"leeg.epub","grootte_bytes":0},
            {"id":"e","titel":"Leeg","formaat":"epub","bestandsnaam":"leeg.epub","grootte_bytes":0}
        ]);
        let uit = LeeslampSoort
            .normaliseer(&json!({"actie":"ontdubbel","boeken":boeken}), 0)
            .unwrap();
        assert_eq!(uit.lading["aantal_verwijderd"], 1);
        let lijst = uit.lading["boeken"].as_array().unwrap();
        let ids: Vec<_> = lijst.iter().map(|b| b["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["b", "c", "d", "e"]);
        let meditaties = &lijst[0];
        assert_eq!(meditaties["formaat"], "epub");
        assert_eq!(meditaties["voortgang_pct"], 64.0);
        assert_eq!(meditaties["positie"], "pagina 88");
        assert_eq!(meditaties["categorie"], "Avond");
        assert_eq!(meditaties["categorie_handmatig"], true);
        assert_eq!(meditaties["omslag"], "omslag-a.jpg");
        assert_eq!(meditaties["aantekeningen"].as_array().unwrap().len(), 2);
        // Boeken zonder dubbelganger en lege bestanden blijven onaangeroerd.
        assert_eq!(lijst[1]["voortgang_pct"], 5.0);
        assert_eq!(lijst[2]["grootte_bytes"], 0);
        assert_eq!(uit.lading["groepen"][0]["behouden"], "b");
        assert_eq!(uit.lading["groepen"][0]["verwijderd"], json!(["a"]));
    }

    #[test]
    fn ontdubbelen_vraagt_echt_bewijs() {
        let lees =
            |waarde: Value| boek_uit(serde_json::from_value(waarde).unwrap(), 0, false).unwrap();
        // Titel afgeleid van de bestandsnaam, zonder auteur: nooit over formaten heen.
        let epub = lees(
            json!({"id":"a","titel":"walden","bestandsnaam":"walden.epub","grootte_bytes":10}),
        );
        let pdf =
            lees(json!({"id":"b","titel":"walden","bestandsnaam":"walden.pdf","grootte_bytes":20}));
        assert!(ontdubbel(&[epub.clone(), pdf.clone()]).groepen.is_empty());
        // Wel met metadatatitel plus auteur.
        let mut epub_m = epub.clone();
        let mut pdf_m = pdf.clone();
        epub_m.titel = "Walden, or Life in the Woods".into();
        pdf_m.titel = "Walden, or Life in the Woods".into();
        epub_m.auteur = "Henry David Thoreau".into();
        pdf_m.auteur = "Henry David Thoreau".into();
        assert_eq!(ontdubbel(&[pdf_m.clone(), epub_m]).groepen[0].behouden, "a");
        // Metadatatitel zonder auteur is niet genoeg.
        pdf_m.auteur.clear();
        let mut epub_zonder = epub.clone();
        epub_zonder.titel = pdf_m.titel.clone();
        assert!(ontdubbel(&[pdf_m, epub_zonder]).groepen.is_empty());
        // Zelfde formaat: exacte grootte plus naam; gekoppeld wint van geïmporteerd.
        let mut kopie = epub.clone();
        kopie.id = "c".into();
        kopie.bron = Bron::Gekoppeld;
        kopie.bestandsnaam = "Walden.EPUB".into();
        let uit = ontdubbel(&[epub.clone(), kopie.clone()]);
        assert_eq!(uit.groepen[0].behouden, "c");
        assert_eq!(uit.boeken.len(), 1);
        // Andere grootte binnen hetzelfde formaat: twee boeken.
        kopie.grootte_bytes = Some(11);
        assert!(ontdubbel(&[epub, kopie]).groepen.is_empty());
    }

    #[test]
    fn lege_bestanden_en_cbr_worden_eerlijk_geweigerd() {
        let fout = |invoer: Value| match LeeslampSoort.normaliseer(&invoer, 0) {
            Err(KernFout::OngeldigeInvoer { reden, .. }) => reden,
            ander => panic!("verwacht een weigering, kreeg {ander:?}"),
        };
        assert!(fout(json!({"titel":"Strip","formaat":"cbr"})).contains("CBR"));
        assert!(fout(json!({"bestandsnaam":"strip.CBR"})).contains("CBZ"));
        assert!(
            fout(json!({"titel":"Boek","formaat":"epub","grootte_bytes":0}))
                .contains("leeg (0 bytes)")
        );
        assert!(fout(json!({"bestandsnaam":"liedje.mp3"})).contains("mp3"));
        assert!(fout(json!({})).contains("titel"));
        assert!(fout(json!("   ")).contains("titel"));
        for formaat in Formaat::ALLE {
            let uit = LeeslampSoort
                .normaliseer(
                    &json!({"titel":"Boek","formaat":formaat.sleutel(),"grootte_bytes":1}),
                    0,
                )
                .unwrap();
            assert_eq!(uit.lading["formaat"], formaat.sleutel());
        }
        assert!(
            Formaat::Epub.herschaalbaar()
                && !Formaat::Pdf.herschaalbaar()
                && !Formaat::Cbz.herschaalbaar()
        );
    }

    #[test]
    fn opzoekcontext_neemt_4000_tekens_ervoor_en_1500_erna() {
        let voor = "woord ".repeat(1000);
        let na = " einde".repeat(500);
        let tekst = format!("{voor}Zeno van Citium{na}");
        let context = opzoek_context(&tekst, "Zeno van Citium").unwrap();
        let lengte_voor = context.voor.chars().count();
        let lengte_na = context.na.chars().count();
        assert!(lengte_voor <= CONTEXT_VOOR && lengte_voor > CONTEXT_VOOR - 10);
        assert!(lengte_na <= CONTEXT_NA && lengte_na > CONTEXT_NA - 10);
        // Geen half woord aan de buitenrand.
        assert!(context.voor.starts_with("woord "));
        assert!(context.na.ends_with("einde"));
        assert!(tekst.contains(&format!("{}Zeno van Citium{}", context.voor, context.na)));
        // Korte tekst gaat helemaal mee.
        let kort = opzoek_context("Hij zag het licht. Dit was het.", "het licht").unwrap();
        assert_eq!(kort.voor, "Hij zag ");
        assert_eq!(kort.na, ". Dit was het.");
        // Precies op een woordgrens blijft alles staan.
        let grens = format!("{}x", "a ".repeat(2000));
        assert_eq!(
            opzoek_context(&grens, "x").unwrap().voor.chars().count(),
            4000
        );
        assert!(opzoek_context("abc", "zzz").is_none());
        assert!(opzoek_context("abc", "  ").is_none());
        let lang = "a".repeat(MAX_SELECTIE + 1);
        assert!(opzoek_context(&lang, &lang).is_none());

        let uit = LeeslampSoort
            .normaliseer(&json!({"titel":"Stoa","inhoud":tekst,"actie":"opzoeken","selectie":"Zeno van Citium"}), 0)
            .unwrap();
        assert_eq!(uit.lading["context"]["selectie"], "Zeno van Citium");
        assert_eq!(LeeslampSoort.normaliseer(&uit.lading, 0).unwrap(), uit);
        assert!(
            LeeslampSoort
                .normaliseer(
                    &json!({"titel":"Stoa","actie":"opzoeken","selectie":"x"}),
                    0
                )
                .is_err()
        );
    }

    #[test]
    fn natuurlijke_tekst_en_markeren() {
        let titel = LeeslampSoort.normaliseer(&json!("Meditaties"), 0).unwrap();
        assert_eq!(titel.titel, "Meditaties");
        assert_eq!(titel.lading["formaat"], Value::Null);
        let fragment = LeeslampSoort
            .normaliseer(
                &json!("# Boek I\n\nVan mijn grootvader Verus: zachtheid."),
                0,
            )
            .unwrap();
        assert_eq!(fragment.titel, "Boek I");
        assert_eq!(fragment.lading["formaat"], "md");
        assert!(fragment.zoektekst.contains("grootvader"));
        assert_eq!(
            LeeslampSoort.normaliseer(&fragment.lading, 0).unwrap(),
            fragment
        );

        let ongelezen = LeeslampSoort
            .normaliseer(
                &json!({"titel":"Boek","voortgang_pct":70,"positie":"h3","gelezen":true,"actie":"markeer_ongelezen"}),
                0,
            )
            .unwrap();
        assert_eq!(ongelezen.lading["voortgang_pct"], 0.0);
        assert_eq!(ongelezen.lading["positie"], "");
        assert_eq!(ongelezen.lading["actie"], "lezen");
        let gelezen = LeeslampSoort
            .normaliseer(
                &json!({"titel":"Boek","voortgang_pct":70,"actie":"gelezen"}),
                0,
            )
            .unwrap();
        assert_eq!(gelezen.stand, Stand::Waarde);
        assert_eq!(gelezen.lading["nu_aan_het_lezen"], false);
        assert!(
            LeeslampSoort
                .normaliseer(&json!({"titel":"Boek","actie":"dansen"}), 0)
                .is_err()
        );
    }

    #[test]
    fn leesweergave_is_stil_offline_en_veilig() {
        let uit = LeeslampSoort
            .normaliseer(
                &json!({
                    "titel":"Licht \u{2014} en schaduw", "auteur":"Piet", "formaat":"md", "thema":"sepia",
                    "voortgang_pct":42.5,
                    "inhoud":"# Een\n\nTekst met </script><script>alert(1)</script> erin.\n\nNog een alinea \u{2013} rustig.",
                    "aantekeningen":[{"citaat":"<b>vet</b>","notitie":"let op"}],
                }),
                0,
            )
            .unwrap();
        let artefact = LeeslampSoort
            .uitbrengen(&uit.titel, &uit.lading, &BTreeMap::new())
            .unwrap();
        assert_eq!(artefact.bestandsnaam, "leesweergave.html");
        assert_eq!(artefact.mime_type, "text/html; charset=utf-8");
        assert!(!artefact.telt_voor_weekbudget);
        let html = String::from_utf8(artefact.bytes).unwrap();
        for thema in LeesThema::ALLE {
            assert!(html.contains(&format!("data-zet-thema=\"{}\"", thema.sleutel())));
            assert!(html.contains(&format!(">{}</button>", thema.naam())));
            assert!(html.contains(thema.tokens().achtergrond));
        }
        assert!(html.contains("data-zet-thema=\"sepia\" aria-pressed=\"true\""));
        assert!(html.contains(
            "<summary aria-label=\"Lettergrootte, regelbreedte en weergave\">Aa</summary>"
        ));
        assert!(html.contains("data-zet-grootte") && html.contains("data-zet-breedte"));
        assert!(html.contains("role=\"progressbar\"") && html.contains("42,5%"));
        assert!(html.contains("textContent") && !html.contains("innerHTML"));
        // Geen netwerk: geen adressen, geen externe bronnen, strikte CSP.
        assert!(!html.contains("://"));
        assert!(!html.contains("src="));
        assert!(html.contains("default-src 'none'"));
        // Geen em- of en-dash, ook niet uit de invoer.
        assert!(!html.contains('\u{2014}') && !html.contains('\u{2013}'));
        // Ingevoegde tekst kan het script niet breken.
        assert_eq!(html.matches("<script").count(), 2);
        assert!(html.contains("\\u003c/script\\u003e"));
        assert!(!html.contains("<b>vet</b>"));
        let ontdubbel = LeeslampSoort
            .normaliseer(&json!({"actie":"ontdubbel","boeken":[{"titel":"A"}]}), 0)
            .unwrap();
        assert!(matches!(
            LeeslampSoort.uitbrengen("x", &ontdubbel.lading, &BTreeMap::new()),
            Err(KernFout::UitbrengGeweigerd(_))
        ));
    }
}
