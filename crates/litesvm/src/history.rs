use {crate::types::TransactionResult, indexmap::IndexMap, solana_signature::Signature};

/// Most recent transaction results, keyed by signature.
///
/// Once the map reaches `capacity`, new entries overwrite the slot at `oldest`
/// via `swap_remove_index` so eviction stays O(1) without storing more than
/// `capacity` entries. Entries from `oldest` to the end, followed by `0..oldest`,
/// are in oldest-first order; `oldest` is non-zero only when the map is full.
#[derive(Clone)]
pub struct TransactionHistory {
    entries: IndexMap<Signature, TransactionResult>,
    capacity: usize,
    oldest: usize,
}

impl TransactionHistory {
    pub fn new() -> Self {
        Self {
            entries: IndexMap::with_capacity(32),
            capacity: 32,
            oldest: 0,
        }
    }

    fn restore_order(&mut self) {
        if self.oldest != 0 {
            let mut ordered = self.entries.split_off(self.oldest);
            ordered.append(&mut self.entries);
            self.entries = ordered;
            self.oldest = 0;
        }
    }

    pub fn set_capacity(&mut self, new_cap: usize) {
        if new_cap == 0 {
            self.entries.clear();
            self.oldest = 0;
        } else {
            self.restore_order();
        }
        if new_cap <= self.capacity {
            // Entries are ordered oldest first, so keep the newest ones.
            let excess = self.entries.len().saturating_sub(new_cap);
            self.entries.drain(..excess);
            self.entries.shrink_to_fit();
        }
        self.capacity = new_cap;
    }

    pub fn get_transaction(&self, signature: &Signature) -> Option<&TransactionResult> {
        self.entries.get(signature)
    }

    pub fn is_enabled(&self) -> bool {
        self.capacity != 0
    }

    pub fn add_new_transaction(&mut self, signature: Signature, result: TransactionResult) {
        if self.capacity == 0 {
            return;
        }
        self.entries.insert(signature, result);
        if self.entries.len() > self.capacity {
            self.entries.swap_remove_index(self.oldest);
            self.oldest = (self.oldest + 1) % self.capacity;
        }
    }

    pub fn check_transaction(&self, signature: &Signature) -> bool {
        self.entries.contains_key(signature)
    }

    /// Live entries, oldest first.
    #[cfg(feature = "persistence-internal")]
    pub fn entries(&self) -> IndexMap<Signature, TransactionResult> {
        if self.oldest == 0 {
            return self.entries.clone();
        }
        let (head, tail) = self.entries.as_slice().split_at(self.oldest);
        let mut ordered = IndexMap::with_capacity(self.entries.len());
        ordered.extend(
            tail.iter()
                .chain(head.iter())
                .map(|(sig, res)| (*sig, res.clone())),
        );
        ordered
    }

    #[cfg(feature = "persistence-internal")]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    #[cfg(feature = "persistence-internal")]
    pub fn from_entries(entries: IndexMap<Signature, TransactionResult>, capacity: usize) -> Self {
        let mut history = Self {
            entries,
            capacity,
            oldest: 0,
        };
        history.set_capacity(capacity);
        history
    }
}

