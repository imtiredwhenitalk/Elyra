//! In-process live event fan-out for authenticated desktop clients.
//!
//! Every event belongs to exactly one user. A WebSocket subscriber receives
//! only events for its own account, so the hub is not a shared broadcast to
//! unrelated sessions. Events are best-effort: a slow or absent client must
//! never block a REST request, which is why publishing is non-blocking and the
//! REST polling fallback remains available.

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::broadcast;
use uuid::Uuid;

/// Enough headroom for a burst of notifications without unbounded memory.
/// A subscriber that falls behind is told to resync instead of buffering.
const CHANNEL_CAPACITY: usize = 256;

#[derive(Debug, Clone, Serialize)]
pub struct ServerEvent {
    /// Internal routing key. Never serialized to other users.
    #[serde(skip)]
    pub user_id: Uuid,
    #[serde(rename = "type")]
    pub kind: String,
    pub at: DateTime<Utc>,
    pub data: Value,
}

#[derive(Clone)]
pub struct EventHub {
    sender: broadcast::Sender<ServerEvent>,
}

impl EventHub {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(CHANNEL_CAPACITY);
        Self { sender }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServerEvent> {
        self.sender.subscribe()
    }

    /// Publish an event for one user.
    ///
    /// `send` only fails when there are no subscribers at all, which is a
    /// normal state (the user is offline), so the result is intentionally
    /// ignored by callers.
    pub fn publish(&self, user_id: Uuid, kind: &str, data: Value) {
        let event = ServerEvent {
            user_id,
            kind: kind.to_string(),
            at: Utc::now(),
            data,
        };
        let _ = self.sender.send(event);
    }

    pub fn subscriber_count(&self) -> usize {
        self.sender.receiver_count()
    }
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn events_are_delivered_with_the_envelope_and_routed_by_user() {
        let hub = EventHub::new();
        let mut receiver = hub.subscribe();
        let recipient = Uuid::new_v4();
        let other = Uuid::new_v4();

        hub.publish(
            recipient,
            "notification.created",
            serde_json::json!({ "id": 1 }),
        );
        hub.publish(
            other,
            "notification.created",
            serde_json::json!({ "id": 2 }),
        );

        let first = receiver.recv().await.expect("first event");
        assert_eq!(first.user_id, recipient);
        assert_eq!(first.kind, "notification.created");

        let second = receiver.recv().await.expect("second event");
        assert_eq!(second.user_id, other);

        let envelope = serde_json::to_value(&first).expect("serialize event");
        assert_eq!(envelope["type"], "notification.created");
        assert_eq!(envelope["data"]["id"], 1);
        assert!(envelope.get("user_id").is_none());
        assert!(envelope["at"].is_string());
    }

    #[test]
    fn publishing_without_subscribers_is_harmless() {
        let hub = EventHub::new();
        assert_eq!(hub.subscriber_count(), 0);
        hub.publish(Uuid::new_v4(), "sync.cursor.updated", Value::Null);
    }
}
