#![forbid(unsafe_code)]
use crate::{AtoomWeergave, PartitieId, Zicht};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize)]
pub struct ZoekTreffer {
    pub atoom: AtoomWeergave,
    pub score: f64,
}

fn stam(woord: &str) -> String {
    let klein = woord.to_lowercase();
    let mut basis = klein.as_str();
    if let Some(stam) = basis
        .strip_suffix("heden")
        .filter(|s| s.chars().count() >= 2)
    {
        return format!("{stam}heid");
    }
    for achter in ["tjes", "jes", "tje", "je", "en", "s"] {
        if let Some(stam) = basis
            .strip_suffix(achter)
            .filter(|s| s.chars().count() >= 3)
        {
            // Een enkelvoud op -is of -us (huis, buis, cursus) behoudt zijn slot-s.
            if achter == "s" && (basis.ends_with("is") || basis.ends_with("us")) {
                break;
            }
            basis = stam;
            break;
        }
    }
    basis = basis
        .strip_suffix("ing")
        .filter(|s| s.chars().count() >= 3)
        .unwrap_or(basis);
    let mut letters: Vec<char> = basis.chars().collect();
    if let Some(c) = letters.last_mut() {
        *c = match *c {
            'z' => 's',
            'v' => 'f',
            ander => ander,
        };
    }
    let mut uit = String::new();
    for c in letters {
        if !uit.ends_with(c) {
            uit.push(c)
        }
    }
    uit
}
fn termen(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(stam)
}

#[derive(Default)]
pub(crate) struct Bm25Index {
    documenten: BTreeMap<String, (usize, BTreeSet<String>)>,
    posten: BTreeMap<String, BTreeMap<String, usize>>,
    lengte: usize,
}
impl Bm25Index {
    pub fn zet(&mut self, id: &str, tekst: &str) {
        if let Some((lengte, oud)) = self.documenten.remove(id) {
            self.lengte -= lengte;
            for term in oud {
                if let Some(post) = self.posten.get_mut(&term) {
                    post.remove(id);
                    if post.is_empty() {
                        self.posten.remove(&term);
                    }
                }
            }
        }
        let mut uniek = BTreeSet::new();
        let mut lengte = 0;
        for term in termen(tekst) {
            lengte += 1;
            *self
                .posten
                .entry(term.clone())
                .or_default()
                .entry(id.into())
                .or_default() += 1;
            uniek.insert(term);
        }
        self.lengte += lengte;
        self.documenten.insert(id.into(), (lengte, uniek));
    }
    pub fn zoek(&self, zicht: &Zicht, p: &PartitieId, query: &str) -> BTreeMap<String, f64> {
        let mut scores = BTreeMap::new();
        if !zicht.staat_toe(p) || self.lengte == 0 {
            return scores;
        }
        let n = self.documenten.len() as f64;
        let gemiddeld = self.lengte as f64 / n;
        for term in termen(query).collect::<BTreeSet<_>>() {
            let Some(post) = self.posten.get(&term) else {
                continue;
            };
            let df = post.len() as f64;
            let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
            for (id, tf) in post {
                let tf = *tf as f64;
                let norm = 0.25 + 0.75 * self.documenten[id].0 as f64 / gemiddeld;
                *scores.entry(id.clone()).or_default() += idf * tf * 2.2 / (tf + 1.2 * norm);
            }
        }
        scores
    }
}
