//! The binding layer itself: the foreign traits implemented here as the apps
//! will, driven through the FFI Engine.

use std::sync::Arc;

use hqchat_engine::KeyVault as _;
use hqchat_engine::Store as _;
use hqchat_engine::software::{MemoryStore, SoftwareVault};
use hqchat_ffi::*;

/// A week boundary, where the seeded schedules here start.
/// A day into that schedule's first period, in milliseconds.
const NOW: i64 = 1_789_689_600_000;

struct Vault(SoftwareVault);

impl KeyVault for Vault {
    fn create(&self) -> Result<Tier, VaultError> {
        self.0
            .create()
            .map(Into::into)
            .map_err(|_| VaultError::Missing)
    }
    fn device_public_key(&self) -> Result<Vec<u8>, VaultError> {
        self.0.device_public_key().map_err(|_| VaultError::Missing)
    }
    fn agree(&self, ephemeral_public: Vec<u8>) -> Result<Vec<u8>, VaultError> {
        self.0
            .agree(ephemeral_public)
            .map_err(|_| VaultError::Locked)
    }
    fn state_secret(&self) -> Result<Vec<u8>, VaultError> {
        self.0.state_secret().map_err(|_| VaultError::Locked)
    }
    fn tier(&self) -> Tier {
        Tier::Software
    }
}

struct Blobs(MemoryStore);

impl Store for Blobs {
    fn get(&self, key: String) -> Option<Vec<u8>> {
        self.0.get(key)
    }
    fn put(&self, key: String, value: Vec<u8>) -> Result<(), StoreError> {
        self.0.put(key, value).map_err(|_| StoreError::Write {
            reason: "full".into(),
        })
    }
    fn append(&self, key: String, value: Vec<u8>) -> Result<(), StoreError> {
        self.0.append(key, value).map_err(|_| StoreError::Write {
            reason: "full".into(),
        })
    }
    fn delete(&self, key: String) {
        self.0.delete(key)
    }
    fn list(&self, prefix: String) -> Vec<String> {
        self.0.list(prefix)
    }
}

fn config() -> Config {
    Config {
        server_url: "https://hqchat.test".into(),
        profile_id: "p".into(),
        device: Device::Ios,
        hqn_pins: vec![],
        media_url: Some("https://media.test".into()),
        moderation_key: None,
        hide: false,
    }
}

#[test]
fn the_mode_a_shell_kept_is_the_engines_and_choosing_it_again_does_nothing() {
    use hqchat_engine::{Config as CoreConfig, Mode};
    assert_eq!(CoreConfig::from(config()).mode, Mode::Speed);
    let kept = Config {
        hide: true,
        ..config()
    };
    assert_eq!(CoreConfig::from(kept.clone()).mode, Mode::Hide);

    let vault: Arc<dyn KeyVault> = Arc::new(Vault(SoftwareVault::default()));
    let store: Arc<dyn Store> = Arc::new(Blobs(MemoryStore::default()));
    let engine = Engine::new(kept, vault, store).unwrap();
    engine.create_identity(NOW).unwrap();
    // Already in hide: nothing to close, nothing to open.
    assert!(engine.set_mode(true, NOW).is_empty());
    // Speed is another mode. With no link up there is none to close, and
    // choosing it a second time is choosing the mode in use.
    engine.set_mode(false, NOW);
    assert!(engine.set_mode(false, NOW).is_empty());
}

#[test]
fn files_go_only_to_friends_and_come_only_from_messages() {
    let vault: Arc<dyn KeyVault> = Arc::new(Vault(SoftwareVault::default()));
    let store: Arc<dyn Store> = Arc::new(Blobs(MemoryStore::default()));
    let engine = Engine::new(config(), vault, store).unwrap();
    engine.create_identity(NOW).unwrap();
    let stranger = "a".repeat(64);
    let file = OutgoingFile {
        kind: MediaKind::Image,
        content: vec![1; 1000],
        preview: vec![],
        width: 10,
        height: 10,
        duration_ms: 0,
        name: String::new(),
        path: None,
    };
    assert!(engine.send_file(stranger.clone(), file, 0).is_err());
    let clip = OnDisk::holding("stranger", &[1; 1000]);
    assert!(
        engine
            .send_file(stranger.clone(), clip.file(Vec::new()), 0)
            .is_err(),
        "nor one left on the disk"
    );
    assert!(engine.fetch_media(stranger.clone(), "m".into()).is_err());
    assert!(engine.media_content(stranger, "m".into()).is_err());
    assert!(
        engine.on_uploaded(7, 200, 0).is_empty(),
        "an unknown job is ignored"
    );
    assert!(engine.on_downloaded(7, 200, vec![1, 2]).is_empty());
}

