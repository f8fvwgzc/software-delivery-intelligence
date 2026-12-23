use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct DesktopCodeRow {
    pub session_id: Uuid,
    pub challenge: String,
    pub expires_at: DateTime<Utc>,
}

/// Stores a code for the live session with this token hash; `false` when
/// there is no such session. Codes nobody redeemed go on the way.
pub async fn insert<'e>(
    exec: impl PgExecutor<'e>,
    code_hash: &[u8],
    session_token_hash: &[u8],
    challenge: &str,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "WITH expired AS (DELETE FROM desktop_codes WHERE expires_at < now()) \
         INSERT INTO desktop_codes (code_hash, session_id, challenge, expires_at) \
         SELECT $1, id, $3, $4 FROM sessions \
         WHERE token_hash = $2 AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(code_hash)
    .bind(session_token_hash)
    .bind(challenge)
    .bind(expires_at)
    .execute(exec)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Takes the code out: whoever asks second finds nothing.
pub async fn take<'e>(
    exec: impl PgExecutor<'e>,
    code_hash: &[u8],
) -> sqlx::Result<Option<DesktopCodeRow>> {
    sqlx::query_as(
        "DELETE FROM desktop_codes WHERE code_hash = $1 \
         RETURNING session_id, challenge, expires_at",
    )
    .bind(code_hash)
    .fetch_optional(exec)
    .await
}
