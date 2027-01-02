use std::path::Path;
use std::sync::{Arc, Mutex};
use tracing::{debug, error, info};
use wasmtime::*;
use wasmtime_wasi::WasiCtxBuilder;
use wasmtime_wasi::p1::{WasiP1Ctx, add_to_linker_sync};

/// A session representing a loaded and running WASM module.
/// Holds the store and instance together to ensure they stay in sync.
pub struct WasmSession {
    pub store: Store<HostState>,
    pub instance: Instance,
}

/// Host state for WASI and CVKG logic.
pub struct HostState {
    pub wasi: WasiP1Ctx,
}

/// Default fuel budget allocated per WASM initialization and per `tick()`.
const DEFAULT_TICK_FUEL: u64 = 10_000_000_000;

/// A server-side WASM host for executing CVKG logic natively.
/// Supporting Wasmtime v52.0.1 with hardened lifecycle and WASI wiring.
#[derive(Clone)]
pub struct NativeWasmServer {
    engine: Engine,
    session: Arc<Mutex<Option<WasmSession>>>,
    inherit_stdio: bool,
    fuel_per_tick: u64,
}

impl NativeWasmServer {
    /// Create a new WASM server with a shared engine.
    pub fn new() -> anyhow::Result<Self> {
        let mut config = Config::new();
        config.consume_fuel(true);
        config.async_support(false);

        let engine = Engine::new(&config)?;
        Ok(Self {
            engine,
            session: Arc::new(Mutex::new(None)),
            inherit_stdio: false,
            fuel_per_tick: DEFAULT_TICK_FUEL,
        })
    }

    /// Enable stdio inheritance for standard out / error (opt-in) (M6)
    pub fn with_inherited_stdio(mut self) -> Self {
        self.inherit_stdio = true;
        self
    }

    /// Override the per-tick fuel budget (useful for bounding execution or testing).
    pub fn with_fuel_per_tick(mut self, fuel: u64) -> Self {
        self.fuel_per_tick = fuel;
        self
    }

    /// Initialize or reload a WASM module into a persistent session.
    ///
    /// If `force_reload` is false and a session already exists, this call is a no-op,
    /// preserving the existing WASM state (memory, globals).
    /// If `force_reload` is true, the module is re-instantiated, resetting all state.
    pub fn load_module(&self, wasm_path: &Path, force_reload: bool) -> anyhow::Result<()> {
        if !force_reload {
            let guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
            if guard.is_some() {
                debug!("[Native Wasm] Module already loaded, skipping reload to preserve state.");
                return Ok(());
            }
        }

        info!("[Native Wasm] Loading module: {:?}", wasm_path);

        let module = Module::from_file(&self.engine, wasm_path)?;
        let mut linker = Linker::new(&self.engine);

        // Link WASI Preview 1
        add_to_linker_sync(&mut linker, |s: &mut HostState| &mut s.wasi)?;

        // Build hardened WASI context for Preview 1
        let mut wasi_builder = WasiCtxBuilder::new();
        if self.inherit_stdio {
            wasi_builder.inherit_stdout().inherit_stderr();
        }

        // Hardened: Preopen only the current working directory as a safe root.
        // This prevents the WASM guest from accessing the entire host filesystem.
        let safe_root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        info!(
            "[Native Wasm] Hardening WASI: Preopening safe root: {:?}",
            safe_root
        );

        wasi_builder
            .preopened_dir(&safe_root, ".", wasmtime_wasi::FsPerms::ReadOnly)
            .map_err(|e| anyhow::anyhow!("Failed to preopen directory: {:?}", e))?;

        let wasi = wasi_builder.build_p1();

        let mut store = Store::new(&self.engine, HostState { wasi });
        // Set fuel limit to prevent infinite loop DoS
        store.set_fuel(self.fuel_per_tick)?;

        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| anyhow::anyhow!("WASM instantiation failed: {:?}", e))?;

        // Run init if present
        if let Some(func) = instance.get_func(&mut store, "cvkg_init") {
            info!("[Native Wasm] Calling cvkg_init()...");
            let typed = func.typed::<(), ()>(&store)?;
            typed
                .call(&mut store, ())
                .map_err(|e| anyhow::anyhow!("cvkg_init failed: {:?}", e))?;
        }

        let mut session_guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        *session_guard = Some(WasmSession { store, instance });

