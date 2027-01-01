//! Membership is keyed by account UUID. Neither DNS nor email suffix grants access.
use super::{authenticated_user, ApiError, AppState};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, patch, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::sync::Arc;
use uuid::Uuid;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/workspaces", get(list))
        .route("/v1/organizations", post(create))
        .route("/v1/organizations/:id/members", get(members).post(invite))
        .route("/v1/organizations/:id/accept", post(accept))
        .route(
            "/v1/organizations/:id/members/:user",
            patch(change_role).delete(remove),
        )
}

#[derive(Serialize, FromRow, Debug)]
pub(super) struct Workspace {
    pub(super) id: Uuid,
    name: String,
    kind: String,
    role: String,
    pending: bool,
}

pub(super) async fn list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<Workspace>>, ApiError> {
    let actor = authenticated_user(&state, &headers)?;
    sqlx::query_as("SELECT id, display_name AS name, 'personal' AS kind, 'owner' AS role, false AS pending
        FROM users WHERE id=$1
        UNION ALL
        SELECT o.id,o.name,'organization',coalesce(m.role,'owner'),o.owner_id<>$1 AND m.accepted_at IS NULL
        FROM organizations o LEFT JOIN organization_members m ON m.organization_id=o.id AND m.user_id=$1
        WHERE o.owner_id=$1 OR m.user_id IS NOT NULL
        ORDER BY kind DESC,name,id")
        .bind(actor).fetch_all(&state.database.0).await.map(Json).map_err(ApiError::Database)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewOrg {
    pub(super) name: String,
}

fn valid_name(name: &str) -> Result<&str, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(ApiError::BadRequest(
            "Use 1–100 printable characters for the organization name".into(),
        ));
    }
    Ok(name)
}

pub(super) async fn create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<NewOrg>,
) -> Result<Json<Workspace>, ApiError> {
    let actor = authenticated_user(&state, &headers)?;
    sqlx::query_as(
        "INSERT INTO organizations (id,owner_id,name) VALUES ($1,$2,$3)
        RETURNING id,name,'organization' AS kind,'owner' AS role,false AS pending",
    )
    .bind(Uuid::new_v4())
    .bind(actor)
    .bind(valid_name(&input.name)?)
    .fetch_one(&state.database.0)
    .await
    .map(Json)
    .map_err(ApiError::Database)
}

#[derive(Serialize, FromRow, Debug)]
pub(super) struct Member {
    user_id: Uuid,
    display_name: String,
    role: String,
    pending: bool,
}