#[cfg(test)]
mod tests {
    use {super::*, crate::types::TransactionMetadata};

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0
        }

        fn next_usize(&mut self, upper: usize) -> usize {
            ((self.next() >> 32) as usize) % upper
        }
    }

    struct ReferenceHistory {
        entries: Vec<(Signature, u64)>,
        capacity: usize,
    }

    impl ReferenceHistory {
        fn new() -> Self {
            Self {
                entries: Vec::new(),
                capacity: 32,
            }
        }

        fn set_capacity(&mut self, new_cap: usize, evicted: &mut Vec<Signature>) {
            if new_cap <= self.capacity {
                let excess = self.entries.len().saturating_sub(new_cap);
                for (sig, _) in self.entries.drain(..excess) {
                    record_evicted(evicted, sig);
                }
            }
            self.capacity = new_cap;
        }

        fn add_new_transaction(
            &mut self,
            signature: Signature,
            value: u64,
            evicted: &mut Vec<Signature>,
        ) {
            if self.capacity == 0 {
                return;
            }
            if let Some((_, existing)) = self.entries.iter_mut().find(|(sig, _)| *sig == signature)
            {
                *existing = value;
                return;
            }
            if self.entries.len() >= self.capacity {
                let (removed, _) = self.entries.remove(0);
                record_evicted(evicted, removed);
            }
            evicted.retain(|sig| *sig != signature);
            self.entries.push((signature, value));
        }
    }

    fn record_evicted(evicted: &mut Vec<Signature>, sig: Signature) {
        if !evicted.contains(&sig) {
            if evicted.len() >= 64 {
                evicted.remove(0);
            }
            evicted.push(sig);
        }
    }

    fn sig_from_u64(id: u64) -> Signature {
        let mut bytes = [0u8; 64];
        bytes[..8].copy_from_slice(&id.to_le_bytes());
        Signature::from(bytes)
    }

    fn result_with_id(id: u64) -> TransactionResult {
        Ok(TransactionMetadata {
            compute_units_consumed: id,
            ..Default::default()
        })
    }

    fn result_id(result: &TransactionResult) -> u64 {
        match result {
            Ok(meta) => meta.compute_units_consumed,
            Err(failed) => failed.meta.compute_units_consumed,
        }
    }

    fn ordered_signatures(history: &TransactionHistory) -> Vec<Signature> {
        let (head, tail) = history.entries.as_slice().split_at(history.oldest);
        tail.iter()
            .chain(head.iter())
            .map(|(sig, _)| *sig)
            .collect()
    }

    fn assert_matches_reference(
        history: &TransactionHistory,
        reference: &ReferenceHistory,
        evicted: &[Signature],
        unseen: &Signature,
    ) {
        assert!(history.entries.len() <= history.capacity);
        assert_eq!(history.entries.len(), reference.entries.len());
        assert_eq!(history.is_enabled(), reference.capacity != 0);
        if history.oldest != 0 {
            assert_eq!(history.entries.len(), history.capacity);
            assert!(history.oldest < history.capacity);
        }

        let expected_sigs: Vec<Signature> = reference.entries.iter().map(|(sig, _)| *sig).collect();
        assert_eq!(ordered_signatures(history), expected_sigs);

        for (sig, val) in &reference.entries {
            assert!(history.check_transaction(sig));
            assert_eq!(history.get_transaction(sig).map(result_id), Some(*val));
        }

        for sig in evicted {
            assert!(!history.check_transaction(sig));
            assert!(history.get_transaction(sig).is_none());
        }

        assert!(!history.check_transaction(unseen));
        assert!(history.get_transaction(unseen).is_none());
    }

    #[test]
    fn ring_buffer_matches_reference_model() {
        let mut rng = Lcg(0x5eed_cafe_1234_5678);
        let mut history = TransactionHistory::new();
        let mut reference = ReferenceHistory::new();
        let mut evicted = Vec::new();
        let mut next_sig_id = 1u64;
        let mut next_val = 1u64;
        let unseen = sig_from_u64(u64::MAX);
        let capacities = [0, 1, 2, 3, 4, 7, 16, 32];

        for step in 0..4_000 {
            let op = rng.next_usize(100);
            if op < 15 {
                let new_cap = capacities[rng.next_usize(capacities.len())];
                history.set_capacity(new_cap);
                reference.set_capacity(new_cap, &mut evicted);
            } else {
                let sig = if op < 35 && !reference.entries.is_empty() {
                    // Re-insert a live signature.
                    let idx = rng.next_usize(reference.entries.len());
                    reference.entries[idx].0
                } else if op < 55 && !evicted.is_empty() {
                    // Re-insert an evicted signature.
                    let idx = rng.next_usize(evicted.len());
                    evicted[idx]
                } else {
                    // Insert a fresh signature.
                    let sig = sig_from_u64(next_sig_id);
                    next_sig_id += 1;
                    sig
                };
                let val = next_val;
                next_val += 1;
                history.add_new_transaction(sig, result_with_id(val));
                reference.add_new_transaction(sig, val, &mut evicted);
            }

            assert_matches_reference(&history, &reference, &evicted, &unseen);

            if step % 250 == 0 {
                let cloned = history.clone();
                assert_matches_reference(&cloned, &reference, &evicted, &unseen);
            }
        }
    }

    #[cfg(feature = "persistence-internal")]
    #[test]
    fn entries_and_from_entries_preserve_order_and_lookup() {
        let mut history = TransactionHistory::new();
        history.set_capacity(3);
        let sigs: Vec<_> = (1..=5).map(sig_from_u64).collect();
        for (i, sig) in sigs.iter().enumerate() {
            history.add_new_transaction(*sig, result_with_id(i as u64 + 10));
        }

        // Ring buffer has wrapped: oldest is non-zero.
        assert_ne!(history.oldest, 0);
        let entries = history.entries();
        assert_eq!(entries.keys().copied().collect::<Vec<_>>(), sigs[2..]);
        assert!(entries.get(&sigs[1]).is_none());
        assert_eq!(entries.get(&sigs[2]).map(result_id), Some(12));
        assert_eq!(entries.get(&sigs[4]).map(result_id), Some(14));

        // Passing more entries than capacity keeps the newest entries.
        let mut oversized = IndexMap::new();
        for (i, sig) in sigs.iter().enumerate() {
            oversized.insert(*sig, result_with_id(i as u64 + 100));
        }
        let restored = TransactionHistory::from_entries(oversized, 2);
        let restored_entries = restored.entries();
        assert_eq!(
            restored_entries.keys().copied().collect::<Vec<_>>(),
            sigs[3..]
        );
        assert!(restored_entries.get(&sigs[2]).is_none());
        assert_eq!(restored_entries.get(&sigs[3]).map(result_id), Some(103));
        assert_eq!(restored_entries.get(&sigs[4]).map(result_id), Some(104));
    }
}
