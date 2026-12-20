//! Run against an isolated PostgreSQL instance. All DDL is scoped to a
//! randomly named schema, including the deliberately failing migration.
use super::*;
use crate::{User, auth::Session, encounter, id, now};
use serde_json::json;

fn fixture() -> (Db, Value, Value) {
    let mut db = Db::default();
    for uid in ["alice", "bob"] {
        db.users.insert(
            uid.into(),
            User {
                id: uid.into(),
                name: uid.into(),
                handle: uid.into(),
                email: format!("{uid}@example.invalid"),
                prefs: json!({"custom":"a\0b"}),
                created: now(),
                ..Default::default()
            },
        );
    }
    db.sessions.insert(
        "token".into(),
        Session {
            uid: "alice".into(),
            expires: now() + 600_000,
        },
    );
    let room = db.write("alice", "play.solo", &json!({"level":1})).unwrap();
    db.write("alice", "play.leave", &room).unwrap();
    let live = db.write("alice", "play.create", &json!({})).unwrap();
    db.write(
        "alice",
        "play.chat",
        &json!({"id":live["id"],"body":"Hello"}),
    )
    .unwrap();
    encounter(&mut db, "alice", "play", "47", "47", "/math");
    encounter(&mut db, "alice", "play", "11", "J", "/math");
    encounter(&mut db, "bob", "lookup", "1213", "QK", "/math");
    db.write("alice", "users.follow", &json!({"id":"bob","follow":true}))
        .unwrap();
    db.write("bob", "users.follow", &json!({"id":"alice","follow":true}))
        .unwrap();
    let event = db
        .write(
            "alice",
            "events.create",
            &json!({
                "name":"Test", "preset":"standard", "start": now(), "mode":"league"
            }),
        )
        .unwrap();
    db.write(
        "bob",
        "events.enter",
        &json!({"id":event["id"], "enter":true}),
    )
    .unwrap();
    db.write(
        "bob",
        "events.check",
        &json!({"id":event["id"], "checked":true}),
    )
    .unwrap();
    db.write("alice", "events.cancel", &event).unwrap();
    // Legacy match summaries may have no play count. Keep their hand
    // details, relative order and statistics when importing them.
    let mut root = json!(db);
    root["stats"]["notes"]["alice"] = json!([{
        "id":room["id"],"index":0,"at":now(),"state":"later","memo":"legacy"
    }]);
    root["stats"]["stars"]["alice"] = json!([room["id"]]);
    root["stats"]["hall"] = json!([room["id"]]);
    let summary = &mut root["stats"]["games"][0];
    summary["plays"] = Value::Null;
    summary["hands"] = json!([
        {"uid":"alice","number":"1213","prime":true,"cards":"QK","penalty":false,"out":false,"factors":false,"revolution":false,"step":1},
        {"uid":"alice","number":"57","prime":false,"cards":"57","penalty":false,"out":false,"factors":false,"revolution":false,"cut":true,"step":2},
        {"uid":"alice","number":"9","prime":false,"cards":"9","penalty":true,"out":false,"factors":false,"revolution":false,"step":3}
    ]);
    (serde_json::from_value(root).unwrap(), room, live)
}

