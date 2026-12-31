//! Encrypts what the app remembers. Without the key a file says nothing, and nobody can change it unnoticed.
//!
//! A sealed file is a mark, the name of its key, a random nonce, and the text under ChaCha20-Poly1305.

use std::fmt;

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom as _, SystemRandom};

use crate::{Error, Result};

/// How every sealed file begins. The last byte is the version of the format.
const MARK: &[u8; 8] = b"JIRLEE\0\x01";
const NAME: usize = 8;
const NONCE: usize = 12;

/// The secret that opens the files. Where it is kept is up to the desktop.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; Key::LENGTH]);

impl Key {
    const LENGTH: usize = 32;

    /// A new key that nobody can guess.
    pub fn random() -> Result<Key> {
        random().map(Key)
    }

    /// As text, for the place where it is kept: two hexadecimal digits for each byte.
    pub fn to_text(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// Reads what [`Key::to_text`] wrote.
    pub fn from_text(text: &str) -> Option<Key> {
        let digits: Option<Vec<u8>> = text.trim().chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
        let (pairs, []) = digits.as_ref()?.as_chunks::<2>() else { return None };
        let bytes: Vec<u8> = pairs.iter().map(|[high, low]| high << 4 | low).collect();
        bytes.try_into().ok().map(Key)
    }

    /// Tells two keys apart without giving anything away about them.
    fn name(&self) -> [u8; NAME] {
        let hash = digest(&SHA256, &[b"Jirlee Lab, the name of a key: ".as_slice(), &self.0].concat());
        std::array::from_fn(|i| hash.as_ref()[i])
    }

    fn cipher(&self) -> Result<LessSafeKey> {
        UnboundKey::new(&CHACHA20_POLY1305, &self.0).map(LessSafeKey::new).map_err(|_| Error::Encryption)
    }

    /// Encrypts something.
    pub fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce: [u8; NONCE] = random()?;
        let head = [MARK.as_slice(), &self.name()].concat();
        let mut data = plain.to_vec();
        self.cipher()?.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(&head), &mut data).map_err(|_| Error::Encryption)?;
        Ok([head, nonce.to_vec(), data].concat())
    }

    /// Decrypts what [`Key::seal`] made.
    pub fn open(&self, sealed: &[u8]) -> std::result::Result<Vec<u8>, Refusal> {
        let (head, rest) = sealed.split_at_checked(MARK.len() + NAME).ok_or(Refusal::Damaged)?;
        let (nonce, data) = rest.split_first_chunk::<NONCE>().ok_or(Refusal::Damaged)?;
        match head.strip_prefix(MARK) {
            None => return Err(Refusal::Damaged),
            Some(name) if name != self.name() => return Err(Refusal::OtherKey),
            Some(_) => {}
        }
        let mut data = data.to_vec();
        let cipher = self.cipher().map_err(|_| Refusal::Damaged)?;
        let plain = cipher.open_in_place(Nonce::assume_unique_for_key(*nonce), Aad::from(head), &mut data).map_err(|_| Refusal::Damaged)?.len();
        data.truncate(plain);
        Ok(data)
    }
}

/// So that no log ever shows it.
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key")
    }
}

/// Why something sealed stays closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It was sealed with another key.
    OtherKey,
    /// Somebody or something has changed it, or it was never sealed.
    Damaged,
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).map(|()| bytes).map_err(|_| Error::Encryption)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_key_opens_it() {
        let (key, other) = (Key::random().unwrap(), Key::random().unwrap());
        let text = "ئەمە نهێنییە".as_bytes();
        let sealed = key.seal(text).unwrap();
        assert_eq!(key.open(&sealed).as_deref(), Ok(text));
        assert_eq!(Key::from_text(&key.to_text()).unwrap().open(&sealed).as_deref(), Ok(text));
        assert_eq!(other.open(&sealed), Err(Refusal::OtherKey));
        assert!(!sealed.windows(4).any(|w| text.windows(4).any(|t| t == w)), "nothing of the text can be seen");
        assert_ne!(sealed, key.seal(text).unwrap(), "the same text looks different every time");
        assert_eq!(key.open(&key.seal(b"").unwrap()).as_deref(), Ok(b"".as_slice()));
    }

    #[test]
    fn every_changed_byte_is_noticed() {
        let key = Key::random().unwrap();
        let sealed = key.seal(b"silav").unwrap();
        for i in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[i] ^= 1;
            assert!(key.open(&changed).is_err(), "byte {i}");
            assert!(key.open(&sealed[..i]).is_err(), "cut off after {i}");
        }
        assert_eq!(key.open(b"[{\"time\":1}]"), Err(Refusal::Damaged));
    }

    #[test]
    fn a_key_is_only_shown_on_purpose() {
        let key = Key(std::array::from_fn(|i| i as u8 * 8));
        assert_eq!(format!("{key:?}"), "Key");
        assert!(key.to_text().starts_with("0008101820"));
        assert_eq!(Key::from_text(&format!("{}\n", key.to_text())), Some(key.clone()));
        assert_eq!([&key.to_text()[1..], &key.to_text()[2..], "", "silav"].map(Key::from_text), [const { None }; 4]);
    }
}
