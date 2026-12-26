//! What the container does before the framework takes over: `start`, `key` and `health`.

use std::fs::{File, TryLockError};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

const DATA: &str = "OFFLINE_DATA";

/// Check the settings, run the migrations, and become the server.
pub fn start() -> ExitCode {
    let problems = problems(|name| std::env::var(name).ok());

    if !problems.is_empty() {
        eprintln!("Offline does not start. In .env:");
        problems.iter().for_each(|problem| eprintln!("  - {problem}"));

        return ExitCode::FAILURE;
    }

    match prepare() {
        Ok(never) => match never {},
        Err(problem) => {
            eprintln!("Offline does not start: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn prepare() -> Result<std::convert::Infallible, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let lock = lock_data()?;
    let migrated = Command::new(&program)
        .args(["migrate", "--force"])
        .env_remove(DATA)
        .status()
        .map_err(|error| error.to_string())?;

    if !migrated.success() {
        return Err("the database could not be brought up to date.".into());
    }

    drop(lock);

    // The framework serves only when it is given no arguments; `exec` keeps this one process, so signals reach it...
    Err(Command::new(program).exec().to_string())
}

/// Hold the data directory for as long as the returned file lives. `None` outside a container.
pub fn lock_data() -> Result<Option<File>, String> {
    std::env::var(DATA).ok().map(|data| lock(Path::new(&data))).transpose()
}

pub fn lock(data: &Path) -> Result<File, String> {
    let path = data.join("offline.lock");
    let file = File::create(&path).map_err(|error| format!("{} cannot be written: {error}", path.display()))?;

    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(format!("another server is using {}.", data.display())),
        Err(TryLockError::Error(error)) => Err(format!("{} cannot be locked: {error}", path.display())),
    }
}

/// What is missing or wrong in the settings, without repeating any value.
pub fn problems(setting: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let given = |name| setting(name).filter(|value| !value.trim().is_empty());
    let mut problems = Vec::new();

    match given("APP_URL") {
        None => {
            problems.push("APP_URL is missing: the address people open, such as https://offline.example.com".into())
        }
        Some(url) if !url.starts_with("https://") && !url.starts_with("http://") => {
            problems.push("APP_URL has to begin with https://".into());
        }
        Some(_) => {}
    }

    match given("APP_KEY") {
        None => problems.push("APP_KEY is missing: make one with `docker compose run --rm offline key`".into()),
        Some(key) if !is_key(&key) => problems.push("APP_KEY is not a key as `key` prints it".into()),
        Some(_) => {}
    }

    problems
}

fn is_key(value: &str) -> bool {
    value.strip_prefix("base64:").is_some_and(|key| {
        key.len() == 44
            && key.ends_with('=')
            && key[..43]
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+/".contains(&byte))
    })
}

/// A new value for `APP_KEY`.
pub fn print_key() -> ExitCode {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut key = [0u8; 33];

    if getrandom::fill(&mut key[..32]).is_err() {
        eprintln!("This system gives no random numbers.");

        return ExitCode::FAILURE;
    }

    let digits: String = key
        .chunks(3)
        .flat_map(|part| {
            let bits = u32::from_be_bytes([0, part[0], part[1], part[2]]);
            [18, 12, 6, 0].map(|shift| DIGITS[(bits >> shift) as usize & 63] as char)
        })
        .take(43)
        .collect();
    println!("base64:{digits}=");

    ExitCode::SUCCESS
}

/// Ask the server in this container whether it is up.
pub fn check_health() -> ExitCode {
    let port = std::env::var("SERVER_PORT").unwrap_or_else(|_| "8000".into());

    if is_up(&port).unwrap_or(false) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn is_up(port: &str) -> std::io::Result<bool> {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET /up HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut answer = [0u8; 12];
    stream.read_exact(&mut answer)?;

    Ok(&answer == b"HTTP/1.1 200")
}
