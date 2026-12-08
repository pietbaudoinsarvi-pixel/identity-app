#![forbid(unsafe_code)]
use crate::{
    MembraanFout, PartitieId, Resultaat,
    kluis::{self, Cijfertekst},
    mandaat::Beleid,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, File, Metadata, OpenOptions},
    io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Inhoud {
    Helder(Value),
    Kluis(Cijfertekst),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    seq: u64,
    vorige_hash: String,
    inhoud: Inhoud,
    regel_hash: String,
}
impl Event {
    fn hash(&self, p: &PartitieId) -> Resultaat<String> {
        Ok(hex::encode(Sha256::digest(serde_json::to_vec(&(
            p,
            self.seq,
            &self.vorige_hash,
            &self.inhoud,
        ))?)))
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Commit {
    seq: u64,
    tx: String,
    beleid: Beleid,
    // In het controlejournaal staan alleen de verwijzing en de beleidsstand.
    event: Option<(PartitieId, String)>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournaalRegel {
    #[serde(flatten)]
    commit: Commit,
    crc32: u32,
}

fn corrupt(s: &str) -> MembraanFout {
    MembraanFout::Corrupt(s.into())
}
fn controle(meta: &Metadata) -> Resultaat<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(MembraanFout::OnveiligPad);
        }
    }
    if meta.file_type().is_symlink() {
        return Err(MembraanFout::OnveiligPad);
    }
    Ok(())
}
fn inspecteer(p: &Path) -> Resultaat<Option<Metadata>> {
    match fs::symlink_metadata(p) {
        Ok(meta) => {
            controle(&meta)?;
            Ok(Some(meta))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn veilige_naam(n: &OsStr) -> bool {
    #[cfg(windows)]
    {
        let s = n.to_string_lossy();
        let basis = s
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        !s.contains([':', '*', '?', '"', '<', '>', '|'])
            && !s.ends_with(['.', ' '])
            && !matches!(
                basis.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !["COM", "LPT"].iter().any(|prefix| {
                basis
                    .strip_prefix(prefix)
                    .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
            })
    }
    #[cfg(not(windows))]
    {
        let _ = n;
        true
    }
}
fn opties() -> OpenOptions {
    let mut o = OpenOptions::new();
    o.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.custom_flags(0x00200000).share_mode(3); // OPEN_REPARSE_POINT, geen FILE_SHARE_DELETE
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o
}
fn bestand(p: &Path, nieuw: bool) -> Resultaat<File> {
    inspecteer(p)?;
    let f = if nieuw {
        opties().create_new(true).open(p)?
    } else {
        opties().create(true).open(p)?
    };
    let meta = f.metadata()?;
    controle(&meta)?;
    if !meta.is_file() {
        return Err(MembraanFout::OnveiligPad);
    }
    Ok(f)
}
/// Houd op Windows elke geopende map vast tijdens het gebruik van haar kinderen.
fn map(p: &Path, pinnen: &mut Vec<File>) -> Resultaat<()> {
    if inspecteer(p)?.is_none() {
        match fs::create_dir(p) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        }
    }
    let meta = fs::symlink_metadata(p)?;
    controle(&meta)?;
    if !meta.is_dir() {
        return Err(MembraanFout::OnveiligPad);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let f = OpenOptions::new()
            .access_mode(0x80)
            .share_mode(3)
            .custom_flags(0x02200000)
            .open(p)
            .map_err(|e| {
                std::io::Error::new(e.kind(), format!("Map {} openen: {e}", p.display()))
            })?;
        controle(&f.metadata()?)?;
        pinnen.push(f);
    }
    #[cfg(not(windows))]
    {
        let _ = pinnen;
    }
    Ok(())
}
fn wortel(p: &Path, pinnen: &mut Vec<File>) -> Resultaat<PathBuf> {
    if p.as_os_str().is_empty()
        || p.components().any(|c| {
            matches!(c, Component::ParentDir)
                || matches!(c,Component::Normal(n) if !veilige_naam(n))
        })
    {
        return Err(MembraanFout::OnveiligPad);
    }
    #[cfg(windows)]
    if let Some(Component::Prefix(prefix)) = p.components().next()
        && (!matches!(
            prefix.kind(),
            std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
        ) || !p.is_absolute())
    {
        return Err(MembraanFout::OnveiligPad);
    }
    let pad = std::path::absolute(p)?;
    let mut deel = PathBuf::new();
    for c in pad.components() {
        deel.push(c);
        if matches!(c, Component::Normal(_)) && (deel == pad || inspecteer(&deel)?.is_none()) {
            map(&deel, pinnen)?
        }
    }
    Ok(pad)
}
fn doorloop(p: &Path) -> Resultaat<()> {
    let mut stapel = vec![p.to_owned()];
    while let Some(map) = stapel.pop() {
        for item in fs::read_dir(map)? {
            let item = item?;
            let path = item.path();
            let meta = fs::symlink_metadata(&path)?;
            controle(&meta)?;
            if meta.is_dir() {
                stapel.push(path)
            }
        }
    }
    Ok(())
}
fn schrijf(f: &mut File, waarde: &impl Serialize) -> Resultaat<()> {
    let mut regel = serde_json::to_vec(waarde)?;
    regel.push(b'\n');
    f.seek(SeekFrom::End(0))?;
    f.write_all(&regel)?;
    f.sync_all()?;
    Ok(())
}
fn vervang(f: &mut File, bytes: &[u8]) -> Resultaat<()> {
    f.seek(SeekFrom::Start(0))?;
    f.write_all(bytes)?;
    f.set_len(bytes.len() as u64)?;
    f.sync_all()?;
    Ok(())
}
struct Lezer {
    bestand: BufReader<File>,
    pos: u64,
    regel_start: u64,
    lengte: u64,
}
impl Lezer {
    fn nieuw(f: &File) -> Resultaat<Self> {
        let mut bestand = BufReader::new(f.try_clone()?);
        bestand.seek(SeekFrom::Start(0))?;
        Ok(Self {
            bestand,
            pos: 0,
            regel_start: 0,
            lengte: f.metadata()?.len(),
        })
    }
    fn volgende<T: DeserializeOwned>(&mut self) -> Resultaat<Option<T>> {
        let mut bytes = Vec::new();
        if self.bestand.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(None);
        }
        let eind = self.pos + bytes.len() as u64;
        if bytes.last() == Some(&b'\n') {
            match serde_json::from_slice(&bytes) {
                Ok(r) => {
                    self.regel_start = self.pos;
                    self.pos = eind;
                    return Ok(Some(r));
                }
                Err(e)
                    if eind != self.lengte
                        || (e.is_data()
                            && serde_json::from_slice::<serde::de::IgnoredAny>(&bytes).is_ok()) =>
                {
                    return Err(corrupt(&format!(
                        "ongeldige logregel op byte {} ({e})",
                        self.pos
                    )));
                }
                Err(_) => (),
            }
        }
        let f = self.bestand.get_ref();
        f.set_len(self.pos)?;
        f.sync_all()?;
        self.lengte = self.pos;
        Ok(None)
    }
}
struct PartitieBestand {
    bestand: File,
    herstel: File,
    laatste: String,
    volgnummer: u64,
}
pub(crate) struct Opslag {
    dir: PathBuf,
    _lock: File,
    pinnen: Vec<File>,
    journal: File,
    sleutel: [u8; 32],
    bestanden: BTreeMap<PartitieId, PartitieBestand>,
    seq: u64,
    defect: bool,
}

impl Opslag {
    pub fn open(
        dir: &Path,
        mut speel: impl FnMut(PartitieId, Value) -> Resultaat<()>,
    ) -> Resultaat<(Self, Beleid)> {
        let mut pinnen = Vec::new();
        let dir = wortel(dir, &mut pinnen)?;
        let control = dir.join("control");
        map(&control, &mut pinnen)?;
        let lock = bestand(&control.join(".openos.lock"), false)?;
        match lock.try_lock() {
            Ok(()) => (),
            Err(std::fs::TryLockError::WouldBlock) => return Err(MembraanFout::Bezet),
            Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
        }
        let p = dir.join("p");
        map(&p, &mut pinnen)?;
        doorloop(&dir)?;
        for naam in ["open", "eigen", "kluis", "muur"] {
            map(&p.join(naam), &mut pinnen)?
        }
        let key = control.join("kluis.key");
        let journaalpad = control.join("commits.jsonl");
        if inspecteer(&journaalpad)?.is_none() && inspecteer(&key)?.is_some() {
            return Err(corrupt("commitjournaal ontbreekt"));
        }
        let journal = bestand(&journaalpad, false)?;
        let sleutel = if inspecteer(&key)?.is_some() {
            let mut f = bestand(&key, false)?;
            if f.metadata()?.len() != 32 {
                return Err(corrupt("ongeldige kluissleutel"));
            }
            let mut k = [0; 32];
            f.read_exact(&mut k)?;
            k
        } else {
            if journal.metadata()?.len() != 0 {
                return Err(corrupt("kluissleutel ontbreekt"));
            }
            let k = kluis::sleutel();
            let mut f = bestand(&key, true)?;
            f.write_all(&k)?;
            f.sync_all()?;
            k
        };
        let mut o = Self {
            dir,
            _lock: lock,
            pinnen,
            journal,
            sleutel,
            bestanden: BTreeMap::new(),
            seq: 0,
            defect: false,
        };
        let mut lezer = Lezer::nieuw(&o.journal)?;
        let mut lezers = BTreeMap::<PartitieId, Lezer>::new();
        let mut beleid = Beleid::default();
        while let Some(r) = lezer.volgende::<JournaalRegel>()? {
            let c = r.commit;
            if crc32fast::hash(&serde_json::to_vec(&c)?) != r.crc32 || c.seq != o.seq + 1 {
                return Err(corrupt("CRC32 of volgnummer in commitjournaal"));
            }
            if let Some((id, regel_hash)) = c.event {
                if id.normaal()? != id {
                    return Err(corrupt("ongeldige partitie in commit"));
                }
                let sleutel = o.sleutel;
                let b = o.partitie(&id)?;
                let l = match lezers.entry(id.clone()) {
                    std::collections::btree_map::Entry::Vacant(v) => {
                        v.insert(Lezer::nieuw(&b.bestand)?)
                    }
                    std::collections::btree_map::Entry::Occupied(v) => v.into_mut(),
                };
                let aanwezig = l.volgende::<Event>()?;
                let gescheurd = aanwezig.is_none();
                let e = if let Some(e) = aanwezig {
                    e
                } else {
                    b.herstel.seek(SeekFrom::Start(0))?;
                    serde_json::from_reader::<_, Event>(&b.herstel)
                        .map_err(|_| corrupt("bevestigd event ontbreekt"))?
                };
                if e.seq != b.volgnummer + 1
                    || e.regel_hash != regel_hash
                    || e.hash(&id)? != regel_hash
                    || b.laatste != e.vorige_hash
                {
                    return Err(corrupt("volgnummer of hashketen in partitielog wijkt af"));
                }
                if gescheurd {
                    schrijf(&mut b.bestand, &e)?;
                    l.regel_start = l.pos;
                    l.pos = b.bestand.metadata()?.len();
                    l.lengte = l.pos;
                    l.bestand.seek(SeekFrom::Start(l.pos))?;
                }
                let inhoud = match (&id, e.inhoud) {
                    (PartitieId::Kluis, Inhoud::Kluis(k)) => {
                        serde_json::from_slice(&k.open(&sleutel, e.seq)?)?
                    }
                    (PartitieId::Kluis, _) | (_, Inhoud::Kluis(_)) => {
                        return Err(corrupt("ongeldige versleuteling in partitie"));
                    }
                    (_, Inhoud::Helder(v)) => v,
                };
                b.volgnummer = e.seq;
                b.laatste = e.regel_hash;
                speel(id, inhoud)?;
            }
            beleid = c.beleid;
            o.seq = c.seq;
        }
        // Na een crash kan een event al gesynchroniseerd zijn terwijl zijn commit ontbreekt.
        for (id, l) in &mut lezers {
            let b = o.bestanden.get_mut(id).expect("geopende partitie");
            if b.bestand.metadata()?.len() > l.pos {
                let bevestigd = l.pos;
                let start = l.regel_start;
                if let Some(wees) = l.volgende::<Event>()?
                    && (wees.seq != b.volgnummer + 1
                        || wees.vorige_hash != b.laatste
                        || wees.hash(id)? != wees.regel_hash
                        || l.volgende::<Event>()?.is_some())
                {
                    return Err(corrupt("ongeldige onbevestigde staart"));
                }
                // Herstel ook de reservekopie als die al een onbevestigd event bevat.
                l.bestand.seek(SeekFrom::Start(start))?;
                let mut laatste = Vec::new();
                l.bestand.read_until(b'\n', &mut laatste)?;
                vervang(&mut b.herstel, &laatste)?;
                b.bestand.set_len(bevestigd)?;
                b.bestand.sync_all()?;
            }
        }
        for id in [PartitieId::Open, PartitieId::Eigen, PartitieId::Kluis] {
            if !lezers.contains_key(&id) {
                o.leeg_wees(&p.join(id.map()?), Some(&id))?;
            }
        }
        let bekend = lezers
            .keys()
            .map(PartitieId::map)
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        for entry in fs::read_dir(p.join("muur"))? {
            let entry = entry?;
            let naam = entry.file_name();
            let s = naam.to_string_lossy();
            if s.len() != 64
                || !s.bytes().all(|b| b.is_ascii_hexdigit())
                || !entry.file_type()?.is_dir()
            {
                return Err(MembraanFout::OnveiligPad);
            }
            if !bekend.contains(&PathBuf::from("muur").join(&naam)) {
                o.leeg_wees(&entry.path(), None)?
            }
        }
        o.sentinel(beleid.stop)?;
        Ok((o, beleid))
    }
    fn leeg_wees(&self, dir: &Path, id: Option<&PartitieId>) -> Resultaat<()> {
        let pad = dir.join("events.jsonl");
        if inspecteer(&pad)?.is_some() {
            let f = bestand(&pad, false)?;
            let mut l = Lezer::nieuw(&f)?;
            if let Some(e) = l.volgende::<Event>()?
                && (e.seq != 1
                    || !e.vorige_hash.is_empty()
                    || id
                        .map(|id| e.hash(id))
                        .transpose()?
                        .is_some_and(|h| h != e.regel_hash)
                    || l.volgende::<Event>()?.is_some())
            {
                return Err(corrupt("partitielog zonder bijbehorende commits"));
            }
            f.set_len(0)?;
            f.sync_all()?;
        }
        let reserve = dir.join("herstel.json");
        if inspecteer(&reserve)?.is_some() {
            let f = bestand(&reserve, false)?;
            f.set_len(0)?;
            f.sync_all()?
        }
        Ok(())
    }
    fn partitie(&mut self, id: &PartitieId) -> Resultaat<&mut PartitieBestand> {
        match self.bestanden.entry(id.clone()) {
            std::collections::btree_map::Entry::Occupied(v) => Ok(v.into_mut()),
            std::collections::btree_map::Entry::Vacant(v) => {
                let dir = self.dir.join("p").join(id.map()?);
                map(&dir, &mut self.pinnen)?;
                Ok(v.insert(PartitieBestand {
                    bestand: bestand(&dir.join("events.jsonl"), false)?,
                    herstel: bestand(&dir.join("herstel.json"), false)?,
                    laatste: String::new(),
                    volgnummer: 0,
                }))
            }
        }
    }
    fn sentinel(&self, actief: bool) -> Resultaat<()> {
        let p = self.dir.join("control/STOP");
        match (actief, inspecteer(&p)?.is_some()) {
            (true, false) => {
                let mut f = bestand(&p, true)?;
                f.write_all(b"STOP\n")?;
                f.sync_all()?
            }
            (false, true) => fs::remove_file(p)?,
            _ => (),
        }
        Ok(())
    }
    pub fn commit(
        &mut self,
        tx: String,
        beleid: &Beleid,
        event: Option<(&PartitieId, Value)>,
        stop_wijziging: bool,
    ) -> Resultaat<()> {
        if self.defect {
            return Err(corrupt("heropen de opslag na een schrijffout"));
        }
        self.defect = true;
        let seq = self.seq + 1;
        let event = if let Some((id, v)) = event {
            let sleutel = self.sleutel;
            let b = self.partitie(id)?;
            let lokaal = b.volgnummer + 1;
            let inhoud = if *id == PartitieId::Kluis {
                Inhoud::Kluis(Cijfertekst::sluit(
                    &sleutel,
                    lokaal,
                    serde_json::to_vec(&v)?,
                ))
            } else {
                Inhoud::Helder(v)
            };
            let mut e = Event {
                seq: lokaal,
                vorige_hash: b.laatste.clone(),
                regel_hash: String::new(),
                inhoud,
            };
            e.regel_hash = e.hash(id)?;
            // Het begrensde herstelbestand bewaart uitsluitend de laatste regel van deze partitie.
            // Eerst het event synchroniseren. Een gescheurd herstelbestand is dan nooit vereist.
            schrijf(&mut b.bestand, &e)?;
            vervang(&mut b.herstel, &serde_json::to_vec(&e)?)?;
            b.volgnummer = lokaal;
            b.laatste = e.regel_hash.clone();
            Some((id.clone(), e.regel_hash))
        } else {
            None
        };
        let commit = Commit {
            seq,
            tx,
            beleid: beleid.clone(),
            event,
        };
        let crc32 = crc32fast::hash(&serde_json::to_vec(&commit)?);
        schrijf(&mut self.journal, &JournaalRegel { commit, crc32 })?;
        if stop_wijziging {
            self.sentinel(beleid.stop)?
        }
        self.seq = seq;
        self.defect = false;
        Ok(())
    }
}
