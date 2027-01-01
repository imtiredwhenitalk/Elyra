use super::{client, parse_response, require_session};
use crate::{platform::storage, vault::crypto};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;
use uuid::Uuid;

fn encrypted_request(
    from: &str,
    to: &str,
    subject: &str,
    body: &str,
    seal: impl FnOnce(String) -> Result<String, String>,
) -> Result<Value, String> {
    if subject.trim().is_empty()
        || subject.len() > 200
        || body.trim().is_empty()
        || body.len() > 100_000
    {
        return Err("Enter a subject and message within the mail limits.".into());
    }
    let payload =
        json!({"format":"elyra.hosted.v1","from":from,"to":to,"subject":subject,"body":body});
    let envelope = seal(payload.to_string())?;
    if envelope.len() > 100_000 {
        return Err("Encrypted message exceeds 100,000 bytes. Shorten the message.".into());
    }
    Ok(json!({"from":from,"to":to, "envelope":envelope}))
}

fn read_payload(text: &str, from: &str, to: &str) -> Result<Value, String> {
    let data: Value = serde_json::from_str(text).map_err(|_| "Invalid encrypted message")?;
    if data["format"] != "elyra.hosted.v1"
        || data["from"] != from
        || data["to"] != to
        || !data["subject"].is_string()
        || !data["body"].is_string()
    {
        return Err("Message does not match the expected sender or recipient.".into());
    }
    Ok(json!({"subject": data["subject"], "body": data["body"]}))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkspaceRequest {
    Mailboxes,
    MailAdmin,
    Reserve {
        mailbox: Uuid,
        username: String,
    },
    Plan {
        mailbox: Uuid,
        plan: String,
    },
    Inbox {
        mailbox: Uuid,
        before: Option<String>,
    },
    OpenEncrypted {
        from: String,
        to: String,
        envelope: String,
    },
    SendEncrypted {
        mailbox: Uuid,
        from: String,
        to: String,
        subject: String,
        body: String,
    },
    Send {
        mailbox: Uuid,
        to: String,
        subject: String,
        body: String,
    },
    DeleteMessage {
        mailbox: Uuid,
        message: String,
    },
    List,
    Create {
        name: String,
    },
    Members {
        org: Uuid,
    },
    Invite {
        org: Uuid,
        user: Uuid,
        role: String,
    },
    Accept {
        org: Uuid,
    },
    ChangeRole {
        org: Uuid,
        user: Uuid,
        role: String,
    },
    Remove {
        org: Uuid,
        user: Uuid,
    },
}

#[tauri::command(async)]
pub fn cloud_workspace(app: AppHandle, request: WorkspaceRequest) -> Result<Value, String> {
    let session = require_session(&app)?;
    let base = format!("{}/v1", session.api_origin);
    let client = client()?;
    let req = match request {
        WorkspaceRequest::Mailboxes => client.get(format!("{base}/mailboxes")),
        WorkspaceRequest::MailAdmin => client.get(format!("{base}/mail-admin")),
        WorkspaceRequest::Reserve { mailbox, username } => client
            .put(format!("{base}/mailboxes/{mailbox}/address"))
            .json(&json!({"username": username})),
        WorkspaceRequest::Plan { mailbox, plan } => client
            .put(format!("{base}/mail-admin/{mailbox}/plan"))
            .json(&json!({"plan": plan})),
        WorkspaceRequest::Inbox { mailbox, before } => client
            .get(format!("{base}/mailboxes/{mailbox}/messages"))
            .query(&[("before", before)]),
        WorkspaceRequest::SendEncrypted {
            mailbox,
            from,
            to,
            subject,
            body,
        } => {
            let to = to.trim().to_ascii_lowercase();
            let db = storage::connection(&app)?;
            let contact:i64 = db.query_row(
                "SELECT id FROM crypto_contacts WHERE email=?1 AND trust_state='verified' AND encryption_public_key IS NOT NULL",
                [&to], |row| row.get(0)
            ).map_err(|_| "Import and verify both contact keys for this address in Elyra Shield. Nothing was sent.")?;
            let wire = encrypted_request(&from, &to, &subject, &body, |payload| {
                crypto::seal_message_envelope(app, contact, payload)
            })?;
            client
                .post(format!("{base}/mailboxes/{mailbox}/encrypted"))
                .json(&wire)
        }
        WorkspaceRequest::OpenEncrypted { from, to, envelope } => {
            let parsed = elyra_crypto::MessageEnvelope::from_json(&envelope)
                .map_err(|_| "Invalid encrypted envelope")?;
            let db = storage::connection(&app)?;
            db.query_row("SELECT 1 FROM crypto_contacts WHERE email=?1 AND fingerprint=?2 AND trust_state='verified'",
                [&from,&parsed.sender_identity_key_id], |_| Ok(()))
                .map_err(|_| "Verify the sender's identity key for this address in Elyra Shield.")?;
            let text = crypto::open_message_envelope(app, envelope)?;
            return read_payload(&text, &from, &to);
        }
        WorkspaceRequest::Send {
            mailbox,
            to,
            subject,
            body,
        } => client
            .post(format!("{base}/mailboxes/{mailbox}/send"))
            .json(&json!({"to":to,"subject":subject,"body":body})),
        WorkspaceRequest::DeleteMessage { mailbox, message } => {
            let id = message.parse::<i64>().map_err(|_| "Invalid message ID")?;
            client.delete(format!("{base}/mailboxes/{mailbox}/messages/{id}"))
        }
        WorkspaceRequest::List => client.get(format!("{base}/workspaces")),
        WorkspaceRequest::Create { name } => client
            .post(format!("{base}/organizations"))
            .json(&json!({"name":name})),
        WorkspaceRequest::Members { org } => {
            client.get(format!("{base}/organizations/{org}/members"))
        }
        WorkspaceRequest::Invite { org, user, role } => client
            .post(format!("{base}/organizations/{org}/members"))
            .json(&json!({"user_id":user,"role":role})),
        WorkspaceRequest::Accept { org } => {
            client.post(format!("{base}/organizations/{org}/accept"))
        }
        WorkspaceRequest::ChangeRole { org, user, role } => client
            .patch(format!("{base}/organizations/{org}/members/{user}"))
            .json(&json!({"role":role})),
        WorkspaceRequest::Remove { org, user } => {
            client.delete(format!("{base}/organizations/{org}/members/{user}"))
        }
    };
    let response = req
        .bearer_auth(&session.access_token)
        .send()
        .map_err(|_| "Cannot reach the workspace server".to_string())?;
    parse_response(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosted_mail_round_trip() {
        use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
        let sender = ed25519_dalek::SigningKey::generate(&mut rand::rngs::OsRng);
        let recipient = elyra_crypto::X25519KeyPair::generate();
        let from = "alice@elyra.test";
        let to = "bob@elyra.test";
        let wire = encrypted_request(
            from,
            to,
            "Закрита тема",
            "Привіт 👋",
            |text| {
                let envelope = elyra_crypto::seal_message_envelope(
                    "sender",
                    &B64.encode(sender.to_bytes()),
                    &[elyra_crypto::RecipientPublicKey {
                        key_id: "recipient".into(),
                        public_key: recipient.public_key_base64(),
                    }],
                    text.as_bytes(),
                )
                .unwrap();
                Ok(envelope.to_json().unwrap())
            },
        )
        .unwrap();
        assert!(!wire.to_string().contains("Закрита тема"));
        assert!(!wire.to_string().contains("Привіт"));
        let envelope =
            elyra_crypto::MessageEnvelope::from_json(wire["envelope"].as_str().unwrap()).unwrap();
        let opened = elyra_crypto::open_message_envelope(
            &envelope,
            "recipient",
            &recipient.private_key_base64(),
            &B64.encode(sender.verifying_key().to_bytes()),
        )
        .unwrap();
        let data = read_payload(std::str::from_utf8(&opened).unwrap(), from, to).unwrap();
        assert_eq!(data, json!({"subject":"Закрита тема","body":"Привіт 👋"}));
        assert!(encrypted_request(from, to, "a", "b", |_| Err("locked".into())).is_err());
    }
    #[test]
    fn only_typed_workspace_requests_are_allowed() {
        assert!(serde_json::from_value::<WorkspaceRequest>(
            json!({"action":"members","org":"not-a-uuid"})
        )
        .is_err());
        assert!(serde_json::from_value::<WorkspaceRequest>(
            json!({"action":"create","name":"Studio","owner_id":"other"})
        )
        .is_err());
        assert!(serde_json::from_value::<WorkspaceRequest>(json!({"action":"list"})).is_ok());
    }
}
