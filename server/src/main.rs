use std::process::ExitCode;

use app::start;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("key") => start::print_key(),
        Some("health") => start::check_health(),
        Some("start") => start::start(),
        Some(_) => app::configure().run(),
        None => serve(),
    }
}

fn serve() -> ExitCode {
    match start::lock_data() {
        Ok(_lock) => app::configure().run(),
        Err(problem) => {
            eprintln!("Offline does not start: {problem}");
            ExitCode::FAILURE
        }
    }
}
