//! Upgrade both previous formats in the same transaction as schema creation.
//! The cursor bounds the number of legacy replay payloads held at once.
use super::*;
use serde_json::json;

pub(super) async fn initialize(tx: &Transaction<'_>) -> Result {
    let tables = tx
        .query_one(
            "SELECT to_regclass('qk_schema') IS NOT NULL,
            to_regclass('qk_items') IS NOT NULL,to_regclass('qk_state') IS NOT NULL",
            &[],
        )
        .await?;
    let initialized = tables.get::<_, bool>(0);
    let items = tables.get::<_, bool>(1)
        && tx
            .query_opt("SELECT 1 FROM qk_items LIMIT 1", &[])
            .await?
            .is_some();
    let snapshot = if tables.get::<_, bool>(2) {
        tx.query_opt("SELECT payload FROM qk_state WHERE id=1", &[])
            .await?
    } else {
        None
    };
    if (initialized && items) || (initialized || items) && snapshot.is_some() {
        return Err("Conflicting storage versions, refusing to overwrite existing data".into());
    }
    if initialized {
        let version = tx
            .query_one("SELECT version FROM qk_schema", &[])
            .await?
            .get::<_, i32>(0);
        match version {
            1 => add_turn_summaries(tx).await?,
            2..=6 => {}
            7 => return Ok(()),
            _ => return Err("Unsupported QK++ schema version".into()),
        }
        if version < 3 {
            tx.batch_execute("ALTER TABLE qk_users ADD COLUMN traq_id text UNIQUE")
                .await?;
        }
        if version < 4 {
            tx.batch_execute(
                "CREATE TABLE qk_feedback (
                seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, sender text REFERENCES qk_users,
                message text NOT NULL, at_ms bigint NOT NULL
             )",
            )
            .await?;
        }
        if version < 5 {
            tx.batch_execute(
                "ALTER TABLE qk_users ADD COLUMN icon_id text, ADD COLUMN icon_png bytea",
            )
            .await?;
        }
        if version < 6 {
            // Keep historical data out of the active schema without deleting it on upgrade.
            tx.batch_execute("ALTER TABLE IF EXISTS qk_reports RENAME TO qk_legacy_reports")
                .await?;
        }
        tx.batch_execute(
            "ALTER TABLE qk_hands ADD COLUMN field_play json;
             UPDATE qk_schema SET version=7",
        )
        .await?;
        stats::postgres::backfill_field_plays(tx).await?;
        return Ok(());
    }
    tx.batch_execute(include_str!("schema.sql")).await?;
    let empty = Db::default();
    if let Some(row) = snapshot {
        let old = decode_snapshot(row.try_get(0)?)?;
        persist(tx, &empty, &old).await?;
        tx.execute("DELETE FROM qk_state WHERE id=1", &[]).await?;
    }
    if items {
        // Sort only keys. User/room FKs precede dependent rows. The old
        // game index (not the timestamp or lexicographic ID) defines order.
        tx.batch_execute(
            "DECLARE legacy NO SCROLL CURSOR FOR
                SELECT section,id FROM qk_items ORDER BY
                CASE section WHEN 'users' THEN 1 WHEN 'play.rooms' THEN 2 WHEN
                    'stats.games' THEN 3 ELSE 4 END,
                CASE WHEN section='stats.games' THEN id::bigint END,section,id",
        )
        .await?;
        let mut next = 0;
        loop {
            let keys = tx.query("FETCH 32 FROM legacy", &[]).await?;
            if keys.is_empty() {
                break;
            }
            let sections: Vec<&str> = keys.iter().map(|r| r.get(0)).collect();
            let ids: Vec<&str> = keys.iter().map(|r| r.get(1)).collect();
            let rows = tx
                .query(
                    "SELECT section,id,payload FROM unnest($1::text[],$2::text[]) WITH
                        ORDINALITY a(section,id,ord)
                    JOIN qk_items USING(section,id) ORDER BY ord",
                    &[&sections, &ids],
                )
                .await?;
            let db = restore(
                rows.into_iter().map(|r| (r.get(0), r.get(1), r.get(2))),
                &mut next,
            )?;
            persist(tx, &empty, &db).await?;
        }
        // Rooms and match rows can come from different legacy batches.
        stats::postgres::backfill_field_plays(tx).await?;
        tx.batch_execute("CLOSE legacy; DELETE FROM qk_items")
            .await?;
    }
    Ok(())
}

