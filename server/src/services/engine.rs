//! Runs a tool's own file inside the server (SPEC 9.3). Text goes in and text comes out.
//!
//! Each call has an engine of its own that is thrown away afterwards. It reaches no network, file or clock, and it is
//! stopped when it takes too long or too much memory.

use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use laravel::task;
use rquickjs::allocator::{Allocator, RustAllocator};
use rquickjs::function::Args;
use rquickjs::loader::{BuiltinLoader, BuiltinResolver};
use rquickjs::{CatchResultExt, Context, Ctx, Exception, Function, Module, Object, Runtime};
use tokio::sync::Semaphore;

const HOST: &str = include_str!("engine.js");
const STACK: usize = 1024 * 1024;
const AT_ONCE: usize = 2;

static SLOTS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(AT_ONCE)));

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("it took too long")]
    Time,
    #[error("it needed too much memory")]
    Memory,
    #[error("the engine has no {0}")]
    Missing(String),
    #[error("{0}")]
    Script(String),
}

/// One call of a function that a tool's file exports.
#[derive(Debug, Clone)]
pub struct Call {
    pub source: Arc<str>,
    pub function: String,
    pub arguments: Vec<String>,
    /// What the tool takes for the current time, in milliseconds since 1970.
    pub time: i64,
    /// Where the tool's random numbers come from.
    pub seed: [u8; 16],
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(10),
            memory: 256 * 1024 * 1024,
        }
    }
}

/// Make a call away from the threads that serve requests, and at most two at a time.
pub async fn run(call: Call) -> laravel::Result<String> {
    let slot = Arc::clone(&SLOTS).acquire_owned().await?;

    let answer = task::spawn_blocking(move || {
        // The slot moves in here: the call goes on when the request that wanted it is gone...
        let _slot = slot;
        run_now(&call, Limits::default())
    })
    .await??;

    Ok(answer)
}

/// Fails when this server cannot run tools at all.
pub async fn check() -> laravel::Result<()> {
    run(Call {
        source: "export const ping = (text) => text".into(),
        function: "ping".into(),
        arguments: vec!["ping".into()],
        time: 0,
        seed: [0; 16],
    })
    .await
    .map(drop)
}

/// Make a call and wait for it.
pub fn run_now(call: &Call, limits: Limits) -> Result<String, EngineError> {
    let refused = Arc::new(AtomicBool::new(false));
    let late = Arc::new(AtomicBool::new(false));
    let missing = Arc::new(OnceLock::new());

    let answer = evaluate(call, limits, &refused, &late, &missing);

    // Checked before the answer: the code may have caught the error and gone on with half of its work...
    if let Some(name) = missing.get() {
        return Err(EngineError::Missing(name.clone()));
    }

    if late.load(Ordering::Relaxed) {
        return Err(EngineError::Time);
    }

    if refused.load(Ordering::Relaxed) {
        return Err(EngineError::Memory);
    }

    answer.map_err(EngineError::Script)
}

fn evaluate(
    call: &Call,
    limits: Limits,
    refused: &Arc<AtomicBool>,
    late: &Arc<AtomicBool>,
    missing: &Arc<OnceLock<String>>,
) -> Result<String, String> {
    let bounded = Bounded {
        used: 0,
        limit: limits.memory,
        refused: Arc::clone(refused),
    };
    let runtime = Runtime::new_with_alloc(bounded).map_err(|error| error.to_string())?;
    let end = Instant::now() + limits.time;
    let stopped = Arc::clone(late);

    runtime.set_max_stack_size(STACK);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let is_over = Instant::now() > end;

        if is_over {
            stopped.store(true, Ordering::Relaxed);
        }

        is_over
    })));

    let (mut resolver, mut loader) = (BuiltinResolver::default(), BuiltinLoader::default());

    for (name, source) in [("host.js", HOST), ("tool.js", &*call.source)] {
        resolver.add_module(name);
        loader.add_module(name, source);
    }

    runtime.set_loader(resolver, loader);

    let context = Context::full(&runtime).map_err(|error| error.to_string())?;
    let missing = Arc::clone(missing);
    let seed: String = call.seed.iter().map(|byte| format!("{byte:02x}")).collect();

    context.with(|ctx| {
        let globals = ctx.globals();
        let report = Function::new(ctx.clone(), move |ctx: Ctx<'_>, name: String| -> rquickjs::Result<()> {
            let error = Exception::throw_message(&ctx, &format!("the engine has no {name}"));
            let _ = missing.set(name);

            Err(error)
        });
        let start = || -> rquickjs::Result<String> {
            globals.set("missing", report?)?;
            Module::evaluate(ctx.clone(), "host", "import 'host.js'")?.finish::<()>()?;
            let begin: Function = globals.get("begin")?;
            begin.call::<_, ()>((call.time as f64, seed))?;
            Module::evaluate(
                ctx.clone(),
                "start",
                "import * as tool from 'tool.js'\nglobalThis.tool = tool",
            )?
            .finish::<()>()?;

            let tool: Object = globals.get("tool")?;
            let function: Function = tool.get(call.function.as_str())?;
            let mut given = Args::new(ctx.clone(), call.arguments.len());
            given.push_args(call.arguments.iter().map(String::as_str))?;

            function.call_arg(given)
        };

        start().catch(&ctx).map_err(|error| error.to_string())
    })
}

/// Memory up to a limit. It remembers that it refused, which the code in the engine could otherwise hide.
struct Bounded {
    used: usize,
    limit: usize,
    refused: Arc<AtomicBool>,
}

impl Bounded {
    fn has_room(&self, size: usize) -> bool {
        let has_room = self.used.checked_add(size).is_some_and(|total| total <= self.limit);

        if !has_room {
            self.refused.store(true, Ordering::Relaxed);
        }

        has_room
    }

    fn counted(&mut self, pointer: *mut u8) -> *mut u8 {
        if !pointer.is_null() {
            // SAFETY: the pointer was just given by `RustAllocator`...
            self.used += unsafe { RustAllocator::usable_size(pointer) };
        }

        pointer
    }
}

// SAFETY: every pointer comes from `RustAllocator` and goes back to it; this only counts and refuses with null...
unsafe impl Allocator for Bounded {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        if !self.has_room(size) {
            return ptr::null_mut();
        }

        self.counted(RustAllocator.alloc(size))
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        let Some(total) = count.checked_mul(size) else {
            return ptr::null_mut();
        };

        if !self.has_room(total) {
            return ptr::null_mut();
        }

        self.counted(RustAllocator.calloc(count, size))
    }

    unsafe fn dealloc(&mut self, pointer: *mut u8) {
        unsafe {
            self.used -= RustAllocator::usable_size(pointer);
            RustAllocator.dealloc(pointer);
        }
    }

    unsafe fn realloc(&mut self, pointer: *mut u8, new_size: usize) -> *mut u8 {
        let old_size = unsafe { RustAllocator::usable_size(pointer) };

        if new_size > old_size && !self.has_room(new_size - old_size) {
            return ptr::null_mut();
        }

        let moved = unsafe { RustAllocator.realloc(pointer, new_size) };

        if !moved.is_null() {
            self.used -= old_size;
        }

        self.counted(moved)
    }

    unsafe fn usable_size(pointer: *mut u8) -> usize {
        unsafe { RustAllocator::usable_size(pointer) }
    }
}