#[test]
fn an_engine_runs_on_foreign_vault_and_store() {
    let vault: Arc<dyn KeyVault> = Arc::new(Vault(SoftwareVault::default()));
    let store: Arc<dyn Store> = Arc::new(Blobs(MemoryStore::default()));
    let engine = Engine::new(config(), vault.clone(), store.clone()).unwrap();
    assert_eq!(
        engine.create_identity(NOW).unwrap(),
        vec![Effect::TierChanged {
            tier: Tier::Software
        }]
    );
    let started = engine.start(
        0,
        NetworkInfo {
            key: "wifi".into(),
            expensive: false,
        },
    );
    assert!(started.iter().any(
        |e| matches!(e, Effect::Http { path, method: Method::Post, .. } if path == "/auth/init")
    ));

    let again = Engine::new(config(), vault, store).unwrap();
    assert_eq!(again.unlock(0).unwrap(), vec![Effect::FriendsChanged]);
    assert_eq!(again.history("a".repeat(64), None, 5).unwrap(), vec![]);
    assert_eq!(
        again.send_text("b".repeat(64), "hi".into(), 0),
        Err(CoreError::NotAFriend)
    );
    again.lock();
    assert_eq!(
        again.history("a".repeat(64), None, 5),
        Err(CoreError::Locked)
    );
    assert_eq!(core_api_version(), hqchat_engine::CORE_API_VERSION);
}

/// The request to `path` among these effects.
fn asked(effects: &[Effect], to: &str) -> u64 {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::Http { req, path, .. } if path == to => Some(*req),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request to {to}"))
}

