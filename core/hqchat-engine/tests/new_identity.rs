//! A profile's first identity, drawn or derived from a seed: the id a seed
//! names, and a write that fails (a full disk, the app killed) leaving
//! nothing behind that a retry cannot read.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hqchat_engine::software::{MemoryStore, SoftwareVault};
use hqchat_engine::{CoreError, Effect, Engine, Store, StoreError, Tier};

mod support;

use support::{EPOCH, NOW, config, seeded_id};

const SEED: [u8; 32] = [9; 32];

/// A store whose write of `state` fails while `fail_state` is set.
#[derive(Default)]
struct FailingStore {
    inner: MemoryStore,
    fail_state: AtomicBool,
}

impl Store for FailingStore {
    fn get(&self, key: String) -> Option<Vec<u8>> {
        self.inner.get(key)
    }
    fn put(&self, key: String, value: Vec<u8>) -> Result<(), StoreError> {
        if key == "state" && self.fail_state.load(Ordering::SeqCst) {
            return Err(StoreError::Write("the disk is full".into()));
        }
        self.inner.put(key, value)
    }
    fn append(&self, key: String, value: Vec<u8>) -> Result<(), StoreError> {
        self.inner.append(key, value)
    }
    fn delete(&self, key: String) {
        self.inner.delete(key)
    }
    fn list(&self, prefix: String) -> Vec<String> {
        self.inner.list(prefix)
    }
}

#[test]
fn a_seed_names_the_identity_it_derives_which_survives_a_restart() {
    let vault = Arc::new(SoftwareVault::default());
    let store = Arc::new(MemoryStore::default());
    let engine = Engine::new(config("p"), vault.clone(), store.clone()).unwrap();
    assert_eq!(
        engine.create_seeded_identity(SEED, EPOCH).unwrap(),
        vec![Effect::TierChanged(Tier::Software)]
    );
    assert!(engine.create_identity(NOW).is_err(), "it has its identity");
    assert!(engine.create_seeded_identity(SEED, EPOCH).is_err(), "once");

    let restarted = Engine::new(config("p"), vault, store).unwrap();
    restarted.unlock(0).unwrap();
    assert_eq!(engine.my_id().unwrap(), seeded_id(SEED));
    assert_eq!(restarted.my_id().unwrap(), seeded_id(SEED), "the same id");
    assert_eq!(restarted.history("a".repeat(64), None, 1), Ok(vec![]));
}

#[test]
fn an_epoch_off_a_period_boundary_is_refused_and_nothing_is_kept() {
    let store = Arc::new(MemoryStore::default());
    let engine = Engine::new(
        config("p"),
        Arc::new(SoftwareVault::default()),
        store.clone(),
    )
    .unwrap();
    assert!(engine.create_seeded_identity(SEED, EPOCH + 1).is_err());
    assert!(store.snapshot().is_empty(), "nothing was written");
    engine.create_seeded_identity(SEED, EPOCH).unwrap();
}

#[test]
fn a_failed_write_leaves_a_profile_that_can_be_given_an_identity_again() {
    type Create = fn(&Engine) -> Result<Vec<Effect>, CoreError>;
    let ways: [Create; 2] = [
        |e| e.create_identity(NOW),
        |e| e.create_seeded_identity(SEED, EPOCH),
    ];
    for create in ways {
        let store = Arc::new(FailingStore::default());
        let engine = Engine::new(
            config("p"),
            Arc::new(SoftwareVault::default()),
            store.clone(),
        )
        .unwrap();
        // What an attempt the app was killed in left, under a lost key.
        for slot in ["session/x", "msg/x/1/y", "pending/1"] {
            store.inner.put(slot.into(), vec![1]).unwrap();
        }
        store.fail_state.store(true, Ordering::SeqCst);
        assert!(create(&engine).is_err());
        assert!(store.inner.snapshot().is_empty(), "nothing is left");
        assert!(engine.my_id().is_none(), "and no identity");

        store.fail_state.store(false, Ordering::SeqCst);
        create(&engine).expect("the retry succeeds");
        assert!(engine.my_id().is_some());
    }
}