        Ok(())
    }

    /// Execute a single 'tick' (update + render) of the loaded module.
    ///
    /// Holds the session lock across execution so concurrent `tick()` calls serialize
    /// instead of observing an empty session, and `load_module(force_reload=true)`
    /// cannot be clobbered by a stale in-flight tick restoring an old session.
    pub fn tick(&self) -> anyhow::Result<()> {
        let mut guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        let Some(session) = guard.as_mut() else {
            return Err(anyhow::anyhow!("No active WASM session"));
        };

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.execute_tick(session)
        }));

        match result {
            Ok(r) => r,
            Err(_) => {
                // Drop poisoned session permanently (M5)
                *guard = None;
                Err(anyhow::anyhow!("WASM tick panicked - session dropped"))
            }
        }
    }

    fn execute_tick(&self, session: &mut WasmSession) -> anyhow::Result<()> {
        // Refill fuel budget on every tick so long-running sessions do not
        // permanently exhaust fuel while still bounding per-tick execution.
        session
            .store
            .set_fuel(self.fuel_per_tick)
            .map_err(|e| anyhow::anyhow!("Failed to refill WASM fuel: {:?}", e))?;

        if let Some(func) = session.instance.get_func(&mut session.store, "cvkg_update") {
            let typed = func.typed::<(), ()>(&session.store)?;
            typed
                .call(&mut session.store, ())
                .map_err(|e| anyhow::anyhow!("cvkg_update failed: {:?}", e))?;
        }

        if let Some(func) = session.instance.get_func(&mut session.store, "cvkg_render") {
            let typed = func.typed::<(), ()>(&session.store)?;
            typed
                .call(&mut session.store, ())
                .map_err(|e| anyhow::anyhow!("cvkg_render failed: {:?}", e))?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    fn write_temp_wasm(name: &str, wat_src: &str) -> std::path::PathBuf {
        let bytes = wat::parse_str(wat_src).expect("valid WAT");
        let path = std::env::temp_dir().join(format!(
            "cvkg_wasm_server_test_{}_{}.wasm",
            std::process::id(),
            name
        ));
        std::fs::write(&path, bytes).expect("write temp wasm");
        path
    }

    #[test]
    fn tick_refills_fuel_every_tick() {
        // Each cvkg_update executes a small loop (~200 fuel). With a 1_000 fuel budget
        // per tick, 20 consecutive ticks would exhaust fuel if not refilled.
        let wat_src = r#"
            (module
              (func (export "cvkg_update")
                (local $i i32)
                (loop $l
                  (local.set $i (i32.add (local.get $i) (i32.const 1)))
                  (br_if $l (i32.lt_u (local.get $i) (i32.const 40)))
                )
              )
            )
        "#;
        let path = write_temp_wasm("fuel_refill", wat_src);
        let server = NativeWasmServer::new().unwrap().with_fuel_per_tick(1_000);
        server.load_module(&path, true).unwrap();

        for i in 0..20 {
            server
                .tick()
                .unwrap_or_else(|e| panic!("tick {i} failed: {e}"));
        }

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn concurrent_ticks_and_reload_do_not_fail_or_clobber() {
        let wat_src = r#"
            (module
              (func (export "cvkg_update")
                (local $i i32)
                (loop $l
                  (local.set $i (i32.add (local.get $i) (i32.const 1)))
                  (br_if $l (i32.lt_u (local.get $i) (i32.const 100)))
                )
              )
            )
        "#;
        let path = write_temp_wasm("concurrent_tick", wat_src);
        let server = NativeWasmServer::new().unwrap();
        server.load_module(&path, true).unwrap();

        let barrier = Arc::new(Barrier::new(4));
        let mut handles = Vec::new();
        for _ in 0..3 {
            let s = server.clone();
            let b = barrier.clone();
            handles.push(std::thread::spawn(move || {
                b.wait();
                for _ in 0..10 {
                    s.tick().expect("concurrent tick must not see empty session");
                }
            }));
        }
        {
            let s = server.clone();
            let b = barrier.clone();
            let p = path.clone();
            handles.push(std::thread::spawn(move || {
                b.wait();
                for _ in 0..3 {
                    s.load_module(&p, true).expect("force reload must succeed");
                }
            }));
        }

        for h in handles {
            h.join().expect("worker thread panicked");
        }

        // Session must still be intact after concurrent ticks + reloads.
        server.tick().expect("post-reload tick must succeed");
        let _ = std::fs::remove_file(&path);
    }
}
