use app::start::{lock, problems};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_server_says_that_it_is_up(app: Application) {
    app.get("/up").await.assert_ok();
}

#[test]
fn missing_and_wrong_settings_are_named_without_their_values() {
    assert_eq!(problems(|_| None).len(), 2);

    let wrong = problems(|name| Some(format!("wrong {name}")));
    assert_eq!(wrong.len(), 2);
    assert!(wrong.iter().all(|problem| !problem.contains("wrong APP")));

    let right = |name: &str| match name {
        "APP_URL" => Some("https://offline.example.com".into()),
        "APP_KEY" => Some(format!("base64:{}=", "A".repeat(43))),
        _ => None,
    };
    assert!(problems(right).is_empty());
}

#[test]
fn two_servers_cannot_use_the_same_data() {
    let data = tempfile::tempdir().unwrap();
    let first = lock(data.path()).unwrap();

    assert!(lock(data.path()).unwrap_err().contains("another server"));
    drop(first);
    assert!(lock(data.path()).is_ok());
}
