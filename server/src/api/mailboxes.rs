//! Hosted mail is distinct from IMAP caches and from the account login email.
use super::{
    authenticated_user, is_unique_violation, limit_mail, validate_mail_input, ApiError, AppState,
    MailInput,
};
use crate::database::Database;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    middleware,
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;
use std::{env, io::Read, sync::Arc};
use uuid::Uuid;

type Response = Result<Json<Value>, ApiError>;
const SEALED_SUBJECT: &str = "[Elyra E2EE v1]";
const RESERVED: &[&str] = &[
    "admin",
    "administrator",
    "abuse",
    "postmaster",
    "root",
    "security",
    "support",
    "info",
    "help",
    "billing",
    "noreply",
    "no-reply",
    "mailer-daemon",
    "webmaster",
    "hostmaster",
    "elyra",
    "system",
    "contact",
    "sales",
    "privacy",
    "dmarc",
];

pub(super) fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/mailboxes", get(list))
        .route("/v1/mailboxes/:id/address", put(reserve))
        .route("/v1/mailboxes/:id/messages", get(messages))
        .route("/v1/mailboxes/:id/messages/:message", delete(remove))
        .route(
            "/v1/mailboxes/:id/encrypted",
            post(send_encrypted).layer(middleware::from_fn_with_state(state.clone(), limit_mail)),
        )
        .route(
            "/v1/mailboxes/:id/send",
            post(send).layer(middleware::from_fn_with_state(state, limit_mail)),
        )
        .route("/v1/mail-admin", get(admin))
        .route("/v1/mail-admin/:id/plan", put(assign))
}

