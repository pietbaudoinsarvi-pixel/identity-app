#![forbid(unsafe_code)]

//! Wanneertje: 5-seconden afspraakplanner zonder account, direct deelbaar als zelfstandige kaart.

use openos_kern::{
    KernFout, KlasseNaam, NormalisatieUitkomst, Richting, Soort, SoortMeta, Stand,
    UitbrengResultaat, VeldSchema, VeldType, WeergaveRij,
};
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct WanneertjeSoort;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct WanneertjeInvoer {
    titel: String,
    organisator: String,
    plek: String,
    opties: Vec<String>,
    stemmen: Vec<Stem>,
    tekst: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Stem {
    naam: String,
    beschikbaar: Vec<String>,
    misschien: Vec<String>,
}

fn fout(reden: impl Into<String>) -> KernFout {
    KernFout::OngeldigeInvoer {
        soort: "wanneertje".into(),
        reden: reden.into(),
    }
}

fn lees_invoer(invoer: &Value) -> Result<WanneertjeInvoer, KernFout> {
    let is_kale_tekst = invoer.is_string();
    let v = if let Some(t) = invoer.as_str() {
        json!({"tekst": t})
    } else {
        invoer.clone()
    };
    let mut w: WanneertjeInvoer = serde_json::from_value(v).map_err(|e| fout(e.to_string()))?;
    if w.opties.is_empty() && !w.tekst.trim().is_empty() {
        let delen: Vec<String> = w
            .tekst
            .split([',', ';', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        if let Some((eerste, rest)) = delen.split_first() {
            if is_kale_tekst && w.titel.trim().is_empty() && !rest.is_empty() {
                w.titel = eerste.clone();
                w.opties = rest.to_vec();
            } else {
                w.opties = delen;
            }
        }
    }
    w.opties = w
        .opties
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if w.opties.is_empty() {
        return Err(fout(
            "Geef minstens een datum of tijdvak op, bijvoorbeeld: Vrijdag 19:00, Zaterdag 18:00.",
        ));
    }
    if w.titel.trim().is_empty() {
        w.titel = "Wanneer kan iedereen".into();
    }
    Ok(w)
}

impl Soort for WanneertjeSoort {
    fn meta(&self) -> SoortMeta {
        SoortMeta {
            id: "wanneertje".into(),
            naam: "Wanneertje".into(),
            korte_zin: "In vijf seconden zien wie wanneer kan, zonder account.".into(),
            richting: Richting::Gevolg,
            klasse: KlasseNaam::Eigen,
            schema_versie: 1,
            velden: vec![
                VeldSchema {
                    sleutel: "titel".into(),
                    label: "Afspraak".into(),
                    soort: VeldType::Tekst,
                    verplicht: false,
                    voorbeeld: "Etentje bij het water".into(),
                },
                VeldSchema {
                    sleutel: "plek".into(),
                    label: "Plek".into(),
                    soort: VeldType::Tekst,
                    verplicht: false,
                    voorbeeld: "Zaltbommel".into(),
                },
                VeldSchema {
                    sleutel: "tekst".into(),
                    label: "Opties (komma of nieuwe regel)".into(),
                    soort: VeldType::LangeTekst,
                    verplicht: true,
                    voorbeeld: "Vrijdag 19:00, Zaterdag 18:00, Zondag 16:00".into(),
                },
            ],
        }
    }

    fn normaliseer(&self, invoer: &Value, _tijd_us: i64) -> Result<NormalisatieUitkomst, KernFout> {
        let w = lees_invoer(invoer)?;
        let mut tellingen: Vec<(String, usize, usize)> = w
            .opties
            .iter()
            .map(|opt| {
                let ja = w
                    .stemmen
                    .iter()
                    .filter(|s| s.beschikbaar.iter().any(|b| b.eq_ignore_ascii_case(opt)))
                    .count();
                let misschien = w
                    .stemmen
                    .iter()
                    .filter(|s| s.misschien.iter().any(|b| b.eq_ignore_ascii_case(opt)))
                    .count();
                (opt.clone(), ja, misschien)
            })
            .collect();
        tellingen.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

        let beste = tellingen.first().cloned();
        let stand = if w.stemmen.is_empty() {
            Stand::Stilte
        } else {
            Stand::Waarde
        };

        let mut weergave_rijen = Vec::new();
        if !w.plek.trim().is_empty() {
            weergave_rijen.push(WeergaveRij {
                sleutel: "Plek".into(),
                waarde: w.plek.clone(),
                stand: Stand::Waarde,
            });
        }
        for (opt, ja, mis) in &tellingen {
            weergave_rijen.push(WeergaveRij {
                sleutel: opt.clone(),
                waarde: format!("{ja} kan, {mis} misschien"),
                stand: if *ja > 0 { Stand::Waarde } else { Stand::Stilte },
            });
        }

        let optie_woord = if w.opties.len() == 1 {
            "moment"
        } else {
            "momenten"
        };
        let samenvatting = match beste {
            Some((opt, ja, _)) if ja > 0 => format!(
                "{}: voorlopig vooraan is {} ({} beschikbaar, {} reacties).",
                w.titel,
                opt,
                ja,
                w.stemmen.len()
            ),
            _ => format!(
                "{}: {} {} klaar om te delen zonder account.",
                w.titel,
                w.opties.len(),
                optie_woord
            ),
        };

        let mut vrijgeefbare_velden = BTreeMap::new();
        vrijgeefbare_velden.insert("titel".into(), json!(w.titel));
        vrijgeefbare_velden.insert("organisator".into(), json!(w.organisator));
        vrijgeefbare_velden.insert("plek".into(), json!(w.plek));
        vrijgeefbare_velden.insert("opties".into(), json!(w.opties));

        let zoektekst = format!("{} {} {}", w.titel, w.plek, w.opties.join(" "));
        let lading = json!({
            "titel": w.titel,
            "organisator": w.organisator,
            "plek": w.plek,
            "opties": w.opties,
            "stemmen": w.stemmen,
        });

        Ok(NormalisatieUitkomst {
            titel: w.titel,
            stand,
            lading,
            zoektekst,
            samenvatting,
            levende_kleur: None,
            gat_ernst: 0.0,
            vrijgeefbare_velden,
            weergave_rijen,
        })
    }

    fn uitbrengen(
        &self,
        titel: &str,
        lading: &Value,
        vrijgeefbaar: &BTreeMap<String, Value>,
    ) -> Result<UitbrengResultaat, KernFout> {
        let plek = vrijgeefbaar
            .get("plek")
            .or_else(|| lading.get("plek"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let organisator = vrijgeefbaar
            .get("organisator")
            .or_else(|| lading.get("organisator"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let opties: Vec<String> = vrijgeefbaar
            .get("opties")
            .or_else(|| lading.get("opties"))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();

        let mut knoppen = String::new();
        for (i, opt) in opties.iter().enumerate() {
            let esc = escape(opt);
            knoppen.push_str(&format!(
                "<label class=\"opt\"><input type=\"checkbox\" data-idx=\"{i}\" value=\"{esc}\"> <span>{esc}</span></label>\n"
            ));
        }

        let titel_esc = escape(titel);
        let org_html = if organisator.is_empty() {
            String::new()
        } else {
            format!("<p class=\"sub\">Voorstel van: {}</p>", escape(organisator))
        };
        let plek_html = if plek.is_empty() {
            String::new()
        } else {
            format!("<p class=\"sub\">Plek: {}</p>", escape(plek))
        };

        let html = format!(
            "<!doctype html><html lang=\"nl\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{titel_esc}</title><style>\
body{{font-family:system-ui,-apple-system,sans-serif;background:#f7f5f0;color:#1c1b18;margin:0;padding:24px;line-height:1.5}}\
main{{max-width:560px;margin:0 auto;background:#fff;border:1px solid #dedad0;padding:24px;border-radius:4px}}\
h1{{font-size:22px;margin:0 0 8px}} .sub{{color:#57534a;margin:0 0 8px}}\
.opt{{display:flex;gap:10px;align-items:center;padding:10px 12px;border:1px solid #dedad0;border-radius:3px;margin:8px 0;cursor:pointer}}\
input[type=text]{{width:100%;box-sizing:border-box;padding:10px;border:1px solid #c9c3b6;border-radius:3px;font-size:15px;margin:8px 0 16px}}\
.rij{{display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-top:16px}}\
button{{padding:12px 14px;border:1px solid #1c1b18;background:#fff;color:#1c1b18;font-size:15px;border-radius:3px;cursor:pointer}}\
button:hover{{background:#f0ece2}}\
#uit-kop{{font-size:13px;color:#57534a;margin-top:16px;display:none}}\
pre{{white-space:pre-wrap;background:#f7f5f0;padding:12px;border-radius:3px;margin-top:6px;display:none}}\
</style></head><body><main>\
<h1>{titel_esc}</h1>{org_html}{plek_html}\
<p>Tik aan wanneer je kunt. Deze kaart stuurt niets zelf weg: hij maakt een kort antwoord om te plakken in WhatsApp of mail.</p>\
<label>Jouw naam<input id=\"naam\" type=\"text\" placeholder=\"Voornaam\"></label>\
<div id=\"opties\">{knoppen}</div>\
<div class=\"rij\">\
<button type=\"button\" id=\"btn-kan\">Maak antwoord</button>\
<button type=\"button\" id=\"btn-niet\">Ik kan deze keren niet</button>\
</div>\
<div id=\"uit-kop\"></div>\
<pre id=\"uit\"></pre>\
</main><script>\
const uit=document.getElementById('uit');\
const kop=document.getElementById('uit-kop');\
function toon(tekst){{kop.textContent='Kopieer en plak dit antwoord terug in WhatsApp of mail:';kop.style.display='block';uit.textContent=tekst;uit.style.display='block';}}\
document.getElementById('btn-kan').addEventListener('click',()=>{{const n=(document.getElementById('naam').value||'Ik').trim();const k=[...document.querySelectorAll('#opties input:checked')].map(e=>e.value);toon(n+': ik kan op '+(k.length?k.join(', '):'(nog niets aangevinkt)')+'.');}});\
document.getElementById('btn-niet').addEventListener('click',()=>{{const n=(document.getElementById('naam').value||'Ik').trim();toon(n+': deze keren lukt het mij helaas niet. Graag een volgende keer.');}});\
</script></body></html>"
        );

        let slug: String = titel
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .take(48)
            .collect();
        let slug = slug.trim_matches('-');
        let bestandsnaam = format!(
            "wanneertje-{}.html",
            if slug.is_empty() { "kaart" } else { slug }
        );

        let opt_label = if opties.len() == 1 { "optie" } else { "opties" };
        Ok(UitbrengResultaat {
            bestandsnaam,
            mime_type: "text/html; charset=utf-8".into(),
            bytes: html.into_bytes(),
            samenvatting: format!("Zelfstandige Wanneertje-kaart met {} {}.", opties.len(), opt_label),
            telt_voor_weekbudget: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vrije_tekst_splitst_titel_en_opties() {
        let uit = WanneertjeSoort
            .normaliseer(&json!("Etentje, Vrijdag 19:00, Zaterdag 18:00"), 0)
            .expect("normaliseer");
        assert_eq!(uit.titel, "Etentje");
        assert_eq!(uit.lading["opties"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn gestructureerd_met_lege_titel_eet_geen_eerste_datum_op() {
        let uit = WanneertjeSoort
            .normaliseer(&json!({"tekst":"Vrijdag 19:00, Zaterdag 18:00"}), 0)
            .expect("normaliseer");
        assert_eq!(uit.titel, "Wanneer kan iedereen");
        assert_eq!(uit.lading["opties"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn uitbrengen_bevat_gelijke_knoppen_en_geen_em_dash() {
        let uit = WanneertjeSoort
            .normaliseer(
                &json!({"titel":"Koffie","plek":"Utrecht","opties":["Ma 10:00","Di 14:00"]}),
                0,
            )
            .expect("ok");
        let res = WanneertjeSoort
            .uitbrengen(&uit.titel, &uit.lading, &uit.vrijgeefbare_velden)
            .expect("html");
        let html = String::from_utf8(res.bytes).unwrap();
        assert!(!html.contains('\u{2014}') && !html.contains('\u{2013}'));
        assert!(html.contains("Maak antwoord"));
        assert!(html.contains("Ik kan deze keren niet"));
    }
}
