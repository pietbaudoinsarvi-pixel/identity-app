#![forbid(unsafe_code)]

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Weekday};
use serde::{Deserialize, Serialize};

/// Offline Europe/Amsterdam (CET UTC+1 / CEST UTC+2) tijdrekening zonder systeem-TZDB.
/// EU-regel sinds 1996:
/// - Zomertijd begint: laatste zondag van maart om 01:00 UTC (02:00 CET -> 03:00 CEST).
/// - Wintertijd begint: laatste zondag van oktober om 01:00 UTC (03:00 CEST -> 02:00 CET).

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AmsterdamWeek {
    pub jaar: i32,
    pub week: u32,
}

impl AmsterdamWeek {
    pub fn sleutel(self) -> String {
        format!("{:04}-W{:02}", self.jaar, self.week)
    }
}

/// Laatste zondag van een maand (`maand` = 3 of 10).
fn laatste_zondag(jaar: i32, maand: u32) -> NaiveDate {
    let laatste_dag = NaiveDate::from_ymd_opt(jaar, maand, 31).expect("geldige datum");
    let terug = laatste_dag.weekday().num_days_from_sunday() as i64;
    laatste_dag - chrono::Duration::days(terug)
}

/// Geeft de UTC-offset in seconden voor Europe/Amsterdam op een gegeven UTC-timestamp (seconden).
pub fn amsterdam_offset_sec(utc_secs: i64) -> i64 {
    let Some(dt) = chrono::DateTime::from_timestamp(utc_secs, 0) else {
        return 3600;
    };
    let jaar = dt.year();
    let start_zomer = NaiveDateTime::new(
        laatste_zondag(jaar, 3),
        NaiveTime::from_hms_opt(1, 0, 0).expect("01:00"),
    )
    .and_utc()
    .timestamp();
    let eind_zomer = NaiveDateTime::new(
        laatste_zondag(jaar, 10),
        NaiveTime::from_hms_opt(1, 0, 0).expect("01:00"),
    )
    .and_utc()
    .timestamp();

    if utc_secs >= start_zomer && utc_secs < eind_zomer {
        7200
    } else {
        3600
    }
}

/// Zet een UTC-timestamp (microseconden) om naar lokale Europe/Amsterdam NaiveDateTime.
pub fn naar_amsterdam_lokaal(utc_us: i64) -> NaiveDateTime {
    let utc_secs = utc_us.div_euclid(1_000_000);
    let offset = amsterdam_offset_sec(utc_secs);
    let local_secs = utc_secs.saturating_add(offset);
    chrono::DateTime::from_timestamp(local_secs, 0)
        .map(|d| d.naive_utc())
        .unwrap_or_else(|| {
            NaiveDateTime::new(
                NaiveDate::from_ymd_opt(2026, 1, 1).expect("datum"),
                NaiveTime::from_hms_opt(0, 0, 0).expect("tijd"),
            )
        })
}

/// Berekent de Amsterdamse ISO-week `(jaar, week)` uit een UTC-timestamp in microseconden.
pub fn amsterdam_iso_week(utc_us: i64) -> AmsterdamWeek {
    let lokaal = naar_amsterdam_lokaal(utc_us);
    let iso = lokaal.date().iso_week();
    AmsterdamWeek {
        jaar: iso.year(),
        week: iso.week(),
    }
}

/// Geeft het Amsterdamse dagblok terug voor Integrator/Ritme.
pub fn amsterdam_dagblok(utc_us: i64) -> &'static str {
    let uur = naar_amsterdam_lokaal(utc_us).time().hour();
    match uur {
        5..=8 => "ochtendstilte",
        9..=12 => "diep_maken",
        13..=17 => "buiten_en_gesprek",
        18..=21 => "avond_klank_en_spel",
        _ => "nacht_droom",
    }
}

/// Geeft de dag van de week in het Nederlands (Europe/Amsterdam).
pub fn amsterdam_dagnaam(utc_us: i64) -> &'static str {
    match naar_amsterdam_lokaal(utc_us).date().weekday() {
        Weekday::Mon => "maandag",
        Weekday::Tue => "dinsdag",
        Weekday::Wed => "woensdag",
        Weekday::Thu => "donderdag",
        Weekday::Fri => "vrijdag",
        Weekday::Sat => "zaterdag",
        Weekday::Sun => "zondag",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zomertijd_overgang_maart_en_oktober_2026() {
        // 2026: laatste zondag van maart is 29 maart 2026
        let net_voor_zomer = NaiveDate::from_ymd_opt(2026, 3, 29)
            .unwrap()
            .and_hms_opt(0, 59, 59)
            .unwrap()
            .and_utc()
            .timestamp();
        let net_in_zomer = NaiveDate::from_ymd_opt(2026, 3, 29)
            .unwrap()
            .and_hms_opt(1, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp();
        assert_eq!(amsterdam_offset_sec(net_voor_zomer), 3600);
        assert_eq!(amsterdam_offset_sec(net_in_zomer), 7200);

        // 2026: laatste zondag van oktober is 25 oktober 2026
        let net_voor_winter = NaiveDate::from_ymd_opt(2026, 10, 25)
            .unwrap()
            .and_hms_opt(0, 59, 59)
            .unwrap()
            .and_utc()
            .timestamp();
        let net_in_winter = NaiveDate::from_ymd_opt(2026, 10, 25)
            .unwrap()
            .and_hms_opt(1, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp();
        assert_eq!(amsterdam_offset_sec(net_voor_winter), 7200);
        assert_eq!(amsterdam_offset_sec(net_in_winter), 3600);
    }

    #[test]
    fn weekgrens_verschuift_correct_bij_zomertijd() {
        // Zondag 2026-07-05 22:30 UTC == maandag 2026-07-06 00:30 CEST (week 28, niet week 27!)
        let ts_us = NaiveDate::from_ymd_opt(2026, 7, 5)
            .unwrap()
            .and_hms_opt(22, 30, 0)
            .unwrap()
            .and_utc()
            .timestamp()
            * 1_000_000;
        let w = amsterdam_iso_week(ts_us);
        assert_eq!(w, AmsterdamWeek { jaar: 2026, week: 28 });
        assert_eq!(amsterdam_dagnaam(ts_us), "maandag");
    }
}
