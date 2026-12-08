#![forbid(unsafe_code)]

//! De Levende Taal: een persoonlijke woordenschat van nieuw gemunte Engelse woorden voor
//! deugden, tilbewegingen en vervormingen, met regels die woorden pas laten verschijnen
//! wanneer ze geleefd zijn. Elk woord draagt een stille Sanskriet-verwantschap die intern
//! blijft en nooit naar buiten gaat.

use crate::mnemos::weergavetekst;
use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub struct TaalSoort;

const SOORT: &str = "taal";
/// Naam van de broedplaats voor geleefde momenten zonder woord.
pub const NAAMLOOS: &str = "Dit heeft nog geen naam";
/// Zoveel verschillende momenten heeft een patroon nodig voordat het een naam mag krijgen.
pub const MOMENTEN_VOOR_NAAM: usize = 3;
/// Na zoveel keer voorbijgaan vervaagt een woord uit de kantlijn.
pub const VERVAAG_NA: u8 = 3;

fn invoerfout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: SOORT.into(),
        reden: reden.into(),
    }
}

/// De pool waartoe een woord behoort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pool {
    /// Een kwaliteit om te kweken.
    Deugd,
    /// Een beweging die een grove reactie een dimensie optilt.
    Tilbeweging,
    /// Een vervorming of namaak die op een deugd lijkt.
    Vervorming,
}

impl Pool {
    pub fn naam(self) -> &'static str {
        match self {
            Self::Deugd => "Deugd",
            Self::Tilbeweging => "Tilbeweging",
            Self::Vervorming => "Vervorming",
        }
    }

    fn sleutel(self) -> &'static str {
        match self {
            Self::Deugd => "deugd",
            Self::Tilbeweging => "tilbeweging",
            Self::Vervorming => "vervorming",
        }
    }
}

/// Hoe dicht een woord bij het dagelijks handelen ligt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Laag {
    Concreet,
    Brug,
    Subtiel,
}

impl Laag {
    pub fn naam(self) -> &'static str {
        match self {
            Self::Concreet => "concreet",
            Self::Brug => "brug",
            Self::Subtiel => "subtiel",
        }
    }
}

/// Eén woord uit de levende taal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaalWoord {
    pub woord: String,
    pub wortels: Vec<String>,
    /// Het grove alledaagse woord waar dit woord van wegkantelt, bijvoorbeeld `anger`.
    pub tilt_grof_woord: String,
    pub pool: Pool,
    pub laag: Laag,
    /// Interne Sanskriet-verwantschap. Komt nooit in vrijgeefbare velden of in een export.
    #[serde(default)]
    pub stille_wortel: String,
    /// Eén heldere zin, zonder gedachtestreepjes.
    pub betekenis: String,
    /// Eén natuurlijke Engelse voorbeeldzin, zonder gedachtestreepjes.
    pub voorbeeld: String,
    /// Het woord aan de andere kant van de spiegel: deugd tegenover namaak.
    #[serde(default)]
    pub spiegel: Option<String>,
}

impl TaalWoord {
    /// Alleen wat naar buiten mag; de stille wortel ontbreekt bewust.
    pub fn vrijgeefbaar(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("woord".into(), json!(self.woord)),
            ("wortels".into(), json!(self.wortels)),
            ("tilt_grof_woord".into(), json!(self.tilt_grof_woord)),
            ("pool".into(), json!(self.pool)),
            ("laag".into(), json!(self.laag)),
            ("betekenis".into(), json!(self.betekenis)),
            ("voorbeeld".into(), json!(self.voorbeeld)),
            ("spiegel".into(), json!(self.spiegel)),
        ])
    }
}

