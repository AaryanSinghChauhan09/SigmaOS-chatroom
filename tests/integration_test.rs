// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-chatroom (AAA pattern).

use sigmaos_chatroom::{
    ChatError, ChatMessage, ChatRoom, ChatUser, MessagePayload, PresenceStatus,
};
use std::path::PathBuf;

fn user(nick: &str) -> ChatUser {
    ChatUser::new(nick, "192.168.1.10:9000").unwrap()
}

fn tmp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sigmaos-chatroom-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn nickname_length_boundary_is_enforced() {
    // Arrange & Act
    let ok = ChatUser::new("a".repeat(32), "addr");
    let too_long = ChatUser::new("a".repeat(33), "addr");
    let empty = ChatUser::new("   ", "addr");

    // Assert
    assert!(ok.is_ok());
    assert!(matches!(too_long, Err(ChatError::InvalidNickname(_))));
    assert!(matches!(empty, Err(ChatError::InvalidNickname(_))));
}

#[test]
fn non_member_cannot_post() {
    // Arrange
    let mut room = ChatRoom::new("lobby");
    room.join(user("alice")).unwrap();

    // Act
    let err = room.post_message("mallory", "intruder");

    // Assert
    assert_eq!(err, Err(ChatError::UserNotFound("mallory".into())));
}

#[test]
fn oversized_message_is_rejected_before_join_check_passes() {
    // Arrange
    let mut room = ChatRoom::new("lobby");
    room.join(user("alice")).unwrap();

    // Act
    let err = room.post_message("alice", &"x".repeat(4097));

    // Assert
    assert_eq!(err, Err(ChatError::MessageTooLarge(4097)));
    assert!(room.history().is_empty());
}

#[test]
fn message_ids_increment_monotonically() {
    // Arrange
    let mut room = ChatRoom::new("general");
    room.join(user("bob")).unwrap();

    // Act
    let ids: Vec<u64> = (0..5)
        .map(|_| room.post_message("bob", "ping").unwrap())
        .collect();

    // Assert
    assert_eq!(ids, vec![1, 2, 3, 4, 5]);
}

#[test]
fn history_is_bounded_to_max_capacity() {
    // Arrange
    let mut room = ChatRoom::new("busy");
    room.join(user("carol")).unwrap();

    // Act: post more than the 100-message history capacity
    for _ in 0..120 {
        room.post_message("carol", "msg").unwrap();
    }

    // Assert
    assert_eq!(room.history().len(), 100);
    // Oldest retained message should be id 21 (120 - 100 + 1)
    assert_eq!(room.history()[0].id, 21);
    assert_eq!(room.history()[99].id, 120);
}

#[test]
fn save_and_load_roundtrip_preserves_members_and_history() {
    // Arrange
    let mut room = ChatRoom::new("persisted");
    room.topic = "sigmaos dev".into();
    room.join(user("dave")).unwrap();
    room.post_message("dave", "persist me").unwrap();
    let path = tmp_path("room.json");

    // Act
    room.save_to(&path).unwrap();
    let loaded = ChatRoom::load_from(&path).unwrap();

    // Assert
    assert_eq!(loaded.name, "persisted");
    assert_eq!(loaded.topic, "sigmaos dev");
    assert!(loaded.members.contains_key("dave"));
    assert_eq!(loaded.history().len(), 1);
}

#[test]
fn load_from_missing_file_is_io_error() {
    // Arrange
    let path = tmp_path("missing-room.json");
    let _ = std::fs::remove_file(&path);

    // Act
    let err = ChatRoom::load_from(&path).unwrap_err();

    // Assert
    assert!(matches!(err, ChatError::Io(_)));
}

#[test]
fn message_payload_variants_serialize() {
    // Arrange
    let msg = ChatMessage {
        id: 7,
        sender: "erin".into(),
        payload: MessagePayload::FileAnnouncement {
            filename: "photo.png".into(),
            size_bytes: 2048,
        },
        timestamp_epoch_sec: 0,
    };

    // Act
    let json = serde_json::to_string(&msg).unwrap();
    let back: ChatMessage = serde_json::from_str(&json).unwrap();

    // Assert
    assert_eq!(back, msg);
}

#[test]
fn user_status_defaults_to_online_and_is_mutable() {
    // Arrange
    let mut u = user("frank");
    assert_eq!(u.status, PresenceStatus::Online);

    // Act
    u.status = PresenceStatus::Away;

    // Assert
    assert_eq!(u.status, PresenceStatus::Away);
}

#[test]
fn rejoin_after_leave_is_allowed() {
    // Arrange
    let mut room = ChatRoom::new("lounge");
    room.join(user("gina")).unwrap();
    room.leave("gina");

    // Act
    room.join(user("gina")).unwrap();

    // Assert
    assert_eq!(room.members.len(), 1);
}
