use std::time::{Duration, Instant};

use app::services::engine::{self, Call, EngineError, Limits, run_now};
use laravel::testing::prelude::*;

const TIME: i64 = 1_798_250_000_000;

fn call(function: &str, arguments: &[&str]) -> Call {
    Call {
        source: include_str!("tool.js").into(),
        function: function.into(),
        arguments: arguments.iter().map(ToString::to_string).collect(),
        time: TIME,
        seed: [7; 16],
    }
}

fn run(function: &str, arguments: &[&str]) -> Result<String, EngineError> {
    run_now(&call(function, arguments), Limits::default())
}

#[laravel::test]
async fn a_tool_changes_its_text(_app: Application) {
    let answer = engine::run(call("act", &["one 😀\n", "add_line", r#"{"line":"漢字 \u0000"}"#]))
        .await
        .unwrap();

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&answer).unwrap(),
        json!({ "text": "one 😀\n漢字 \0\n", "answer": "add_line" })
    );
}

#[test]
fn time_and_chance_are_those_of_the_call() {
    let first = run("chance", &[]).unwrap();
    let parts: Vec<&str> = first.split(' ').collect();

    assert_eq!(parts[..4], ["1798250000000", "2026-12-26T01:53:20.000Z", "5", "true"]);
    assert!(
        parts[4..]
            .iter()
            .all(|number| (0.0..1.0).contains(&number.parse::<f64>().unwrap()))
    );
    assert_ne!(parts[4], parts[5]);
    assert_eq!(run("chance", &[]).unwrap(), first);
    assert_ne!(
        run_now(
            &Call {
                seed: [8; 16],
                ..call("chance", &[])
            },
            Limits::default()
        )
        .unwrap(),
        first
    );
}

#[test]
fn a_tool_reaches_nothing_outside() {
    assert_eq!(run("reach", &[]).unwrap(), "");
    assert!(run("other", &[]).is_err());
}

#[test]
fn a_call_leaves_nothing_for_the_next() {
    assert_eq!(run("remember", &[]).unwrap(), "1");
    assert_eq!(run("remember", &[]).unwrap(), "1");
}

#[test]
fn what_the_engine_lacks_ends_the_call_even_when_the_tool_catches_it() {
    assert_eq!(run("lacking", &[]), Err(EngineError::Missing("Intl.Segmenter".into())));
}

#[test]
fn a_call_that_does_not_end_is_stopped() {
    let started = Instant::now();
    let limits = Limits {
        time: Duration::from_millis(300),
        ..Limits::default()
    };

    assert_eq!(run_now(&call("forever", &[]), limits), Err(EngineError::Time));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_call_that_takes_too_much_memory_is_stopped_even_when_the_tool_catches_it() {
    let limits = Limits {
        memory: 32 << 20,
        ..Limits::default()
    };

    assert_eq!(run_now(&call("hungry", &[]), limits), Err(EngineError::Memory));
}

#[test]
fn an_error_of_the_tool_is_reported() {
    assert!(matches!(run("wrong", &[]), Err(EngineError::Script(message)) if message.contains("no such line")));
    assert!(run("not_there", &[]).is_err());
}
