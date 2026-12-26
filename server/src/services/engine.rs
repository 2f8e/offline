//! Planfile's own code, run inside the server (SPEC 9.3). Text goes in and text comes out.
//!
//! Each call has an engine of its own that is thrown away afterwards. It reaches no network, file, clock or source of
//! chance, and it is stopped when it takes too long or too much memory.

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

type Modules = &'static [(&'static str, &'static str)];

const MODULES: Modules = include!(concat!(env!("OUT_DIR"), "/engine_modules.rs"));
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

/// Call a function of `engine/main.js`, away from the threads that serve requests and at most two at a time.
pub async fn run(function: &'static str, arguments: Vec<String>) -> laravel::Result<String> {
    let slot = Arc::clone(&SLOTS).acquire_owned().await?;

    let answer = task::spawn_blocking(move || {
        // The slot moves in here: the call goes on when the request that wanted it is gone...
        let _slot = slot;
        call("main.js", function, &arguments, Limits::default(), &[])
    })
    .await??;

    Ok(answer)
}

/// Call `function` of `module` and wait for it. `extra` are modules beside those of `engine/`, for tests.
pub fn call(
    module: &str,
    function: &str,
    arguments: &[String],
    limits: Limits,
    extra: &[(&str, &str)],
) -> Result<String, EngineError> {
    let refused = Arc::new(AtomicBool::new(false));
    let late = Arc::new(AtomicBool::new(false));
    let missing = Arc::new(OnceLock::new());

    let answer = evaluate(module, function, arguments, limits, extra, &refused, &late, &missing);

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

#[allow(clippy::too_many_arguments)]
fn evaluate(
    module: &str,
    function: &str,
    arguments: &[String],
    limits: Limits,
    extra: &[(&str, &str)],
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

    for (name, source) in MODULES.iter().chain(extra) {
        resolver.add_module(*name);
        loader.add_module(*name, *source);
    }

    runtime.set_loader(resolver, loader);

    let context = Context::full(&runtime).map_err(|error| error.to_string())?;
    let missing = Arc::clone(missing);

    context.with(|ctx| {
        let globals = ctx.globals();
        let report = Function::new(ctx.clone(), move |ctx: Ctx<'_>, name: String| -> rquickjs::Result<()> {
            let error = Exception::throw_message(&ctx, &format!("the engine has no {name}"));
            let _ = missing.set(name);

            Err(error)
        });
        let start = || -> rquickjs::Result<String> {
            globals.set("missing", report?)?;
            Module::evaluate(
                ctx.clone(),
                "start",
                format!("import './host.js'\nimport * as called from './{module}'\nglobalThis.called = called"),
            )?
            .finish::<()>()?;

            let called: Object = globals.get("called")?;
            let function: Function = called.get(function)?;
            let mut given = Args::new(ctx.clone(), arguments.len());
            given.push_args(arguments.iter().map(String::as_str))?;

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