struct Zaad {
    woord: &'static str,
    wortels: [&'static str; 2],
    grof: &'static str,
    pool: Pool,
    laag: Laag,
    stil: &'static str,
    betekenis: &'static str,
    voorbeeld: &'static str,
}

use Laag::{Brug, Concreet, Subtiel};
use Pool::{Deugd, Tilbeweging, Vervorming};

/// De oogst van zes modellen: Sol, Astra, Fable, Opus, Grok en Neon.
const ZADEN: [Zaad; 48] = [
    // Concrete deugden en handelingen.
    Zaad {
        woord: "warmno",
        wortels: ["warm", "no"],
        grof: "refusal",
        pool: Deugd,
        laag: Concreet,
        stil: "maitrī",
        betekenis: "A refusal given with the door of the heart left open.",
        voorbeeld: "She gave the extra project a warmno, and her colleague walked away feeling cared for instead of turned down.",
    },
    Zaad {
        woord: "firstmend",
        wortels: ["first", "mend"],
        grof: "apology",
        pool: Deugd,
        laag: Concreet,
        stil: "kṣamā",
        betekenis: "Being the first to repair after a rupture, without waiting to be proven right.",
        voorbeeld: "After the argument he made the firstmend and put the kettle on before either of them had cooled down.",
    },
    Zaad {
        woord: "feelcraft",
        wortels: ["feel", "craft"],
        grof: "emotion",
        pool: Deugd,
        laag: Concreet,
        stil: "bhāva",
        betekenis: "The practiced skill of letting a feeling move through you and shaping what it asks of you.",
        voorbeeld: "Years of feelcraft let her cry at the funeral and still read the poem out loud.",
    },
    Zaad {
        woord: "withgrain",
        wortels: ["with", "grain"],
        grof: "effort",
        pool: Deugd,
        laag: Concreet,
        stil: "ṛta",
        betekenis: "Acting along the natural grain of a situation instead of forcing it against itself.",
        voorbeeld: "He stopped pushing the team for Friday and worked withgrain, and the release landed on Tuesday without a single late night.",
    },
    Zaad {
        woord: "truesit",
        wortels: ["true", "sit"],
        grof: "waiting",
        pool: Deugd,
        laag: Concreet,
        stil: "sthiratā",
        betekenis: "Sitting with what is here without fidgeting it away into tasks.",
        voorbeeld: "In the hospital corridor she chose truesit over scrolling, and the hour became her own.",
    },
    Zaad {
        woord: "heldloose",
        wortels: ["held", "loose"],
        grof: "control",
        pool: Deugd,
        laag: Concreet,
        stil: "vairāgya",
        betekenis: "Holding what you care about firmly enough to keep it and loosely enough to let it breathe.",
        voorbeeld: "He kept his plans for the garden heldloose, so the wild poppies could stay.",
    },
    Zaad {
        woord: "baretrue",
        wortels: ["bare", "true"],
        grof: "honesty",
        pool: Deugd,
        laag: Concreet,
        stil: "satya",
        betekenis: "Truth said plainly, with no armor and no blade.",
        voorbeeld: "Her baretrue answer was simply that she was scared, and the whole room softened.",
    },
    // Brugdeugden en relationele deugden.
    Zaad {
        woord: "stillwarm",
        wortels: ["still", "warm"],
        grof: "affection",
        pool: Deugd,
        laag: Brug,
        stil: "karuṇā",
        betekenis: "Warmth that stays steady without needing anything back.",
        voorbeeld: "Her grandmother's stillwarm presence filled the kitchen even when nobody spoke.",
    },
    Zaad {
        woord: "kindsight",
        wortels: ["kind", "sight"],
        grof: "judgment",
        pool: Deugd,
        laag: Brug,
        stil: "anukampā",
        betekenis: "Seeing someone's mistake and their reasons in the same glance.",
        voorbeeld: "With a little kindsight he noticed that the rude driver was rushing toward a hospital.",
    },
    Zaad {
        woord: "sparkback",
        wortels: ["spark", "back"],
        grof: "envy",
        pool: Deugd,
        laag: Brug,
        stil: "utsāha",
        betekenis: "The lift you feel when someone else shines, turned into fuel for your own work.",
        voorbeeld: "Reading her friend's novel gave him a sparkback, and he opened his own manuscript that night.",
    },
    Zaad {
        woord: "clearsee",
        wortels: ["clear", "see"],
        grof: "opinion",
        pool: Deugd,
        laag: Brug,
        stil: "darśana",
        betekenis: "Seeing what is actually there before your preferences paint over it.",
        voorbeeld: "It took a clearsee to notice that the plan she disliked was, in fact, the better one.",
    },
    Zaad {
        woord: "catchjoy",
        wortels: ["catch", "joy"],
        grof: "jealousy",
        pool: Deugd,
        laag: Brug,
        stil: "muditā",
        betekenis: "Gladness that catches from someone else's good fortune.",
        voorbeeld: "When his sister got the job he had wanted, catchjoy surprised him before anything else could.",
    },
    Zaad {
        woord: "clearjoy",
        wortels: ["clear", "joy"],
        grof: "excitement",
        pool: Deugd,
        laag: Brug,
        stil: "sukha",
        betekenis: "Joy that is bright without being restless.",
        voorbeeld: "The morning swim left her in a clearjoy that lasted well past lunch.",
    },
    Zaad {
        woord: "cleanglad",
        wortels: ["clean", "glad"],
        grof: "pride",
        pool: Deugd,
        laag: Brug,
        stil: "santoṣa",
        betekenis: "Gladness about your own good work, with no need to compare it.",
        voorbeeld: "He felt cleanglad about the bookshelf he built, even though it leaned a little.",
    },
    Zaad {
        woord: "truefire",
        wortels: ["true", "fire"],
        grof: "passion",
        pool: Deugd,
        laag: Brug,
        stil: "tapas",
        betekenis: "Intensity that comes from caring, not from wanting to be seen caring.",
        voorbeeld: "Her truefire for the river showed in the forty Saturdays she spent cleaning its banks.",
    },
    Zaad {
        woord: "withglow",
        wortels: ["with", "glow"],
        grof: "loneliness",
        pool: Deugd,
        laag: Brug,
        stil: "satsaṅga",
        betekenis: "The quiet warmth of being alongside someone without needing to talk.",
        voorbeeld: "They read on the same sofa all evening, sharing a withglow that needed no words.",
    },
    // Subtiele en hoge deugden.
    Zaad {
        woord: "underquiet",
        wortels: ["under", "quiet"],
        grof: "calm",
        pool: Deugd,
        laag: Subtiel,
        stil: "śānti",
        betekenis: "The quiet that stays underneath, even while the surface is busy.",
        voorbeeld: "Even during the move she could feel an underquiet that the boxes could not touch.",
    },
    Zaad {
        woord: "plainlit",
        wortels: ["plain", "lit"],
        grof: "insight",
        pool: Deugd,
        laag: Subtiel,
        stil: "prakāśa",
        betekenis: "Ordinary understanding that has become lit from within, without any special effects.",
        voorbeeld: "Nothing dramatic happened; the old advice simply became plainlit one Tuesday afternoon.",
    },
    Zaad {
        woord: "widekeen",
        wortels: ["wide", "keen"],
        grof: "focus",
        pool: Deugd,
        laag: Subtiel,
        stil: "samprajanya",
        betekenis: "Attention that is open wide and sharp at the same time.",
        voorbeeld: "On the mountain path he walked widekeen, aware of the whole valley and of every loose stone.",
    },
    Zaad {
        woord: "worldhum",
        wortels: ["world", "hum"],
        grof: "belonging",
        pool: Deugd,
        laag: Subtiel,
        stil: "nāda",
        betekenis: "The felt sense of being one note in a much larger hum.",
        voorbeeld: "Standing in the night market she caught the worldhum and stopped feeling like a stranger.",
    },
    Zaad {
        woord: "seestill",
        wortels: ["see", "still"],
        grof: "attention",
        pool: Deugd,
        laag: Subtiel,
        stil: "sākṣin",
        betekenis: "Looking without the urge to fix, explain, or move on.",
        voorbeeld: "He sat with his crying son in seestill, and the storm passed through both of them.",
    },
    Zaad {
        woord: "lighthold",
        wortels: ["light", "hold"],
        grof: "responsibility",
        pool: Deugd,
        laag: Subtiel,
        stil: "niṣkāma karma",
        betekenis: "Carrying what is yours without gripping it.",
        voorbeeld: "She kept the family finances in a lighthold, careful but never anxious.",
    },
    Zaad {
        woord: "brimless",
        wortels: ["brim", "less"],
        grof: "fullness",
        pool: Deugd,
        laag: Subtiel,
        stil: "pūrṇa",
        betekenis: "A fullness that never spills, because it has no edge to spill over.",
        voorbeeld: "After the retreat his days felt brimless, full without any rush to overflow.",
    },
    // Tilbewegingen: een grove reactie een dimensie optillen.
    Zaad {
        woord: "sidedoor",
        wortels: ["side", "door"],
        grof: "anger",
        pool: Tilbeweging,
        laag: Brug,
        stil: "pratipakṣa",
        betekenis: "A sideways way out of anger that neither fights it nor swallows it.",
        voorbeeld: "Instead of shouting back she took the sidedoor and asked what he needed right now.",
    },
    Zaad {
        woord: "fistgap",
        wortels: ["fist", "gap"],
        grof: "anger",
        pool: Tilbeweging,
        laag: Concreet,
        stil: "kṣaṇa",
        betekenis: "The small pause between the clench and the blow, where choice still lives.",
        voorbeeld: "He found the fistgap, unclenched his hand, and walked to the window instead.",
    },
    Zaad {
        woord: "urgegap",
        wortels: ["urge", "gap"],
        grof: "craving",
        pool: Tilbeweging,
        laag: Concreet,
        stil: "saṃvara",
        betekenis: "The breath of space between an urge and the act that would follow it.",
        voorbeeld: "Each night she widened the urgegap by one slow breath before reaching for her phone.",
    },
    Zaad {
        woord: "springloose",
        wortels: ["spring", "loose"],
        grof: "anxiety",
        pool: Tilbeweging,
        laag: Brug,
        stil: "śithila",
        betekenis: "Letting coiled tension release so the readiness stays and the strain goes.",
        voorbeeld: "Before the interview he shook his hands springloose and walked in light on his feet.",
    },
    Zaad {
        woord: "fightthaw",
        wortels: ["fight", "thaw"],
        grof: "anger",
        pool: Tilbeweging,
        laag: Brug,
        stil: "upaśama",
        betekenis: "The slow melting of a quarrel once both people stop guarding their position.",
        voorbeeld: "Somewhere in the second cup of tea the fightthaw began, and they started laughing at themselves.",
    },
    Zaad {
        woord: "sidehear",
        wortels: ["side", "hear"],
        grof: "criticism",
        pool: Tilbeweging,
        laag: Brug,
        stil: "śravaṇa",
        betekenis: "Hearing the need beside the words instead of the attack inside them.",
        voorbeeld: "With a little sidehear she understood that his complaint about dinner was really about feeling unseen.",
    },
    Zaad {
        woord: "handproof",
        wortels: ["hand", "proof"],
        grof: "doubt",
        pool: Tilbeweging,
        laag: Concreet,
        stil: "pratyakṣa",
        betekenis: "Testing an idea with your own hands before you trust it or throw it out.",
        voorbeeld: "Rather than argue about the recipe, they gave it a handproof and baked it twice.",
    },
    Zaad {
        woord: "bonedrop",
        wortels: ["bone", "drop"],
        grof: "fatigue",
        pool: Tilbeweging,
        laag: Concreet,
        stil: "viśrānti",
        betekenis: "Letting your weight fall fully into support so the effort of holding yourself up can stop.",
        voorbeeld: "On the floor after the long shift he did a slow bonedrop and felt his shoulders let go.",
    },
    Zaad {
        woord: "roomshift",
        wortels: ["room", "shift"],
        grof: "stuckness",
        pool: Tilbeweging,
        laag: Concreet,
        stil: "deśa",
        betekenis: "Changing the space you are in so your state can change along with it.",
        voorbeeld: "A small roomshift to the balcony was enough to unknot the whole conversation.",
    },
    Zaad {
        woord: "skysight",
        wortels: ["sky", "sight"],
        grof: "worry",
        pool: Tilbeweging,
        laag: Subtiel,
        stil: "ākāśa",
        betekenis: "Seeing a problem from high enough that its true size becomes clear.",
        voorbeeld: "With a little skysight the missed train turned into a quiet hour in a new town.",
    },
    Zaad {
        woord: "selfslip",
        wortels: ["self", "slip"],
        grof: "self-consciousness",
        pool: Tilbeweging,
        laag: Subtiel,
        stil: "nirahaṃkāra",
        betekenis: "The moment you forget yourself because the task has taken you in.",
        voorbeeld: "Halfway through the song she had a selfslip and stopped wondering who was watching.",
    },
    Zaad {
        woord: "stillwide",
        wortels: ["still", "wide"],
        grof: "overwhelm",
        pool: Tilbeweging,
        laag: Subtiel,
        stil: "bhūman",
        betekenis: "Becoming spacious when everything presses in, instead of shrinking around it.",
        voorbeeld: "With six deadlines on her desk she went stillwide and took them one at a time.",
    },
    // Vervormingen en namaak.
    Zaad {
        woord: "downsnap",
        wortels: ["down", "snap"],
        grof: "anger",
        pool: Vervorming,
        laag: Concreet,
        stil: "krodha",
        betekenis: "Snapping at someone with less power because the real target is out of reach.",
        voorbeeld: "After the meeting with his boss he caught himself in a downsnap at the cashier.",
    },
    Zaad {
        woord: "souryes",
        wortels: ["sour", "yes"],
        grof: "agreement",
        pool: Vervorming,
        laag: Concreet,
        stil: "dambha",
        betekenis: "A yes given with hidden resentment, which costs more than an honest no.",
        voorbeeld: "Her souryes to hosting the party turned into a week of quiet bitterness.",
    },
    Zaad {
        woord: "jabhear",
        wortels: ["jab", "hear"],
        grof: "criticism",
        pool: Vervorming,
        laag: Brug,
        stil: "parikalpa",
        betekenis: "Hearing every remark as a jab, even the ones that were never thrown.",
        voorbeeld: "In his jabhear, a simple question about the budget sounded like an accusation.",
    },
    Zaad {
        woord: "busyhide",
        wortels: ["busy", "hide"],
        grof: "busyness",
        pool: Vervorming,
        laag: Concreet,
        stil: "rajas",
        betekenis: "Hiding from a feeling by staying busy.",
        voorbeeld: "She reorganized the whole garage as a busyhide from the letter on the table.",
    },
    Zaad {
        woord: "oldgroove",
        wortels: ["old", "groove"],
        grof: "habit",
        pool: Vervorming,
        laag: Concreet,
        stil: "saṃskāra",
        betekenis: "Running in an old groove and mistaking its ease for rightness.",
        voorbeeld: "Ordering the same dish again was pure oldgroove, and he did not even like it anymore.",
    },
    Zaad {
        woord: "faultstamp",
        wortels: ["fault", "stamp"],
        grof: "judgment",
        pool: Vervorming,
        laag: Brug,
        stil: "doṣadṛṣṭi",
        betekenis: "Stamping a single mistake onto a person as if it were who they are.",
        voorbeeld: "One late report, and the faultstamp followed her through the whole year.",
    },
    Zaad {
        woord: "gripblind",
        wortels: ["grip", "blind"],
        grof: "control",
        pool: Vervorming,
        laag: Brug,
        stil: "upādāna",
        betekenis: "Holding so tightly that you can no longer see what you are holding.",
        voorbeeld: "In his gripblind over the project he missed that the team had already solved it.",
    },
    Zaad {
        woord: "shoutdeep",
        wortels: ["shout", "deep"],
        grof: "passion",
        pool: Vervorming,
        laag: Brug,
        stil: "rāga",
        betekenis: "Mistaking the loudness of a feeling for its depth.",
        voorbeeld: "Their shoutdeep romance burned bright for a month and left nothing to stand on.",
    },
    Zaad {
        woord: "knowblind",
        wortels: ["know", "blind"],
        grof: "certainty",
        pool: Vervorming,
        laag: Subtiel,
        stil: "avidyā",
        betekenis: "Being blinded by what you already know.",
        voorbeeld: "Her knowblind about the old neighborhood kept her from seeing how much it had changed.",
    },
    Zaad {
        woord: "loopfog",
        wortels: ["loop", "fog"],
        grof: "worry",
        pool: Vervorming,
        laag: Brug,
        stil: "moha",
        betekenis: "Thinking the same thought in circles until it hides the way out.",
        voorbeeld: "At three in the morning the loopfog rolled in, and every option looked like the same dead end.",
    },
    Zaad {
        woord: "tightlove",
        wortels: ["tight", "love"],
        grof: "affection",
        pool: Vervorming,
        laag: Brug,
        stil: "tṛṣṇā",
        betekenis: "Love that holds on so hard it starts to squeeze.",
        voorbeeld: "His tightlove made him check her messages, and she slowly stopped telling him things.",
    },
    Zaad {
        woord: "numbcalm",
        wortels: ["numb", "calm"],
        grof: "calm",
        pool: Vervorming,
        laag: Subtiel,
        stil: "tamas",
        betekenis: "Calm that comes from switching feeling off rather than letting it settle.",
        voorbeeld: "Everyone praised her composure, but she knew it was numbcalm and that the grief was waiting.",
    },
    Zaad {
        woord: "borrowlit",
        wortels: ["borrow", "lit"],
        grof: "insight",
        pool: Vervorming,
        laag: Subtiel,
        stil: "parokṣa",
        betekenis: "Insight borrowed from someone else and worn as if it were your own.",
        voorbeeld: "His talk was full of borrowlit, quotes he had never once tested in his own life.",
    },
];

/// Deugd tegenover haar namaak; elk paar spiegelt in beide richtingen.
const SPIEGELS: [(&str, &str); 13] = [
    ("warmno", "souryes"),
    ("underquiet", "numbcalm"),
    ("plainlit", "borrowlit"),
    ("stillwarm", "tightlove"),
    ("kindsight", "faultstamp"),
    ("sidehear", "jabhear"),
    ("truesit", "busyhide"),
    ("seestill", "loopfog"),
    ("widekeen", "knowblind"),
    ("clearsee", "gripblind"),
    ("truefire", "shoutdeep"),
    ("withgrain", "oldgroove"),
    ("fightthaw", "downsnap"),
];

/// Nederlandse grove woorden die naar het Engelse kantelwoord verwijzen.
const GROVE_VERTALINGEN: [(&str, &str); 44] = [
    ("woede", "anger"),
    ("boosheid", "anger"),
    ("kwaadheid", "anger"),
    ("weigering", "refusal"),
    ("nee", "refusal"),
    ("excuses", "apology"),
    ("sorry", "apology"),
    ("emotie", "emotion"),
    ("gevoel", "emotion"),
    ("moeite", "effort"),
    ("inspanning", "effort"),
    ("wachten", "waiting"),
    ("controle", "control"),
    ("eerlijkheid", "honesty"),
    ("genegenheid", "affection"),
    ("oordeel", "judgment"),
    ("afgunst", "envy"),
    ("mening", "opinion"),
    ("jaloezie", "jealousy"),
    ("opwinding", "excitement"),
    ("trots", "pride"),
    ("passie", "passion"),
    ("eenzaamheid", "loneliness"),
    ("kalmte", "calm"),
    ("rust", "calm"),
    ("inzicht", "insight"),
    ("focus", "focus"),
    ("verbondenheid", "belonging"),
    ("aandacht", "attention"),
    ("verantwoordelijkheid", "responsibility"),
    ("volheid", "fullness"),
    ("hunkering", "craving"),
    ("angst", "anxiety"),
    ("onrust", "anxiety"),
    ("kritiek", "criticism"),
    ("twijfel", "doubt"),
    ("vermoeidheid", "fatigue"),
    ("vastzitten", "stuckness"),
    ("zorgen", "worry"),
    ("piekeren", "worry"),
    ("schaamte", "self-consciousness"),
    ("overweldiging", "overwhelm"),
    ("gewoonte", "habit"),
    ("zekerheid", "certainty"),
];

/// De vooraf gezaaide levende woordenschat: alle 48 gemunte woorden.
pub fn kern_lexicon() -> Vec<TaalWoord> {
    let spiegel = |woord: &str| {
        SPIEGELS.iter().find_map(|&(a, b)| match woord {
            w if w == a => Some(b.to_owned()),
            w if w == b => Some(a.to_owned()),
            _ => None,
        })
    };
    ZADEN
        .iter()
        .map(|zaad| TaalWoord {
            woord: zaad.woord.into(),
            wortels: zaad.wortels.map(str::to_owned).to_vec(),
            tilt_grof_woord: zaad.grof.into(),
            pool: zaad.pool,
            laag: zaad.laag,
            stille_wortel: zaad.stil.into(),
            betekenis: zaad.betekenis.into(),
            voorbeeld: zaad.voorbeeld.into(),
            spiegel: spiegel(zaad.woord),
        })
        .collect()
}

/// De drie lagen van de kantlijn: nooit vóór eigen ervaring, nooit over iemand anders,
/// en een woord vervaagt nadat het drie keer is voorbijgegaan.
pub fn mag_in_kantlijn_verschijnen(ervaren: bool, genegeerd_aantal: u8, voor_derde: bool) -> bool {
    ervaren && !voor_derde && genegeerd_aantal < VERVAAG_NA
}

fn sleutel(tekst: &str) -> String {
    tekst
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Vindt een woord, ongevoelig voor hoofdletters.
pub fn vind_woord<'a>(lexicon: &'a [TaalWoord], woord: &str) -> Option<&'a TaalWoord> {
    let gezocht = sleutel(woord);
    lexicon.iter().find(|kandidaat| kandidaat.woord == gezocht)
}

