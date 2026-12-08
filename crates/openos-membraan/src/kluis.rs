#![forbid(unsafe_code)]
use crate::{MembraanFout, Resultaat};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

// HMAC-SHA-256 (RFC 2104), met vaste 32-byte sleutels.
fn hmac(key: &[u8; 32], delen: &[&[u8]]) -> [u8; 32] {
    let mut binnen = [0x36; 64];
    let mut buiten = [0x5c; 64];
    for (i, k) in key.iter().enumerate() {
        binnen[i] ^= k;
        buiten[i] ^= k;
    }
    let mut hash = Sha256::new().chain_update(binnen);
    for deel in delen {
        hash.update(deel)
    }
    Sha256::new()
        .chain_update(buiten)
        .chain_update(hash.finalize())
        .finalize()
        .into()
}
pub fn sleutel() -> [u8; 32] {
    Sha256::new()
        .chain_update(Uuid::new_v4().as_bytes())
        .chain_update(Uuid::new_v4().as_bytes())
        .chain_update(Uuid::new_v4().as_bytes())
        .finalize()
        .into()
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Cijfertekst {
    nonce: Uuid,
    tekst: String,
    mac: String,
}
fn stroom(key: &[u8; 32], nonce: &Uuid, bytes: &mut [u8]) {
    let basis = Sha256::new()
        .chain_update(hmac(key, &[b"openos/ctr/v1"]))
        .chain_update(nonce.as_bytes());
    for (i, blok) in bytes.chunks_mut(32).enumerate() {
        let masker = basis
            .clone()
            .chain_update((i as u64).to_be_bytes())
            .finalize();
        for (byte, m) in blok.iter_mut().zip(masker) {
            *byte ^= m;
        }
    }
}
fn zegel(key: &[u8; 32], seq: u64, nonce: &Uuid, tekst: &[u8]) -> [u8; 32] {
    hmac(
        &hmac(key, &[b"openos/mac/v1"]),
        &[&seq.to_be_bytes(), nonce.as_bytes(), tekst],
    )
}
impl Cijfertekst {
    pub fn sluit(key: &[u8; 32], seq: u64, mut bytes: Vec<u8>) -> Self {
        let nonce = Uuid::new_v4();
        stroom(key, &nonce, &mut bytes);
        Self {
            nonce,
            mac: hex::encode(zegel(key, seq, &nonce, &bytes)),
            tekst: hex::encode(bytes),
        }
    }
    pub fn open(&self, key: &[u8; 32], seq: u64) -> Resultaat<Vec<u8>> {
        let fout = || MembraanFout::Corrupt("ongeldig kluiszegel".into());
        let mut bytes = hex::decode(&self.tekst).map_err(|_| fout())?;
        let mut mac = [0; 32];
        hex::decode_to_slice(&self.mac, &mut mac).map_err(|_| fout())?;
        let verwacht = zegel(key, seq, &self.nonce, &bytes);
        let verschil = mac.iter().zip(verwacht).fold(0, |v, (a, b)| v | (a ^ b));
        if verschil != 0 {
            return Err(fout());
        }
        stroom(key, &self.nonce, &mut bytes);
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    #![forbid(unsafe_code)]
    use super::*;
    #[test]
    fn mac_weigert_gewijzigde_bytes_nonce_en_volgnummer() {
        let key = sleutel();
        let data = "meer dan één blok met UTF-8 en een tweede blok".as_bytes();
        let c = Cijfertekst::sluit(&key, 7, data.to_vec());
        assert_eq!(c.open(&key, 7).unwrap(), data);
        assert!(c.open(&key, 8).is_err());
        let mut gewijzigd = c.clone();
        let mut bytes = hex::decode(&gewijzigd.tekst).unwrap();
        bytes[20] ^= 1;
        gewijzigd.tekst = hex::encode(bytes);
        assert!(gewijzigd.open(&key, 7).is_err());
        gewijzigd = c;
        gewijzigd.nonce = Uuid::new_v4();
        assert!(gewijzigd.open(&key, 7).is_err());
    }
    #[test]
    fn hmac_sha256_rfc4231_geval_een() {
        let mut key = [0; 32];
        key[..20].fill(0x0b);
        assert_eq!(
            hex::encode(hmac(&key, &[b"Hi There"])),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }
}
