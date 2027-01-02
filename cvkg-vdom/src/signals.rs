//! Fine-grained reactivity primitives (Signals) for modern UI state management.
//!
//! This module provides a foundational Signal architecture similar to SolidJS,
//! designed to replace expensive VDOM tree-diffing with targeted, instantaneous
//! side-effects when reactive state changes.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use cvkg_core::DependencyGraph;
use cvkg_core::DirtyFlags;

thread_local! {
    /// Tracks the currently executing effect to auto-subscribe it to signals.
    /// Thread-local because dependency tracking only matters for the thread executing the effect.
    static CURRENT_EFFECT: RwLock<Option<Arc<dyn EffectRunner>>> = const { RwLock::new(None) };
    /// Tracks signal reads during a component render pass.
    static COMPONENT_TRACKING: RwLock<Option<(u64, Vec<u64>)>> = const { RwLock::new(None) };
}

/// Process-global atomic dirty-flag accumulator with a `.with(...)` helper
/// preserving compatibility with callers expecting the former `LocalKey` API.
pub struct GlobalDirtyFlags(AtomicU8);

impl GlobalDirtyFlags {
    /// Creates a zero-initialized accumulator.
    pub const fn new(val: u8) -> Self {
        Self(AtomicU8::new(val))
    }

    /// Runs `f` against the underlying process-global `AtomicU8`.
    pub fn with<R>(&self, f: impl FnOnce(&AtomicU8) -> R) -> R {
        f(&self.0)
    }

    /// Atomically ORs `val` into the accumulator.
    pub fn fetch_or(&self, val: u8, order: Ordering) -> u8 {
        self.0.fetch_or(val, order)
    }

    /// Loads the current accumulated dirty flags.
    pub fn load(&self, order: Ordering) -> u8 {
        self.0.load(order)
    }

    /// Stores a new value into the accumulator.
    pub fn store(&self, val: u8, order: Ordering) {
        self.0.store(val, order);
    }

    /// Atomically swaps the accumulator value.
    pub fn swap(&self, val: u8, order: Ordering) -> u8 {
        self.0.swap(val, order)
    }
}

/// OR-ed across every `set_with_flags` call in this frame (process-global so
/// worker-thread `Signal::set` dirty flags are not lost).
/// Read and reset by `FrameScheduler::begin_frame()`.
pub static FRAME_DIRTY_FLAGS: GlobalDirtyFlags = GlobalDirtyFlags::new(0);

static DEPENDENCY_GRAPH: OnceLock<RwLock<DependencyGraph>> = OnceLock::new();

pub fn dependency_graph() -> &'static RwLock<DependencyGraph> {
    DEPENDENCY_GRAPH.get_or_init(|| RwLock::new(DependencyGraph::new()))
}

pub trait EffectRunner: Send + Sync {
    fn id(&self) -> u64;
    fn run(self: Arc<Self>);
}

static NEXT_SIGNAL_ID: AtomicU64 = AtomicU64::new(1);

/// Subscriber entry with accumulated dirty flags.
/// Replaces bare `Arc<dyn EffectRunner>` so we can track per-subscriber flags.
#[derive(Clone)]
struct SubscriberEntry {
    runner: Arc<dyn EffectRunner>,
    /// Bitmask of DirtyFlags accumulated across set_with_flags calls
    /// since the last run. Reset when the runner is dispatched.
    accumulated: Arc<AtomicU8>,
}

/// A reactive primitive that holds a value and notifies subscribers when it changes.
pub struct Signal<T> {
    pub id: u64,
    value: Arc<RwLock<T>>,
    subscribers: Arc<RwLock<Vec<SubscriberEntry>>>,
    /// Monotonically increasing version counter. Incremented on every `set()`.
    /// Used by the VDOM layer to detect when a signal's value has changed since
    /// the last frame, enabling incremental VDOM rebuilds.
    version: Arc<std::sync::atomic::AtomicU64>,
}

impl<T: Clone> Signal<T> {
    pub fn new(initial: T) -> Self {
        Self {
            id: NEXT_SIGNAL_ID.fetch_add(1, Ordering::Relaxed),
            value: Arc::new(RwLock::new(initial)),
            subscribers: Arc::new(RwLock::new(Vec::new())),
            version: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        }
    }