/// Alle woorden die van een grof alledaags woord wegkantelen, in het Engels of Nederlands.
pub fn zoek_op_grof_woord<'a>(lexicon: &'a [TaalWoord], grof: &str) -> Vec<&'a TaalWoord> {
    let gezocht = sleutel(grof);
    let gezocht = GROVE_VERTALINGEN
        .iter()
        .find(|(nl, _)| *nl == gezocht)
        .map_or(gezocht.as_str(), |&(_, en)| en);
    if gezocht.is_empty() {
        return Vec::new();
    }
    lexicon
        .iter()
        .filter(|woord| {
            woord
                .tilt_grof_woord
                .split([',', '/'])
                .any(|deel| sleutel(deel) == gezocht)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Dit heeft nog geen naam
// ---------------------------------------------------------------------------

/// Een geleefd moment dat nog geen woord heeft, met een patroonlabel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NaamloosMoment {
    pub patroon: String,
    pub moment: String,
}

/// Hoe ver een patroon is: hoeveel verschillende momenten, en of het klaar is voor een naam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Patroonstand {
    pub patroon: String,
    pub momenten: usize,
    pub klaar_voor_naam: bool,
}

/// Telt verschillende momenten per patroon. Een woord wordt nooit opgelegd: een patroon
/// is alleen klaar om een naam te krijgen.
pub fn broed(momenten: &[NaamloosMoment]) -> Vec<Patroonstand> {
    let mut patronen: Vec<(String, String, BTreeSet<String>)> = Vec::new();
    for moment in momenten {
        let (patroon, inhoud) = (sleutel(&moment.patroon), sleutel(&moment.moment));
        if patroon.is_empty() || inhoud.is_empty() {
            continue;
        }
        match patronen
            .iter_mut()
            .find(|(sleutel, _, _)| *sleutel == patroon)
        {
            Some((_, _, gezien)) => {
                gezien.insert(inhoud);
            }
            None => patronen.push((
                patroon,
                moment.patroon.trim().to_owned(),
                BTreeSet::from([inhoud]),
            )),
        }
    }
    patronen
        .into_iter()
        .map(|(_, patroon, gezien)| Patroonstand {
            patroon,
            momenten: gezien.len(),
            klaar_voor_naam: gezien.len() >= MOMENTEN_VOOR_NAAM,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Soort
// ---------------------------------------------------------------------------

#[derive(Default, Deserialize)]
#[serde(default)]
struct TaalInvoer {
    actie: String,
    woord: String,
    grof: String,
    ervaren: bool,
    genegeerd_aantal: u32,
    voor_derde: bool,
    moment: String,
    patroon: String,
    momenten: Vec<NaamloosMoment>,
    eigen_woorden: Vec<TaalWoord>,
    wortels: Vec<String>,
    tilt_grof_woord: String,
    pool: Option<Pool>,
    laag: Option<Laag>,
    stille_wortel: String,
    betekenis: String,
    voorbeeld: String,
    spiegel: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Actie {
    Woord,
    Zoek,
    Munt,
    Naamloos,
    Lexicon,
}

impl TaalInvoer {
    fn lees(invoer: &Value) -> Result<Self, KernFout> {
        if let Some(tekst) = invoer.as_str() {
            let tekst = tekst.trim();
            if tekst.is_empty() {
                return Err(invoerfout(
                    "Geef een woord of een grof woord om op te zoeken.",
                ));
            }
            return Ok(if vind_woord(&kern_lexicon(), tekst).is_some() {
                Self {
                    woord: tekst.into(),
                    ..Self::default()
                }
            } else {
                Self {
                    grof: tekst.into(),
                    ..Self::default()
                }
            });
        }
        if !invoer.is_object() {
            return Err(invoerfout(
                "Geef een woord, een grof woord of een JSON-object.",
            ));
        }
        serde_json::from_value(invoer.clone()).map_err(|fout| invoerfout(fout.to_string()))
    }

    fn actie(&self) -> Result<Actie, KernFout> {
        Ok(match sleutel(&self.actie).as_str() {
            "" if !self.woord.trim().is_empty() => Actie::Woord,
            "" if !self.grof.trim().is_empty() => Actie::Zoek,
            "" if !self.moment.trim().is_empty() || !self.momenten.is_empty() => Actie::Naamloos,
            "" | "lexicon" | "alle" => Actie::Lexicon,
            "woord" | "toon" => Actie::Woord,
            "zoek" | "zoeken" => Actie::Zoek,
            "munt" | "munten" => Actie::Munt,
            "naamloos" => Actie::Naamloos,
            ander => {
                return Err(invoerfout(format!(
                    "Onbekende actie {}. Kies woord, zoek, munt, naamloos of lexicon.",
                    weergavetekst(ander)
                )));
            }
        })
    }

    fn alle_woorden(&self) -> Vec<TaalWoord> {
        let mut alle = kern_lexicon();
        alle.extend(self.eigen_woorden.iter().cloned());
        alle
    }

    fn genegeerd(&self) -> u8 {
        u8::try_from(self.genegeerd_aantal).unwrap_or(u8::MAX)
    }
}

fn rij(sleutel: impl Into<String>, waarde: impl Into<String>, stand: Stand) -> WeergaveRij {
    WeergaveRij {
        sleutel: sleutel.into(),
        waarde: waarde.into(),
        stand,
    }
}

fn zoektekst(woorden: &[&TaalWoord]) -> String {
    woorden
        .iter()
        .map(|w| {
            format!(
                "{} {} {} {}",
                w.woord, w.tilt_grof_woord, w.betekenis, w.voorbeeld
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn kantlijn_reden(ervaren: bool, genegeerd: u8, voor_derde: bool) -> &'static str {
    if !ervaren {
        "Blijft stil: nog niet zelf meegemaakt"
    } else if voor_derde {
        "Blijft stil: dit gaat over iemand anders"
    } else if genegeerd >= VERVAAG_NA {
        "Vervaagd: drie keer voorbijgegaan"
    } else {
        "Mag verschijnen"
    }
}

fn woordrijen(woord: &TaalWoord) -> Vec<WeergaveRij> {
    let mut rijen = vec![
        rij("Betekenis", woord.betekenis.clone(), Stand::Waarde),
        rij("Voorbeeld", woord.voorbeeld.clone(), Stand::Waarde),
        rij("Wortels", woord.wortels.join(" + "), Stand::Waarde),
        rij("Kantelt van", woord.tilt_grof_woord.clone(), Stand::Waarde),
        rij(
            "Soort",
            format!("{}, {}", woord.pool.naam(), woord.laag.naam()),
            Stand::Waarde,
        ),
    ];
    if let Some(spiegel) = &woord.spiegel {
        rijen.push(rij("Spiegel", spiegel.clone(), Stand::Waarde));
    }
    rijen
}

fn uitkomst(
    titel: String,
    stand: Stand,
    lading: Value,
    zoektekst: String,
    samenvatting: String,
    vrijgeefbare_velden: BTreeMap<String, Value>,
    weergave_rijen: Vec<WeergaveRij>,
) -> NormalisatieUitkomst {
    NormalisatieUitkomst {
        titel,
        stand,
        lading,
        zoektekst,
        samenvatting,
        levende_kleur: None,
        gat_ernst: if stand == Stand::Gat { 0.3 } else { 0.0 },
        vrijgeefbare_velden,
        weergave_rijen,
    }
}

fn normaliseer_woord(invoer: &TaalInvoer) -> Result<NormalisatieUitkomst, KernFout> {
    let alle = invoer.alle_woorden();
    let woord = vind_woord(&alle, &invoer.woord).ok_or_else(|| {
        invoerfout(format!(
            "{} staat nog niet in de levende taal. Munt het met actie munt, of bewaar het moment onder {NAAMLOOS}.",
            weergavetekst(invoer.woord.trim())
        ))
    })?;
    let genegeerd = invoer.genegeerd();
    let kantlijn = mag_in_kantlijn_verschijnen(invoer.ervaren, genegeerd, invoer.voor_derde);
    let mut rijen = woordrijen(woord);
    rijen.push(rij(
        "Kantlijn",
        kantlijn_reden(invoer.ervaren, genegeerd, invoer.voor_derde),
        if kantlijn {
            Stand::Waarde
        } else {
            Stand::Stilte
        },
    ));
    Ok(uitkomst(
        woord.woord.clone(),
        Stand::Waarde,
        json!({
            "actie": "woord", "woord": woord.woord, "ervaren": invoer.ervaren,
            "genegeerd_aantal": genegeerd, "voor_derde": invoer.voor_derde,
            "kantlijn": kantlijn, "eigen_woorden": invoer.eigen_woorden,
        }),
        zoektekst(&[woord]),
        format!("{}: {}", woord.woord, woord.betekenis),
        woord.vrijgeefbaar(),
        rijen,
    ))
}

fn normaliseer_zoek(invoer: &TaalInvoer) -> NormalisatieUitkomst {
    let alle = invoer.alle_woorden();
    let grof = if invoer.grof.trim().is_empty() {
        invoer.woord.trim()
    } else {
        invoer.grof.trim()
    };
    let treffers = zoek_op_grof_woord(&alle, grof);
    let grof_weergave = weergavetekst(grof).into_owned();
    let samenvatting = if treffers.is_empty() {
        format!(
            "Nog geen woord kantelt van {grof_weergave}. Bewaar het moment onder {NAAMLOOS} als het terugkomt."
        )
    } else {
        format!(
            "{} {} kantelen van {grof_weergave}.",
            treffers.len(),
            if treffers.len() == 1 {
                "woord"
            } else {
                "woorden"
            }
        )
    };
    let rijen = treffers
        .iter()
        .map(|w| rij(w.woord.clone(), w.betekenis.clone(), Stand::Waarde))
        .collect();
    let vrijgeefbaar = if treffers.is_empty() {
        BTreeMap::new()
    } else {
        BTreeMap::from([(
            "woorden".to_owned(),
            Value::Array(treffers.iter().map(|w| json!(w.vrijgeefbaar())).collect()),
        )])
    };
    uitkomst(
        format!("Van {grof_weergave}"),
        if treffers.is_empty() {
            Stand::Stilte
        } else {
            Stand::Waarde
        },
        json!({"actie": "zoek", "grof": grof, "eigen_woorden": invoer.eigen_woorden}),
        zoektekst(&treffers),
        samenvatting,
        vrijgeefbaar,
        rijen,
    )
}

fn normaliseer_munt(invoer: &TaalInvoer) -> Result<NormalisatieUitkomst, KernFout> {
    let woord = sleutel(&invoer.woord);
    if !(3..=24).contains(&woord.len()) || !woord.chars().all(|t| t.is_ascii_lowercase()) {
        return Err(invoerfout(
            "Een nieuw woord bestaat uit 3 tot 24 letters, zonder spaties, cijfers of tekens.",
        ));
    }
    let alle = invoer.alle_woorden();
    if vind_woord(&alle, &woord).is_some() {
        return Err(invoerfout(format!(
            "{woord} bestaat al in de levende taal."
        )));
    }
    let betekenis = weergavetekst(invoer.betekenis.trim()).into_owned();
    let voorbeeld = weergavetekst(invoer.voorbeeld.trim()).into_owned();
    if betekenis.is_empty() || voorbeeld.is_empty() {
        return Err(invoerfout(
            "Geef het nieuwe woord een betekenis en een voorbeeldzin.",
        ));
    }
    let spiegel = invoer
        .spiegel
        .as_deref()
        .map(sleutel)
        .filter(|spiegel| !spiegel.is_empty());
    if let Some(spiegel) = &spiegel
        && vind_woord(&alle, spiegel).is_none()
    {
        return Err(invoerfout(format!(
            "Het spiegelwoord {} staat niet in de levende taal.",
            weergavetekst(spiegel)
        )));
    }
    let nieuw = TaalWoord {
        woord: woord.clone(),
        wortels: invoer
            .wortels
            .iter()
            .map(|wortel| sleutel(wortel))
            .filter(|wortel| !wortel.is_empty())
            .collect(),
        tilt_grof_woord: sleutel(&invoer.tilt_grof_woord),
        pool: invoer.pool.unwrap_or(Pool::Deugd),
        laag: invoer.laag.unwrap_or(Laag::Concreet),
        stille_wortel: invoer.stille_wortel.trim().to_owned(),
        betekenis,
        voorbeeld,
        spiegel,
    };
    let mut eigen = invoer.eigen_woorden.clone();
    eigen.push(nieuw.clone());
    Ok(uitkomst(
        woord.clone(),
        Stand::Waarde,
        json!({
            "actie": "woord", "woord": woord, "ervaren": invoer.ervaren,
            "genegeerd_aantal": invoer.genegeerd(), "voor_derde": invoer.voor_derde,
            "eigen_woorden": eigen,
        }),
        zoektekst(&[&nieuw]),
        format!("Nieuw woord gemunt: {woord}."),
        nieuw.vrijgeefbaar(),
        woordrijen(&nieuw),
    ))
}

fn normaliseer_naamloos(invoer: &TaalInvoer) -> Result<NormalisatieUitkomst, KernFout> {
    let mut momenten: Vec<NaamloosMoment> = invoer
        .momenten
        .iter()
        .map(|m| NaamloosMoment {
            patroon: m.patroon.trim().to_owned(),
            moment: m.moment.trim().to_owned(),
        })
        .filter(|m| !m.patroon.is_empty() && !m.moment.is_empty())
        .collect();
    let nieuw_patroon = invoer.patroon.trim();
    if !invoer.moment.trim().is_empty() {
        if nieuw_patroon.is_empty() {
            return Err(invoerfout(
                "Geef het moment een patroonlabel, bijvoorbeeld avondonrust, zodat herhaling zichtbaar wordt.",
            ));
        }
        let nieuw = NaamloosMoment {
            patroon: nieuw_patroon.to_owned(),
            moment: invoer.moment.trim().to_owned(),
        };
        let al_bewaard = momenten.iter().any(|m| {
            sleutel(&m.patroon) == sleutel(&nieuw.patroon)
                && sleutel(&m.moment) == sleutel(&nieuw.moment)
        });
        if !al_bewaard {
            momenten.push(nieuw);
        }
    }
    if momenten.is_empty() {
        return Err(invoerfout(
            "Beschrijf een moment dat nog geen naam heeft, met een patroonlabel.",
        ));
    }
    let standen = broed(&momenten);
    let actueel = standen
        .iter()
        .find(|s| !nieuw_patroon.is_empty() && sleutel(&s.patroon) == sleutel(nieuw_patroon));
    let klaar = actueel
        .filter(|s| s.klaar_voor_naam)
        .or_else(|| standen.iter().find(|s| s.klaar_voor_naam));
    let (stand, samenvatting) = match klaar {
        Some(s) => (
            Stand::Gat,
            format!(
                "Het patroon {} kwam {} keer terug en is klaar voor een naam, als jij dat wilt. Munt dan een woord met actie munt.",
                weergavetekst(&s.patroon),
                s.momenten
            ),
        ),
        None => {
            let s = actueel.unwrap_or(&standen[0]);
            (
                Stand::Stilte,
                format!(
                    "Bewaard onder {NAAMLOOS}. Patroon {}: {} van {MOMENTEN_VOOR_NAAM} momenten.",
                    weergavetekst(&s.patroon),
                    s.momenten
                ),
            )
        }
    };
    let rijen = standen
        .iter()
        .map(|s| {
            if s.klaar_voor_naam {
                rij(
                    weergavetekst(&s.patroon).into_owned(),
                    format!("{} momenten, klaar voor een naam", s.momenten),
                    Stand::Gat,
                )
            } else {
                rij(
                    weergavetekst(&s.patroon).into_owned(),
                    format!("{} van {MOMENTEN_VOOR_NAAM} momenten", s.momenten),
                    Stand::Stilte,
                )
            }
        })
        .collect();
    let zoektekst = momenten
        .iter()
        .map(|m| format!("{} {}", m.patroon, m.moment))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(uitkomst(
        NAAMLOOS.into(),
        stand,
        json!({
            "actie": "naamloos", "momenten": momenten, "patronen": standen,
            "eigen_woorden": invoer.eigen_woorden,
        }),
        zoektekst,
        samenvatting,
        // Geleefde momenten blijven privé.
        BTreeMap::new(),
        rijen,
    ))
}

fn normaliseer_lexicon(invoer: &TaalInvoer) -> NormalisatieUitkomst {
    let alle = invoer.alle_woorden();
    let verwijzingen: Vec<&TaalWoord> = alle.iter().collect();
    let tel = |pool: Pool| alle.iter().filter(|w| w.pool == pool).count();
    let rijen = [Pool::Deugd, Pool::Tilbeweging, Pool::Vervorming]
        .into_iter()
        .map(|pool| rij(pool.naam(), format!("{} woorden", tel(pool)), Stand::Waarde))
        .collect();
    uitkomst(
        "De Levende Taal".into(),
        Stand::Waarde,
        json!({"actie": "lexicon", "eigen_woorden": invoer.eigen_woorden}),
        zoektekst(&verwijzingen),
        format!("{} levende woorden.", alle.len()),
        BTreeMap::from([(
            "woorden".to_owned(),
            Value::Array(alle.iter().map(|w| json!(w.vrijgeefbaar())).collect()),
        )]),
        rijen,
    )
}

// ---------------------------------------------------------------------------
// Uitbrengen: een rustige woordenkaart
// ---------------------------------------------------------------------------

const KAARTSTIJL: &str = r#"
:root{--bg:#f3f3ef;--kaart:#fafbf7;--fg:#252b28;--stil:#58615b;--lijn:#d2d7cf;--koper:#925331;--groen:#376455;color-scheme:light dark}
@media (prefers-color-scheme:dark){:root{--bg:#171c19;--kaart:#202822;--fg:#e5eae2;--stil:#a1ada3;--lijn:#343e36;--koper:#d4a080;--groen:#a9c9b9}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.55 -apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;-webkit-font-smoothing:antialiased}
main{max-width:880px;margin:0 auto;padding:56px 24px 80px}
header{padding-bottom:24px;margin-bottom:32px;border-bottom:1px solid var(--lijn)}
.merk{margin:0 0 8px;font-size:11px;letter-spacing:.08em;text-transform:uppercase;color:var(--koper)}
h1{margin:0;font:400 32px/1.2 Georgia,"Iowan Old Style",serif;letter-spacing:-.02em}
.stil{color:var(--stil);font-size:13px}
.kaarten{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}
.kaart{padding:20px;background:var(--kaart);border:1px solid var(--lijn);border-top:2px solid var(--koper);border-radius:2px}
.kaart.tilbeweging{border-top-color:var(--groen)}
.kaart.vervorming{border-top:2px dashed var(--stil)}
.kaart h2{margin:0;font:600 22px/1.2 Georgia,serif}
.wortels{margin:4px 0 12px;font-size:12px;letter-spacing:.04em;color:var(--stil)}
.betekenis{margin:0 0 10px}
.voorbeeld{margin:0 0 14px;font-family:Georgia,serif;font-style:italic;color:var(--stil)}
dl{display:grid;grid-template-columns:auto 1fr;gap:2px 12px;margin:0;padding-top:12px;border-top:1px solid var(--lijn);font-size:12px}
dt{color:var(--stil)}
dd{margin:0}
footer{margin-top:40px;padding-top:16px;border-top:1px solid var(--lijn)}
"#;

fn kaart(html: &mut String, woord: &TaalWoord) {
    // Alleen vrijgeefbare velden; de stille wortel wordt hier nooit gelezen.
    let veilig = |tekst: &str| escape(weergavetekst(tekst)).into_owned();
    let _ = write!(
        html,
        "<article class=\"kaart {}\"><h2 lang=\"en\">{}</h2><p class=\"wortels\" lang=\"en\">{}</p><p class=\"betekenis\">{}</p><p class=\"voorbeeld\" lang=\"en\">{}</p><dl><dt>Kantelt van</dt><dd lang=\"en\">{}</dd><dt>Soort</dt><dd>{}, {}</dd>",
        woord.pool.sleutel(),
        veilig(&woord.woord),
        veilig(&woord.wortels.join(" + ")),
        veilig(&woord.betekenis),
        veilig(&woord.voorbeeld),
        veilig(&woord.tilt_grof_woord),
        woord.pool.naam(),
        woord.laag.naam(),
    );
    if let Some(spiegel) = &woord.spiegel {
        let _ = write!(
            html,
            "<dt>Spiegel</dt><dd lang=\"en\">{}</dd>",
            veilig(spiegel)
        );
    }
    html.push_str("</dl></article>\n");
}

fn woordenkaart(titel: &str, woorden: &[&TaalWoord]) -> String {
    let titel = escape(weergavetekst(titel)).into_owned();
    let mut html = format!(
        "<!doctype html>\n<html lang=\"nl\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n<title>{titel}</title>\n<style>{KAARTSTIJL}</style>\n</head>\n<body>\n<main>\n<header><p class=\"merk\">De Levende Taal</p><h1>{titel}</h1><p class=\"stil\">{} {}</p></header>\n<section class=\"kaarten\">\n",
        woorden.len(),
        if woorden.len() == 1 {
            "woord"
        } else {
            "woorden"
        }
    );
    for woord in woorden {
        kaart(&mut html, woord);
    }
    html.push_str("</section>\n<footer><p class=\"stil\">Persoonlijke woordenlijst. Een woord verschijnt pas in de kantlijn als je het zelf hebt meegemaakt, nooit over iemand anders, en het vervaagt als je het drie keer voorbij laat gaan.</p></footer>\n</main>\n</body>\n</html>\n");
    html
}

impl Soort for TaalSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: SOORT.into(),
            naam: "Taal".into(),
            korte_zin: "Een levende woordenschat die pas spreekt als je iets zelf hebt meegemaakt."
                .into(),
            richting: Richting::Bron,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: [
                (
                    "actie",
                    "Actie",
                    VeldType::Keuze,
                    "woord | zoek | munt | naamloos | lexicon",
                ),
                ("woord", "Woord", VeldType::Tekst, "warmno"),
                ("grof", "Grof woord", VeldType::Tekst, "anger"),
                ("ervaren", "Zelf meegemaakt", VeldType::Json, "true"),
                (
                    "genegeerd_aantal",
                    "Keer voorbijgegaan",
                    VeldType::Getal,
                    "0",
                ),
                ("voor_derde", "Over iemand anders", VeldType::Json, "false"),
                (
                    "moment",
                    "Moment zonder naam",
                    VeldType::LangeTekst,
                    "Die rust vlak voor het slapen, als het huis stil wordt.",
                ),
                ("patroon", "Patroon", VeldType::Tekst, "avondstilte"),
                (
                    "betekenis",
                    "Betekenis",
                    VeldType::Tekst,
                    "One crisp sentence.",
                ),
                (
                    "voorbeeld",
                    "Voorbeeldzin",
                    VeldType::Tekst,
                    "One natural sentence that uses the word.",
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
        let invoer = TaalInvoer::lees(invoer)?;
        match invoer.actie()? {
            Actie::Woord => normaliseer_woord(&invoer),
            Actie::Zoek => Ok(normaliseer_zoek(&invoer)),
            Actie::Munt => normaliseer_munt(&invoer),
            Actie::Naamloos => normaliseer_naamloos(&invoer),
            Actie::Lexicon => Ok(normaliseer_lexicon(&invoer)),
        }
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        _: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let invoer = TaalInvoer::lees(lading)?;
        let alle = invoer.alle_woorden();
        let (standaardtitel, woorden): (String, Vec<&TaalWoord>) = match invoer.actie()? {
            Actie::Naamloos => {
                return Err(KernFout::UitbrengGeweigerd(format!(
                    "Momenten onder {NAAMLOOS} blijven bij jou. Er is nog geen woord om uit te brengen."
                )));
            }
            Actie::Munt | Actie::Woord => {
                let woord = vind_woord(&alle, &invoer.woord).ok_or_else(|| {
                    KernFout::UitbrengGeweigerd("Dit woord staat niet in de levende taal.".into())
                })?;
                (woord.woord.clone(), vec![woord])
            }
            Actie::Zoek => {
                let grof = if invoer.grof.trim().is_empty() {
                    &invoer.woord
                } else {
                    &invoer.grof
                };
                (
                    format!("Van {}", grof.trim()),
                    zoek_op_grof_woord(&alle, grof),
                )
            }
            Actie::Lexicon => ("De Levende Taal".into(), alle.iter().collect()),
        };
        if woorden.is_empty() {
            return Err(KernFout::UitbrengGeweigerd(
                "Er is nog geen woord om uit te brengen.".into(),
            ));
        }
        let titel = titel.split_whitespace().collect::<Vec<_>>().join(" ");
        let titel = if titel.is_empty() {
            standaardtitel
        } else {
            titel
        };
        Ok(UitbrengResultaat {
            bestandsnaam: "levende-taal.html".into(),
            mime_type: "text/html; charset=utf-8".into(),
            bytes: woordenkaart(&titel, &woorden).into_bytes(),
            samenvatting: format!(
                "Woordenkaart met {} {}.",
                woorden.len(),
                if woorden.len() == 1 {
                    "woord"
                } else {
                    "woorden"
                }
            ),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLE_48: [&str; 48] = [
        "warmno",
        "firstmend",
        "feelcraft",
        "withgrain",
        "truesit",
        "heldloose",
        "baretrue",
        "stillwarm",
        "kindsight",
        "sparkback",
        "clearsee",
        "catchjoy",
        "clearjoy",
        "cleanglad",
        "truefire",
        "withglow",
        "underquiet",
        "plainlit",
        "widekeen",
        "worldhum",
        "seestill",
        "lighthold",
        "brimless",
        "sidedoor",
        "fistgap",
        "urgegap",
        "springloose",
        "fightthaw",
        "sidehear",
        "handproof",
        "bonedrop",
        "roomshift",
        "skysight",
        "selfslip",
        "stillwide",
        "downsnap",
        "souryes",
        "jabhear",
        "busyhide",
        "oldgroove",
        "faultstamp",
        "gripblind",
        "shoutdeep",
        "knowblind",
        "loopfog",
        "tightlove",
        "numbcalm",
        "borrowlit",
    ];

    fn heeft_streep(tekst: &str) -> bool {
        tekst.contains(['\u{2014}', '\u{2013}'])
    }

    #[test]
    fn alle_48_woorden_zijn_gezaaid_en_compleet() {
        let lexicon = kern_lexicon();
        assert_eq!(lexicon.len(), 48);
        let namen: BTreeSet<_> = lexicon.iter().map(|w| w.woord.as_str()).collect();
        assert_eq!(namen, BTreeSet::from(ALLE_48));
        for woord in &lexicon {
            assert_eq!(woord.wortels.len(), 2, "{}", woord.woord);
            assert_eq!(woord.wortels.concat(), woord.woord, "{}", woord.woord);
            assert!(!woord.tilt_grof_woord.is_empty());
            assert!(!woord.stille_wortel.is_empty());
            assert!(woord.betekenis.ends_with('.') && woord.voorbeeld.ends_with('.'));
            assert!(woord.voorbeeld.contains(&woord.woord), "{}", woord.woord);
            if let Some(spiegel) = &woord.spiegel {
                let ander = vind_woord(&lexicon, spiegel).expect("spiegel bestaat");
                assert_eq!(ander.spiegel.as_deref(), Some(woord.woord.as_str()));
                assert_ne!(ander.pool, woord.pool);
            }
        }
        let spiegel = |w: &str| vind_woord(&lexicon, w).unwrap().spiegel.clone();
        assert_eq!(spiegel("warmno").as_deref(), Some("souryes"));
        assert_eq!(spiegel("numbcalm").as_deref(), Some("underquiet"));
        assert_eq!(spiegel("plainlit").as_deref(), Some("borrowlit"));
        let tel = |pool| lexicon.iter().filter(|w| w.pool == pool).count();
        assert_eq!(
            (
                tel(Pool::Deugd),
                tel(Pool::Tilbeweging),
                tel(Pool::Vervorming)
            ),
            (23, 12, 13)
        );
        // Elke vervorming heeft een spiegel.
        assert!(
            lexicon
                .iter()
                .filter(|w| w.pool == Pool::Vervorming)
                .all(|w| w.spiegel.is_some())
        );
    }

    #[test]
    fn geen_enkel_gedachtestreepje_in_betekenis_of_voorbeeld() {
        for woord in kern_lexicon() {
            for tekst in [&woord.betekenis, &woord.voorbeeld, &woord.tilt_grof_woord] {
                assert!(!heeft_streep(tekst), "{}: {tekst}", woord.woord);
            }
        }
        let uit = TaalSoort
            .normaliseer(&json!({"actie":"lexicon"}), 0)
            .unwrap();
        let kaart = TaalSoort
            .uitbrengen(&uit.titel, &uit.lading, &BTreeMap::new())
            .unwrap();
        assert!(!heeft_streep(&String::from_utf8(kaart.bytes).unwrap()));
    }

    #[test]
    fn stille_wortel_lekt_nooit_naar_buiten() {
        let lexicon = kern_lexicon();
        let stil: Vec<String> = lexicon.iter().map(|w| w.stille_wortel.clone()).collect();
        let lekt = |tekst: &str| stil.iter().find(|s| tekst.contains(s.as_str())).cloned();
        let mut uitkomsten = vec![
            TaalSoort
                .normaliseer(&json!({"actie":"lexicon"}), 0)
                .unwrap(),
            TaalSoort.normaliseer(&json!("anger"), 0).unwrap(),
        ];
        for woord in ALLE_48 {
            uitkomsten.push(TaalSoort.normaliseer(&json!(woord), 0).unwrap());
        }
        for uit in &uitkomsten {
            let vrij = serde_json::to_string(&uit.vrijgeefbare_velden).unwrap();
            assert!(!vrij.contains("stille_wortel"));
            assert_eq!(lekt(&vrij), None, "{}", uit.titel);
            assert_eq!(lekt(&uit.lading.to_string()), None, "{}", uit.titel);
            assert_eq!(lekt(&uit.zoektekst), None, "{}", uit.titel);
            let rijen = serde_json::to_string(&uit.weergave_rijen).unwrap();
            assert_eq!(lekt(&rijen), None, "{}", uit.titel);
            let kaart = TaalSoort
                .uitbrengen(&uit.titel, &uit.lading, &uit.vrijgeefbare_velden)
                .unwrap();
            let html = String::from_utf8(kaart.bytes).unwrap();
            assert_eq!(lekt(&html), None, "{}", uit.titel);
            assert!(!html.contains("://") && !html.contains("<script"));
        }
        // Ook een eigen gemunt woord met een stille wortel houdt die binnen.
        let munt = TaalSoort
            .normaliseer(
                &json!({"actie":"munt","woord":"duskglad","wortels":["dusk","glad"],"stille_wortel":"saṃdhyā",
                        "betekenis":"Gladness at the end of a day \u{2014} simply for its ending.",
                        "voorbeeld":"She felt duskglad as the lamps came on."}),
                0,
            )
            .unwrap();
        assert!(
            !serde_json::to_string(&munt.vrijgeefbare_velden)
                .unwrap()
                .contains("saṃdhyā")
        );
        assert!(!heeft_streep(
            &munt.vrijgeefbare_velden["betekenis"].to_string()
        ));
        let kaart = TaalSoort
            .uitbrengen("", &munt.lading, &BTreeMap::new())
            .unwrap();
        let html = String::from_utf8(kaart.bytes).unwrap();
        assert!(html.contains("duskglad") && !html.contains("saṃdhyā"));
    }

    #[test]
    fn kantlijn_volgt_de_drie_lagen() {
        // Nooit vóór eigen ervaring.
        assert!(!mag_in_kantlijn_verschijnen(false, 0, false));
        // Nooit over of voor iemand anders.
        assert!(!mag_in_kantlijn_verschijnen(true, 0, true));
        // Vervaagt na drie keer voorbijgaan.
        assert!(mag_in_kantlijn_verschijnen(true, 0, false));
        assert!(mag_in_kantlijn_verschijnen(true, 2, false));
        assert!(!mag_in_kantlijn_verschijnen(true, 3, false));
        assert!(!mag_in_kantlijn_verschijnen(true, u8::MAX, false));

        let toon = |invoer: Value| TaalSoort.normaliseer(&invoer, 0).unwrap();
        let nieuw = toon(json!({"woord":"Warmno"}));
        assert_eq!(nieuw.lading["kantlijn"], false);
        assert!(
            nieuw
                .weergave_rijen
                .iter()
                .any(|r| r.waarde.contains("nog niet zelf meegemaakt"))
        );
        let geleefd = toon(json!({"woord":"warmno","ervaren":true}));
        assert_eq!(geleefd.lading["kantlijn"], true);
        let derde = toon(json!({"woord":"warmno","ervaren":true,"voor_derde":true}));
        assert_eq!(derde.lading["kantlijn"], false);
        let vervaagd = toon(json!({"woord":"warmno","ervaren":true,"genegeerd_aantal":3000}));
        assert_eq!(vervaagd.lading["kantlijn"], false);
        assert_eq!(vervaagd.lading["genegeerd_aantal"], 255);
        assert_eq!(TaalSoort.normaliseer(&geleefd.lading, 0).unwrap(), geleefd);
    }

    #[test]
    fn dit_heeft_nog_geen_naam_wacht_op_drie_momenten() {
        let eerste = TaalSoort
            .normaliseer(
                &json!({"actie":"naamloos","patroon":"Avondstilte","moment":"Het huis wordt stil en iets in mij ook."}),
                0,
            )
            .unwrap();
        assert_eq!(eerste.titel, NAAMLOOS);
        assert_eq!(eerste.stand, Stand::Stilte);
        assert!(eerste.samenvatting.contains("1 van 3"));
        assert!(eerste.vrijgeefbare_velden.is_empty());
        // Hetzelfde moment nog eens telt niet dubbel.
        let mut lading = eerste.lading.clone();
        lading["patroon"] = json!("avondstilte");
        lading["moment"] = json!("het huis wordt stil  en iets in mij ook.");
        let dubbel = TaalSoort.normaliseer(&lading, 0).unwrap();
        assert_eq!(dubbel.lading["patronen"][0]["momenten"], 1);
        lading["moment"] = json!("De lamp gaat uit en de dag zakt.");
        let tweede = TaalSoort.normaliseer(&lading, 0).unwrap();
        assert_eq!(tweede.stand, Stand::Stilte);
        let mut lading = tweede.lading.clone();
        lading["patroon"] = json!("ochtendhaast");
        lading["moment"] = json!("Koffie in de ene hand, sleutels in de andere.");
        let ander = TaalSoort.normaliseer(&lading, 0).unwrap();
        assert_eq!(ander.stand, Stand::Stilte);
        let mut lading = ander.lading.clone();
        lading["patroon"] = json!("AVONDSTILTE");
        lading["moment"] = json!("Na het afwassen blijft de keuken even zacht.");
        let derde = TaalSoort.normaliseer(&lading, 0).unwrap();
        assert_eq!(derde.stand, Stand::Gat);
        assert!(derde.gat_ernst > 0.0);
        assert!(derde.samenvatting.contains("klaar voor een naam"));
        assert_eq!(derde.lading["patronen"][0]["klaar_voor_naam"], true);
        assert_eq!(derde.lading["patronen"][1]["klaar_voor_naam"], false);
        // Geen opgelegd woord: de samenvatting noemt geen enkel woord uit het lexicon.
        assert!(ALLE_48.iter().all(|w| !derde.samenvatting.contains(w)));
        assert_eq!(TaalSoort.normaliseer(&derde.lading, 0).unwrap(), derde);
        assert!(matches!(
            TaalSoort.uitbrengen("x", &derde.lading, &BTreeMap::new()),
            Err(KernFout::UitbrengGeweigerd(_))
        ));
        assert!(
            TaalSoort
                .normaliseer(&json!({"actie":"naamloos","moment":"zonder patroon"}), 0)
                .is_err()
        );
    }

    #[test]
    fn zoeken_op_grof_woord_en_munten() {
        let lexicon = kern_lexicon();
        let woede: BTreeSet<_> = zoek_op_grof_woord(&lexicon, "anger")
            .into_iter()
            .map(|w| w.woord.as_str())
            .collect();
        assert_eq!(
            woede,
            BTreeSet::from(["sidedoor", "fistgap", "downsnap", "fightthaw"])
        );
        assert_eq!(zoek_op_grof_woord(&lexicon, "Woede").len(), 4);
        assert!(zoek_op_grof_woord(&lexicon, "").is_empty());
        let uit = TaalSoort.normaliseer(&json!({"grof":"anger"}), 0).unwrap();
        assert_eq!(uit.stand, Stand::Waarde);
        assert_eq!(uit.weergave_rijen.len(), 4);
        let niets = TaalSoort.normaliseer(&json!("giraffe"), 0).unwrap();
        assert_eq!(niets.stand, Stand::Stilte);
        assert!(niets.samenvatting.contains(NAAMLOOS));
        assert!(
            TaalSoort
                .uitbrengen("", &niets.lading, &BTreeMap::new())
                .is_err()
        );

        let munt = TaalSoort
            .normaliseer(
                &json!({"actie":"munt","woord":"Duskglad","wortels":["dusk","glad"],"tilt_grof_woord":"Tiredness",
                        "betekenis":"Gladness at the end of a day, simply for its ending.",
                        "voorbeeld":"She felt duskglad as the lamps came on.","spiegel":"numbcalm"}),
                0,
            )
            .unwrap();
        assert_eq!(munt.titel, "duskglad");
        assert_eq!(munt.lading["actie"], "woord");
        assert_eq!(
            munt.lading["eigen_woorden"][0]["tilt_grof_woord"],
            "tiredness"
        );
        // Opnieuw normaliseren toont het eigen woord.
        let terug = TaalSoort.normaliseer(&munt.lading, 0).unwrap();
        assert_eq!(terug.titel, "duskglad");
        // Dubbel munten, een bestaand kernwoord of een ongeldig woord wordt geweigerd.
        let mut nog_eens = munt.lading.clone();
        nog_eens["actie"] = json!("munt");
        nog_eens["betekenis"] = json!("x.");
        nog_eens["voorbeeld"] = json!("y.");
        assert!(TaalSoort.normaliseer(&nog_eens, 0).is_err());
        for woord in ["warmno", "two words", "x", "naïef"] {
            assert!(
                TaalSoort
                    .normaliseer(
                        &json!({"actie":"munt","woord":woord,"betekenis":"a.","voorbeeld":"b."}),
                        0
                    )
                    .is_err(),
                "{woord}"
            );
        }
        assert!(
            TaalSoort
                .normaliseer(&json!({"actie":"munt","woord":"nieuwwoord","betekenis":"a.","voorbeeld":"b.","spiegel":"bestaatniet"}), 0)
                .is_err()
        );
    }

    #[test]
    fn woordenkaart_is_rustig_en_veilig() {
        let uit = TaalSoort.normaliseer(&json!("underquiet"), 0).unwrap();
        let kaart = TaalSoort
            .uitbrengen(&uit.titel, &uit.lading, &uit.vrijgeefbare_velden)
            .unwrap();
        assert_eq!(kaart.bestandsnaam, "levende-taal.html");
        assert_eq!(kaart.mime_type, "text/html; charset=utf-8");
        assert!(!kaart.telt_voor_weekbudget);
        let html = String::from_utf8(kaart.bytes).unwrap();
        assert!(html.contains("<h2 lang=\"en\">underquiet</h2>"));
        assert!(html.contains("under + quiet"));
        assert!(html.contains("<dt>Spiegel</dt><dd lang=\"en\">numbcalm</dd>"));
        assert!(html.contains("default-src 'none'"));
        let eigen = TaalSoort
            .normaliseer(
                &json!({"actie":"munt","woord":"tagtest","betekenis":"<script>alert(1)</script>.","voorbeeld":"A tagtest & more."}),
                0,
            )
            .unwrap();
        let html = String::from_utf8(
            TaalSoort
                .uitbrengen("", &eigen.lading, &BTreeMap::new())
                .unwrap()
                .bytes,
        )
        .unwrap();
        assert!(!html.contains("<script>") && html.contains("&lt;script&gt;"));
        assert!(html.contains("A tagtest &amp; more."));
    }
}