/// Accepts a request from someone the server then lists as a friend.
fn befriend(engine: &Engine) -> String {
    let friend = "a".repeat(64);
    let accept = asked(&engine.accept(friend.clone()), "/friends/accept");
    let after = engine.on_http(accept, 200, br#"{"ok":true}"#.to_vec(), NOW);
    // The directory is read again: blocks, then invites, then friends.
    let blocked = asked(&after, "/friends/blocked");
    let after = engine.on_http(blocked, 200, br#"{"blocked":[]}"#.to_vec(), NOW);
    let invites = asked(&after, "/friends/invites");
    let after = engine.on_http(
        invites,
        200,
        br#"{"incoming":[],"outgoing":[]}"#.to_vec(),
        NOW,
    );
    let list = format!(
        r#"{{"friends":[{{"id":"{friend}","username":"friend","convo_id":"{}","handshake_id":"{}"}}]}}"#,
        "c".repeat(64),
        "d".repeat(64)
    );
    engine.on_http(asked(&after, "/friends"), 200, list.into_bytes(), NOW);
    assert_eq!(engine.friends().len(), 1);
    friend
}

#[test]
fn the_safety_engine_loads_only_its_model_and_blurs_in_the_core() {
    assert!(matches!(
        SafetyEngine::new(b"not the model".to_vec()),
        Err(SafetyError::WrongModel)
    ));
    let model = std::fs::read(
        std::env::var("HQCHAT_SAFETY_MODEL")
            .expect("run inside `nix develop`, which sets HQCHAT_SAFETY_MODEL"),
    )
    .unwrap();
    let engine = SafetyEngine::new(model).unwrap();
    let grey = vec![128u8; 300 * 200 * 4];
    let v = engine.review(300, 200, grey.clone()).unwrap();
    assert_eq!(v.tier, SafetyTier::Clear);
    assert_eq!(v.views, 1);
    assert!(engine.review(300, 200, vec![0; 10]).is_err());
    assert_eq!(safety_blur(300, 200, grey).unwrap().len(), 300 * 200 * 4);
}

#[test]
fn a_group_is_created_written_to_and_read_through_the_binding() {
    let vault: Arc<dyn KeyVault> = Arc::new(Vault(SoftwareVault::default()));
    let store: Arc<dyn Store> = Arc::new(Blobs(MemoryStore::default()));
    let engine = Engine::new(config(), vault, store).unwrap();
    engine.create_identity(NOW).unwrap();
    let me = engine.my_id().unwrap();
    let gid = "c".repeat(64);
    let friend = "a".repeat(64);

    // Nothing of a group this user is not in, and nothing under a bad id.
    assert_eq!(engine.groups(), vec![]);
    assert_eq!(engine.group_invites(), vec![]);
    assert_eq!(engine.group_history(gid.clone(), None, 5), Ok(vec![]));
    assert!(
        engine
            .send_group_text(gid.clone(), "hi".into(), NOW)
            .is_err()
    );
    assert!(
        engine
            .send_group_text("nope".into(), "hi".into(), NOW)
            .is_err()
    );
    assert!(engine.fetch_group_media(gid.clone(), "m".into()).is_err());
    assert!(engine.group_media_content(gid.clone(), "m".into()).is_err());
    assert!(engine.leave_group(gid.clone(), NOW).is_err());
    assert!(engine.accept_group(gid.clone()).is_err());
    assert!(engine.invite_to_group(gid.clone(), friend.clone()).is_err());
    assert!(
        engine
            .cancel_group_invite(gid.clone(), friend.clone())
            .is_err()
    );
    assert!(
        engine
            .remove_from_group(gid.clone(), friend.clone())
            .is_err()
    );
    assert!(engine.hand_over_group(gid.clone(), friend.clone()).is_err());
    assert!(engine.rename_group(gid.clone(), "x".into(), NOW).is_err());
    assert!(engine.mark_group_read(gid.clone()).is_err());
    assert!(engine.forget_group(gid.clone()).is_err());

    // Creating asks the server, whose answer makes the group.
    let asked = engine.create_group("Friends".into()).unwrap();
    let req = asked
        .iter()
        .find_map(|e| match e {
            Effect::Http {
                req,
                path,
                method: Method::Post,
                ..
            } if path == "/groups/create" => Some(*req),
            _ => None,
        })
        .unwrap();
    let answer = format!(
        r#"{{"group":{{"id":"{gid}","version":1,"admin":"{me}","members":[{{"id":"{me}","mailbox_id":"{}"}}],"invited":[]}}}}"#,
        "d".repeat(64)
    );
    let created = engine.on_http(req, 200, answer.into_bytes(), NOW);
    assert!(created.contains(&Effect::GroupsChanged));
    assert!(created.iter().any(|e| matches!(
        e,
        Effect::ActionDone {
            action: Action::GroupCreate,
            ask
        } if *ask != 0
    )));

    let groups = engine.groups();
    assert_eq!(groups.len(), 1);
    let group = &groups[0];
    assert_eq!(group.id, gid);
    assert_eq!(group.name.as_deref(), Some("Friends"));
    assert_eq!(group.admin.as_deref(), Some(me.as_str()));
    assert_eq!(group.members.len(), 1);
    assert!(group.members[0].me && group.members[0].id == me);
    assert!(!group.left && !group.frozen && group.invited.is_empty());

    // A message to it comes back as a message of that group.
    let sent = engine
        .send_group_text(gid.clone(), "hello".into(), NOW)
        .unwrap();
    let message = sent
        .iter()
        .find_map(|e| match e {
            Effect::MessageAdded { message } => Some(message.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(message.group.as_deref(), Some(gid.as_str()));
    assert_eq!(message.peer, me);
    assert!(message.outgoing);
    assert_eq!(message.text, "hello");
    assert_eq!((message.delivered, message.recipients), (0, 0));
    let history = engine.group_history(gid.clone(), None, 5).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].msg_id, message.msg_id);
    assert_eq!(history[0].group.as_deref(), Some(gid.as_str()));
    assert_eq!(engine.history(me, None, 5).unwrap(), vec![]);
    // A file it is sent from the disk is one of its messages too.
    let clip = OnDisk::holding("group", &[5; 3000]);
    let sent = engine
        .send_group_file(gid.clone(), clip.file(Vec::new()), NOW)
        .unwrap();
    // Sealed: its length, the padding, a header and a tag.
    assert_eq!(attached(&sent), Some(3133));
    // Handed over whole, it is sealed to the same length.
    let whole = engine
        .send_group_file(gid.clone(), clip.file(vec![5; 3000]), NOW)
        .unwrap();
    assert_eq!(attached(&whole), Some(3133));
    assert!(
        engine
            .send_group_file("no such group".into(), clip.file(vec![5; 3000]), NOW)
            .is_err(),
        "nor is one for a group this user is not in"
    );
    assert!(
        engine
            .send_group_file(gid.clone(), clip.gone().file(Vec::new()), NOW)
            .is_err(),
        "a file that is not there is not sent"
    );
    assert_eq!(engine.group_history(gid.clone(), None, 5).unwrap().len(), 3);
    engine.mark_group_read(gid).unwrap();
}

/// A file under the temporary directory, removed when the test is done.
struct OnDisk(std::path::PathBuf);

impl OnDisk {
    fn holding(name: &str, content: &[u8]) -> Self {
        let at = std::env::temp_dir().join(format!("binding-{}-{name}", std::process::id()));
        std::fs::write(&at, content).unwrap();
        OnDisk(at)
    }
    /// The same place, with no file there.
    fn gone(&self) -> Self {
        OnDisk(self.0.with_extension("gone"))
    }
    /// A video to send: `content` given, or left on the disk.
    fn file(&self, content: Vec<u8>) -> OutgoingFile {
        OutgoingFile {
            kind: MediaKind::Video,
            path: content
                .is_empty()
                .then(|| self.0.to_str().unwrap().to_owned()),
            content,
            preview: vec![],
            width: 10,
            height: 10,
            duration_ms: 1000,
            name: String::new(),
        }
    }
}

impl Drop for OnDisk {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// How long the sealed file of the message these effects add is.
fn attached(effects: &[Effect]) -> Option<u64> {
    effects.iter().find_map(|e| match e {
        Effect::MessageAdded { message } => match &message.attachment {
            Some(Attachment::Media { summary }) => Some(summary.blob_len),
            _ => None,
        },
        _ => None,
    })
}

#[test]
fn a_file_that_names_its_place_on_the_disk_is_read_from_there() {
    let blobs = Arc::new(Blobs(MemoryStore::default()));
    let engine = Engine::new(
        config(),
        Arc::new(Vault(SoftwareVault::default())),
        blobs.clone(),
    )
    .unwrap();
    engine.create_identity(NOW).unwrap();
    let friend = befriend(&engine);

    // The same video, handed over whole and left on the disk: two messages
    // whose sealed files are as long as each other, both kept.
    let content: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let clip = OnDisk::holding("friend", &content);
    let whole = engine
        .send_file(friend.clone(), clip.file(content.clone()), NOW)
        .unwrap();
    let from_disk = engine
        .send_file(friend.clone(), clip.file(Vec::new()), NOW)
        .unwrap();
    let sealed = attached(&whole).unwrap();
    assert!(sealed > 200_000);
    assert_eq!(attached(&from_disk), Some(sealed));
    let kept: Vec<usize> = blobs
        .list("media/".into())
        .into_iter()
        .map(|key| blobs.get(key).unwrap().len())
        .collect();
    assert_eq!(kept, vec![sealed as usize; 2]);

    // A file that is not there is an error, and no message.
    assert!(
        engine
            .send_file(friend.clone(), clip.gone().file(Vec::new()), NOW)
            .is_err()
    );
    assert_eq!(engine.history(friend, None, 10).unwrap().len(), 2);
}

#[test]
fn a_failure_is_worded_and_a_report_is_sorted_by_the_core() {
    // One table for every app: a code reads by what the action was on, and
    // one nobody wrote words for is never shown as it came.
    assert_eq!(
        failure_words(Action::Invite, 404, "USER_NOT_FOUND".into()),
        "No account with that username."
    );
    assert_eq!(
        failure_words(Action::GroupAccept, 404, "NOT_FOUND".into()),
        "That group is no longer there."
    );
    assert_eq!(
        failure_words(Action::Report, 400, "INVALID_FIELD".into()),
        "That couldn't be done. Try again."
    );
    assert_eq!(no_answer_words(), "The server didn't answer. Try again.");

    let categories = report_categories();
    assert_eq!(
        categories.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["harassment", "spam", "sexual", "violence", "csae", "other"]
    );
    assert_eq!(categories[4].label, "child sexual abuse or exploitation");
}

#[test]
fn a_username_is_judged_by_the_cores_rule() {
    assert_eq!(hqchat_ffi::username_sanitized(" a-l_1 ".into()), "al_1");
    assert_eq!(hqchat_ffi::username_rejection("alice".into()), None);
    assert!(hqchat_ffi::username_rejection("Admin".into()).is_some());
    assert!(hqchat_ffi::username_hint().contains("letters"));
}