fn domain() -> String {
    env::var("ELYRA_MAIL_DOMAIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "elyra.test".into())
        .trim()
        .to_ascii_lowercase()
}
pub(crate) fn validate_domain() -> Result<(), String> {
    let d = domain();
    if d.len() > 253
        || !d.contains('.')
        || !d
            .rsplit('.')
            .next()
            .unwrap_or("")
            .bytes()
            .any(|b| b.is_ascii_alphabetic())
        || d.split('.').any(|l| {
            l.is_empty()
                || l.len() > 63
                || l.starts_with('-')
                || l.ends_with('-')
                || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err("Invalid ELYRA_MAIL_DOMAIN".into());
    }
    Ok(())
}
pub(super) fn is_local(address: &str) -> bool {
    address
        .trim()
        .rsplit_once('@')
        .is_some_and(|(_, d)| d.eq_ignore_ascii_case(&domain()))
}
fn local_name(value: &str) -> Result<String, ApiError> {
    let name = value.trim().to_ascii_lowercase();
    if !(3..=32).contains(&name.len())
        || !name.as_bytes()[0].is_ascii_lowercase()
        || !name.as_bytes()[name.len() - 1].is_ascii_alphanumeric()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        || name.starts_with("mb-")
        || RESERVED.contains(&name.as_str())
    {
        return Err(ApiError::BadRequest("Reserved or invalid username. Use 3–32 letters, digits, hyphens or underscores, starting with a letter.".into()));
    }
    Ok(name)
}
#[derive(FromRow)]
struct BoxInfo {
    id: Uuid,
    organization_id: Option<Uuid>,
    user_id: Option<Uuid>,
    handle: Option<String>,
    plan: String,
    used_bytes: i64,
    quota_bytes: i64,
    role: String,
    name: String,
}
impl BoxInfo {
    fn address(&self) -> String {
        format!(
            "{}@{}",
            self.handle
                .clone()
                .unwrap_or_else(|| format!("mb-{}", self.id.simple())),
            domain()
        )
    }
    fn view(&self) -> Value {
        json!({"id":self.id,"name":self.name,"user_id":self.user_id,"organization_id":self.organization_id,
         "address":self.address(),"reserved":self.handle.is_some(),"role":self.role,
         "plan":self.plan,"used_bytes":self.used_bytes,"quota_bytes":self.quota_bytes})
    }
}

// Operators get storage metadata only. API operations on contents always use the actor's membership.
async fn boxes(
    db: &Database,
    actor: Uuid,
    id: Option<Uuid>,
    operator: bool,
) -> Result<Vec<BoxInfo>, ApiError> {
    sqlx::query_as("SELECT b.id,b.user_id,b.organization_id,b.handle,b.plan,b.used_bytes,p.quota_bytes,
            coalesce(u.display_name,o.name) AS name,
            CASE WHEN b.user_id=$1 OR o.owner_id=$1 THEN 'owner' ELSE coalesce(m.role,'operator') END AS role
        FROM hosted_mailboxes b JOIN mailbox_plans p ON p.code=b.plan
        LEFT JOIN users u ON u.id=b.user_id
        LEFT JOIN organizations o ON o.id=b.organization_id
        LEFT JOIN organization_members m ON m.organization_id=o.id AND m.user_id=$1 AND m.accepted_at IS NOT NULL
        WHERE ($2::uuid IS NULL OR b.id=$2) AND ($3 OR b.user_id=$1 OR o.owner_id=$1 OR m.user_id=$1)
        ORDER BY b.corporate,b.id")
        .bind(actor).bind(id).bind(operator).fetch_all(&db.0).await.map_err(ApiError::Database)
}
async fn access(s: &AppState, actor: Uuid, id: Uuid) -> Result<BoxInfo, ApiError> {
    boxes(&s.database, actor, Some(id), false)
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}
fn operator(actor: Uuid) -> bool {
    env::var("ELYRA_MAIL_ADMIN_ID")
        .ok()
        .and_then(|v| v.parse::<Uuid>().ok())
        == Some(actor)
}
async fn catalog(s: &AppState, actor: Uuid, all: bool) -> Response {
    if all && !operator(actor) {
        return Err(ApiError::NotFound);
    }
    let rows = boxes(&s.database, actor, None, all).await?;
    let plans = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(p) FROM mailbox_plans p ORDER BY quota_bytes",
    )
    .fetch_all(&s.database.0)
    .await
    .map_err(ApiError::Database)?;
    Ok(Json(
        json!({"domain":domain(),"admin":operator(actor),"plans":plans,"mailboxes":rows.iter().map(BoxInfo::view).collect::<Vec<_>>()}),
    ))
}
async fn list(State(s): State<Arc<AppState>>, h: HeaderMap) -> Response {
    catalog(&s, authenticated_user(&s, &h)?, false).await
}
async fn admin(State(s): State<Arc<AppState>>, h: HeaderMap) -> Response {
    catalog(&s, authenticated_user(&s, &h)?, true).await
}
#[derive(Deserialize)]
struct Reservation {
    username: String,
}
async fn reserve(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<Reservation>,
) -> Response {
    let actor = authenticated_user(&s, &h)?;
    let mailbox = access(&s, actor, id).await?;
    if mailbox.role != "owner" {
        return Err(ApiError::NotFound);
    }
    let handle = local_name(&input.username)?;
    let result = sqlx::query(
        "UPDATE hosted_mailboxes SET handle=$1 WHERE id=$2 AND (handle IS NULL OR handle=$1)",
    )
    .bind(&handle)
    .bind(id)
    .execute(&s.database.0)
    .await;
    match result {
        Ok(done) if done.rows_affected() == 1 => {
            Ok(Json(json!({"address":format!("{handle}@{}",domain())})))
        }
        Err(e) if !is_unique_violation(&e) => Err(ApiError::Database(e)),
        _ => Err(ApiError::Conflict(
            "Address unavailable or already assigned".into(),
        )),
    }
}
#[derive(Deserialize)]
struct Plan {
    plan: String,
}
async fn assign(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<Plan>,
) -> Result<StatusCode, ApiError> {
    if !operator(authenticated_user(&s, &h)?) {
        return Err(ApiError::NotFound);
    }
    let result = sqlx::query(
        "UPDATE hosted_mailboxes b SET plan=p.code FROM mailbox_plans p
         WHERE b.id=$1 AND p.code=$2 AND b.corporate=p.corporate AND b.used_bytes<=p.quota_bytes",
    )
    .bind(id)
    .bind(input.plan)
    .execute(&s.database.0)
    .await
    .map_err(ApiError::Database)?;
    if result.rows_affected() != 1 {
        return Err(ApiError::Conflict(
            "Plan unavailable or storage exceeds the new limit".into(),
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Page {
    before: Option<i64>,
}
async fn messages(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(page): Query<Page>,
) -> Response {
    access(&s, authenticated_user(&s, &h)?, id).await?;
    let rows = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(m) || jsonb_build_object('id',id::text)
        FROM hosted_messages m WHERE mailbox_id=$1 AND id<$2 ORDER BY id DESC LIMIT 25",
    )
    .bind(id)
    .bind(page.before.unwrap_or(i64::MAX))
    .fetch_all(&s.database.0)
    .await
    .map_err(ApiError::Database)?;
    Ok(Json(json!(rows)))
}
async fn remove(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path((id, message)): Path<(Uuid, i64)>,
) -> Result<StatusCode, ApiError> {
    let mailbox = access(&s, authenticated_user(&s, &h)?, id).await?;
    if mailbox.role == "member" {
        return Err(ApiError::NotFound);
    }
    let mut tx = s.database.0.begin().await.map_err(ApiError::Database)?;
    let bytes = sqlx::query_scalar::<_, i64>(
        "DELETE FROM hosted_messages WHERE mailbox_id=$1 AND id=$2 RETURNING size_bytes",
    )
    .bind(id)
    .bind(message)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::Database)?
    .ok_or(ApiError::NotFound)?;
    sqlx::query("UPDATE hosted_mailboxes SET used_bytes=used_bytes-$2 WHERE id=$1")
        .bind(id)
        .bind(bytes)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::Database)?;
    tx.commit().await.map_err(ApiError::Database)?;
    Ok(StatusCode::NO_CONTENT)
}

// Both the authenticated API and the MTA pipe use the same transaction.
// Lock the mailbox before reading its plan, including during concurrent downgrades.
async fn deliver(
    db: &Database,
    sender: &str,
    input: &MailInput,
    source: &str,
) -> Result<Option<Uuid>, ApiError> {
    validate_mail_input(input)?;
    if !is_local(&input.to) {
        return Err(ApiError::NotFound);
    }
    let to = input.to.trim().to_ascii_lowercase();
    let local = to.split_once('@').ok_or(ApiError::NotFound)?.0;
    let generated = local
        .strip_prefix("mb-")
        .and_then(|id| Uuid::parse_str(id).ok())
        .filter(|id| format!("mb-{}", id.simple()) == local);
    let mut tx = db.0.begin().await.map_err(ApiError::Database)?;
    let (id,plan,used,user):(Uuid,String,i64,Option<Uuid>)=sqlx::query_as(
        "SELECT id,plan,used_bytes,user_id FROM hosted_mailboxes WHERE handle=$1 OR id=$2 FOR UPDATE")
        .bind(local).bind(generated).fetch_optional(&mut *tx).await.map_err(ApiError::Database)?.ok_or(ApiError::NotFound)?;
    if input.subject == SEALED_SUBJECT && (user.is_none() || source != "internal") {
        return Err(ApiError::BadRequest(
            "E2EE requires a personal Elyra mailbox".into(),
        ));
    }
    let quota: i64 =
        sqlx::query_scalar("SELECT quota_bytes FROM mailbox_plans WHERE code=$1 FOR SHARE")
            .bind(plan)
            .fetch_one(&mut *tx)
            .await
            .map_err(ApiError::Database)?;
    let bytes: i64 = sqlx::query_scalar(
        "INSERT INTO hosted_messages(mailbox_id,sender,recipient,subject,body,source)
        VALUES($1,$2,$3,$4,$5,$6) RETURNING size_bytes",
    )
    .bind(id)
    .bind(sender)
    .bind(to)
    .bind(input.subject.trim())
    .bind(&input.body)
    .bind(source)
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::Database)?;
    if bytes > quota - used {
        return Err(ApiError::Conflict("Mailbox storage quota exceeded".into()));
    }
    sqlx::query("UPDATE hosted_mailboxes SET used_bytes=used_bytes+$2 WHERE id=$1")
        .bind(id)
        .bind(bytes)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::Database)?;
    tx.commit().await.map_err(ApiError::Database)?;
    Ok(user)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EncryptedInput {
    from: String,
    to: String,
    envelope: String,
}

async fn send_encrypted(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<EncryptedInput>,
) -> Response {
    let actor = authenticated_user(&s, &h)?;
    let mailbox = access(&s, actor, id).await?;
    if mailbox.user_id != Some(actor) || mailbox.address() != input.from || !is_local(&input.to) {
        return Err(ApiError::BadRequest(
            "Refresh your personal mailbox and choose a local recipient".into(),
        ));
    }
    let envelope: Value = serde_json::from_str(&input.envelope)
        .map_err(|_| ApiError::BadRequest("Invalid envelope".into()))?;
    if envelope["payloadCiphertext"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        return Err(ApiError::BadRequest("Encrypted payload required".into()));
    }
    send_from(
        &s,
        actor,
        &mailbox,
        MailInput {
            to: input.to,
            subject: SEALED_SUBJECT.into(),
            body: input.envelope,
        },
    )
    .await
}

async fn send(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<MailInput>,
) -> Response {
    let actor = authenticated_user(&s, &h)?;
    let mailbox = access(&s, actor, id).await?;
    if mailbox.role == "member" {
        return Err(ApiError::NotFound);
    }
    if input.subject.trim() == SEALED_SUBJECT {
        return Err(ApiError::BadRequest("Reserved subject".into()));
    }
    send_from(&s, actor, &mailbox, input).await
}
pub(super) async fn send_personal(s: &AppState, actor: Uuid, input: MailInput) -> Response {
    if input.subject.trim() == SEALED_SUBJECT {
        return Err(ApiError::BadRequest("Reserved subject".into()));
    }
    let mailbox = boxes(&s.database, actor, None, false)
        .await?
        .into_iter()
        .find(|m| m.user_id == Some(actor))
        .ok_or(ApiError::NotFound)?;
    send_from(s, actor, &mailbox, input).await
}
async fn send_from(s: &AppState, actor: Uuid, mailbox: &BoxInfo, input: MailInput) -> Response {
    validate_mail_input(&input)?;
    let sender = mailbox.address();
    if input.subject == SEALED_SUBJECT && (mailbox.user_id.is_none() || !is_local(&input.to)) {
        return Err(ApiError::BadRequest(
            "E2EE requires two personal Elyra mailboxes".into(),
        ));
    }
    if is_local(&input.to) {
        if let Some(user) = deliver(&s.database, &sender, &input, "internal").await? {
            s.events
                .publish(user, "mail.received", json!({"source":"hosted"}));
        }
    } else {
        if domain().ends_with(".test") {
            return Err(ApiError::BadRequest(
                "Test mailboxes only support local delivery".into(),
            ));
        }
        s.mail
            .send(
                &input.to,
                &input.subject,
                &input.body,
                Some((sender, mailbox.name.clone())),
            )
            .await
            .map_err(ApiError::Mail)?;
    }
    s.events
        .publish(actor, "mail.sent", json!({"status":"sent","to":input.to}));
    Ok(Json(json!({"status":"sent"})))
}

// Trusted local MTA interface. Recipient comes from the envelope, never a To header.
// Return sysexits-compatible codes and never print message contents.
pub(crate) async fn receive(db: &Database, recipient: String) -> i32 {
    let mut raw = Vec::new();
    if std::io::stdin().take(524289).read_to_end(&mut raw).is_err() {
        return 75;
    }
    if raw.len() > 524288 {
        return 65;
    }
    let Some(msg) = mail_parser::MessageParser::default().parse(&raw) else {
        return 65;
    };
    if msg.attachments().next().is_some() || msg.text_body().next().is_none() {
        return 65;
    }
    let Some(sender) = msg.from().and_then(|a| a.first()).and_then(|a| a.address()) else {
        return 65;
    };
    if sender.parse::<lettre::Address>().is_err() {
        return 65;
    }
    let input = MailInput {
        to: recipient,
        subject: msg.subject().unwrap_or("(no subject)").to_string(),
        body: msg.body_text(0).unwrap_or_default().into_owned(),
    };
    if input.subject.trim() == SEALED_SUBJECT {
        return 65;
    }
    match deliver(db, sender, &input, "mta").await {
        Ok(_) => 0,
        Err(ApiError::NotFound) => 67,
        Err(ApiError::BadRequest(_)) => 65,
        Err(_) => 75,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn encrypted_mail_survives_storage_and_opens_on_recipient() {
        use crate::api::tests::{auth_header, cleanup_user, test_state};
        use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
        let Some(s) = test_state().await else { return };
        let mut users = Vec::new();
        for name in ["Alice", "Bob"] {
            let user = s
                .users
                .create(&format!("{}@example.test", Uuid::new_v4()), name, "fixture")
                .await
                .unwrap();
            let mailbox = boxes(&s.database, user.id, None, false)
                .await
                .unwrap()
                .pop()
                .unwrap();
            users.push((
                user.id,
                mailbox,
                auth_header(&s.auth.issue(user.id).unwrap().0),
            ));
        }
        let (_, alice, sender) = &users[0];
        let (_, bob, receiver) = &users[1];
        let signing = ed25519_dalek::SigningKey::generate(&mut rand::rngs::OsRng);
        let key = elyra_crypto::X25519KeyPair::generate();
        let payload = json!({"format":"elyra.hosted.v1","from":alice.address(),"to":bob.address(),"subject":"Закрита тема","body":"Лише для Боба"});
        let sealed = elyra_crypto::seal_message_envelope(
            "sender",
            &B64.encode(signing.to_bytes()),
            &[elyra_crypto::RecipientPublicKey {
                key_id: "bob".into(),
                public_key: key.public_key_base64(),
            }],
            payload.to_string().as_bytes(),
        )
        .unwrap()
        .to_json()
        .unwrap();
        let _ = send_encrypted(
            State(s.clone()),
            sender.clone(),
            Path(alice.id),
            Json(EncryptedInput {
                from: alice.address(),
                to: bob.address(),
                envelope: sealed.clone(),
            }),
        )
        .await
        .unwrap();
        let Json(rows) = messages(
            State(s.clone()),
            receiver.clone(),
            Path(bob.id),
            Query(Page { before: None }),
        )
        .await
        .unwrap();
        assert_eq!(rows[0]["subject"], SEALED_SUBJECT);
        assert_eq!(rows[0]["body"], sealed);
        assert!(!rows.to_string().contains("Закрита тема"));
        assert!(!rows.to_string().contains("Лише для Боба"));
        let stored =
            elyra_crypto::MessageEnvelope::from_json(rows[0]["body"].as_str().unwrap()).unwrap();
        let opened = elyra_crypto::open_message_envelope(
            &stored,
            "bob",
            &key.private_key_base64(),
            &B64.encode(signing.verifying_key().to_bytes()),
        )
        .unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&opened).unwrap(), payload);
        for (id, _, _) in users {
            cleanup_user(&s, id).await;
        }
    }

    #[tokio::test]
    async fn concurrent_delivery_and_storage_reclamation() {
        use crate::api::tests::{auth_header, cleanup_user, test_state};
        let Some(s) = test_state().await else { return };
        let plan = Uuid::new_v4().simple().to_string();
        let user = s
            .users
            .create(&format!("{plan}@example.test"), "Mailbox", "fixture")
            .await
            .unwrap();
        let headers = auth_header(&s.auth.issue(user.id).unwrap().0);
        let pool = &s.database.0;
        sqlx::query("INSERT INTO mailbox_plans(code,corporate,quota_bytes) VALUES($1,false,500)")
            .bind(&plan)
            .execute(pool)
            .await
            .unwrap();
        let id: Uuid =
            sqlx::query_scalar("UPDATE hosted_mailboxes SET plan=$1 WHERE user_id=$2 RETURNING id")
                .bind(&plan)
                .bind(user.id)
                .fetch_one(pool)
                .await
                .unwrap();
        let to = access(&s, user.id, id).await.unwrap().address();
        let input = MailInput {
            to,
            subject: "Привіт".into(),
            body: "📩".into(),
        };
        let send_one = || deliver(&s.database, "sender@example.test", &input, "internal");
        let (a, b) = tokio::join!(send_one(), send_one());
        assert!(matches!(
            (a, b),
            (Ok(_), Err(ApiError::Conflict(_))) | (Err(ApiError::Conflict(_)), Ok(_))
        ));
        let (mid, size): (i64, i64) =
            sqlx::query_as("SELECT id,size_bytes FROM hosted_messages WHERE mailbox_id=$1")
                .bind(id)
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(access(&s, user.id, id).await.unwrap().used_bytes, size);
        assert_eq!(
            remove(State(s.clone()), headers, Path((id, mid)))
                .await
                .unwrap(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(access(&s, user.id, id).await.unwrap().used_bytes, 0);
        cleanup_user(&s, user.id).await;
        sqlx::query("DELETE FROM mailbox_plans WHERE code=$1")
            .bind(plan)
            .execute(pool)
            .await
            .unwrap();
    }
    #[test]
    fn address_rules() {
        assert_eq!(local_name("  Studio_7 ").unwrap(), "studio_7");
        for bad in [
            "root",
            "Admin",
            "ab",
            "mb-abc",
            "abc-",
            "a@b",
            "a b",
            "a.b",
            "postmaster",
            "аdmin",
        ] {
            assert!(local_name(bad).is_err());
        }
    }
}
