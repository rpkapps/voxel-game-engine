//! Insertion-ordered JSON object map.

use crate::Value;
use std::fmt;
use std::hash::{BuildHasher, RandomState};

/// Maps with more than this many entries keep a hash index; smaller maps use a linear scan.
pub const INDEX_THRESHOLD: usize = 8;

const EMPTY: u32 = u32::MAX;

/// Open-addressing hash index over the entry vector (linear probing, load factor <= 1/2).
///
/// Slots hold entry positions. The hasher is randomly keyed per index (std `RandomState`), so
/// adversarial keys cannot force quadratic behaviour. The index only accelerates lookups: map
/// iteration order is the entry order and never depends on the hash keys, so all observable
/// behaviour is deterministic.
#[derive(Clone)]
struct Index {
    hasher: RandomState,
    slots: Vec<u32>,
}

impl Index {
    fn build(entries: &[(String, Value)]) -> Index {
        let cap = (entries.len().max(1) * 2).next_power_of_two().max(16);
        let mut index = Index { hasher: RandomState::new(), slots: vec![EMPTY; cap] };
        for (pos, (key, _)) in entries.iter().enumerate() {
            index.insert_new(key, pos);
        }
        index
    }

    fn mask(&self) -> usize {
        self.slots.len() - 1
    }

    fn start(&self, key: &str) -> usize {
        (self.hasher.hash_one(key) as usize) & self.mask()
    }

    /// Position of `key` in `entries`, or `Err(slot)` with the empty slot where it would go.
    fn find(&self, entries: &[(String, Value)], key: &str) -> Result<usize, usize> {
        let mut i = self.start(key);
        loop {
            let s = self.slots[i];
            if s == EMPTY {
                return Err(i);
            }
            if entries[s as usize].0 == key {
                return Ok(s as usize);
            }
            i = (i + 1) & self.mask();
        }
    }

    /// Insert `pos` for a key known to be absent. The caller guarantees spare capacity.
    fn insert_new(&mut self, key: &str, pos: usize) {
        let mut i = self.start(key);
        while self.slots[i] != EMPTY {
            i = (i + 1) & self.mask();
        }
        self.slots[i] = pos as u32;
    }
}

/// A JSON object: string keys mapped to [`Value`]s, **iterated in insertion order**.
///
/// Storage is a `Vec` of `(key, value)` entries. Objects with more than [`INDEX_THRESHOLD`]
/// entries also keep a hash index of entry positions.
///
/// Complexity (n = number of entries):
///
/// | operation | cost |
/// |---|---|
/// | `get`, `get_mut`, `contains_key` | O(n) for n <= 8, expected O(1) above |
/// | `insert` of a new key | amortised expected O(1) (O(n) when the index is rebuilt) |
/// | `insert` of an existing key | replaces the value in place (keeps its position) |
/// | `remove` | O(n): shifts later entries to keep order, rebuilds the index |
/// | `sort_keys`, `retain` | O(n log n) / O(n), rebuild the index |
///
/// Keys are unique. Equality (`==`) is **order-insensitive**: two maps are equal when they have
/// the same keys mapped to equal values, which is JSON object semantics. Iteration order, and
/// therefore written output, does depend on insertion order (use canonical writing for sorted
/// keys).
///
/// The index uses at most 4 bytes per slot and 2-4 slots per entry. Index hash keys are random
/// per map, but they only affect speed, never results or iteration order.
#[derive(Clone, Default)]
pub struct Map {
    entries: Vec<(String, Value)>,
    index: Option<Box<Index>>,
}

impl Map {
    /// An empty map.
    pub const fn new() -> Map {
        Map { entries: Vec::new(), index: None }
    }

