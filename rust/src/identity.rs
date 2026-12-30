//! This Mac's own certificate, made once on first launch. Its fingerprint is how friends recognise you.
use ring::{rand::SystemRandom, signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING as KIND}};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivateSec1KeyDer};
use sha2::{Digest, Sha256};
use std::{fs, io::{self, Write}, os::unix::fs::{DirBuilderExt, OpenOptionsExt}, path::Path};

pub struct Identity { key: Vec<u8>, cert: Vec<u8>, pub print: String }
pub fn hexed(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn fingerprint(der: &[u8]) -> String { hexed(&Sha256::digest(der)) }
pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::fill(&mut b).expect("no randomness"); b }

impl Identity {
    /// The file is a raw P-256 key pair (97 bytes) followed by the certificate, as the Swift version wrote it.
    /// `dir` None makes a throwaway one for checks.
    pub fn load(dir: Option<&Path>) -> io::Result<Identity> {
        if let Some(b) = dir.and_then(|d| fs::read(d.join("identity")).ok()).filter(|b| b.len() > 97) {
            if pair(&b[..97]).is_some() { return Ok(Self::make(&b[..97], b[97..].to_vec())) }
        }
        // A fresh key comes in a fixed wrapper (RFC 5958): the secret is bytes 36 to 68, the public half the last 65.
        let made = EcdsaKeyPair::generate_pkcs8(&KIND, &SystemRandom::new()).map_err(|_| io::Error::other("no key"))?; let made = made.as_ref();
        let mut raw = made[made.len() - 65..].to_vec(); raw.extend(&made[36..68]);
        let cert = certificate(&pair(&raw).ok_or(io::ErrorKind::InvalidData)?);
        if let Some(d) = dir {
            fs::DirBuilder::new().recursive(true).mode(0o700).create(d)?;
            let tmp = d.join("identity.new"); let _ = fs::remove_file(&tmp);
            let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
            f.write_all(&raw)?; f.write_all(&cert)?; f.sync_all()?; fs::rename(tmp, d.join("identity"))?;
        }
        Ok(Self::make(&raw, cert))
    }
    fn make(raw: &[u8], cert: Vec<u8>) -> Identity {
        // The same key in the wrapper TLS wants (RFC 5915).
        let mut key = vec![0x30, 0x77, 2, 1, 1, 4, 32]; key.extend(&raw[65..97]);
        key.extend([0xA0, 10, 6, 8, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 3, 1, 7, 0xA1, 0x44, 3, 0x42, 0]); key.extend(&raw[..65]);
        Identity { key, print: fingerprint(&cert), cert }
    }
    pub fn tls(&self) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) { (vec![self.cert.clone().into()], PrivateSec1KeyDer::from(self.key.clone()).into()) }
}
/// The two halves as a working key, if they belong together.
fn pair(raw: &[u8]) -> Option<EcdsaKeyPair> { EcdsaKeyPair::from_private_key_and_public_key(&KIND, &raw[65..97], &raw[..65], &SystemRandom::new()).ok() }
/// The smallest valid self-signed X.509 certificate.
fn certificate(k: &EcdsaKeyPair) -> Vec<u8> {
    fn tlv(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
        let c = parts.concat(); let n = c.len(); let mut o = vec![tag];
        if n < 128 { o.push(n as u8) } else if n < 256 { o.extend([0x81, n as u8]) } else { o.extend([0x82, (n >> 8) as u8, n as u8]) }
        o.extend(c); o
    }
    let alg = tlv(0x30, &[&tlv(6, &[&[0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, 2]])]);
    let name = tlv(0x30, &[&tlv(0x31, &[&tlv(0x30, &[&tlv(6, &[&[0x55, 4, 3]]), &tlv(0x0C, &[b"Splat"])])])]);
    let dates = tlv(0x30, &[&tlv(0x17, &[b"260101000000Z"]), &tlv(0x17, &[b"491231235959Z"])]);
    let mut serial = vec![1]; serial.extend(random::<8>());
    let public = tlv(0x30, &[&tlv(0x30, &[&tlv(6, &[&[0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1]]), &tlv(6, &[&[0x2A, 0x86, 0x48, 0xCE, 0x3D, 3, 1, 7]])]), &tlv(3, &[&[0], k.public_key().as_ref()])]);
    let body = tlv(0x30, &[&tlv(0xA0, &[&tlv(2, &[&[2]])]), &tlv(2, &[&serial]), &alg, &name, &dates, &name, &public]);
    let sig = k.sign(&SystemRandom::new(), &body).expect("a signature");
    tlv(0x30, &[&body, &alg, &tlv(3, &[&[0], sig.as_ref()])])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_same_key_comes_back_and_a_broken_one_does_not() {
        let t = tempfile::tempdir().unwrap(); let a = Identity::load(Some(t.path())).unwrap(); let b = Identity::load(Some(t.path())).unwrap(); assert_eq!((&a.print, &a.key), (&b.print, &b.key));
        let f = t.path().join("identity"); use std::os::unix::fs::PermissionsExt; assert_eq!(fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        let mut raw = fs::read(&f).unwrap(); raw[70] ^= 1; fs::write(&f, raw).unwrap(); assert_ne!(Identity::load(Some(t.path())).unwrap().print, a.print);
    }
}