pub(super) async fn members(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(org): Path<Uuid>,
) -> Result<Json<Vec<Member>>, ApiError> {
    let actor = authenticated_user(&state, &headers)?;
    // The same snapshot authorizes and reads the roster. Pending invites are private to managers.
    let rows = sqlx::query_as::<_, Member>(
        "WITH visible AS (
        SELECT o.id,o.owner_id,(o.owner_id=$1 OR m.role='admin') AS manager
        FROM organizations o LEFT JOIN organization_members m
        ON m.organization_id=o.id AND m.user_id=$1 AND m.accepted_at IS NOT NULL
        WHERE o.id=$2 AND (o.owner_id=$1 OR m.user_id IS NOT NULL))
        SELECT u.id AS user_id,u.display_name,'owner' AS role,false AS pending
        FROM visible v JOIN users u ON u.id=v.owner_id
        UNION ALL
        SELECT m.user_id,u.display_name,m.role,m.accepted_at IS NULL
        FROM visible v JOIN organization_members m ON m.organization_id=v.id
        JOIN users u ON u.id=m.user_id WHERE v.manager OR m.accepted_at IS NOT NULL
        ORDER BY pending,display_name,user_id",
    )
    .bind(actor)
    .bind(org)
    .fetch_all(&state.database.0)
    .await
    .map_err(ApiError::Database)?;
    if rows.is_empty() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(rows))
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    Admin,
    Member,
}
impl Role {
    fn label(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Invite {
    pub(super) user_id: Uuid,
    pub(super) role: Role,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    pub(super) role: Role,
}

#[derive(Clone, Copy)]
enum Action {
    Invite(Role),
    Change(Role),
    Remove,
    Accept,
}

fn allowed(owner: bool, admin: bool, same: bool, existing: Option<&str>, action: Action) -> bool {
    match action {
        Action::Accept => same,
        Action::Remove => same || owner || (admin && existing == Some("member")),
        Action::Invite(role) => owner || (admin && role == Role::Member),
        Action::Change(_) => owner,
    }
}

async fn modify(
    state: &AppState,
    actor: Uuid,
    org: Uuid,
    target: Uuid,
    action: Action,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.database.0.begin().await.map_err(ApiError::Database)?;
    // Serialize role checks with revocations for this organization only.
    let owner =
        sqlx::query_scalar::<_, Uuid>("SELECT owner_id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_optional(&mut *tx)
            .await
            .map_err(ApiError::Database)?
            .ok_or(ApiError::NotFound)?;
    if owner == target {
        return Err(ApiError::NotFound);
    }
    let admin = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM organization_members
        WHERE organization_id=$1 AND user_id=$2 AND accepted_at IS NOT NULL AND role='admin')",
    )
    .bind(org)
    .bind(actor)
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::Database)?;
    let existing = sqlx::query_scalar::<_, String>(
        "SELECT role FROM organization_members WHERE organization_id=$1 AND user_id=$2",
    )
    .bind(org)
    .bind(target)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::Database)?;
    if !allowed(
        owner == actor,
        admin,
        actor == target,
        existing.as_deref(),
        action,
    ) {
        return Err(ApiError::NotFound);
    }
    let query = match action {
        Action::Invite(role) => {
            if existing.is_some() {
                return Err(ApiError::Conflict(
                    "Membership or invitation already exists".into(),
                ));
            }
            sqlx::query(
                "INSERT INTO organization_members (organization_id,user_id,role)
                SELECT $1,id,$3 FROM users WHERE id=$2",
            )
            .bind(org)
            .bind(target)
            .bind(role.label())
        }
        Action::Change(role) => sqlx::query(
            "UPDATE organization_members SET role=$3
            WHERE organization_id=$1 AND user_id=$2 AND accepted_at IS NOT NULL",
        )
        .bind(org)
        .bind(target)
        .bind(role.label()),
        Action::Remove => {
            sqlx::query("DELETE FROM organization_members WHERE organization_id=$1 AND user_id=$2")
                .bind(org)
                .bind(target)
        }
        Action::Accept => sqlx::query(
            "UPDATE organization_members SET accepted_at=now()
            WHERE organization_id=$1 AND user_id=$2 AND accepted_at IS NULL",
        )
        .bind(org)
        .bind(target),
    };
    if query
        .execute(&mut *tx)
        .await
        .map_err(ApiError::Database)?
        .rows_affected()
        != 1
    {
        return Err(ApiError::NotFound);
    }
    tx.commit().await.map_err(ApiError::Database)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn invite(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(org): Path<Uuid>,
    Json(i): Json<Invite>,
) -> Result<StatusCode, ApiError> {
    modify(
        &s,
        authenticated_user(&s, &h)?,
        org,
        i.user_id,
        Action::Invite(i.role),
    )
    .await
}
pub(super) async fn accept(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path(org): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated_user(&s, &h)?;
    modify(&s, actor, org, actor, Action::Accept).await
}
pub(super) async fn change_role(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path((org, user)): Path<(Uuid, Uuid)>,
    Json(i): Json<Change>,
) -> Result<StatusCode, ApiError> {
    modify(
        &s,
        authenticated_user(&s, &h)?,
        org,
        user,
        Action::Change(i.role),
    )
    .await
}
pub(super) async fn remove(
    State(s): State<Arc<AppState>>,
    h: HeaderMap,
    Path((org, user)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    modify(&s, authenticated_user(&s, &h)?, org, user, Action::Remove).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_owner_assigns_admins() {
        assert!(!allowed(
            false,
            true,
            false,
            None,
            Action::Invite(Role::Admin)
        ));
        assert!(!allowed(false, true, false, Some("admin"), Action::Remove));
        assert!(!allowed(
            false,
            true,
            true,
            Some("member"),
            Action::Change(Role::Admin)
        ));
        assert!(allowed(false, true, false, Some("member"), Action::Remove));
        assert!(allowed(false, false, true, Some("admin"), Action::Remove));
        assert!(serde_json::from_str::<Role>("\"owner\"").is_err());
    }
    #[test]
    fn organization_names() {
        assert_eq!(valid_name("  Studio  ").unwrap(), "Studio");
        for name in ["  ", "a\nb", &"x".repeat(101)] {
            assert!(valid_name(name).is_err())
        }
    }
}
