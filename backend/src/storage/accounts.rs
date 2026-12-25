use super::*;
use crate::{User, auth, field, now};
use base64::{Engine, engine::general_purpose::STANDARD};
use tokio_postgres::{Row, types::Json};

// Lookups for opponents, friends, standings and public profiles never
// fetch credentials or private preferences. Only session/auth paths use user().
fn profile(row: &Row) -> Result<User> {
    Ok(User {
        id: row.get("id"),
        handle: row.get("handle"),
        name: row.get("name"),
        created: row.get("created_ms"),
        deleted: row.get("deleted"),
        suspended: row.get("suspended"),
        icon: row.try_get::<_, Json<_>>("icon")?.0,
        icon_id: row.get("icon_id"),
        privacy: row.try_get::<_, Json<_>>("privacy")?.0,
        favorite: row.get("favorite"),
        bio: row.try_get::<_, Json<_>>("bio")?.0,
        ..Default::default()
    })
}

fn user(row: Row) -> Result<User> {
    Ok(User {
        email: String::from_utf8(row.get("email"))?,
        password: row.get("password_hash"),
        identities: row.try_get::<_, Json<_>>("identities")?.0,
        email_verified: row.get("email_verified"),
        prefs: row.try_get::<_, Json<_>>("prefs")?.0,
        ..profile(&row)?
    })
}

pub(crate) async fn identify(client: &Client, token: &str) -> Result<Option<auth::Session>> {
    Ok(client
        .query_opt(
            "SELECT uid,expires_ms FROM qk_sessions s JOIN qk_users u ON u.id=s.uid
            WHERE digest=$1 AND expires_ms>$2 AND NOT deleted AND NOT suspended",
            &[&token, &now()],
        )
        .await?
        .map(|r| auth::Session {
            uid: r.get(0),
            expires: r.get(1),
        }))
}

pub(super) async fn session(tx: &Transaction<'_>, db: &mut Db, token: &str) -> Result {
    // Even anonymous starts establish a snapshot before releasing the lock.
    if let Some(row) = tx
        .query_opt(
            "SELECT u.id,handle,name,created_ms,deleted,suspended,icon,icon_id,privacy,
                    favorite,bio,email,password_hash,identities,email_verified,prefs,s.expires_ms FROM qk_sessions s
            JOIN qk_credentials u ON u.id=s.uid WHERE s.digest=$1",
            &[&token],
        )
        .await?
    {
        let uid: String = row.get("id");
        db.sessions.insert(
            token.into(),
            auth::Session {
                uid: uid.clone(),
                expires: row.get("expires_ms"),
            },
        );
        db.users.insert(uid, user(row)?);
    }
    Ok(())
}

pub(crate) async fn users(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    let keys: Vec<_> = ids
        .iter()
        .filter(|id| !id.is_empty() && !id.starts_with("bot:") && !db.users.contains_key(*id))
        .collect();
    if keys.is_empty() {
        return Ok(());
    }
    for row in tx
        .query(
            "SELECT
                    id,handle,name,created_ms,deleted,suspended,icon,icon_id,privacy,favorite,bio
                    FROM qk_users WHERE id=ANY($1)",
            &[&keys],
        )
        .await?
    {
        db.users.entry(row.get("id")).or_insert(profile(&row)?);
    }
    Ok(())
}

pub(crate) async fn handles(tx: &Transaction<'_>, db: &mut Db, names: &[String]) -> Result {
    for row in tx
        .query(
            "SELECT id,handle,name,created_ms,deleted,suspended,icon,icon_id,privacy,favorite,bio
                FROM qk_users WHERE handle<>'' AND handle=ANY($1)",
            &[&names],
        )
        .await?
    {
        db.users.entry(row.get("id")).or_insert(profile(&row)?);
    }
    Ok(())
}

pub(super) async fn prepare(
    tx: &Transaction<'_>,
    db: &mut Db,
    token: &str,
    data: &Value,
    target: Option<&str>,
) -> Result {
    let action = field(data, "action");
    if matches!(action, "login" | "reset")
        || target.is_some() && matches!(action, "change" | "register")
    {
        let address = field(data, "email").to_ascii_lowercase();
        let handle = field(data, "handle").to_ascii_lowercase();
        for r in tx
            .query(
                "SELECT * FROM qk_credentials WHERE (email<>''::bytea AND email=$1) OR
                    (handle<>'' AND handle=$2)",
                &[&address.as_bytes(), &handle],
            )
            .await?
        {
            db.users.insert(r.get("id"), user(r)?);
        }
    }
    if let Some(uid) = target {
        if action == "oauth" {
            if let Some(row) = tx.query_opt(
                "SELECT * FROM qk_credentials WHERE id=(SELECT uid FROM qk_auth_identities WHERE provider=$1 AND subject=$2)",
                &[&field(data, "provider"), &field(data, "sub")],
            ).await? {
                db.users.insert(row.get("id"), user(row)?);
                return Ok(());
            }
            if db.users.get(uid).is_some_and(User::registered) {
                return Ok(());
            }
            handles(tx, db, &[field(data, "handle").to_owned()]).await?;
        }
        if matches!(action, "register" | "oauth") {
            stats::postgres::transfer(tx, db, uid).await?;
            learning::postgres::load(tx, db, uid, "register", data).await?;
        }
        if action == "delete" {
            events::postgres::load(tx, db, uid, "delete", data).await?;
            social::postgres::clubs(tx, db, uid, "delete", data).await?;
        }
        social::postgres::summary(tx, db, uid).await?;
    } else if action == "start"
        && let Some(uid) = auth::identify(db, token)
    {
        social::postgres::summary(tx, db, &uid).await?;
    }
    Ok(())
}