    /// An empty map with room for `n` entries.
    pub fn with_capacity(n: usize) -> Map {
        Map { entries: Vec::with_capacity(n), index: None }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` if the map has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn position(&self, key: &str) -> Option<usize> {
        match &self.index {
            Some(index) => index.find(&self.entries, key).ok(),
            None => self.entries.iter().position(|(k, _)| k == key),
        }
    }

    fn sync_index(&mut self) {
        if self.entries.len() > INDEX_THRESHOLD {
            self.index = Some(Box::new(Index::build(&self.entries)));
        } else {
            self.index = None;
        }
    }

    /// The value for `key`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.position(key).map(|p| &self.entries[p].1)
    }

    /// The value for `key`, mutably.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.position(key).map(move |p| &mut self.entries[p].1)
    }

    /// `true` if `key` is present.
    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    /// The position of `key` in iteration order.
    pub fn index_of(&self, key: &str) -> Option<usize> {
        self.position(key)
    }

    /// The entry at iteration position `i`.
    pub fn get_index(&self, i: usize) -> Option<(&str, &Value)> {
        self.entries.get(i).map(|(k, v)| (k.as_str(), v))
    }

    /// Insert or replace. A new key is appended at the end; an existing key keeps its position
    /// and its old value is returned.
    pub fn insert(&mut self, key: impl Into<String>, value: Value) -> Option<Value> {
        let key = key.into();
        let found = match &self.index {
            Some(index) => index.find(&self.entries, &key).ok(),
            None => self.entries.iter().position(|(k, _)| *k == key),
        };
        if let Some(p) = found {
            return Some(std::mem::replace(&mut self.entries[p].1, value));
        }
        assert!(self.entries.len() < EMPTY as usize, "vx_json::Map: too many entries");
        let pos = self.entries.len();
        self.entries.push((key, value));
        let len = self.entries.len();
        match &mut self.index {
            Some(index) if len * 2 <= index.slots.len() => {
                index.insert_new(&self.entries[pos].0, pos);
            }
            _ => {
                if len > INDEX_THRESHOLD {
                    self.index = Some(Box::new(Index::build(&self.entries)));
                }
            }
        }
        None
    }

    /// Remove `key`, keeping the order of the remaining entries. O(n).
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let p = self.position(key)?;
        let (_, v) = self.entries.remove(p);
        self.sync_index();
        Some(v)
    }

    /// Remove and return the entry at iteration position `i`, keeping the order of the rest.
    pub fn remove_index(&mut self, i: usize) -> Option<(String, Value)> {
        if i >= self.entries.len() {
            return None;
        }
        let e = self.entries.remove(i);
        self.sync_index();
        Some(e)
    }

    /// Keep only the entries for which `f` returns `true` (order preserved).
    ///
    /// Panic safety: if `f` panics, the entries visited so far have been filtered and the rest
    /// are kept; the map stays consistent (lookups and inserts remain correct).
    pub fn retain(&mut self, mut f: impl FnMut(&str, &mut Value) -> bool) {
        // Drop the index first: if `f` panics, `retain_mut` has already shifted entries, and a
        // stale index would make lookups miss present keys (so `insert` could duplicate a key)
        // or index out of bounds. Without an index, lookups fall back to a linear scan.
        self.index = None;
        self.entries.retain_mut(|(k, v)| f(k, v));
        self.sync_index();
    }

    /// Remove all entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index = None;
    }

    /// Reorder the entries by key (byte-wise, i.e. Unicode code point order).
    pub fn sort_keys(&mut self) {
        self.entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        self.sync_index();
    }

    /// Iterate `(key, value)` in insertion order.
    pub fn iter(&self) -> Iter<'_> {
        Iter(self.entries.iter())
    }

    /// Iterate `(key, mutable value)` in insertion order. Keys cannot be changed in place.
    pub fn iter_mut(&mut self) -> IterMut<'_> {
        IterMut(self.entries.iter_mut())
    }

    /// Keys in insertion order.
    pub fn keys(&self) -> impl ExactSizeIterator<Item = &str> + DoubleEndedIterator {
        self.entries.iter().map(|(k, _)| k.as_str())
    }

    /// Values in insertion order.
    pub fn values(&self) -> impl ExactSizeIterator<Item = &Value> + DoubleEndedIterator {
        self.entries.iter().map(|(_, v)| v)
    }

    /// Mutable values in insertion order.
    pub fn values_mut(&mut self) -> impl ExactSizeIterator<Item = &mut Value> + DoubleEndedIterator {
        self.entries.iter_mut().map(|(_, v)| v)
    }

    /// Order-sensitive equality: same entries in the same order.
    pub fn eq_ordered(&self, other: &Map) -> bool {
        self.entries == other.entries
    }

    /// `true` if the hash index is currently built (exposed for tests and diagnostics).
    pub fn has_index(&self) -> bool {
        self.index.is_some()
    }
}

impl PartialEq for Map {
    fn eq(&self, other: &Map) -> bool {
        self.len() == other.len() && self.iter().all(|(k, v)| other.get(k) == Some(v))
    }
}

impl fmt::Debug for Map {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// Iterator over `(&str, &Value)` in insertion order.
#[derive(Debug, Clone)]
pub struct Iter<'a>(std::slice::Iter<'a, (String, Value)>);

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a str, &'a Value);
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(k, v)| (k.as_str(), v))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}
impl DoubleEndedIterator for Iter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(|(k, v)| (k.as_str(), v))
    }
}
impl ExactSizeIterator for Iter<'_> {}

/// Iterator over `(&str, &mut Value)` in insertion order.
#[derive(Debug)]
pub struct IterMut<'a>(std::slice::IterMut<'a, (String, Value)>);

impl<'a> Iterator for IterMut<'a> {
    type Item = (&'a str, &'a mut Value);
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(k, v)| (k.as_str(), v))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}
impl DoubleEndedIterator for IterMut<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(|(k, v)| (k.as_str(), v))
    }
}
impl ExactSizeIterator for IterMut<'_> {}

impl<'a> IntoIterator for &'a Map {
    type Item = (&'a str, &'a Value);
    type IntoIter = Iter<'a>;
    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Map {
    type Item = (&'a str, &'a mut Value);
    type IntoIter = IterMut<'a>;
    fn into_iter(self) -> IterMut<'a> {
        self.iter_mut()
    }
}

impl IntoIterator for Map {
    type Item = (String, Value);
    type IntoIter = std::vec::IntoIter<(String, Value)>;
    /// Consume the map, yielding entries in insertion order.
    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<K: Into<String>> FromIterator<(K, Value)> for Map {
    /// Later duplicates replace earlier values (the key keeps its first position).
    fn from_iter<I: IntoIterator<Item = (K, Value)>>(iter: I) -> Map {
        let mut m = Map::new();
        m.extend(iter);
        m
    }
}

impl<K: Into<String>> Extend<(K, Value)> for Map {
    fn extend<I: IntoIterator<Item = (K, Value)>>(&mut self, iter: I) {
        for (k, v) in iter {
            self.insert(k, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simple reference model: a Vec of pairs with linear lookup.
    #[derive(Default)]
    struct Model(Vec<(String, Value)>);

    impl Model {
        fn insert(&mut self, k: &str, v: Value) -> Option<Value> {
            if let Some(e) = self.0.iter_mut().find(|(ek, _)| ek == k) {
                return Some(std::mem::replace(&mut e.1, v));
            }
            self.0.push((k.to_string(), v));
            None
        }
        fn remove(&mut self, k: &str) -> Option<Value> {
            let p = self.0.iter().position(|(ek, _)| ek == k)?;
            Some(self.0.remove(p).1)
        }
        fn get(&self, k: &str) -> Option<&Value> {
            self.0.iter().find(|(ek, _)| ek == k).map(|(_, v)| v)
        }
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn check_same(m: &Map, model: &Model) {
        assert_eq!(m.len(), model.0.len());
        assert_eq!(m.has_index(), m.len() > INDEX_THRESHOLD);
        for (i, ((k, v), (mk, mv))) in m.iter().zip(model.0.iter()).enumerate() {
            assert_eq!(k, mk, "order differs at {i}");
            assert_eq!(v, mv);
            assert_eq!(m.index_of(k), Some(i));
        }
    }

    #[test]
    fn matches_reference_model_under_random_operations() {
        for seed in 0..20u64 {
            let mut rng = Rng(seed);
            let mut m = Map::new();
            let mut model = Model::default();
            let key_space = 4 + rng.below(60);
            for step in 0..3000 {
                let k = format!("k{}", rng.below(key_space));
                match rng.below(10) {
                    0..=4 => {
                        let v = Value::from(step as i64);
                        assert_eq!(m.insert(k.clone(), v.clone()), model.insert(&k, v));
                    }
                    5..=6 => assert_eq!(m.remove(&k), model.remove(&k)),
                    7 => {
                        assert_eq!(m.get(&k), model.get(&k));
                        assert_eq!(m.contains_key(&k), model.get(&k).is_some());
                    }
                    8 => {
                        let keep = rng.below(3);
                        m.retain(|key, _| key.len() as u64 % 3 != keep);
                        model.0.retain(|(key, _)| key.len() as u64 % 3 != keep);
                    }
                    _ => {
                        if let Some(v) = m.get_mut(&k) {
                            *v = Value::from("changed");
                        }
                        if let Some(e) = model.0.iter_mut().find(|(ek, _)| *ek == k) {
                            e.1 = Value::from("changed");
                        }
                    }
                }
                check_same(&m, &model);
            }
            // Absent keys are reported absent.
            assert_eq!(m.get("absent"), None);
            m.sort_keys();
            model.0.sort_by(|a, b| a.0.cmp(&b.0));
            check_same(&m, &model);
        }
    }

    #[test]
    fn large_map_inserts_and_lookups() {
        let mut m = Map::new();
        for i in 0..20_000 {
            assert!(m.insert(format!("key{i}"), Value::from(i)).is_none());
        }
        for i in 0..20_000 {
            assert_eq!(m.get(&format!("key{i}")), Some(&Value::from(i)));
            assert_eq!(m.index_of(&format!("key{i}")), Some(i as usize));
        }
        assert!(m.get("key20000").is_none());
        assert_eq!(m.remove("key0"), Some(Value::from(0)));
        assert_eq!(m.get_index(0).map(|e| e.0), Some("key1"));
        assert_eq!(m.get("key19999"), Some(&Value::from(19_999)));
    }

    #[test]
    fn equality_is_order_insensitive() {
        let a: Map = [("x", Value::from(1)), ("y", Value::from(2))].into_iter().collect();
        let b: Map = [("y", Value::from(2)), ("x", Value::from(1))].into_iter().collect();
        assert_eq!(a, b);
        assert!(!a.eq_ordered(&b));
        let c: Map = [("x", Value::from(1)), ("y", Value::from(3))].into_iter().collect();
        assert_ne!(a, c);
    }

    #[test]
    fn duplicate_keys_in_from_iter_keep_first_position_last_value() {
        let m: Map =
            [("a", Value::from(1)), ("b", Value::from(2)), ("a", Value::from(3))].into_iter().collect();
        assert_eq!(m.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(m.get("a"), Some(&Value::from(3)));
    }

    /// Regression: a panic inside the `retain` predicate used to leave the hash index pointing at
    /// pre-shift positions, so present keys were reported absent, `insert` appended a duplicate
    /// key, and some lookups indexed out of bounds.
    #[test]
    fn retain_predicate_panic_leaves_map_consistent() {
        let mut m: Map = (0..20).map(|i| (format!("k{i}"), Value::from(i))).collect();
        assert!(m.has_index());
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut seen = 0;
            m.retain(|_, _| {
                seen += 1;
                assert!(seen != 5, "predicate panics on the fifth entry");
                seen % 2 == 0
            });
        }));
        assert!(caught.is_err());
        let keys: Vec<String> = m.keys().map(str::to_string).collect();
        assert!(keys.len() < 20, "some entries were filtered before the panic");
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(m.index_of(k), Some(i), "{k}");
            assert!(m.get(k).is_some(), "{k}");
        }
        for k in &keys {
            assert!(m.insert(k.clone(), Value::Null).is_some(), "{k} must be replaced, not appended");
        }
        assert_eq!(m.len(), keys.len());
        for i in 100..120 {
            m.insert(format!("n{i}"), Value::from(i));
        }
        assert!(m.has_index());
        assert_eq!(m.get("n119"), Some(&Value::from(119)));
        assert_eq!(m.index_of(&keys[0]), Some(0));
    }

    #[test]
    fn remove_index_and_clear() {
        let mut m: Map = (0..12).map(|i| (format!("{i}"), Value::from(i))).collect();
        assert!(m.has_index());
        assert_eq!(m.remove_index(3), Some(("3".to_string(), Value::from(3))));
        assert_eq!(m.remove_index(100), None);
        assert_eq!(m.get("4"), Some(&Value::from(4)));
        assert_eq!(m.index_of("4"), Some(3));
        m.clear();
        assert!(m.is_empty() && !m.has_index());
    }
}