async fn old_items(client: &Client, db: &Db) -> Result {
    client.batch_execute("CREATE TABLE qk_items(section text,id text,payload bytea,PRIMARY KEY(section,id));
        INSERT INTO qk_items SELECT 'users',i::text,convert_to(json_build_object('id',i::text)::text,'UTF8')
        FROM generate_series(1,100) i;").await?;
    let root = json!(db);
    let mut rows = vec![];
    for (key, items) in [
        ("users", &root["users"]),
        ("sessions", &root["sessions"]),
        ("play.rooms", &root["play"]["rooms"]),
        ("stats.logs", &root["stats"]["logs"]),
        ("stats.notes", &root["stats"]["notes"]),
    ] {
        for (id, v) in items.as_object().unwrap() {
            rows.push((key, id.as_str(), v));
        }
    }
    rows.extend([
        ("stats.games", "0", &root["stats"]["games"][0]),
        ("stats.stars", "", &root["stats"]["stars"]),
        ("stats.hall", "", &root["stats"]["hall"]),
        ("stats.ratings", "", &root["stats"]["ratings"]),
        ("stats.first", "", &root["stats"]["first"]),
        ("stats.awards", "", &root["stats"]["awards"]),
        ("social", "", &root["social"]),
        ("events", "", &root["events"]),
    ]);
    for (section, id, value) in rows {
        client
            .execute(
                "INSERT INTO qk_items VALUES($1,$2,$3)",
                &[&section, &id, &serde_json::to_vec(value)?],
            )
            .await?;
    }
    Ok(())
}

async fn read(app: &Server, op: &str, data: &Value) -> Value {
    let (snapshot, reply) = app
        .snapshot("token", Some("alice"), op, data)
        .await
        .unwrap();
    reply
        .unwrap_or_else(|| snapshot.read("alice", op, data))
        .unwrap()
}

async fn write(app: &Server, op: &str, data: &Value) -> std::result::Result<(), String> {
    let mut live = app.db.write().await;
    let mut writer = app.store.writer().await;
    let mut change = writer.begin(&live).await?;
    change.load("token", "alice", Some(op), data).await?;
    let mut next = change.before.clone();
    next.write("alice", op, data)?;
    app.commit(&mut live, change, next, None).await
}

#[tokio::test]
#[ignore = "requires QK_TEST_POSTGRES_SOCKET (dedicated PostgreSQL 16)"]
async fn postgres_migration_roundtrip_and_rollback() -> Result {
    let socket = env::var("QK_TEST_POSTGRES_SOCKET")?;
    let base = format!("host={socket} user=postgres dbname=postgres");
    let control = connect(&base, Default::default()).await?;
    let (expected, finished, live) = fixture();
    for items in [true, false] {
        let schema = format!("qk_test_{}", id());
        control
            .batch_execute(&format!("CREATE SCHEMA {schema}; SET search_path={schema}"))
            .await?;
        let url = format!("{base} options='-c search_path={schema}'");
        if items {
            old_items(&control, &expected).await?;
            control
                .batch_execute("INSERT INTO qk_items VALUES('unsupported','','{}')")
                .await?;
            assert!(Postgres::open(&url).await.is_err());
            assert!(
                control
                    .query_one(
                        "SELECT to_regclass('qk_schema') IS NULL AND (SELECT count(*)>100 FROM
                        qk_items)",
                        &[]
                    )
                    .await?
                    .get::<_, bool>(0)
            );
            control
                .batch_execute("DELETE FROM qk_items WHERE section='unsupported'")
                .await?;
        } else {
            control
                .batch_execute("CREATE TABLE qk_state(id integer,payload json)")
                .await?;
            control
                .execute("INSERT INTO qk_state VALUES(1,$1)", &[&document(&expected)])
                .await?;
        }
        let (pg, db) = Postgres::open(&url).await?;
        assert!(db.users.is_empty() && db.sessions.is_empty());
        assert_eq!(json!(db)["stats"], json!(Db::default())["stats"]);
        assert_eq!(json!(db)["play"]["rooms"].as_object().unwrap().len(), 1);
        let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
        assert!(Postgres::open(&url).await.is_err());
        // Legacy fields cannot publish a private room or be queried via the API.
        assert_eq!(
            read(&app, "stats.history", &json!({"scope":"all"})).await,
            json!([])
        );
        assert_eq!(
            control
                .query_one(
                    "SELECT note->>'memo' FROM qk_notes JOIN qk_stars USING(uid,room)
                     JOIN qk_hall USING(room) WHERE uid='alice'",
                    &[],
                )
                .await?
                .get::<_, String>(0),
            "legacy"
        );
        for op in [
            "me",
            "stats.history",
            "stats.profile",
            "stats.numbers",
            "stats.leaders",
            "stats.awards",
            "stats.book",
            "play.lobby",
            "events.list",
        ] {
            assert_eq!(
                read(&app, op, &json!({})).await,
                expected.read("alice", op, &json!({})).unwrap(),
                "{op}"
            );
        }
        for number in ["1213", "9", "47"] {
            let data = json!({"number": number});
            assert_eq!(
                read(&app, "stats.detail", &data).await,
                expected.read("alice", "stats.detail", &data).unwrap()
            );
        }
        assert_eq!(
            read(&app, "play.room", &live).await["chat"][0]["body"],
            "Hello"
        );
        assert_eq!(
            read(&app, "play.room", &finished).await["phase"],
            "finished"
        );
        let (scoped, _) = app
            .snapshot("token", Some("alice"), "me", &json!({}))
            .await
            .unwrap();
        assert_eq!(scoped.users.len(), 2);
        assert_eq!(json!(scoped)["stats"]["games"], json!([]));
        for filters in [
            json!({"scope":"all"}),
            json!({"matchType":"bot","people":2}),
            json!({"days":7,"matchType":"rated"}),
            json!({"matchType":"human"}),
        ] {
            assert_eq!(
                read(&app, "stats.numbers", &filters).await,
                expected.read("alice", "stats.numbers", &filters).unwrap()
            );
        }
        // Failure after staging a room must leave both SQL and the clock intact.
        control
            .batch_execute("ALTER TABLE qk_rooms ADD CONSTRAINT reject_new CHECK (false) NOT VALID")
            .await?;
        assert!(write(&app, "play.create", &json!({})).await.is_err());
        assert_eq!(
            read(&app, "play.lobby", &json!({})).await["rooms"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        control
            .batch_execute("ALTER TABLE qk_rooms DROP CONSTRAINT reject_new")
            .await?;
        write(&app, "math.mark", &json!({"kind":"lookup","number":"101"}))
            .await
            .unwrap();
        write(&app, "play.leave", &live).await.unwrap();

        // Force failure after the room UPDATE, while inserting the results.
        // A retry must finish the same game exactly once.
        write(
            &app,
            "play.solo",
            &json!({"level":1,"settings":{"handSize":3,"deck":"6*X"}}),
        )
        .await
        .unwrap();
        let game = read(&app, "play.lobby", &json!({})).await["rooms"][0].clone();
        write(
            &app,
            "play.action",
            &json!({"id":game["id"],"index":0,
            "action":{"type":"play","cards":["X","X"],"jokers":[2,3]}}),
        )
        .await
        .unwrap();
        control
            .batch_execute(
                "ALTER TABLE qk_results ADD CONSTRAINT reject_results CHECK(false) NOT VALID",
            )
            .await?;
        assert!(write(&app, "play.leave", &game).await.is_err());
        assert_eq!(read(&app, "play.room", &game).await["phase"], "playing");
        assert!(
            !control
                .query_one(
                    "SELECT finished FROM qk_rooms WHERE id=$1",
                    &[&game["id"].as_str().unwrap()]
                )
                .await?
                .get::<_, bool>(0)
        );
        control
            .batch_execute("ALTER TABLE qk_results DROP CONSTRAINT reject_results")
            .await?;
        write(&app, "play.leave", &game).await.unwrap();
        assert!(app.db.read().await.users.is_empty());
        assert_eq!(json!(&*app.db.read().await)["play"]["rooms"], json!({}));
        assert_eq!(
            read(&app, "stats.history", &json!({})).await[0]["id"],
            game["id"]
        );
        let numbers = read(&app, "stats.numbers", &json!({})).await;
        assert_eq!(
            numbers["leads"],
            json!([{"size":2,"firstCards":2,"starter":true,
            "opening":true,"outcome":"other","count":1,"wins":0}])
        );
        // Unrelated history should not increase the resident or per-user state.
        control
            .batch_execute(
                "INSERT INTO
                    qk_encounters(uid,at_ms,kind,number,prime,cards,link,hnp,discovery)
                SELECT 'bob',i,'lookup','47',true,'','','f','f' FROM
                    generate_series(1,20000) i",
            )
            .await?;
        drop(app);
        // Both versions predate traQ. Only version 1 lacks turn summaries.
        control
            .batch_execute(
                "ALTER TABLE qk_hands DROP COLUMN field_play; DROP TABLE qk_feedback; ALTER TABLE qk_users DROP COLUMN traq_id,
                DROP COLUMN icon_id, DROP COLUMN icon_png",
            )
            .await?;
        if items {
            control
                .batch_execute(
                    "ALTER TABLE qk_rooms DROP COLUMN turn_summary; UPDATE qk_schema SET version=1",
                )
                .await?;
        } else {
            control
                .batch_execute("UPDATE qk_schema SET version=2")
                .await?;
        }
        let (pg, db) = Postgres::open(&url).await?;
        assert_eq!(
            control
                .query_one(
                    "SELECT count(*) FROM qk_rooms WHERE finished AND turn_summary IS NOT NULL",
                    &[]
                )
                .await?
                .get::<_, i64>(0),
            2
        );
        assert_eq!(
            control
                .query_one("SELECT version FROM qk_schema", &[])
                .await?
                .get::<_, i32>(0),
            7
        );
        let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
        assert_eq!(read(&app, "stats.numbers", &json!({})).await, numbers);
        assert_eq!(read(&app, "me", &json!({})).await["traq"], false);
        assert_eq!(
            json!(&*app.db.read().await)["stats"],
            json!(Db::default())["stats"]
        );
        assert_eq!(read(&app, "stats.profile", &json!({})).await["games"], 2);
        let book = read(&app, "stats.book", &json!({})).await;
        assert_eq!(book["entries"].as_array().unwrap().len(), 4);
        assert!(!book["missing"].as_array().unwrap().contains(&json!("11")));
        assert_eq!(
            read(&app, "play.lobby", &json!({})).await["rooms"],
            json!([])
        );
        // Cross a portal boundary. A game with only the resignation move
        // still matches an unrestricted move search.
        for _ in 0..7 {
            write(&app, "play.solo", &json!({"level":1})).await.unwrap();
            let room = read(&app, "play.lobby", &json!({})).await["rooms"][0].clone();
            write(&app, "play.leave", &room).await.unwrap();
        }
        let history = read(&app, "stats.history", &json!({})).await;
        let searched = read(&app, "stats.history", &json!({"search":{}})).await;
        assert_eq!(searched.as_array().unwrap().len(), 9);
        assert_eq!(searched[8]["id"], finished["id"]);
        for (i, row) in searched.as_array().unwrap().iter().enumerate() {
            assert_eq!(row["id"], history[i]["id"]);
        }
        drop(app);
        // Version 3 already has traQ accounts. Preserve them when adding feedback.
        control
            .batch_execute(
                "ALTER TABLE qk_hands DROP COLUMN field_play; DROP TABLE qk_feedback; UPDATE qk_schema SET version=3;
                 ALTER TABLE qk_users DROP COLUMN icon_id, DROP COLUMN icon_png;
                 UPDATE qk_users SET traq_id='existing' WHERE id='alice'",
            )
            .await?;
        let (pg, db) = Postgres::open(&url).await?;
        let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
        assert_eq!(read(&app, "me", &json!({})).await["traq"], true);
        write(&app, "feedback.add", &json!({"message":"test"}))
            .await
            .unwrap();
        drop(app);
        control
            .batch_execute(
                "ALTER TABLE qk_hands DROP COLUMN field_play;
                 ALTER TABLE qk_users DROP COLUMN icon_id, DROP COLUMN icon_png;
                 UPDATE qk_users SET icon=to_json('A'::text) WHERE id='alice';
                 UPDATE qk_schema SET version=4",
            )
            .await?;
        let (pg, db) = Postgres::open(&url).await?;
        let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
        let me = read(&app, "me", &json!({})).await;
        assert_eq!(me["icon"], "A");
        assert!(me.get("iconUrl").is_none());
        let pixels = STANDARD.encode(vec![255; 128 * 128 * 4]);
        write(
            &app,
            "users.edit",
            &json!({"name":"alice","icon":"A","iconRgba":pixels}),
        )
        .await
        .unwrap();
        let url_before = read(&app, "me", &json!({})).await["iconUrl"].clone();
        drop(app);
        // Version 5 has icons and a separate table that new installations omit.
        control
            .batch_execute(
                "ALTER TABLE qk_hands DROP COLUMN field_play;
                 CREATE TABLE qk_reports (id text PRIMARY KEY);
                 INSERT INTO qk_reports VALUES ('old');
                 UPDATE qk_schema SET version=5",
            )
            .await?;
        let (pg, db) = Postgres::open(&url).await?;
        assert!(
            control
                .query_one(
                    "SELECT version=7 AND to_regclass('qk_reports') IS NULL
                     AND EXISTS (SELECT 1 FROM qk_legacy_reports WHERE id='old') FROM qk_schema",
                    &[],
                )
                .await?
                .get::<_, bool>(0)
        );
        let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
        assert_eq!(read(&app, "me", &json!({})).await["iconUrl"], url_before);
        drop(app);
        control
            .batch_execute(
                "ALTER TABLE qk_hands DROP COLUMN field_play; UPDATE qk_schema SET version=6",
            )
            .await?;
        let (pg, db) = Postgres::open(&url).await?;
        let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
        assert_eq!(
            read(&app, "stats.numbers", &json!({})).await["leads"],
            numbers["leads"]
        );
        let version = url_before
            .as_str()
            .unwrap()
            .strip_prefix("/api/icons/alice/")
            .unwrap();
        assert!(app.icon("alice", version).await?.is_some());
        let row = control
            .query_one("SELECT sender,message FROM qk_feedback", &[])
            .await?;
        assert_eq!(row.get::<_, &str>(0), "alice");
        assert_eq!(row.get::<_, &str>(1), "test");
        drop(app);
        control
            .batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
            .await?;
    }
    Ok(())
}
