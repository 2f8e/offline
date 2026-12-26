use app::services::envelope::{EnvelopeError, Head, Key, open_body, read_head, seal_body, unwrap, wrap};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../tests/vectors/v1.json")).unwrap()
}

fn bytes(value: &Value) -> Vec<u8> {
    BASE64_URL_SAFE_NO_PAD.decode(value.as_str().unwrap()).unwrap()
}

fn key(value: &Value) -> Key {
    Key::from_slice(&bytes(value)).unwrap()
}

#[test]
fn the_fixed_vectors_open() {
    let vectors = vectors();

    for body in vectors["bodies"].as_array().unwrap() {
        let (head, text) = open_body(&key(&body["key"]), body["id"].as_str().unwrap(), &bytes(&body["bytes"])).unwrap();

        assert_eq!(u64::from(head.epoch), body["epoch"].as_u64().unwrap());
        assert_eq!(head.revision, body["revision"].as_u64().unwrap());
        assert_eq!(text, body["text"].as_str().unwrap());
    }

    for wrapped in vectors["wrapped"].as_array().unwrap() {
        let (purpose, id) = (wrapped["purpose"].as_str().unwrap(), wrapped["id"].as_str().unwrap());

        assert_eq!(
            unwrap(&key(&wrapped["key"]), purpose, id, &bytes(&wrapped["text"])).unwrap(),
            bytes(&wrapped["data"])
        );
    }
}

#[test]
fn a_changed_or_missing_byte_is_noticed() {
    let vectors = vectors();
    let vector = &vectors["bodies"][1];
    let (key, id, body) = (
        key(&vector["key"]),
        vector["id"].as_str().unwrap(),
        bytes(&vector["bytes"]),
    );

    for at in 0..body.len() {
        let mut changed = body.clone();
        changed[at] ^= 1;

        assert!(open_body(&key, id, &changed).is_err(), "byte {at}");
        assert!(open_body(&key, id, &body[..at]).is_err(), "length {at}");
    }

    assert_eq!(open_body(&key, "w_other", &body), Err(EnvelopeError::Key));
}

#[test]
fn what_is_sealed_opens_again() {
    let key = Key::from_slice(&[7; 32]).unwrap();
    let head = Head { epoch: 3, revision: 9 };
    let body = seal_body(&key, "w1", head, "漢字 😀 \0").unwrap();

    assert_eq!(read_head(&body), Ok(head));
    assert_eq!(open_body(&key, "w1", &body), Ok((head, "漢字 😀 \0".into())));
    assert_ne!(body, seal_body(&key, "w1", head, "漢字 😀 \0").unwrap());

    let wrapped = wrap(&key, "connect", "w1", b"secret").unwrap();
    assert_eq!(unwrap(&key, "connect", "w1", &wrapped).unwrap(), b"secret");
    assert_eq!(unwrap(&key, "connect", "w2", &wrapped), Err(EnvelopeError::Key));
}

#[test]
fn a_body_that_unpacks_to_more_than_64_mb_is_refused() {
    let key = Key::from_slice(&[7; 32]).unwrap();

    assert_eq!(
        seal_body(&key, "w1", Head { epoch: 1, revision: 1 }, &"x".repeat((64 << 20) + 1)),
        Err(EnvelopeError::Large)
    );
}

#[test]
fn a_key_is_not_shown() {
    assert_eq!(format!("{:?}", Key::from_slice(&[7; 32]).unwrap()), "Key(hidden)");
}