    /// Reads the current value of the signal.
    /// If an Effect is currently running on this thread, it automatically subscribes to this signal.
    pub fn get(&self) -> T {
        COMPONENT_TRACKING.with(|tracker| {
            if let Some((_, ref mut reads)) = *tracker.write().unwrap_or_else(|e| e.into_inner()) {
                reads.push(self.id);
            }
        });

        CURRENT_EFFECT.with(|current| {
            if let Some(effect) = current.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
                let mut subs = self.subscribers.write().unwrap_or_else(|e| e.into_inner());
                let effect_id = effect.id();
                // In a production-grade implementation, we would deduplicate subscriptions
                // and handle dynamic branching cleanup here.
                if !subs.iter().any(|s| s.runner.id() == effect_id) {
                    subs.push(SubscriberEntry {
                        runner: effect.clone(),
                        accumulated: Arc::new(AtomicU8::new(0)),
                    });
                }
                dependency_graph()
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .register(effect_id, self.id);
            }
        });
        self.value.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Returns the current version counter. Incremented on every `set()`.
    /// The VDOM layer snapshots this at build time to detect changes.
    pub fn version(&self) -> u64 {
        self.version.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Default: conservative. Assumes worst case — full pipeline rebuild.
    pub fn set(&self, new_value: T) {
        self.set_with_flags(new_value, DirtyFlags::ALL);
    }

    /// Set value AND annotate which pipeline layers are affected.
    ///
    /// # Invariant enforcement
    /// debug_assert ensures the callers passes one of the four canonical
    /// constants (STATE / LAYOUT / PAINT / COMPOSITE). Manual bit-twiddling
    /// that violates the downstream-propagation invariant is caught here.
    pub fn set_with_flags(&self, new_value: T, flags: DirtyFlags) {
        debug_assert!(
            matches!(
                flags,
                DirtyFlags::STATE | DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::COMPOSITE
            ),
            "set_with_flags: flags must be one of STATE/LAYOUT/PAINT/COMPOSITE \
             (downstream-invariant violation would cause stale pipeline layers)"
        );

        *self.value.write().unwrap_or_else(|e| e.into_inner()) = new_value;
        self.version.fetch_add(1, Ordering::Relaxed);
        cvkg_core::bump_reactive_generation();

        // OR into the frame-level accumulator.
        FRAME_DIRTY_FLAGS.fetch_or(flags.0, Ordering::Relaxed);

        let affected: Vec<u64> = dependency_graph()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .affected_components(self.id)
            .collect();

        // Snapshot subscribers, then compact stale entries (subscribers whose
        // dependency edge for this signal was unregistered).
        let subs = {
            let mut subs_guard = self.subscribers.write().unwrap_or_else(|e| e.into_inner());
            subs_guard.retain(|sub| affected.contains(&sub.runner.id()));
            subs_guard.clone()
        };

        for sub in &subs {
            sub.accumulated.fetch_or(flags.0, Ordering::Relaxed);
            sub.runner.clone().run();
        }
    }
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            value: Arc::clone(&self.value),
            subscribers: Arc::clone(&self.subscribers),
            version: Arc::clone(&self.version),
        }
    }
}

struct ClosureEffect {
    id: u64,
    func: Arc<dyn Fn() + Send + Sync>,
}

impl EffectRunner for ClosureEffect {
    fn id(&self) -> u64 {
        self.id
    }

    fn run(self: Arc<Self>) {
        /// RAII guard that restores the previous `CURRENT_EFFECT` on scope exit
        /// (including unwind) so nested effects do not clobber outer subscriptions.
        struct CurrentEffectGuard {
            previous: Option<Arc<dyn EffectRunner>>,
        }

        impl Drop for CurrentEffectGuard {
            fn drop(&mut self) {
                let prev = self.previous.take();
                CURRENT_EFFECT.with(|current| {
                    *current.write().unwrap_or_else(|e| e.into_inner()) = prev;
                });
            }
        }

        // Unregister previous dependencies before re-running so stale
        // signal->component edges don't keep this effect subscribed.
        dependency_graph()
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .unregister(self.id);

        let previous = CURRENT_EFFECT.with(|current| {
            current
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .replace(self.clone() as Arc<dyn EffectRunner>)
        });
        let _guard = CurrentEffectGuard { previous };

        (self.func)();
    }
}

/// Creates a side-effect that runs immediately and re-runs whenever its dependent
/// signals change.
pub fn create_effect<F>(func: F)
where
    F: Fn() + Send + Sync + 'static,
{
    static NEXT_EFFECT_ID: AtomicU64 = AtomicU64::new(1);
    let effect = Arc::new(ClosureEffect {
        id: NEXT_EFFECT_ID.fetch_add(1, Ordering::Relaxed),
        func: Arc::new(func),
    });
    effect.run();
}

/// Begin tracking signal reads for a component/node render pass.
/// Previous dependency edges for `node_id` are cleared first.
pub fn begin_tracking(node_id: u64) {
    dependency_graph()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .unregister(node_id);
    COMPONENT_TRACKING.with(|tracker| {
        *tracker.write().unwrap_or_else(|e| e.into_inner()) = Some((node_id, Vec::new()));
    });
}

