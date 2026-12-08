#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Declaratieve partitieklasse die een Soort eist.
/// De echte type-afdwinging met verzegelde typen leeft in `openos-membraan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KlasseNaam {
    Open,
    Eigen,
    Kluis,
    Muur,
}

/// De drie waarheidsstanden uit Substrate en Modern People (`○ | ·`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stand {
    Waarde,
    Stilte,
    Gat,
}

/// De omkeerbaarheidsklasse van een handeling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Werking {
    Omkeerbaar,
    MetCompensatie,
    Eenmalig,
}

/// De vier vaste richtingen rond het OpenOS-punt op het werkvlak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Richting {
    Midden,
    Bron,
    Mandaat,
    Gevolg,
}

/// De vijf universele werkwoorden van OpenOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Werkwoord {
    Maken,
    Openen,
    Verbinden,
    Uitbrengen,
    Terugkijken,
}