// Process old tables once, without loading a user's entire replay history or
// re-executing any rules. New rooms save the same summary at completion.
async fn add_turn_summaries(tx: &Transaction<'_>) -> Result {
    use qk_engine::events::Table;
    use tokio_postgres::types::Json;
    tx.batch_execute("ALTER TABLE qk_rooms ADD COLUMN turn_summary json")
        .await?;
    let rows = tx
        .bind(
            "SELECT id,state->'event_game' FROM qk_rooms WHERE finished",
            &[],
        )
        .await?;
    let update = tx
        .prepare("UPDATE qk_rooms SET turn_summary=$2 WHERE id=$1")
        .await?;
    loop {
        let chunk = tx.query_portal(&rows, 8).await?;
        if chunk.is_empty() {
            break;
        }
        for row in chunk {
            let Json(table): Json<Table> = row.try_get(1)?;
            let summary = table.turn_summary(play::HISTORY_FIELDS);
            tx.execute(&update, &[&row.get::<_, &str>(0), &document(summary)])
                .await?;
        }
    }
    tx.batch_execute("UPDATE qk_schema SET version=2").await?;
    Ok(())
}

fn restore(
    rows: impl IntoIterator<Item = (String, String, Vec<u8>)>,
    next: &mut usize,
) -> Result<Db> {
    let mut root = json!({});
    let mut games = vec![];
    for (section, key, bytes) in rows {
        let value: Value = serde_json::from_slice(&bytes)?;
        match section.as_str() {
            "stats.games" => {
                if key.parse::<usize>()? != *next {
                    return Err("Missing rows in match history".into());
                }
                *next += 1;
                games.push(value);
            }
            "users" | "sessions" => root[&section][&key] = value,
            "play.rooms" => root["play"]["rooms"][&key] = value,
            "stats.notes" => root["stats"]["notes"][&key] = value,
            "stats.logs" => root["stats"]["logs"][&key] = value,
            "play.templates" => root["play"]["templates"] = value,
            "events" | "social" | "learning" => root[&section] = value,
            "stats.first" | "stats.awards" | "stats.ratings" | "stats.hall" | "stats.stars" => {
                root["stats"][&section["stats.".len()..]] = value;
            }
            _ => return Err(format!("Unrecognized data section {section}").into()),
        }
    }
    root["stats"]["games"] = Value::Array(games);
    decode_snapshot(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::User;

    #[test]
    fn stored_stock_tables_need_no_extension_slots() {
        let mut db = Db::default();
        let uid = "example";
        db.users.insert(
            uid.into(),
            User {
                id: uid.into(),
                handle: uid.into(),
                ..Default::default()
            },
        );
        let id = db.write(uid, "play.create", &json!({})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut data = json!(db);
        let settings = &mut data["play"]["rooms"][&id]["config"]["settings"];
        settings["modules"] = json!([]);
        settings["firstWin"] = json!(false);
        settings["lockPass"] = json!(false);
        settings["lists"] = json!({});
        settings["params"] = json!({});
        assert!(serde_json::from_value::<qk_engine::Settings>(settings.clone()).is_err());
        assert_eq!(
            json!(super::super::decode_snapshot(data).unwrap()),
            json!(db)
        );
    }

    #[test]
    fn old_snapshots_restore_field_plays_and_keep_them_after_reload() {
        let mut db = Db::default();
        let uid = "alice";
        db.users.insert(
            uid.into(),
            User {
                id: uid.into(),
                ..Default::default()
            },
        );
        let room = db
            .write(
                uid,
                "play.solo",
                &json!({"level":1,"settings":{"handSize":2,"deck":"4*X"}}),
            )
            .unwrap();
        db.write(
            uid,
            "play.action",
            &json!({"id":room["id"],"index":0,
            "action":{"type":"play","cards":["X","X"],"jokers":[2,3]}}),
        )
        .unwrap();
        let mut old = json!(db);
        let hand = &mut old["stats"]["games"][0]["hands"][0];
        let play = hand.as_object_mut().unwrap().remove("field_play").unwrap();
        assert_eq!(play["outcome"], "other");
        let restored = decode_snapshot(old).unwrap();
        assert_eq!(
            json!(restored)["stats"]["games"],
            json!(db)["stats"]["games"]
        );
        let reloaded = decode_snapshot(json!(restored)).unwrap();
        assert_eq!(
            reloaded.read(uid, "stats.numbers", &json!({})).unwrap(),
            db.read(uid, "stats.numbers", &json!({})).unwrap()
        );
    }

    #[test]
    fn invalid_saved_rows_stop_startup() {
        assert!(restore([("stats.games".into(), "1".into(), b"{}".to_vec())], &mut 0).is_err());
        assert!(restore([("unsupported".into(), "".into(), b"{}".to_vec())], &mut 0).is_err());
    }
}
