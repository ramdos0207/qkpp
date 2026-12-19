use super::*;
use crate::storage::{self, Result};
use tokio_postgres::{Transaction, types::Json};

#[derive(Clone)]
pub(crate) enum Delivery {
    Send(String, String, String, String),
    Clear(String, String),
}

pub(crate) async fn follows(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    for r in tx
        .query(
            "SELECT follower,followed FROM qk_follows WHERE follower=ANY($1) OR
                followed=ANY($1)",
            &[&ids],
        )
        .await?
    {
        db.social
            .following
            .entry(r.get(0))
            .or_default()
            .insert(r.get(1));
    }
    Ok(())
}

async fn notices(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    for r in tx
        .query(
            "SELECT id,kind,message,path,at_ms,seen FROM qk_notices WHERE uid=$1 ORDER BY
                seq DESC",
            &[&uid],
        )
        .await?
    {
        db.social
            .notices
            .entry(uid.into())
            .or_default()
            .push(Notice {
                id: r.get(0),
                kind: r.get(1),
                message: r.get(2),
                path: r.get(3),
                at: r.get(4),
                read: r.get(5),
            });
    }
    Ok(())
}

pub(crate) async fn summary(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    notices(tx, db, uid).await?;
    follows(tx, db, &[uid.into()]).await?;
    let ids = db
        .social
        .following
        .get(uid)
        .into_iter()
        .flatten()
        .filter(|id| friends(db, uid, id))
        .cloned()
        .collect::<Vec<_>>();
    storage::users(tx, db, &ids).await?;
    memberships(tx, db, uid).await
}

// A lobby or identity projection needs this user's own memberships only.
// Keep the full roster for management, joins and participant validation.
pub(crate) async fn memberships(tx: &Transaction<'_>, db: &mut Db, uid: &str) -> Result {
    if db.social.clubs.is_empty() {
        for r in tx
            .query(
                "SELECT c.id,c.name,c.owner,c.admission FROM qk_members m
                JOIN qk_clubs c ON c.id=m.club WHERE m.uid=$1 AND NOT pending ORDER BY
                    c.seq",
                &[&uid],
            )
            .await?
        {
            db.social.clubs.push(Club {
                id: r.get(0),
                name: r.get(1),
                owner: r.get(2),
                admission: r.try_get::<_, Json<_>>(3)?.0,
                description: String::new(),
                members: vec![uid.into()],
                pending: vec![],
            });
        }
    }
    Ok(())
}

pub(crate) async fn rosters(tx: &Transaction<'_>, db: &mut Db, ids: &[String]) -> Result {
    let ids = ids
        .iter()
        .filter(|id| !id.is_empty() && !db.social.clubs.iter().any(|c| c.id == **id))
        .collect::<Vec<_>>();
    if ids.is_empty() {
        return Ok(());
    }
    for r in tx
        .query(
            "SELECT id,name,description,owner,admission,
            ARRAY(SELECT uid FROM qk_members WHERE club=c.id AND NOT pending ORDER BY
                position),
            ARRAY(SELECT uid FROM qk_members WHERE club=c.id AND pending ORDER BY
                position)
            FROM qk_clubs c WHERE id=ANY($1) ORDER BY seq",
            &[&ids],
        )
        .await?
    {
        db.social.clubs.push(Club {
            id: r.get(0),
            name: r.get(1),
            description: r.try_get::<_, Json<_>>(2)?.0,
            owner: r.get(3),
            admission: r.try_get::<_, Json<_>>(4)?.0,
            members: r.get(5),
            pending: r.get(6),
        });
    }
    Ok(())
}

pub(crate) async fn clubs(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result {
    let ids = match op {
        "delete" => tx
            .query("SELECT club FROM qk_members WHERE uid=$1", &[&uid])
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect(),
        "clubs.list" => tx
            .query("SELECT id FROM qk_clubs", &[])
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect(),
        _ => vec![field(data, "id").into()],
    };
    rosters(tx, db, &ids).await?;
    if op == "clubs.get" {
        let members = db
            .social
            .clubs
            .iter()
            .flat_map(|c| c.members.iter().chain(&c.pending))
            .cloned()
            .collect::<Vec<_>>();
        storage::users(tx, db, &members).await?;
        stats::postgres::ratings(tx, db, &members).await?;
    }
    Ok(())
}

pub(crate) async fn feedback(tx: &Transaction<'_>, data: &Value) -> Result<Value> {
    let rows = tx
        .query(
            "SELECT f.seq,u.handle,f.message,f.at_ms FROM qk_feedback f
             LEFT JOIN qk_users u ON u.id=f.sender
             WHERE f.seq<$1 ORDER BY f.seq DESC LIMIT $2",
            &[&feedback_before(data), &(FEEDBACK_PAGE as i64 + 1)],
        )
        .await?;
    Ok(feedback_page(
        rows.iter()
            .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3))),
    ))
}

