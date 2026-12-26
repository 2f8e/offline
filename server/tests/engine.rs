use std::time::{Duration, Instant};

use app::services::engine::{self, EngineError, Limits, call};
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

const WORK: &[(&str, &str)] = &[("work.js", include_str!("../../tests/engine/work.js"))];

fn work(function: &str, arguments: &[&str], limits: Limits) -> Result<String, EngineError> {
    let arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();

    call("work.js", function, &arguments, limits, WORK)
}

fn expected() -> serde_json::Value {
    serde_json::from_str(include_str!("../../tests/engine/expected.json")).unwrap()
}

#[test]
fn a_small_workspace_is_written_as_in_node() {
    pretty_eq(
        &work("both", &["20"], Limits::default()).unwrap(),
        expected()["small"].as_str().unwrap(),
    );
}

#[test]
fn a_large_workspace_is_written_as_in_node() {
    let expected = &expected()["large"];
    let written = work("both", &["3000"], Limits::default()).unwrap();
    let digest: String = Sha256::digest(&written)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    assert_eq!(written.len() as u64, expected["length"].as_u64().unwrap());
    assert_eq!(digest, expected["sha256"].as_str().unwrap());
}

#[test]
fn what_the_engine_lacks_ends_the_call_even_when_the_code_catches_it() {
    assert_eq!(
        work("tooLong", &[], Limits::default()),
        Err(EngineError::Missing("Intl.Segmenter".into()))
    );
    assert_eq!(
        work("clock", &[], Limits::default()),
        Err(EngineError::Missing("Date.now".into()))
    );
}

#[test]
fn a_call_that_does_not_end_is_stopped() {
    let started = Instant::now();
    let limits = Limits {
        time: Duration::from_millis(300),
        ..Limits::default()
    };

    assert_eq!(work("forever", &[], limits), Err(EngineError::Time));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_call_that_takes_too_much_memory_is_stopped() {
    let limits = Limits {
        memory: 32 << 20,
        ..Limits::default()
    };

    assert_eq!(work("hungry", &[], limits), Err(EngineError::Memory));
}

#[laravel::test]
async fn the_application_runs_planfiles_code(_app: Application) {
    assert_eq!(engine::run("check", Vec::new()).await.unwrap(), "schema 1");
}

fn pretty_eq(written: &str, expected: &str) {
    for (number, (written, expected)) in written.lines().zip(expected.lines()).enumerate() {
        assert_eq!(written, expected, "line {}", number + 1);
    }

    assert_eq!(written.len(), expected.len());
}
