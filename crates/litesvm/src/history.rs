use {crate::types::TransactionResult, indexmap::IndexMap, solana_signature::Signature};

/// Most recent transaction results, keyed by signature, oldest first.
///
/// Only the newest `capacity` entries are live. Removing the oldest entry of an
/// `IndexMap` is O(len), so evicted entries stay in place as stale and are
/// removed in one batch when the map reaches twice the capacity. Inserts are
/// amortized O(1), and lookups ignore stale entries.
#[derive(Clone)]
pub struct TransactionHistory {
    entries: IndexMap<Signature, TransactionResult>,
    capacity: usize,
}

impl TransactionHistory {
    pub fn new() -> Self {
        Self {
            entries: IndexMap::with_capacity(32),
            capacity: 32,
        }
    }

    /// Index of the oldest live entry. Everything before it is stale.
    fn first_live(&self) -> usize {
        self.entries.len().saturating_sub(self.capacity)
    }

    fn remove_stale(&mut self) {
        let first_live = self.first_live();
        self.entries.drain(..first_live);
    }

    pub fn set_capacity(&mut self, new_cap: usize) {
        // Remove stale entries first, so a larger capacity can't bring them back.
        self.remove_stale();
        let shrinks = new_cap <= self.capacity;
        self.capacity = new_cap;
        if shrinks {
            // Entries are ordered oldest first, so this keeps the newest ones.
            self.remove_stale();
            self.entries.shrink_to_fit();
        }
    }

    pub fn get_transaction(&self, signature: &Signature) -> Option<&TransactionResult> {
        let (index, _, result) = self.entries.get_full(signature)?;
        (index >= self.first_live()).then_some(result)
    }

    pub fn is_enabled(&self) -> bool {
        self.capacity != 0
    }

    pub fn add_new_transaction(&mut self, signature: Signature, result: TransactionResult) {
        if self.capacity == 0 {
            return;
        }
        // Re-sending a live signature replaces its entry in place. A stale one has to be
        // removed first, so that it is added again as the newest entry.
        if let Some(index) = self.entries.get_index_of(&signature) {
            if index < self.first_live() {
                self.entries.shift_remove_index(index);
            }
        }
        self.entries.insert(signature, result);
        if self.entries.len() >= self.capacity.saturating_mul(2) {
            self.remove_stale();
        }
    }

    pub fn check_transaction(&self, signature: &Signature) -> bool {
        self.entries
            .get_index_of(signature)
            .is_some_and(|index| index >= self.first_live())
    }

    /// Live entries, oldest first.
    #[cfg(feature = "persistence-internal")]
    pub fn entries(&self) -> &indexmap::map::Slice<Signature, TransactionResult> {
        &self.entries.as_slice()[self.first_live()..]
    }

    #[cfg(feature = "persistence-internal")]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    #[cfg(feature = "persistence-internal")]
    pub fn from_entries(entries: IndexMap<Signature, TransactionResult>, capacity: usize) -> Self {
        let mut history = Self { entries, capacity };
        history.set_capacity(capacity);
        history
    }
}
