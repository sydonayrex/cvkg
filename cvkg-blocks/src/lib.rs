//! Plain-data block graph.

/// Error from linking block ids.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockGraphError {
    /// The source id does not exist.
    UnknownFrom,
    /// The target id does not exist.
    UnknownTo,
}

/// Nodes and directed edges between blocks.
#[derive(Debug, Default)]
pub struct BlockGraph {
    nodes: Vec<String>,
    edges: Vec<(usize, usize)>,
}

impl BlockGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, kind: impl Into<String>) -> usize {
        let id = self.nodes.len();
        self.nodes.push(kind.into());
        id
    }

    pub fn link(&mut self, from: usize, to: usize) -> Result<(), BlockGraphError> {
        if from >= self.nodes.len() {
            return Err(BlockGraphError::UnknownFrom);
        }
        if to >= self.nodes.len() {
            return Err(BlockGraphError::UnknownTo);
        }
        self.edges.push((from, to));
        Ok(())
    }

    pub fn edges(&self) -> usize {
        self.edges.len()
    }

    pub fn links(&self) -> &[(usize, usize)] {
        &self.edges
    }

    pub fn nodes(&self) -> &[String] {
        &self.nodes
    }
}

#[cfg(test)]
mod tests {
    use super::{BlockGraph, BlockGraphError};

    #[test]
    fn link_rejects_unknown_ids_without_panicking() {
        let mut graph = BlockGraph::new();
        graph.add("only");
        assert_eq!(graph.link(0, 1), Err(BlockGraphError::UnknownTo));
        assert_eq!(graph.link(2, 0), Err(BlockGraphError::UnknownFrom));
        assert_eq!(graph.edges(), 0);
    }
}
