//! The program-scoped synchronous reactive state store: a flat `$name` map
//! with a revision counter and the "pristine default" rule that lets a later
//! parse replace a value read from a truncated statement but never a value the
//! user produced.

use std::collections::{BTreeMap, BTreeSet};

use crate::value::Value;

/// Reactive state for one rendered program.
#[derive(Clone, Debug, Default)]
pub struct GenUiState {
    values: BTreeMap<String, Value>,
    /// Keys still holding their declared default; a later parse may replace them.
    pristine: BTreeSet<String>,
    revision: u64,
}

impl GenUiState {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Monotonic revision, bumped on every effective write.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Read a key.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    /// Read a key, null when absent.
    pub fn read(&self, name: &str) -> Value {
        self.values.get(name).cloned().unwrap_or(Value::Null)
    }

    /// Whether a key exists.
    pub fn contains(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    /// All keys.
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.values.keys()
    }

    /// A snapshot of the whole store.
    pub fn snapshot(&self) -> BTreeMap<String, Value> {
        self.values.clone()
    }

    /// Whether a key still holds its declared default.
    pub fn is_pristine(&self, name: &str) -> bool {
        self.pristine.contains(name)
    }

    /// Write a value. `pristine` marks a restored default. Returns true when
    /// the store changed (and the revision advanced).
    pub fn set(&mut self, name: &str, value: Value, pristine: bool) -> bool {
        if pristine {
            self.pristine.insert(name.to_string());
        } else {
            self.pristine.remove(name);
        }
        if let Some(existing) = self.values.get(name)
            && same_value(existing, &value)
        {
            return false;
        }
        self.values.insert(name.to_string(), value);
        self.revision += 1;
        true
    }

    /// Write a user value.
    pub fn write(&mut self, name: &str, value: Value) -> bool {
        self.set(name, value, false)
    }

    /// Adopt declared defaults and persisted (host-provided) values.
    ///
    /// Defaults replace a pristine value but never a user-set or persisted
    /// one; keys are never deleted, because declarations can briefly disappear
    /// while streaming.
    pub fn initialize(
        &mut self,
        defaults: &BTreeMap<String, Value>,
        persisted: &BTreeMap<String, Value>,
    ) {
        let mut changed = false;
        for (key, value) in persisted {
            self.pristine.remove(key);
            if self.values.get(key) != Some(value) {
                self.values.insert(key.clone(), value.clone());
                changed = true;
            }
        }
        for (key, value) in defaults {
            match self.values.get(key) {
                None => {
                    self.values.insert(key.clone(), value.clone());
                    self.pristine.insert(key.clone());
                    changed = true;
                }
                Some(existing) if self.pristine.contains(key) && existing != value => {
                    self.values.insert(key.clone(), value.clone());
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            self.revision += 1;
        }
    }

    /// Remove a key (used by state-model updates, not by parsing).
    pub fn remove(&mut self, name: &str) -> Option<Value> {
        let out = self.values.remove(name);
        if out.is_some() {
            self.pristine.remove(name);
            self.revision += 1;
        }
        out
    }

    /// Bridge this state into `cvkg_core::State` at a host boundary.
    pub fn to_cvkg_state(&self) -> cvkg_core::State<BTreeMap<String, Value>> {
        cvkg_core::State::new(self.snapshot())
    }

    /// Copy values from a host `cvkg_core::State` snapshot.
    pub fn sync_from_cvkg(&mut self, state: &cvkg_core::State<BTreeMap<String, Value>>) {
        for (key, value) in state.get() {
            self.write(&key, value);
        }
    }
}

/// JavaScript `Object.is`-style equality for the values the store holds:
/// primitives compare exactly and plain objects compare shallowly.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    y.iter()
                        .find(|(yk, _)| yk == k)
                        .map(|(_, yv)| yv == v)
                        .unwrap_or(false)
                })
        }
        _ => a == b,
    }
}
