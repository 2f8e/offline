//! The encryption of SPEC 7.1 for Connected workspaces, the same as in `client/offline-client.js`.
//! `tests/vectors/v1.json` holds the two together.

use std::io::{Read, Write};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use zeroize::{Zeroize, ZeroizeOnDrop};

const HEAD: usize = 30;
const NONCE: usize = 12;
const TAG: usize = 16;
const GZIP: u8 = 1;
const PLAIN_MAX: usize = 64 * 1024 * 1024;
const REVISION_MAX: u64 = (1 << 53) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EnvelopeError {
    #[error("this is not a workspace of Offline")]
    Format,
    #[error("the workspace was saved by a newer version")]
    Newer,
    #[error("this key does not open it, or it was changed")]
    Key,
    #[error("the workspace is larger than 64 MB")]
    Large,
    #[error("this system gives no random numbers")]
    Random,
}

/// A 256-bit key, wiped from memory when it is dropped and never shown.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Key([u8; 32]);

impl Key {
    pub fn from_slice(bytes: &[u8]) -> Result<Self, EnvelopeError> {
        bytes.try_into().map(Self).map_err(|_| EnvelopeError::Format)
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(&self.0.into())
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Key(hidden)")
    }
}

/// What the first bytes of a body say. Not to be believed before the body was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub epoch: u32,
    pub revision: u64,
}

pub fn read_head(body: &[u8]) -> Result<Head, EnvelopeError> {
    if body.len() < HEAD + TAG || !body.starts_with(b"OFL1") {
        return Err(EnvelopeError::Format);
    }

    if body[4] != 1 || body[5] & !GZIP != 0 {
        return Err(EnvelopeError::Newer);
    }

    let epoch = u32::from_be_bytes(body[6..10].try_into().expect("four bytes"));
    let revision = u64::from_be_bytes(body[10..18].try_into().expect("eight bytes"));

    if revision > REVISION_MAX {
        return Err(EnvelopeError::Format);
    }

    Ok(Head { epoch, revision })
}

pub fn open_body(key: &Key, workspace: &str, body: &[u8]) -> Result<(Head, String), EnvelopeError> {
    let head = read_head(body)?;
    let packed = open(
        key,
        &body[18..HEAD],
        &body_context(&body[..HEAD], workspace),
        &body[HEAD..],
    )?;
    let plain = if body[5] & GZIP == 0 { packed } else { unpack(&packed)? };

    Ok((head, String::from_utf8(plain).map_err(|_| EnvelopeError::Format)?))
}

pub fn seal_body(key: &Key, workspace: &str, head: Head, text: &str) -> Result<Vec<u8>, EnvelopeError> {
    if head.revision == 0 || head.revision > REVISION_MAX {
        return Err(EnvelopeError::Format);
    }

    if text.len() > PLAIN_MAX {
        return Err(EnvelopeError::Large);
    }

    let mut body = Vec::from(*b"OFL1\x01\x01");
    body.extend(head.epoch.to_be_bytes());
    body.extend(head.revision.to_be_bytes());
    body.extend(nonce()?);

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes()).map_err(|_| EnvelopeError::Large)?;
    let packed = encoder.finish().map_err(|_| EnvelopeError::Large)?;
    let sealed = seal(key, &body[18..HEAD], &body_context(&body, workspace), &packed)?;
    body.extend(sealed);

    Ok(body)
}

/// A few bytes under a key, with `purpose` and `id` bound to them.
pub fn wrap(key: &Key, purpose: &str, id: &str, data: &[u8]) -> Result<Vec<u8>, EnvelopeError> {
    let mut wrapped = Vec::from(nonce()?);
    let sealed = seal(key, &wrapped, &wrap_context(purpose, id), data)?;
    wrapped.extend(sealed);

    Ok(wrapped)
}

pub fn unwrap(key: &Key, purpose: &str, id: &str, wrapped: &[u8]) -> Result<Vec<u8>, EnvelopeError> {
    if wrapped.len() < NONCE + TAG {
        return Err(EnvelopeError::Format);
    }

    open(key, &wrapped[..NONCE], &wrap_context(purpose, id), &wrapped[NONCE..])
}

fn body_context(head: &[u8], workspace: &str) -> Vec<u8> {
    [head, b"offline/1 body ", workspace.as_bytes()].concat()
}

fn wrap_context(purpose: &str, id: &str) -> Vec<u8> {
    format!("offline/1 {purpose} {id}").into_bytes()
}

fn seal(key: &Key, nonce: &[u8], aad: &[u8], msg: &[u8]) -> Result<Vec<u8>, EnvelopeError> {
    let nonce = Nonce::try_from(nonce).map_err(|_| EnvelopeError::Format)?;

    key.cipher()
        .encrypt(&nonce, Payload { msg, aad })
        .map_err(|_| EnvelopeError::Large)
}

fn open(key: &Key, nonce: &[u8], aad: &[u8], msg: &[u8]) -> Result<Vec<u8>, EnvelopeError> {
    let nonce = Nonce::try_from(nonce).map_err(|_| EnvelopeError::Format)?;

    key.cipher()
        .decrypt(&nonce, Payload { msg, aad })
        .map_err(|_| EnvelopeError::Key)
}

fn unpack(packed: &[u8]) -> Result<Vec<u8>, EnvelopeError> {
    let mut plain = Vec::new();
    GzDecoder::new(packed)
        .take(PLAIN_MAX as u64 + 1)
        .read_to_end(&mut plain)
        .map_err(|_| EnvelopeError::Format)?;

    if plain.len() > PLAIN_MAX {
        Err(EnvelopeError::Large)
    } else {
        Ok(plain)
    }
}

fn nonce() -> Result<[u8; NONCE], EnvelopeError> {
    let mut nonce = [0; NONCE];
    getrandom::fill(&mut nonce).map_err(|_| EnvelopeError::Random)?;

    Ok(nonce)
}
