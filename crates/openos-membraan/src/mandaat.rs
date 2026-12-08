#![forbid(unsafe_code)]
use crate::{MembraanFout, Resultaat};
use openos_kern::{AmsterdamWeek, amsterdam_iso_week};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Beleid {
    pub stop: bool,
    pub reden: String,
    pub weekbudget: u8,
    pub beschermde_week: Option<AmsterdamWeek>,
    pub laatste_week: Option<AmsterdamWeek>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BeleidStand {
    pub stop: bool,
    pub reden: String,
    pub hoogste_geziene_week: AmsterdamWeek,
    pub weekbudget: u8,
    pub beschermd: bool,
    pub limiet: u8,
    pub resterend: u8,
}
impl Beleid {
    pub fn gezien(&self, t: i64) -> Self {
        let mut b = self.clone();
        let week = amsterdam_iso_week(t);
        if b.laatste_week.is_none_or(|vorige| week > vorige) {
            b.laatste_week = Some(week);
            b.weekbudget = 0;
            b.beschermde_week = None
        }
        b
    }
    pub fn vrij(&self) -> Resultaat<()> {
        if self.stop {
            Err(MembraanFout::Gestopt)
        } else {
            Ok(())
        }
    }
    pub fn stand(&self, t: i64) -> BeleidStand {
        let b = self.gezien(t);
        let week = b.laatste_week.expect("week bepaald");
        let beschermd = b.beschermde_week == Some(week);
        let limiet: u8 = if beschermd { 1 } else { 3 };
        BeleidStand {
            stop: b.stop,
            reden: b.reden,
            hoogste_geziene_week: week,
            weekbudget: b.weekbudget,
            beschermd,
            limiet,
            resterend: limiet.saturating_sub(b.weekbudget),
        }
    }
    pub fn verbruik(&mut self, t: i64) -> Resultaat<()> {
        if self.stand(t).resterend == 0 {
            return Err(MembraanFout::Weekbudget);
        }
        self.weekbudget += 1;
        Ok(())
    }
}