/// End tracking and register read signal IDs as dependencies of the tracked node.
/// Returns the deduplicated signal IDs that were read.
pub fn end_tracking() -> Vec<u64> {
    let tracked = COMPONENT_TRACKING
        .with(|tracker| tracker.write().unwrap_or_else(|e| e.into_inner()).take());

    if let Some((node_id, reads)) = tracked {
        let mut deduped = Vec::new();
        if !reads.is_empty() {
            let mut graph = dependency_graph()
                .write()
                .unwrap_or_else(|e| e.into_inner());
            for signal_id in reads {
                if !deduped.contains(&signal_id) {
                    graph.register(node_id, signal_id);
                    deduped.push(signal_id);
                }
            }
        }
        deduped
    } else {
        Vec::new()
    }
}

/// Creates a new Signal, returning a getter and a setter closure.
pub fn create_signal<T: Clone + 'static>(initial: T) -> (impl Fn() -> T, impl Fn(T)) {
    let sig = Signal::new(initial);
    let getter = {
        let s = sig.clone();
        move || s.get()
    };
    let setter = {
        let s = sig.clone();
        move |v| s.set(v)
    };
    (getter, setter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    #[test]
    fn create_signal_get_set_roundtrip() {
        let (get, set) = create_signal(1_u32);
        assert_eq!(get(), 1);
        set(7);
        assert_eq!(get(), 7);
    }

    #[test]
    fn effect_reacts_to_signal_changes() {
        let sig = Signal::new(0_i32);
        let seen = Arc::new(AtomicUsize::new(0));
        let seen_for_effect = Arc::clone(&seen);
        let sig_for_effect = sig.clone();

        create_effect(move || {
            let _ = sig_for_effect.get();
            seen_for_effect.fetch_add(1, AtomicOrdering::Relaxed);
        });

        let initial = seen.load(AtomicOrdering::Relaxed);
        assert!(initial >= 1, "effect should run once on creation");
        sig.set(1);
        assert!(
            seen.load(AtomicOrdering::Relaxed) > initial,
            "effect should rerun after signal change"
        );
    }

    #[test]
    fn signal_set_bumps_global_reactive_generation() {
        // The generation counter is process-global and shared by every
        // test in this binary, so parallel tests may bump it between our
        // reads. Assert monotonicity (`>=`) and that `set` advances the
        // counter by at least one, not exact equality.
        let before = cvkg_core::reactive_generation();
        let sig = Signal::new(0_i32);
        // Construction alone must not count as a mutation. Other tests may
        // still bump the counter, so only require monotonicity here.
        assert!(
            cvkg_core::reactive_generation() >= before,
            "global reactive generation must never go backwards"
        );
        let after_new = cvkg_core::reactive_generation();
        sig.set(1);
        assert!(
            cvkg_core::reactive_generation() > after_new,
            "Signal::set must bump the global reactive generation so the native loop rebuilds the VDOM after a click"
        );
        let mid = cvkg_core::reactive_generation();
        sig.set(2);
        assert!(
            cvkg_core::reactive_generation() > mid,
            "every Signal::set must bump the global generation"
        );
    }

    #[test]
    fn tracking_registers_dependencies_in_graph() {
        let node_id = NEXT_SIGNAL_ID.fetch_add(1, Ordering::Relaxed) + 1_000_000;
        let sig = Signal::new(10_u32);
        begin_tracking(node_id);
        let _ = sig.get();
        let reads = end_tracking();

        assert!(reads.contains(&sig.id), "tracked read should be returned");
        let affected: Vec<u64> = dependency_graph()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .affected_components(sig.id)
            .collect();
        assert!(
            affected.contains(&node_id),
            "end_tracking should register node dependency in graph"
        );
    }

    #[test]
    fn frame_dirty_flags_visible_across_threads() {
        FRAME_DIRTY_FLAGS.store(0, Ordering::SeqCst);
        let sig = Signal::new(0_i32);
        let sig_worker = sig.clone();
        std::thread::spawn(move || {
            sig_worker.set_with_flags(42, DirtyFlags::LAYOUT);
        })
        .join()
        .expect("worker thread");
        let flags = FRAME_DIRTY_FLAGS.load(Ordering::SeqCst);
        assert_ne!(flags & DirtyFlags::LAYOUT.0, 0);
    }

    #[test]
    fn nested_effect_restores_outer_subscription() {
        let outer_sig = Signal::new(1_i32);
        let inner_sig = Signal::new(10_i32);
        let outer_runs = Arc::new(AtomicU64::new(0));

        let o_sig = outer_sig.clone();
        let i_sig = inner_sig.clone();
        let o_runs = Arc::clone(&outer_runs);
        create_effect(move || {
            o_runs.fetch_add(1, Ordering::SeqCst);
            let i_sig_inner = i_sig.clone();
            create_effect(move || {
                let _ = i_sig_inner.get();
            });
            // Read outer_sig AFTER inner effect finishes; outer effect must still be active.
            let _ = o_sig.get();
        });

        let before = outer_runs.load(Ordering::SeqCst);
        outer_sig.set(2);
        assert!(
            outer_runs.load(Ordering::SeqCst) > before,
            "outer effect must stay subscribed to signals read after nested effect"
        );
    }
}
