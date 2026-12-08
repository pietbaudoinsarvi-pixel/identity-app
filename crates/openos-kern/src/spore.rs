#![forbid(unsafe_code)]

//! Een vrijgegeven kaart met een zelfstandig leesbare weergave en een lokale rekenregel.
//! Seal v1 hasht de compacte Serde-JSON en de exacte UTF-8-bestandsbytes.
//! De pakketvingerafdruk hasht "spore/1\n{model_hash}\n{view_hash}" in UTF-8.
//! De reflex en de eventuele voorganger zijn al gebonden door het model.

use crate::handproof::{Breuk, SPOREN, UitvoerKenmerk, handproof, toets_html_tekst};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SporeKaartSoort {
    Meerwerkkaart,
    VariantOfferte,
    Overdrachtskaartje,
    Besliskaart,
    Wanneertje,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SporeVariant {
    pub id: String,
    pub naam: String,
    pub omschrijving: String,
    pub bedrag_cent: Option<i64>,
    pub doorlooptijd: String,
    pub gevolg_bij_uitstel: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SporeActie {
    pub id: String,
    pub label: String,
    pub aard: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareModel {
    pub soort: SporeKaartSoort,
    pub titel: String,
    pub vraag_of_besluit: String,
    pub afzender_naam: String,
    pub ontvanger_naam: String,
    pub datum: String,
    pub feiten: Vec<String>,
    pub onzekerheden: Vec<String>,
    pub varianten: Vec<SporeVariant>,
    pub acties: Vec<SporeActie>,
    pub reflex_regel: Option<String>,
    pub vorige_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SporeSeal {
    pub schema_versie: u32,
    pub model_hash: String,
    pub view_hash: String,
    pub pakket_hash: String,
    pub vorige_hash: Option<String>,
    pub zero_private_soil: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SporePakket {
    pub view_html: String,
    pub model: ShareModel,
    pub reflex: Option<String>,
    pub seal: SporeSeal,
}

const REFLEXEN: [&str; 2] = ["som_cent_btw_21", "keuze_totaal"];
// Vrije knoptekst mag in de eerste uitgave staan. Alleen structurele
// knoptekst en sleutels mogen mee naar een volgende afzender.
const ACTIES: &[(&str, &[&str])] = &[
    ("akkoord", &["Akkoord", "Ja", "Ik ga akkoord"]),
    ("uitstel", &["Uitstellen", "Later", "Uitstel", "Nog niet"]),
    ("vraag", &["Ik heb een vraag", "Vraag", "Vraag stellen"]),
    (
        "nee",
        &["Nee", "Nee bedankt", "Nee, bedankt", "Liever niet"],
    ),
    ("kies", &["Kies", "Kiezen", "Kies deze variant"]),
];

fn structurele_id(id: &str, positie: usize) -> bool {
    ACTIES.iter().any(|(aard, _)| id == *aard)
        || matches!(id, "ja" | "later")
        || id.strip_prefix('a').unwrap_or(id) == positie.to_string()
}

pub fn fork_schoon_sjabloon(bron: &ShareModel) -> ShareModel {
    let mut acties = Vec::new();
    for (i, actie) in bron.acties.iter().enumerate() {
        let Some((_, labels)) = ACTIES.iter().find(|(aard, _)| *aard == actie.aard) else {
            continue;
        };
        acties.push(SporeActie {
            id: if structurele_id(&actie.id, i + 1) {
                actie.id.clone()
            } else {
                format!("actie-{}", i + 1)
            },
            label: labels
                .iter()
                .find(|s| s.eq_ignore_ascii_case(&actie.label))
                .map_or_else(|| labels[0].to_string(), |_| actie.label.clone()),
            aard: actie.aard.clone(),
        });
    }
    ShareModel {
        soort: bron.soort,
        titel: String::new(),
        vraag_of_besluit: String::new(),
        afzender_naam: String::new(),
        ontvanger_naam: String::new(),
        datum: String::new(),
        feiten: vec![],
        onzekerheden: vec![],
        varianten: (1..=bron.varianten.len())
            .map(|i| SporeVariant {
                id: format!("v{i}"),
                naam: String::new(),
                omschrijving: String::new(),
                bedrag_cent: None,
                doorlooptijd: String::new(),
                gevolg_bij_uitstel: String::new(),
            })
            .collect(),
        acties,
        reflex_regel: bron
            .reflex_regel
            .clone()
            .filter(|r| REFLEXEN.contains(&r.as_str())),
        vorige_hash: None,
    }
}

fn valideer(model: &ShareModel, model_json: &str) -> Result<(), Vec<Breuk>> {
    let mut fouten = Vec::new();
    if model.titel.trim().is_empty() || model.vraag_of_besluit.trim().is_empty() {
        fouten.push(Breuk::MeerdereBrandpunten(
            "Geef de kaart een titel en een vraag of besluit.".into(),
        ));
    }
    if !model.acties.is_empty() && model.afzender_naam.trim().is_empty() {
        fouten.push(Breuk::KostInSchaduw(
            "Een antwoord heeft een geadresseerde nodig.".into(),
        ));
    }
    if model
        .reflex_regel
        .as_deref()
        .is_some_and(|r| !REFLEXEN.contains(&r))
    {
        fouten.push(Breuk::KostInSchaduw("Onbekende lokale rekenregel.".into()));
    }
    if model
        .vorige_hash
        .as_deref()
        .is_some_and(|h| h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        fouten.push(Breuk::KostInSchaduw(
            "Ongeldige vingerafdruk van de vorige uitgave.".into(),
        ));
    }
    let mut ids = HashSet::new();
    if model
        .varianten
        .iter()
        .any(|v| v.naam.trim().is_empty() || v.id.trim().is_empty() || !ids.insert(&v.id))
    {
        fouten.push(Breuk::KostInSchaduw(
            "Elke variant heeft een naam en een unieke sleutel nodig.".into(),
        ));
    }
    ids.clear();
    if model.acties.iter().any(|a| {
        a.id.trim().is_empty()
            || !ids.insert(&a.id)
            || a.label.trim().is_empty()
            || !ACTIES.iter().any(|(aard, _)| *aard == a.aard)
    }) {
        fouten.push(Breuk::NeeKleinerDanJa(
            "Ongeldige of dubbele antwoordkeuze.".into(),
        ));
    }
    let keuze = !model.acties.is_empty();
    let weigering = model
        .acties
        .iter()
        .any(|a| matches!(a.aard.as_str(), "nee" | "uitstel"));
    let vrijgegeven_tekst = model_json.to_ascii_lowercase();
    let uit = UitvoerKenmerk {
        beweegt_zonder_oorzaak: false,
        heeft_teller_of_tracker: SPOREN.iter().any(|spoor| vrijgegeven_tekst.contains(spoor)),
        heeft_merk_watermerk: vrijgegeven_tekst.contains("powered by openos"),
        kost_en_onzekerheid_gelijkwaardig: true,
        ingang_stappen: 1,
        uitgang_stappen: 1,
        ja_knop_gewicht: 1,
        nee_knop_gewicht: u8::from(weigering),
        heeft_keuze: keuze,
        aantal_brandpunten: 1,
        bevat_em_dash: model_json.contains('\u{2014}'),
    };
    if let Err(breuken) = handproof(&uit) {
        fouten.extend(breuken);
    }
    if fouten.is_empty() {
        Ok(())
    } else {
        Err(fouten)
    }
}

fn json<T: Serialize + ?Sized>(waarde: &T) -> String {
    // Alle aanroepen betreffen eindige structuren met uitsluitend JSON-primitieven.
    serde_json::to_string(waarde).expect("sporevelden hebben een JSON-representatie")
}

fn scriptdata(tekst: &str) -> String {
    tekst
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

fn tekst(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn lijst(items: &[String], leeg: &str) -> String {
    if items.is_empty() {
        return format!("<p>{leeg}</p>");
    }
    let mut html = String::from("<ul>");
    for item in items {
        write!(html, "<li>{}</li>", tekst(item)).unwrap();
    }
    html.push_str("</ul>");
    html
}

fn prijs(cent: Option<i128>) -> String {
    let Some(c) = cent else {
        return "Nog open".into();
    };
    let a = c.unsigned_abs();
    format!(
        "{}€ {},{:02}",
        if c < 0 { "-" } else { "" },
        a / 100,
        a % 100
    )
}

fn bedragregel(cent: Option<i64>, reflex: Option<&str>) -> String {
    let cent = cent.map(i128::from);
    if let (Some(c), Some("som_cent_btw_21")) = (cent, reflex) {
        let btw = (c * 21 + c.signum() * 50) / 100;
        return format!(
            "{} + 21% btw {} = {}",
            prijs(cent),
            prijs(Some(btw)),
            prijs(Some(c + btw))
        );
    }
    prijs(cent)
}

fn varianten(vs: &[SporeVariant], reflex: Option<&str>) -> String {
    if vs.is_empty() {
        return "<p>Geen varianten opgegeven.</p>".into();
    }
    let mut html = String::new();
    for v in vs {
        write!(html, "<section class=\"variant\"><h3>{}</h3><p>{}</p><dl><dt>Bedrag</dt><dd>{}</dd><dt>Doorlooptijd</dt><dd>{}</dd><dt>Bij uitstel</dt><dd>{}</dd></dl></section>",
            tekst(&v.naam), tekst(&v.omschrijving), bedragregel(v.bedrag_cent, reflex), tekst(&v.doorlooptijd), tekst(&v.gevolg_bij_uitstel)).unwrap();
    }
    html
}

fn hash(tekst: &str) -> String {
    hex::encode(Sha256::digest(tekst.as_bytes()))
}

pub fn bouw_spore_pakket(model: ShareModel) -> Result<SporePakket, Vec<Breuk>> {
    let model_json = json(&model);
    valideer(&model, &model_json)?;
    // De bron van de generieke browserbouwer bevat uitsluitend de lege vorm.
    // Splits de patroonwoorden zodat de uitgaande poort zichzelf niet meetelt.
    let sporen: Vec<_> = SPOREN.iter().map(|s| s.split_at(1)).collect();
    let runtime = format!(
        "const frame = {};\nconst blankModel = {};\nconst markers = {};\n{}",
        scriptdata(&json(FRAME)),
        scriptdata(&json(&fork_schoon_sjabloon(&model))),
        scriptdata(&json(&sporen)),
        APP
    );
    let velden = [
        tekst(&model.titel),
        tekst(&model.titel),
        tekst(&model.vraag_of_besluit),
        tekst(&model.afzender_naam),
        tekst(&model.ontvanger_naam),
        tekst(&model.datum),
        lijst(&model.feiten, "Geen feiten opgegeven."),
        lijst(&model.onzekerheden, "Geen onzekerheden opgegeven."),
        varianten(&model.varianten, model.reflex_regel.as_deref()),
        scriptdata(&model_json),
        runtime,
    ];
    let mut delen = FRAME.split("<!--veld-->");
    let mut view_html = delen.next().unwrap().to_string();
    for veld in velden {
        view_html.push_str(&veld);
        view_html.push_str(
            delen
                .next()
                .expect("ieder veld heeft een plaats in de kaart"),
        );
    }
    debug_assert!(delen.next().is_none());
    toets_html_tekst(&view_html)?;
    let model_hash = hash(&model_json);
    let view_hash = hash(&view_html);
    let seal = SporeSeal {
        schema_versie: 1,
        pakket_hash: hash(&format!("spore/1\n{model_hash}\n{view_hash}")),
        model_hash,
        view_hash,
        vorige_hash: model.vorige_hash.clone(),
        zero_private_soil: true,
    };
    Ok(SporePakket {
        view_html,
        reflex: model.reflex_regel.clone(),
        model,
        seal,
    })
}

const FRAME: &str = r##"<!doctype html>
<html lang="nl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'none'; base-uri 'none'; form-action 'none'">
<meta name="referrer" content="no-referrer"><title><!--veld--></title><style>
:root{color-scheme:light;--papier:#faf8f2;--inkt:#262b25;--rand:#cbcbbd;--blad:#405345}
*{box-sizing:border-box}body{margin:0;background:#eeeee5;color:var(--inkt);font:1rem/1.6 system-ui,sans-serif}
main{max-width:51rem;margin:clamp(0px,4vw,3rem) auto;background:var(--papier);padding:clamp(1.25rem,6vw,4.5rem);border-top:5px solid var(--blad);overflow-wrap:anywhere}
h1,h2,h3{font-family:Georgia,serif;font-weight:400;line-height:1.13;text-wrap:balance}h1{font-size:clamp(2.4rem,7vw,4.6rem);margin:.1em 0 .25em;letter-spacing:-.045em}
h2{font-size:1.55rem;margin:0 0 .6rem}h3{font-size:1.24rem;margin:.25rem 0}p,ul,dl{margin:.45rem 0}ul{padding-left:1.2rem}
.vraag{font:1.3rem/1.55 Georgia,serif}.meta{display:flex;flex-wrap:wrap;gap:.3rem 1.3rem;margin:1.6rem 0}.meta small,dt{font:inherit;color:#495347}
.blok,footer{border-top:1px solid var(--rand);padding-top:1.2rem;margin-top:1.6rem}.paar{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:1.5rem}
.variant{padding:.8rem 0;break-inside:avoid}.variant+.variant{border-top:1px dotted var(--rand)}dl{display:grid;grid-template-columns:max-content 1fr;gap:.15rem 1rem}dd{margin:0}
button,select,input,textarea,.link{font:inherit;color:inherit}button,.link{background:var(--papier);border:1px solid var(--blad);border-radius:.35rem;padding:.65rem 1rem;cursor:pointer;text-align:center;text-decoration:none}
button:hover,.link:hover{background:#e8ece2}:focus-visible{outline:3px solid #536e95;outline-offset:3px}
.keuzes{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,9rem),1fr));grid-auto-rows:1fr;gap:.6rem;align-items:stretch}.keuzes button{overflow-wrap:anywhere}#gevolg{white-space:pre-line}
.rij{display:flex;flex-wrap:wrap;gap:.6rem;margin:.8rem 0}label{display:grid;gap:.2rem;margin:.6rem 0}input,select,textarea{width:100%;padding:.55rem;border:1px solid #899081;border-radius:.25rem;background:#fffefa}
textarea{min-height:4.5rem}pre{white-space:pre-wrap;overflow-wrap:anywhere;font:inherit;background:#edf0e7;padding:1rem}fieldset{border:1px solid var(--rand);margin:1rem 0;padding:1rem}[hidden]{display:none!important}
@media(max-width:40rem){.paar,.keuzes{grid-template-columns:1fr;grid-auto-flow:row}.keuzes{grid-auto-rows:1fr}}
@media print{body,main{background:white}main{max-width:none;margin:0;padding:0;border:0}#werk,footer{display:none}.paar{display:grid}h2,h3{break-after:avoid}}
</style></head><body><main><article id="kaart">
<header><h1><!--veld--></h1><p class="vraag"><!--veld--></p><div class="meta"><span><small>Van</small> <!--veld--></span><span><small>Voor</small> <!--veld--></span><span><!--veld--></span></div></header>
<div class="blok paar"><section><h2>Feiten</h2><!--veld--></section><section><h2>Onzekerheden</h2><!--veld--></section></div>
<section class="blok"><h2>Varianten</h2><!--veld--></section>
<div id="werk" hidden>
<section id="proef" class="blok" hidden><h2>Proef</h2><label>Probeer een variant op dit apparaat<select id="variant"></select></label><p id="gevolg" aria-live="polite"></p></section>
<section id="antwoord" class="blok" hidden><h2>Jouw antwoord</h2><div id="acties" class="keuzes"></div>
<div id="concept" hidden><label>Kanaal<select id="kanaal"><option value="kopie">Kopiëren</option><option value="mail">Mail</option><option value="wa">WhatsApp</option></select></label>
<label id="adresveld" hidden><span id="adreslabel"></span><input id="adres" autocomplete="off"></label>
<label>Toelichting (optioneel)<textarea id="noot"></textarea></label>
<pre id="bericht" aria-live="polite"></pre><div class="rij"><button id="kopie">Kopieer antwoord</button><a class="link" id="delen" rel="noreferrer" hidden></a><button id="sluit">Sluiten</button></div><p id="melding" role="status"></p></div></section>
</div></article><footer hidden><button id="gebruik">Gebruik dit format</button><section id="editor" hidden><h2>Jouw kaart</h2><form id="formulier" autocomplete="off"><div id="velden"></div>
<div class="rij"><button type="submit">Download kaart</button><button type="submit" id="deelkaart" hidden>Deel als bestand</button><button type="button" id="terug">Sluiten</button></div><p id="fout" role="status"></p></form></section></footer>
</main><script type="application/json" id="openos-spore-model"><!--veld--></script><script id="bouwer"><!--veld--></script></body></html>"##;

const APP: &str = r##"
(() => {
    'use strict';
    const el = id => document.getElementById(id);
    const source = document.currentScript.textContent;
    const raw = el('openos-spore-model').textContent;
    // Geld is i64. Lees numerieke tokens als tekst voordat Number precisie verliest.
    const model = JSON.parse(raw.replace(/"(?:\\.|[^"\\])*"|-?\d+/g, t => t[0] === '"' ? t : JSON.stringify(t)));
    for (const v of model.varianten) if (v.bedrag_cent !== null) v.bedrag_cent = BigInt(v.bedrag_cent);

    function wire(x) {
        if (typeof x === 'bigint') return String(x);
        if (Array.isArray(x)) return '[' + x.map(wire).join(',') + ']';
        if (x !== null && typeof x === 'object')
            return '{' + Object.entries(x).map(([k,v]) => JSON.stringify(k) + ':' + wire(v)).join(',') + '}';
        return JSON.stringify(x);
    }
    const safe = s => s.replaceAll('<','\\u003c').replaceAll('>','\\u003e').replaceAll('&','\\u0026');
    const esc = s => s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
    function price(c) {
        if (c === null) return 'Nog open';
        const n = c < 0n ? -c : c;
        return (c < 0n ? '-' : '') + '€ ' + n / 100n + ',' + String(n % 100n).padStart(2,'0');
    }
    function list(a, empty) {
        return a.length ? '<ul>' + a.map(t => '<li>' + esc(t) + '</li>').join('') + '</ul>' : '<p>' + empty + '</p>';
    }
    function amount(c, rule) {
        if (rule !== 'som_cent_btw_21' || c === null) return price(c);
        const vat = (c * 21n + (c < 0n ? -50n : 50n)) / 100n;
        return price(c) + ' + 21% btw ' + price(vat) + ' = ' + price(c + vat);
    }
    function card(v, rule) {
        return '<section class="variant"><h3>' + esc(v.naam) + '</h3><p>' + esc(v.omschrijving)
            + '</p><dl><dt>Bedrag</dt><dd>' + amount(v.bedrag_cent, rule) + '</dd><dt>Doorlooptijd</dt><dd>'
            + esc(v.doorlooptijd) + '</dd><dt>Bij uitstel</dt><dd>' + esc(v.gevolg_bij_uitstel) + '</dd></dl></section>';
    }
    function documentFor(m) {
        const values = [esc(m.titel), esc(m.titel), esc(m.vraag_of_besluit), esc(m.afzender_naam),
            esc(m.ontvanger_naam), esc(m.datum), list(m.feiten,'Geen feiten opgegeven.'),
            list(m.onzekerheden,'Geen onzekerheden opgegeven.'),
            m.varianten.length ? m.varianten.map(v => card(v, m.reflex_regel)).join('') : '<p>Geen varianten opgegeven.</p>', safe(wire(m)), source];
        return frame.split('\x3c!--veld-->').map((part,i) => part + (values[i] ?? '')).join('');
    }
    async function digest(s) {
        const bytes = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s));
        return Array.from(new Uint8Array(bytes), b => b.toString(16).padStart(2,'0')).join('');
    }
    async function seal(m) {
        const [model_hash, view_hash] = await Promise.all([digest(wire(m)),digest(documentFor(m))]);
        const pakket_hash = await digest('spore/1\n' + model_hash + '\n' + view_hash);
        return {schema_versie:1, model_hash, view_hash, pakket_hash, vorige_hash:m.vorige_hash, zero_private_soil:true};
    }
    const node = (tag, text) => {
        const e = document.createElement(tag);
        if (text !== undefined) e.textContent = text;
        return e;
    };
    const select = el('variant');
    for (const v of model.varianten) select.add(new Option(v.naam, v.id));
    const chosen = () => model.varianten[select.selectedIndex];
    function trial() {
        const v = chosen();
        if (!v) return;
        const label = model.reflex_regel === 'keuze_totaal' ? 'Keuzetotaal: ' : 'Bedrag: ';
        const result = label + amount(v.bedrag_cent, model.reflex_regel);
        el('gevolg').textContent = [result, v.omschrijving, v.doorlooptijd, v.gevolg_bij_uitstel].filter(Boolean).join('\n');
    }
    el('werk').hidden = false;
    el('proef').hidden = !model.varianten.length;
    el('antwoord').hidden = !model.acties.length;
    document.querySelector('footer').hidden = false;
    let active = null, fingerprint = '', pendingSeal;
    trial();
    select.onchange = () => { trial(); preview(); };

    function preview() {
        if (!active) return;
        const mode = el('kanaal').value, address = el('adres').value.trim();
        const dest = mode === 'kopie' ? model.afzender_naam : model.afzender_naam + ' (' + (address || 'vul bestemming in') + ')';
        const v = chosen();
        const msg = ['Aan: ' + dest, 'Van: ' + model.ontvanger_naam, model.titel,
            'Antwoord: ' + active.label, 'Variant: ' + (v ? v.naam + ' (' + v.id + ')' : 'geen'),
            'Pakket: ' + (fingerprint || 'wordt berekend'), el('noot').value.trim()].filter(Boolean).join('\n');
        el('bericht').textContent = msg;
        el('adresveld').hidden = mode === 'kopie';
        el('adreslabel').textContent = mode === 'mail' ? 'Mailadres van de ontvanger' : 'WhatsApp-nummer met landcode';
        const mail = mode === 'mail' && /^[^\s@?,&#:]+@[a-z\d.-]+\.[a-z]{2,}$/i.test(address);
        const wa = mode === 'wa' && /^\+[1-9]\d{6,14}$/.test(address);
        const link = el('delen');
        link.hidden = !fingerprint || !(mail || wa);
        link.removeAttribute('href');
        if (!link.hidden) {
            link.textContent = mode === 'mail' ? 'Open mailconcept' : 'Open WhatsApp';
            const enc = encodeURIComponent;
            link.href = mail ? 'mailto:' + enc(address).replace('%40','@') + '?subject=' + enc(model.titel) + '&body=' + enc(msg)
                : 'https://wa.me/' + address.slice(1) + '?text=' + enc(msg);
        }
        el('kopie').disabled = !fingerprint || (mode !== 'kopie' && !(mail || wa));
    }
    for (const action of model.acties) {
        const b = node('button',action.label);
        b.onclick = async () => {
            active = action;
            el('concept').hidden = false;
            el('melding').textContent = '';
            preview();
            try {
                pendingSeal ??= seal(model);
                fingerprint = (await pendingSeal).pakket_hash;
                preview();
            } catch {
                pendingSeal = null;
                el('melding').textContent = 'Open het HTML-bestand in een browser met lokale SHA-256-ondersteuning.';
            }
        };
        el('acties').append(b);
    }
    el('kanaal').onchange = () => { el('adres').value = ''; preview(); };
    el('adres').oninput = el('noot').oninput = preview;
    el('kopie').onclick = async () => {
        try {
            await navigator.clipboard.writeText(el('bericht').textContent);
            el('melding').textContent = 'Antwoord gekopieerd.';
        } catch {
            const range = document.createRange();
            range.selectNodeContents(el('bericht'));
            const selection = getSelection();
            selection.removeAllRanges(); selection.addRange(range);
            el('melding').textContent = 'De tekst is geselecteerd. Kopieer het antwoord met je browser.';
        }
    };
    el('sluit').onclick = () => {
        active = null;
        el('concept').hidden = true;
        el('noot').value = el('adres').value = el('bericht').textContent = '';
        el('delen').removeAttribute('href');
        el('kanaal').value = 'kopie';
    };

    // Velden ontstaan leeg. Geen kopie van het document, formulier of bronmodel.
    const form = el('formulier'), fields = el('velden');
    const fileFor = html => new File([html], 'kaart.html', {type:'text/html'});
    el('deelkaart').hidden = !navigator.canShare?.({files:[fileFor('')]});
    function field(parent, key, title, multi = false, required = false) {
        const label = node('label', title);
        const input = node(multi ? 'textarea' : 'input');
        input.name = key; input.required = required;
        label.append(input); parent.append(label);
    }
    el('gebruik').onclick = () => {
        fields.replaceChildren();
        field(fields,'titel','Titel',false,true);
        field(fields,'vraag','Vraag of besluit',true,true);
        field(fields,'van','Van',false,blankModel.acties.length > 0);
        field(fields,'voor','Voor'); field(fields,'datum','Datum');
        field(fields,'feiten','Feiten (één per regel)',true);
        field(fields,'onzekerheden','Onzekerheden (één per regel)',true);
        blankModel.varianten.forEach((_,i) => {
            const group = node('fieldset');
            group.append(node('legend','Variant ' + (i+1)));
            field(group,'naam'+i,'Naam',false,true);
            field(group,'omschrijving'+i,'Omschrijving',true);
            field(group,'bedrag'+i,'Bedrag in euro (optioneel)');
            field(group,'tijd'+i,'Doorlooptijd');
            field(group,'gevolg'+i,'Gevolg bij uitstel');
            fields.append(group);
        });
        el('fout').textContent = '';
        el('kaart').hidden = true; el('gebruik').hidden = true; el('editor').hidden = false;
        form.elements.namedItem('titel').focus();
    };
    el('terug').onclick = () => {
        fields.replaceChildren(); el('editor').hidden = true;
        el('kaart').hidden = false; el('gebruik').hidden = false; el('gebruik').focus();
    };
    function cents(s) {
        if (!s) return null;
        const m = /^(-?)(\d+)(?:[,.](\d{1,2}))?$/.exec(s);
        if (!m) throw Error('Vul het bedrag in euro in met hoogstens twee decimalen.');
        const n = (BigInt(m[2])*100n + BigInt((m[3] || '').padEnd(2,'0'))) * (m[1] ? -1n : 1n);
        if (BigInt.asIntN(64,n) !== n) throw Error('Dit bedrag past niet op de kaart.');
        return n;
    }
    function readForm() {
        const read = key => form.elements.namedItem(key).value.trim();
        const lines = key => read(key).split(/\r?\n/).map(s => s.trim()).filter(Boolean);
        const m = {...blankModel, titel:read('titel'), vraag_of_besluit:read('vraag'), afzender_naam:read('van'),
            ontvanger_naam:read('voor'), datum:read('datum'), feiten:lines('feiten'), onzekerheden:lines('onzekerheden'),
            varianten:blankModel.varianten.map((v,i) => ({...v, naam:read('naam'+i), omschrijving:read('omschrijving'+i),
                bedrag_cent:cents(read('bedrag'+i)), doorlooptijd:read('tijd'+i), gevolg_bij_uitstel:read('gevolg'+i)}))};
        if (!m.titel || !m.vraag_of_besluit || (m.acties.length && !m.afzender_naam) || m.varianten.some(v => !v.naam))
            throw Error('Vul de titel, vraag, antwoordbestemming en variantnamen in voor zover van toepassing.');
        const content = wire(m).toLowerCase();
        if (content.includes('\u2014') || markers.some(pair => content.includes(pair.join(''))))
            throw Error('Verwijder de lange gedachtestreep, volgcode of merkvermelding uit de tekst.');
        return m;
    }
    form.onsubmit = async event => {
        event.preventDefault();
        try {
            const file = fileFor(documentFor(readForm()));
            if (event.submitter === el('deelkaart')) {
                await navigator.share({files:[file]});
                el('fout').textContent = 'Kaart overgedragen aan het deelvenster.';
                return;
            }
            const url = URL.createObjectURL(file), a = node('a');
            a.href = url; a.download = file.name; a.click();
            setTimeout(() => URL.revokeObjectURL(url), 30000);
            el('fout').textContent = 'Kaart gemaakt. Deel het HTML-bestand als bijlage.';
        } catch (error) {
            el('fout').textContent = error.name === 'AbortError' ? 'Delen geannuleerd.' : error.message;
        }
    };
})();
"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn actie(aard: &str, label: &str) -> SporeActie {
        SporeActie {
            id: aard.into(),
            label: label.into(),
            aard: aard.into(),
        }
    }

    fn bron() -> ShareModel {
        ShareModel {
            soort: SporeKaartSoort::Meerwerkkaart,
            titel: "Schilderwerk Kerkstraat 18".into(),
            vraag_of_besluit: "Mag de dakkapel mee?".into(),
            afzender_naam: "Schilder Jan".into(),
            ontvanger_naam: "Klant Petra".into(),
            datum: "2026-12-08".into(),
            feiten: vec!["Kerkstraat 18".into()],
            onzekerheden: vec!["Eerst de houtrot beoordelen.".into()],
            varianten: vec![SporeVariant {
                id: "petra-dak".into(),
                naam: "Kozijn".into(),
                omschrijving: "Tweemaal lakken".into(),
                bedrag_cent: Some(48000),
                doorlooptijd: "3 dagen".into(),
                gevolg_bij_uitstel: "Nieuwe steiger nodig".into(),
            }],
            acties: vec![
                actie("akkoord", "Akkoord"),
                actie("uitstel", "Uitstellen"),
                actie("vraag", "Ik heb een vraag"),
            ],
            reflex_regel: Some("som_cent_btw_21".into()),
            vorige_hash: Some("1a".repeat(32)),
        }
    }

    #[test]
    fn weergave_werkt_zonder_script_en_is_naamloos() {
        let p = bouw_spore_pakket(bron()).unwrap();
        let (zicht, _) = p.view_html.split_once("<script").unwrap();
        for s in [
            "Mag de dakkapel mee?",
            "Kerkstraat 18",
            "Eerst de houtrot beoordelen.",
            "Kozijn",
            "€ 480,00",
        ] {
            assert!(zicht.contains(s));
        }
        assert!(p.view_html.starts_with("<!doctype html>"));
        assert!(toets_html_tekst(&p.view_html).is_ok());
        for s in [
            "\u{2014}",
            "analytics",
            "Powered by OpenOS",
            "innerHTML",
            "fetch(",
            "localStorage",
            "document.cookie",
        ] {
            assert!(!p.view_html.contains(s), "{s}");
        }
        assert!(p.view_html.contains("Gebruik dit format"));
        assert_eq!(p.reflex, p.model.reflex_regel);
    }

    #[test]
    fn seal_bindt_alle_lagen_en_is_deterministisch() {
        let p = bouw_spore_pakket(bron()).unwrap();
        assert_eq!(
            p.seal.model_hash,
            hex::encode(Sha256::digest(serde_json::to_vec(&p.model).unwrap()))
        );
        assert_eq!(p.seal.view_hash, hash(&p.view_html));
        assert_eq!(
            p.seal.pakket_hash,
            hash(&format!(
                "spore/1\n{}\n{}",
                p.seal.model_hash, p.seal.view_hash
            ))
        );
        assert_eq!(p.seal.vorige_hash, p.model.vorige_hash);
        assert_eq!(p, bouw_spore_pakket(bron()).unwrap());
        let mut ander = bron();
        ander.reflex_regel = Some("keuze_totaal".into());
        let q = bouw_spore_pakket(ander).unwrap();
        assert_ne!(p.seal.model_hash, q.seal.model_hash);
        assert_ne!(p.seal.view_hash, q.seal.view_hash);
        assert_ne!(p.seal.pakket_hash, q.seal.pakket_hash);
    }

    #[test]
    fn tweede_generatie_is_onafhankelijk_van_de_eerste() {
        let a = bouw_spore_pakket(bron()).unwrap();
        let mut b = fork_schoon_sjabloon(&a.model);
        assert_eq!(b.acties, a.model.acties);
        assert_eq!(b.soort, a.model.soort);
        assert_eq!(b.reflex_regel, a.reflex);
        assert_eq!(b.varianten.len(), 1);
        assert_eq!(b.varianten[0].bedrag_cent, None);
        assert!(
            b.feiten.is_empty()
                && b.onzekerheden.is_empty()
                && b.datum.is_empty()
                && b.vorige_hash.is_none()
        );
        let mut andere_bron = bron();
        andere_bron.titel = "Ander huis".into();
        andere_bron.varianten[0].bedrag_cent = Some(i64::MAX);
        andere_bron.varianten[0].id = "ander-adres".into();
        andere_bron.afzender_naam.clear();
        andere_bron.ontvanger_naam.clear();
        assert_eq!(
            hash(&json(&b)),
            hash(&json(&fork_schoon_sjabloon(&andere_bron)))
        );
        b.afzender_naam = "Atelier B".into();
        b.ontvanger_naam = "Studio C".into();
        b.titel = "Planken".into();
        b.vraag_of_besluit = "Welke afwerking?".into();
        b.varianten[0].naam = "Olie".into();
        let nieuw = bouw_spore_pakket(b).unwrap();
        assert!(nieuw.seal.zero_private_soil);
        let bytes = json(&nieuw);
        for spoor in [
            "Schilder Jan",
            "Klant Petra",
            "Kerkstraat 18",
            "48000",
            "480,00",
            "petra-dak",
            "Nieuwe steiger nodig",
            "2026-12-08",
            "houtrot",
            a.seal.pakket_hash.as_str(),
            a.seal.vorige_hash.as_deref().unwrap(),
        ] {
            assert!(!bytes.contains(spoor), "{spoor}");
        }
    }

    #[test]
    fn ook_vrije_actietekst_en_id_blijven_bij_de_bron() {
        let mut m = bron();
        m.acties[0].id = "klus-petra".into();
        m.acties[0].label = "Akkoord voor Kerkstraat 18".into();
        let b = fork_schoon_sjabloon(&m);
        assert_eq!(
            b.acties[0],
            SporeActie {
                id: "actie-1".into(),
                label: "Akkoord".into(),
                aard: "akkoord".into()
            }
        );
    }

    #[test]
    fn browser_erft_precies_de_schone_vorm_van_rust() {
        let mut m = bron();
        m.acties[0].id = "480".into();
        m.acties[0].label = "Akkoord voor Petra".into();
        let leeg = fork_schoon_sjabloon(&m);
        assert_eq!(fork_schoon_sjabloon(&leeg), leeg);
        assert_eq!(leeg.acties[0].id, "actie-1");
        let kaart = bouw_spore_pakket(m).unwrap();
        let ingebed = kaart.view_html.split_once("const blankModel = ").unwrap().1;
        let (ingebed, _) = ingebed.split_once(";\nconst markers").unwrap();
        assert_eq!(serde_json::from_str::<ShareModel>(ingebed).unwrap(), leeg);
    }

    #[test]
    fn geen_verborgen_invoer_of_eenzijdige_keuze() {
        let mut m = bron();
        m.acties.retain(|a| a.aard != "uitstel");
        assert!(matches!(
            bouw_spore_pakket(m).unwrap_err().as_slice(),
            [Breuk::NeeKleinerDanJa(_)]
        ));
        let mut m = bron();
        m.reflex_regel = Some("onbekend".into());
        m.vorige_hash = Some("kort".into());
        m.varianten.push(m.varianten[0].clone());
        m.acties.push(m.acties[0].clone());
        assert_eq!(bouw_spore_pakket(m).unwrap_err().len(), 4);
        for s in ["lange \u{2014} streep", "Powered by OpenOS", "gtag"] {
            let mut m = bron();
            m.acties[0].id = s.into();
            assert!(bouw_spore_pakket(m).is_err());
        }
        let mut met_prive = serde_json::to_value(bron()).unwrap();
        met_prive["mycelium"] = serde_json::json!({"notitie":"intern"});
        assert!(serde_json::from_value::<ShareModel>(met_prive).is_err());
    }

    #[test]
    fn tekst_en_json_blijven_data_en_geld_blijft_exact() {
        let mut m = bron();
        m.titel = "</title></script><b>\" & koffie</b><!--veld-->".into();
        m.varianten[0].bedrag_cent = Some(i64::MIN);
        let p = bouw_spore_pakket(m).unwrap();
        assert!(p.view_html.contains("&lt;/title&gt;&lt;/script&gt;"));
        assert!(p.view_html.contains("-€ 92233720368547758,08"));
        assert_eq!(p.view_html.matches("</script>").count(), 2);
        let embedded = p
            .view_html
            .split_once("id=\"openos-spore-model\">")
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert_eq!(
            serde_json::from_str::<ShareModel>(embedded).unwrap(),
            p.model
        );
    }

    #[test]
    fn rustige_lege_kaart_voor_iedere_soort() {
        for soort in [
            SporeKaartSoort::Meerwerkkaart,
            SporeKaartSoort::VariantOfferte,
            SporeKaartSoort::Overdrachtskaartje,
            SporeKaartSoort::Besliskaart,
            SporeKaartSoort::Wanneertje,
        ] {
            let mut m = bron();
            m.soort = soort;
            m.acties.clear();
            m.feiten.clear();
            m.onzekerheden.clear();
            m.varianten.clear();
            m.reflex_regel = None;
            let p = bouw_spore_pakket(m).unwrap();
            assert!(p.view_html.contains("<p>Geen varianten opgegeven.</p>"));
            assert!(p.reflex.is_none());
        }
    }
}
