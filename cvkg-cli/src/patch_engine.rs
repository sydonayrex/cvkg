//! Patch Engine
//! Responsible for generating patches from compiled artifacts

use serde::{Deserialize, Serialize};

/// Compiled artifact from the build process
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledArtifact {
    /// The root node ID of the view
    pub root_id: u64,
    /// The serialized view
    pub view: SerializedView,
}

/// Serialized view representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedView {
    /// The view type (e.g., "Text", "Button")
    pub view_type: String,
    /// The view properties
    pub props: serde_json::Value,
    /// The child views
    pub children: Vec<SerializedView>,
}

/// Runtime patch types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RuntimePatch {
    /// Replace a view at the specified node ID
    ReplaceView {
        /// The node ID to replace
        node_id: u64,
        /// The new view to insert
        new_view: SerializedView,
    },
    /// Update state at the specified node ID
    UpdateState {
        /// The node ID to update
        node_id: u64,
        /// The field to update
        field: String,
        /// The new value
        value: serde_json::Value,
    },
    /// Batch multiple patches together
    Batch(Vec<RuntimePatch>),
}

/// Derive a deterministic, overflow-safe child node ID from a parent `node_id`
/// and child index using 64-bit FNV-1a mixing.
fn derive_child_id(parent_id: u64, child_index: u64) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = FNV_OFFSET;
    for byte in parent_id
        .to_le_bytes()
        .into_iter()
        .chain(child_index.to_le_bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Patch Engine implementation
/// PatchEngine -- Responsible for generating atomic updates between build artifacts.
///
/// The PatchEngine diffs serialized view trees from the Muspelheim build pipeline
/// to produce minimal patches for runtime hot-reloading.
pub struct PatchEngine {
    previous_view: Option<SerializedView>,
}

impl Default for PatchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PatchEngine {
    /// Create a new PatchEngine
    pub fn new() -> Self {
        Self {
            previous_view: None,
        }
    }

    /// Generate a patch from a compiled artifact
    pub fn generate_patch(&mut self, artifact: CompiledArtifact) -> RuntimePatch {
        let mut patches = Vec::new();

        if let Some(prev) = &self.previous_view {
            self.diff_recursive(artifact.root_id, prev, &artifact.view, &mut patches);
        } else {
            // First run, replace everything
            patches.push(RuntimePatch::ReplaceView {
                node_id: artifact.root_id,
                new_view: artifact.view.clone(),
            });
        }

        self.previous_view = Some(artifact.view);

        match patches.len() {
            0 => RuntimePatch::Batch(vec![]),
            1 => patches.remove(0),
            _ => RuntimePatch::Batch(patches),
        }
    }

    fn diff_recursive(
        &self,
        node_id: u64,
        old: &SerializedView,
        new: &SerializedView,
        patches: &mut Vec<RuntimePatch>,
    ) {
        // If types are different, we must replace the whole subtree
        if old.view_type != new.view_type {
            patches.push(RuntimePatch::ReplaceView {
                node_id,
                new_view: new.clone(),
            });
            return;
        }

        // If props changed, we might generate UpdateState or just ReplaceView
        // For simplicity in this "real" version, we'll replace the node if anything changed
        if old.props != new.props || old.children.len() != new.children.len() {
            patches.push(RuntimePatch::ReplaceView {
                node_id,
                new_view: new.clone(),
            });
            return;
        }

        // Recursively diff children if they exist
        // Note: Without stable IDs for children in SerializedView, we use index-based matching
        for (i, (old_child, new_child)) in old.children.iter().zip(new.children.iter()).enumerate()
        {
            // Derive deterministic, overflow-safe child IDs for deep/wide trees.
            let child_id = derive_child_id(node_id, i as u64);
            self.diff_recursive(child_id, old_child, new_child, patches);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_patch_engine_first_run() {
        let mut engine = PatchEngine::new();
        let artifact = CompiledArtifact {
            root_id: 1,
            view: SerializedView {
                view_type: "Text".to_string(),
                props: json!({"text": "Hello"}),
                children: vec![],
            },
        };

        let patch = engine.generate_patch(artifact);
        if let RuntimePatch::ReplaceView { node_id, .. } = patch {
            assert_eq!(node_id, 1);
        } else {
            panic!("Expected ReplaceView patch");
        }
    }

    #[test]
    fn test_patch_engine_diff_same() {
        let mut engine = PatchEngine::new();
        let view = SerializedView {
            view_type: "Text".to_string(),
            props: json!({"text": "Hello"}),
            children: vec![],
        };

        let artifact1 = CompiledArtifact {
            root_id: 1,
            view: view.clone(),
        };
        let artifact2 = CompiledArtifact {
            root_id: 1,
            view: view.clone(),
        };

        engine.generate_patch(artifact1);
        let patch = engine.generate_patch(artifact2);

        // Identical views should produce an empty batch
        match patch {
            RuntimePatch::Batch(patches) => assert!(patches.is_empty()),
            _ => panic!(
                "Expected RuntimePatch::Batch for identical views, got: {:?}",
                patch
            ),
        }
    }

    #[test]
    fn test_derive_child_id_deep_and_wide_no_overflow_or_collision() {
        let mut id = 1u64;
        for depth in 0..64u64 {
            id = derive_child_id(id, depth);
        }
        assert_ne!(id, 0);

        let mut seen = std::collections::HashSet::new();
        for i in 0..200u64 {
            assert!(seen.insert(derive_child_id(1, i)));
        }
    }
}
