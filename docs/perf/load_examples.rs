//! Executable design examples for the load and rendering review.
//! Run with rustc --edition 2024 --test docs/perf/load_examples.rs -o target/load_examples.exe
//! Synthetic names and byte counts only. No threading, files, game data or GPU required.
#![forbid(unsafe_code)]

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Revision {
    session: u64,
    mods: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Ticket {
    revision: Revision,
    name: String,
    serial: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Queued,
    Reading(u64),
    Ready(u64), // Accounted bytes. The real slot would own the decoded data too.
}

struct Neighbours {
    revision: Revision,
    serial: u64,
    budget: u64,
    order: Vec<String>,
    slots: HashMap<String, Slot>,
}

impl Neighbours {
    fn new(revision: Revision, budget: u64) -> Self {
        Self {
            revision,
            serial: 0,
            budget,
            order: Vec::new(),
            slots: HashMap::new(),
        }
    }

    // Call under the cache lock. Signal the persistent worker after unlocking.
    fn plan(&mut self, revision: Revision, names: &[&str]) {
        if revision != self.revision {
            self.slots.clear();
            self.revision = revision;
        }
        self.order.clear();
        for &name in names {
            if self.order.len() == 6 {
                break;
            }
            if !self.order.iter().any(|old| old == name) {
                self.order.push(name.to_owned());
            }
        }
        self.slots.retain(|key, _| self.order.contains(key));
        for name in &self.order {
            self.slots.entry(name.clone()).or_insert(Slot::Queued);
        }
    }

    // One persistent worker asks for its next job from the current plan.
    fn claim(&mut self) -> Option<Ticket> {
        let name = self
            .order
            .iter()
            .find(|n| self.slots.get(*n) == Some(&Slot::Queued))?;
        self.serial = self
            .serial
            .checked_add(1)
            .expect("ticket counter exhausted");
        self.slots.insert(name.clone(), Slot::Reading(self.serial));
        Some(Ticket {
            revision: self.revision,
            name: name.clone(),
            serial: self.serial,
        })
    }

    fn held(&self) -> u64 {
        self.slots
            .values()
            .filter_map(|slot| match slot {
                Slot::Ready(bytes) => Some(*bytes),
                _ => None,
            })
            .sum()
    }

    // None means the decode failed. Wake waiters after every terminal outcome.
    fn finish(&mut self, job: Ticket, bytes: Option<u64>) -> bool {
        if job.revision != self.revision
            || self.slots.get(&job.name) != Some(&Slot::Reading(job.serial))
        {
            return false;
        }
        let remaining = self.budget.saturating_sub(self.held());
        if let Some(size) = bytes.filter(|&size| size <= remaining) {
            self.slots.insert(job.name, Slot::Ready(size));
            true
        } else {
            self.slots.remove(&job.name);
            false
        }
    }

    // For a ready hit, queued miss or expired wait. Removing a reading slot
    // revokes its ticket, so a late result cannot overwrite a later request.
    fn take_or_expire(&mut self, revision: Revision, name: &str) -> Option<u64> {
        if revision != self.revision {
            return None;
        }
        match self.slots.remove(name) {
            Some(Slot::Ready(bytes)) => Some(bytes),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum FieldAa {
    Off,
    ScaleLimit,
    Unsupported,
    Four,
}

fn field_aa(requested: bool, scale_percent: u16, can_resolve_four: bool) -> FieldAa {
    match (requested, scale_percent, can_resolve_four) {
        (false, _, _) => FieldAa::Off,
        (true, 200.., _) => FieldAa::ScaleLimit,
        (true, _, false) => FieldAa::Unsupported,
        (true, _, true) => FieldAa::Four,
    }
}

// Synthetic timeline in milliseconds, all times relative to the same origin.
fn exposed_wait(closed: u64, prepared: u64, install: u64) -> u64 {
    prepared.saturating_sub(closed).saturating_add(install)
}

const BASE: Revision = Revision {
    session: 1,
    mods: 2,
};

#[test]
fn repeated_plan_still_has_a_reader() {
    let mut q = Neighbours::new(BASE, 10);
    q.plan(BASE, &["a", "b"]);
    q.plan(BASE, &["b", "a"]);
    let b = q.claim().unwrap();
    assert_eq!(b.name, "b");
    q.plan(BASE, &["b", "c"]);
    assert_eq!(q.claim().unwrap().name, "c");
    assert!(q.finish(b, Some(4)));
    assert_eq!(q.take_or_expire(BASE, "b"), Some(4));
    assert_eq!(q.held(), 0);
}

#[test]
fn a_new_session_or_mod_table_rejects_prior_ready_and_reading_entries() {
    for next in [
        Revision { mods: 3, ..BASE },
        Revision { session: 2, ..BASE },
    ] {
        let mut q = Neighbours::new(BASE, 10);
        q.plan(BASE, &["a", "b"]);
        let a = q.claim().unwrap();
        let b = q.claim().unwrap();
        assert!(q.finish(a, Some(4)));
        q.plan(next, &["a", "b"]);
        assert_eq!(q.held(), 0);
        assert!(!q.finish(b, Some(4)));
        assert_eq!(q.take_or_expire(BASE, "a"), None);
        assert_eq!(q.claim().unwrap().revision, next);
    }
}

#[test]
fn a_late_worker_cannot_publish_over_a_retry() {
    let mut q = Neighbours::new(BASE, 10);
    q.plan(BASE, &["a"]);
    let old = q.claim().unwrap();
    assert_eq!(q.take_or_expire(BASE, "a"), None);
    q.plan(BASE, &["a"]);
    let new = q.claim().unwrap();
    assert!(!q.finish(old, Some(1)));
    assert!(q.finish(new, Some(2)));
    assert_eq!(q.take_or_expire(BASE, "a"), Some(2));
}

#[test]
fn budget_is_checked_at_publication_and_failure_allows_retry() {
    let mut q = Neighbours::new(BASE, 10);
    q.plan(BASE, &["a", "b", "c"]);
    let a = q.claim().unwrap();
    let b = q.claim().unwrap();
    let c = q.claim().unwrap();
    assert!(q.finish(a, Some(9)));
    assert!(!q.finish(b, Some(2)));
    assert!(!q.finish(c, None));
    assert_eq!(q.held(), 9);
    q.plan(BASE, &["a", "c"]);
    let retry = q.claim().unwrap();
    assert_eq!(retry.name, "c");
    assert!(q.finish(retry, Some(1)));
    assert_eq!(q.held(), 10);
}

#[test]
fn queued_demand_wins_and_duplicates_do_not_consume_slots() {
    let mut q = Neighbours::new(BASE, 10);
    q.plan(BASE, &["a", "b", "a", "c", "d", "e", "f", "g"]);
    assert_eq!(q.order, ["a", "b", "c", "d", "e", "f"]);
    assert_eq!(q.take_or_expire(BASE, "a"), None);
    assert_eq!(q.claim().unwrap().name, "b");
}

#[test]
fn field_aa_reports_the_effective_setting() {
    assert_eq!(field_aa(false, 100, true), FieldAa::Off);
    assert_eq!(field_aa(true, 150, true), FieldAa::Four);
    assert_eq!(field_aa(true, 200, true), FieldAa::ScaleLimit);
    assert_eq!(field_aa(true, 100, false), FieldAa::Unsupported);
}

#[test]
fn only_unhidden_work_extends_the_hold() {
    assert_eq!(exposed_wait(500, 220, 12), 12);
    assert_eq!(exposed_wait(500, 500, 12), 12);
    assert_eq!(exposed_wait(500, 610, 12), 122);
}

fn pack_levels(base: &[u8], smaller: &[Vec<u8>]) -> Option<Vec<u8>> {
    let size = smaller
        .iter()
        .try_fold(base.len(), |n, mip| n.checked_add(mip.len()))?;
    let mut out = Vec::new();
    out.try_reserve_exact(size).ok()?;
    out.extend_from_slice(base);
    for level in smaller {
        out.extend_from_slice(level);
    }
    Some(out)
}

#[test]
fn packed_upload_matches_the_clone_and_concat_path() {
    for levels in 1..=5 {
        let base = vec![1u8; 16 * 16 * 4];
        let smaller: Vec<_> = (1..levels)
            .map(|level| vec![level as u8 + 1; (16 >> level) * (16 >> level) * 4])
            .collect();
        let mut old = vec![base.clone()];
        old.extend(smaller.iter().cloned());
        assert_eq!(pack_levels(&base, &smaller).unwrap(), old.concat());
    }
}