pub(super) async fn save(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    if !db.users.same(&before.users) {
        for (id, u) in db.users.iter() {
            if Some(u) == before.users.get(id) {
                continue;
            }
            if *id != u.id {
                return Err("User ID mismatch".into());
            }
            tx.execute(
                "INSERT INTO qk_users(id,handle,name,email,password_hash,created_ms,
                        deleted,suspended,icon,prefs,privacy,favorite,bio,email_verified)
                    VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
                    ON CONFLICT(id) DO UPDATE SET
                        handle=$2,name=$3,email=$4,password_hash=$5,created_ms=$6,deleted=$7,
                        suspended=$8,icon=$9,prefs=$10,privacy=$11,favorite=$12,bio=$13,email_verified=$14",
                &[
                    id,
                    &u.handle,
                    &u.name,
                    &u.email.as_bytes(),
                    &u.password,
                    &u.created,
                    &u.deleted,
                    &u.suspended,
                    &Json(&u.icon),
                    &Json(&u.prefs),
                    &Json(&u.privacy),
                    &u.favorite,
                    &Json(&u.bio),
                    &u.email_verified,
                ],
            )
            .await?;
            let identities_changed = match before.users.get(id) {
                Some(old) => old.identities != u.identities,
                None => !u.identities.is_empty(),
            };
            if identities_changed {
                tx.execute("DELETE FROM qk_auth_identities WHERE uid=$1", &[id])
                    .await?;
                for (provider, subject) in &u.identities {
                    tx.execute(
                        "INSERT INTO qk_auth_identities(uid,provider,subject) VALUES($1,$2,$3)",
                        &[id, provider, subject],
                    )
                    .await?;
                }
            }
            if before.users.get(id).and_then(|old| old.icon_id.as_ref()) != u.icon_id.as_ref() {
                let png = u
                    .icon_png
                    .as_deref()
                    .map(|s| STANDARD.decode(s))
                    .transpose()?;
                tx.execute(
                    "UPDATE qk_users SET icon_id=$2,icon_png=$3 WHERE id=$1",
                    &[id, &u.icon_id, &png],
                )
                .await?;
            }
            if u.deleted
                && let Some(old) = before.users.get(id).filter(|v| !v.deleted)
            {
                for sql in [
                    "DELETE FROM qk_templates WHERE uid=$1",
                    "DELETE FROM qk_chat WHERE uid=$1",
                    "DELETE FROM qk_invitations WHERE uid=$1",
                    "DELETE FROM qk_follows WHERE follower=$1 OR followed=$1",
                    "DELETE FROM qk_notices WHERE uid=$1",
                ] {
                    tx.execute(sql, &[id]).await?;
                }
                tx.execute(
                    "DELETE FROM qk_notices WHERE kind='follow' AND path=$1",
                    &[&format!("/user/{}", old.handle)],
                )
                .await?;
            }
        }
    }
    if let Some(uid) = db.pending.as_ref().and_then(|p| p.revoke.as_ref()) {
        tx.execute("DELETE FROM qk_sessions WHERE uid=$1", &[uid])
            .await?;
    }
    if !before.sessions.same(&db.sessions) {
        for key in before
            .sessions
            .keys()
            .filter(|k| !db.sessions.contains_key(*k))
        {
            tx.execute("DELETE FROM qk_sessions WHERE digest=$1", &[key])
                .await?;
        }
        for (key, s) in db
            .sessions
            .iter()
            .filter(|(k, s)| before.sessions.get(*k) != Some(*s))
        {
            tx.execute(
                "INSERT INTO qk_sessions(digest,uid,expires_ms) VALUES($1,$2,$3)",
                &[key, &s.uid, &s.expires],
            )
            .await?;
        }
        tx.execute("DELETE FROM qk_sessions WHERE expires_ms<=$1", &[&now()])
            .await?;
    }
    Ok(())
}