pub(crate) async fn load(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result {
    let id = field(data, "id");
    match op {
        "notices.list" | "notices.read" => notices(tx, db, uid).await?,
        "users.profile" | "users.search" | "users.follow" => {
            follows(tx, db, &[uid.into()]).await?;
            if op == "users.profile" {
                let handle = field(data, "handle");
                if !handle.is_empty() {
                    storage::handles(tx, db, &[handle.to_owned()]).await?;
                }
                let person = db
                    .users
                    .values()
                    .find(|u| {
                        if handle.is_empty() {
                            u.id == uid
                        } else {
                            u.handle == handle
                        }
                    })
                    .map(|u| u.id.clone());
                if let Some(person) = person
                    && visible(db, uid, &person, "profile")
                {
                    stats::postgres::profile(tx, db, &person).await?;
                }
            } else if op == "users.follow" {
                storage::users(tx, db, &[id.to_owned()]).await?;
            } else {
                let term = field(data, "q").to_lowercase();
                let rows = tx
                    .query(
                        "SELECT u.id FROM qk_users u
                        LEFT JOIN qk_follows a ON a.follower=$1 AND a.followed=u.id
                        LEFT JOIN qk_follows b ON b.follower=u.id AND b.followed=$1
                        WHERE u.id<>$1 AND handle<>'' AND NOT deleted
                        AND (strpos(lower(name),$2)>0 OR strpos(handle,$2)>0)
                        AND CASE $3::text WHEN 'following' THEN a.follower IS NOT NULL
                            WHEN 'followers' THEN b.follower IS NOT NULL
                            WHEN 'friends' THEN a.follower IS NOT NULL AND b.follower IS
                                NOT NULL
                            ELSE handle=$2 OR
                                coalesce(privacy->>'profile','public')='public'
                            OR (privacy->>'profile'='friends' AND a.follower IS NOT NULL
                                AND b.follower IS NOT NULL) END
                        ORDER BY handle COLLATE \"C\" LIMIT 100",
                        &[&uid, &term, &field(data, "filter")],
                    )
                    .await?;
                storage::users(tx, db, &rows.iter().map(|r| r.get(0)).collect::<Vec<_>>()).await?;
            }
        }
        "reports.list" | "reports.add" | "reports.resolve" => {
            let rows = match op {
                "reports.list" if db.users[uid].admin() => {
                    tx.query("SELECT report FROM qk_reports ORDER BY seq", &[])
                        .await?
                }
                "reports.resolve" if db.users[uid].admin() => {
                    tx.query("SELECT report FROM qk_reports WHERE id=$1", &[&id])
                        .await?
                }
                "reports.add" => {
                    tx.query(
                        "SELECT report FROM qk_reports WHERE reporter=$1 AND subject=$2
                            AND at_ms>$3",
                        &[&uid, &id, &(now() - 60_000)],
                    )
                    .await?
                }
                _ => vec![],
            };
            let mut people = vec![id.into()];
            for r in rows {
                let report: Report = r.try_get::<_, Json<_>>(0)?.0;
                people.extend([report.from.clone(), report.uid.clone()]);
                db.social.reports.push(report);
            }
            storage::users(tx, db, &people).await?;
        }
        _ => {}
    }
    Ok(())
}

pub(crate) async fn rules(
    tx: &Transaction<'_>,
    db: &mut Db,
    uid: &str,
    op: &str,
    data: &Value,
) -> Result {
    let ids = [
        field(data, "id"),
        field(data, "buildId"),
        field(data, "botTarget"),
        field(&data["policy"], "buildId"),
        field(&data["command"], "buildId"),
        field(&data["command"], "botBuildId"),
    ];
    let own = matches!(op, "rules.save" | "rules.delete");
    let rows = if op == "rules.list" {
        tx.query("SELECT metadata FROM qk_rules ORDER BY seq", &[])
            .await?
    } else {
        if !own && op != "rules.get" && ids.iter().all(|id| id.len() != 32) {
            return Ok(());
        }
        tx.query(
            "SELECT metadata FROM qk_rules WHERE ($1 AND owner=$2) OR
            id IN (SELECT publication FROM qk_versions WHERE id=ANY($3)) ORDER BY seq",
            &[&own, &uid, &&ids[..]],
        )
        .await?
    };
    let mut authors = vec![];
    let mut rules = vec![];
    for r in rows {
        let rule: rules::Rule = r.try_get::<_, Json<_>>(0)?.0;
        authors.push(rule.owner.clone());
        rules.push(rule);
    }
    if op != "rules.list" && !rules.is_empty() {
        // A save checks the author's publication count, but needs complete
        // version history only for the publication that may be rewritten.
        let mut wanted = std::collections::HashSet::new();
        for rule in &rules {
            let editing = rule.owner == uid
                && (op == "rules.save" && rule.name == field(data, "name")
                    || op == "rules.delete" && rule.revisions().any(|r| r.id == field(data, "id")));
            for version in rule.revisions() {
                if editing || ids.contains(&version.id.as_str()) {
                    wanted.insert(version.id.clone());
                }
            }
        }
        let ids = wanted.iter().collect::<Vec<_>>();
        let mut builds = HashMap::<String, crate::compiler::Build>::new();
        for r in tx
            .query(
                "SELECT id,source FROM qk_versions WHERE id=ANY($1)",
                &[&ids],
            )
            .await?
        {
            builds.insert(r.get(0), r.try_get::<_, Json<_>>(1)?.0);
        }
        for rule in &mut rules {
            for v in
                std::iter::once(&mut rule.current).chain(rule.earlier.iter_mut().map(|v| &mut **v))
            {
                if wanted.contains(&v.id) {
                    v.build = builds.remove(&v.id).ok_or("Missing published version")?;
                }
            }
        }
    }
    storage::users(tx, db, &authors).await?;
    db.social.rules = rules.into_iter().map(Into::into).collect();
    Ok(())
}

async fn save_rules(tx: &Transaction<'_>, before: &Social, next: &Social) -> Result {
    for rule in &before.rules {
        if !next.rules.iter().any(|r| r.current.id == rule.current.id) {
            tx.execute("DELETE FROM qk_rules WHERE id=$1", &[&rule.current.id])
                .await?;
        }
    }
    for rule in &next.rules {
        if before.rules.iter().any(|r| r.same(rule)) {
            continue;
        }
        let mut metadata = (**rule).clone();
        for v in std::iter::once(&mut metadata.current)
            .chain(metadata.earlier.iter_mut().map(|v| &mut **v))
        {
            v.build.project = if v.build.project.get("bot").is_some() {
                json!({"bot":""})
            } else {
                json!({})
            };
            v.build.artifact = None;
        }
        let key = &rule.current.id;
        tx.execute(
            "INSERT INTO qk_rules(id,owner,name,metadata) VALUES($1,$2,$3,$4) ON
                    CONFLICT(id) DO UPDATE SET metadata=$4",
            &[
                key,
                &rule.owner,
                &rule.name,
                &crate::storage::document(metadata),
            ],
        )
        .await?;
        tx.execute("DELETE FROM qk_versions WHERE publication=$1", &[key])
            .await?;
        for v in rule.revisions() {
            tx.execute(
                "INSERT INTO qk_versions(id,publication,version,source)
                    VALUES($1,$2,$3,$4)",
                &[
                    &v.id,
                    key,
                    &(v.version as i32),
                    &crate::storage::document(&v.build),
                ],
            )
            .await?;
        }
    }
    Ok(())
}

async fn save_social(tx: &Transaction<'_>, before: &Social, next: &Social) -> Result {
    for (uid, follows) in &before.following {
        for other in follows
            .iter()
            .filter(|o| !next.following.get(uid).is_some_and(|s| s.contains(*o)))
        {
            tx.execute(
                "DELETE FROM qk_follows WHERE follower=$1 AND followed=$2",
                &[uid, other],
            )
            .await?;
        }
    }
    for (uid, follows) in &next.following {
        for other in follows
            .iter()
            .filter(|o| !before.following.get(uid).is_some_and(|s| s.contains(*o)))
        {
            tx.execute(
                "INSERT INTO qk_follows(follower,followed) VALUES($1,$2)",
                &[uid, other],
            )
            .await?;
        }
    }
    for (uid, notices) in &next.notices {
        for n in notices.iter().rev() {
            let old = before
                .notices
                .get(uid)
                .and_then(|list| list.iter().find(|o| o.id == n.id));
            if let Some(old) = old {
                if old.read != n.read {
                    tx.execute(
                        "UPDATE qk_notices SET seen=$2 WHERE id=$1",
                        &[&n.id, &n.read],
                    )
                    .await?;
                }
            } else {
                tx.execute(
                    "INSERT INTO qk_notices(id,uid,kind,path,message,at_ms,seen)
                            VALUES($1,$2,$3,$4,$5,$6,$7)",
                    &[&n.id, uid, &n.kind, &n.path, &n.message, &n.at, &n.read],
                )
                .await?;
            }
        }
    }
    for club in &before.clubs {
        if !next.clubs.iter().any(|c| c.id == club.id) {
            tx.execute("DELETE FROM qk_clubs WHERE id=$1", &[&club.id])
                .await?;
        }
    }
    for c in &next.clubs {
        if before.clubs.iter().any(|o| o == c) {
            continue;
        }
        tx.execute(
            "INSERT INTO qk_clubs(id,owner,name,description,admission)
                VALUES($1,$2,$3,$4,$5)
            ON CONFLICT(id) DO UPDATE SET owner=$2,name=$3,description=$4,admission=$5",
            &[
                &c.id,
                &c.owner,
                &c.name,
                &crate::storage::document(&c.description),
                &crate::storage::document(c.admission),
            ],
        )
        .await?;
        tx.execute("DELETE FROM qk_members WHERE club=$1", &[&c.id])
            .await?;
        for (pending, members) in [(false, &c.members), (true, &c.pending)] {
            tx.execute(
                "INSERT INTO qk_members(club,uid,pending,position)
                    SELECT $1,uid,$2,ordinality FROM unnest($3::text[]) WITH ORDINALITY
                        AS a(uid,ordinality)",
                &[&c.id, &pending, members],
            )
            .await?;
        }
    }
    for r in &next.reports {
        if before.reports.iter().any(|old| old == r) {
            continue;
        }
        tx.execute(
            "INSERT INTO qk_reports(id,reporter,subject,at_ms,report)
                VALUES($1,$2,$3,$4,$5)
            ON CONFLICT(id) DO UPDATE SET report=$5",
            &[&r.id, &r.from, &r.uid, &r.at, &crate::storage::document(r)],
        )
        .await?;
    }
    for f in &next.feedback[before.feedback.len()..] {
        tx.execute(
            "INSERT INTO qk_feedback(sender,message,at_ms) VALUES($1,$2,$3)",
            &[&f.sender, &f.message, &f.at],
        )
        .await?;
    }
    save_rules(tx, before, next).await
}

pub(crate) async fn save(tx: &Transaction<'_>, before: &Db, db: &Db) -> Result {
    if !before.social.same(&db.social) {
        save_social(tx, &before.social, &db.social).await?;
    }
    for delivery in db.pending.iter().flat_map(|p| &p.notices) {
        match delivery {
            Delivery::Clear(uid, room) => {
                tx.execute(
                    "DELETE FROM qk_notices WHERE uid=$1 AND path=$2 AND kind IN
                        ('turn','async')",
                    &[uid, &format!("/room/{room}")],
                )
                .await?;
            }
            Delivery::Send(uid, kind, message, path) => {
                if matches!(kind.as_str(), "invite" | "follow" | "turn" | "async") {
                    tx.execute(
                        "DELETE FROM qk_notices WHERE uid=$1 AND kind=$2 AND path=$3",
                        &[uid, kind, path],
                    )
                    .await?;
                }
                tx.execute(
                    "INSERT INTO qk_notices(id,uid,kind,path,message,at_ms,seen)
                    SELECT $1,id,$3,$4,$5,$6,false FROM qk_users WHERE id=$2 AND NOT
                        deleted",
                    &[&id(), uid, kind, path, message, &now()],
                )
                .await?;
                tx.execute(
                    "DELETE FROM qk_notices WHERE id IN (SELECT id FROM qk_notices
                            WHERE uid=$1 ORDER BY seq DESC OFFSET 200)",
                    &[uid],
                )
                .await?;
            }
        }
    }
    Ok(())
}
