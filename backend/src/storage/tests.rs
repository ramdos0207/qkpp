//! Run against an isolated PostgreSQL instance. All DDL is scoped to a
//! randomly named schema, including checks for incompatible schemas.
use super::*;
use crate::{User, auth::Session, encounter, id, now};
use serde_json::json;

#[test]
fn file_store_checks_the_format_and_version_before_reading_data() {
    let (db, _, _) = fixture();
    let snapshot = |version| {
        serde_json::to_vec(&Snapshot {
            format: SNAPSHOT_FORMAT,
            version,
            data: &db,
        })
        .unwrap()
    };
    let current = 1 + FILE_MIGRATIONS.len() as i32;
    let read = |bytes: &[u8]| read_snapshot(bytes, FILE_MIGRATIONS);
    assert_eq!(json!(read(&snapshot(current)).unwrap()), json!(db));
    for invalid in [
        serde_json::to_vec(&db).unwrap(),
        serde_json::to_vec(&json!({"version":1,"data":db})).unwrap(),
        serde_json::to_vec(&json!({"format":"other","version":1,"data":db})).unwrap(),
        snapshot(0),
        snapshot(current + 1),
    ] {
        assert!(read(&invalid).is_err());
    }
    let invalid = json!({"format":SNAPSHOT_FORMAT,"version":current,"data":{}});
    assert!(read(&serde_json::to_vec(&invalid).unwrap()).is_err());
}

#[test]
fn v1_revokes_only_retired_logins() -> Result {
    let (db, _, _) = fixture();
    let mut data = json!(db);
    for user in data["users"].as_object_mut().unwrap().values_mut() {
        let user = user.as_object_mut().unwrap();
        user.remove("identities");
        user.remove("email_verified");
    }
    data["users"]["bob"]["traq_id"] = json!("former");
    data["sessions"]["former"] = json!({"uid":"bob","expires":now()+60000});
    let snapshot = json!({"format":SNAPSHOT_FORMAT,"version":1,"data":data});
    let migrated = read_snapshot(&serde_json::to_vec(&snapshot)?, FILE_MIGRATIONS)?;
    assert_eq!(json!(migrated), json!(db));
    Ok(())
}

#[test]
fn file_migrations_run_in_order_before_typed_decoding() {
    let (db, _, _) = fixture();
    let mut data = json!(db);
    let accounts = data.as_object_mut().unwrap().remove("users").unwrap();
    data["accounts"] = accounts;
    let input = serde_json::to_vec(&Snapshot {
        format: SNAPSHOT_FORMAT,
        version: 1,
        data,
    })
    .unwrap();
    let steps: &[FileMigration] = &[
        |data| {
            data["members"] = data
                .as_object_mut()
                .unwrap()
                .remove("accounts")
                .ok_or("missing accounts")?;
            Ok(())
        },
        |data| {
            data["users"] = data
                .as_object_mut()
                .unwrap()
                .remove("members")
                .ok_or("missing members")?;
            Ok(())
        },
    ];
    assert!(read_snapshot(&input, &[]).is_err());
    assert!(read_snapshot(&input, &[|_| Err("failed".into())]).is_err());
    assert_eq!(json!(read_snapshot(&input, steps).unwrap()), json!(db));
    let current = serde_json::to_vec(&Snapshot {
        format: SNAPSHOT_FORMAT,
        version: 3,
        data: &db,
    })
    .unwrap();
    assert_eq!(json!(read_snapshot(&current, steps).unwrap()), json!(db));
}

#[tokio::test]
async fn legacy_practice_gets_one_persisted_week_of_grace() -> Result {
    let (mut db, _, _) = fixture();
    let practice = db.write(
        "alice",
        "play.practice",
        &json!({
            "level":1,"seat":0,"position":{
                "settings":{},"hands":[["3"],["5"]],"deck":[],"turn":0,"revolution":false
            }
        }),
    )?;
    let key = practice["id"].as_str().unwrap();
    let mut data = json!(db);
    let room = data["play"]["rooms"][key].as_object_mut().unwrap();
    room.remove("creator");
    room.remove("idle_deadline");
    let mut db: Db = serde_json::from_value(data)?;
    let path = env::temp_dir().join(format!("qk-{}.json", id()));
    let store = Store::File(path.clone());
    let start = now();
    store.upgrade_rooms(&mut db).await?;
    let bytes = fs::read(&path).await?;
    fs::remove_file(path).await?;
    let mut reloaded = read_snapshot(&bytes, FILE_MIGRATIONS)?;
    let room = &json!(reloaded)["play"]["rooms"][key];
    assert_eq!(room["creator"], "alice");
    assert!(room["idle_deadline"].as_i64().unwrap() >= start + 7 * 86_400_000);
    assert!(!reloaded.play.upgrade_rooms(start + 86_400_000));
    Ok(())
}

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
    (db, room, live)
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
async fn postgres_schema_roundtrip_and_rollback() -> Result {
    let socket = env::var("QK_TEST_POSTGRES_SOCKET")?;
    let base = format!("host={socket} user=postgres dbname=postgres");
    let mut control = connect(&base, Default::default()).await?;
    let (expected, finished, live) = fixture();
    let schema = format!("qk_test_{}", id());
    control
        .batch_execute(&format!("CREATE SCHEMA {schema}; SET search_path={schema}"))
        .await?;
    let url = format!("{base} options='-c search_path={schema}'");
    // An unversioned store and a pre-release store with the same number must be
    // refused without changing the existing database.
    control
        .batch_execute("CREATE TABLE qk_state(id integer); INSERT INTO qk_state VALUES(1)")
        .await?;
    assert!(Postgres::open(&url).await.is_err());
    assert!(
        control
            .query_one(
                "SELECT to_regclass('qk_schema') IS NULL AND EXISTS (SELECT FROM qk_state)",
                &[]
            )
            .await?
            .get::<_, bool>(0)
    );
    control
        .batch_execute(
            "DROP TABLE qk_state;
             CREATE TABLE qk_schema(version integer);
             INSERT INTO qk_schema VALUES (1)",
        )
        .await?;
    let error = Postgres::open(&url).await.err().unwrap();
    assert_eq!(error.to_string(), "Unsupported QK++ database format");
    assert_eq!(
        control
            .query_one("SELECT version FROM qk_schema", &[])
            .await?
            .get::<_, i32>(0),
        1
    );
    control.batch_execute("DROP TABLE qk_schema").await?;

    // Test-only migrations in the temporary schema. The second DDL failure
    // must undo the first step and the version bump in the same transaction.
    let tx = control.transaction().await?;
    initialize(&tx, &[]).await?;
    tx.batch_execute("CREATE TABLE probe(n integer); INSERT INTO probe VALUES (3)")
        .await?;
    tx.commit().await?;
    let tx = control.transaction().await?;
    let first = "UPDATE probe SET n=n+2";
    assert!(
        initialize(&tx, &[first, "CREATE TABLE probe(n integer)"])
            .await
            .is_err()
    );
    tx.rollback().await?;
    let row = control
        .query_one("SELECT version,n FROM qk_schema,probe", &[])
        .await?;
    assert_eq!((row.get::<_, i32>(0), row.get::<_, i32>(1)), (1, 3));
    let tx = control.transaction().await?;
    let steps = [first, "UPDATE probe SET n=n*2"];
    initialize(&tx, &steps).await?;
    initialize(&tx, &steps).await?;
    assert!(initialize(&tx, &[]).await.is_err());
    let row = tx
        .query_one("SELECT version,n FROM qk_schema,probe", &[])
        .await?;
    assert_eq!((row.get::<_, i32>(0), row.get::<_, i32>(1)), (3, 10));
    tx.rollback().await?;
    control.batch_execute("DROP TABLE probe;
        INSERT INTO qk_users(id,handle,name,email,password_hash,created_ms,deleted,suspended,icon,prefs,privacy,favorite,bio,traq_id)
        SELECT id,id,id,''::bytea,'',1,false,false,'null','null','{}','','null',subject
        FROM (VALUES ('legacy','former'),('existing',NULL)) AS old(id,subject);
        INSERT INTO qk_sessions SELECT id,id,1 FROM qk_users").await?;
    let (pg, _) = Postgres::open(&url).await?;
    let tables = control
        .query(
            "SELECT tablename FROM pg_tables WHERE schemaname = current_schema()",
            &[],
        )
        .await?;
    assert_eq!(tables.len(), 30);
    let migrated = control
        .query_one(
            "SELECT uid,email_verified FROM qk_sessions JOIN qk_credentials ON id=uid",
            &[],
        )
        .await?;
    assert_eq!(migrated.get::<_, String>(0), "existing");
    assert!(!migrated.get::<_, bool>(1));
    control
        .batch_execute("DELETE FROM qk_sessions; DELETE FROM qk_users")
        .await?;
    let mut writer = pg.writer.lock().await;
    let tx = writer.transaction().await?;
    persist(&tx, &Db::default(), &expected).await?;
    // Simulate a live room from before creator quotas. Its chat is stored
    // separately and must survive the one-time state update.
    tx.execute("UPDATE qk_rooms SET state=(state::jsonb - 'creator' - 'idle_deadline')::json WHERE NOT finished", &[]).await?;
    tx.commit().await?;
    drop(writer);
    drop(pg);
    let (pg, mut db) = Postgres::open(&url).await?;
    let store = Store::Postgres(Box::new(pg));
    store.upgrade_rooms(&mut db).await?;
    drop(store);
    let (pg, mut db) = Postgres::open(&url).await?;
    assert!(!db.play.upgrade_rooms(now()));
    assert_eq!(
        json!(db)["play"]["rooms"][live["id"].as_str().unwrap()]["creator"],
        "alice"
    );
    assert!(db.users.is_empty() && db.sessions.is_empty());
    assert_eq!(json!(db)["stats"], json!(Db::default())["stats"]);
    assert_eq!(json!(db)["play"]["rooms"].as_object().unwrap().len(), 1);
    let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
    assert!(Postgres::open(&url).await.is_err());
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
    let site = json!({"scope":"all","view":"summary"});
    let before = read(&app, "stats.book", &site).await;
    assert_eq!(before, expected.read("alice", "stats.book", &site).unwrap());
    let hand = &read(&app, "play.room", &game).await["eventView"]["hands"][0];
    let a = hand[0]["id"].as_u64().unwrap();
    let b = hand[1]["id"].as_u64().unwrap();
    write(
            &app,
            "play.action",
            &json!({"id":game["id"],"index":0,
            "action":{"id":"play","cards":{"cards":[a,b]},"declarations":{(a.to_string()):2,(b.to_string()):3}}}),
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
    assert_eq!(read(&app, "stats.book", &site).await, before);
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
    // The custom deck produces a self-report, absent from site totals.
    assert_eq!(read(&app, "stats.book", &site).await, before);
    assert!(app.db.read().await.users.is_empty());
    assert_eq!(json!(&*app.db.read().await)["play"]["rooms"], json!({}));
    assert_eq!(
        read(&app, "stats.history", &json!({})).await[0]["id"],
        game["id"]
    );
    assert_eq!(
        read(&app, "stats.numbers", &json!({"scope":"all"})).await["games"],
        2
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
        1 + SQL_MIGRATIONS.len() as i32
    );
    let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
    assert_eq!(read(&app, "stats.numbers", &json!({})).await, numbers);
    assert_eq!(read(&app, "me", &json!({})).await["providers"], json!([]));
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
    // A new official play must invalidate the aggregate after commit.
    assert_eq!(read(&app, "stats.book", &site).await, before);
    {
        let mut live = app.db.write().await;
        let mut writer = app.store.writer().await;
        let mut change = writer.begin(&live).await?;
        change
            .load("token", "alice", Some("math.mark"), &json!({}))
            .await?;
        let mut next = change.before.clone();
        encounter(&mut next, "alice", "play", "97", "97", "/math");
        app.commit(&mut live, change, next, None).await?;
    }
    assert_eq!(read(&app, "stats.book", &site).await["matched"], 3);
    drop(app);
    let (pg, db) = Postgres::open(&url).await?;
    let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
    write(&app, "feedback.add", &json!({"message":"test"}))
        .await
        .unwrap();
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
    let (pg, db) = Postgres::open(&url).await?;
    let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
    assert_eq!(read(&app, "me", &json!({})).await["iconUrl"], url_before);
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
    Ok(())
}

/// 50 players, four two-player games each per day for a year. The queries here
/// use summaries only. No synthetic room state should be opened as a replay.
#[tokio::test]
#[ignore = "requires QK_TEST_POSTGRES_SOCKET (dedicated PostgreSQL 16)"]
async fn postgres_year_of_activity() -> Result {
    let socket = env::var("QK_TEST_POSTGRES_SOCKET")?;
    let base = format!("host={socket} user=postgres dbname=postgres");
    let control = connect(&base, Default::default()).await?;
    let schema = format!("qk_year_{}", id());
    control
        .batch_execute(&format!("CREATE SCHEMA {schema}; SET search_path={schema}"))
        .await?;
    let url = format!("{base} options='-c search_path={schema}'");
    let (pg, db) = Postgres::open(&url).await?;
    let app = Server::new(Store::Postgres(Box::new(pg)), db, None);
    control.batch_execute(r#"
        CREATE TEMP TABLE players AS
            SELECT n, CASE WHEN n=0 THEN 'alice' ELSE 'u'||n END AS uid FROM generate_series(0,49) n;
        INSERT INTO qk_users(id,handle,name,email,password_hash,created_ms,deleted,suspended,icon,prefs,privacy,favorite,bio)
            SELECT uid,uid,uid,''::bytea,'',0,false,false,'""','{}','{}','','""' FROM players;
        INSERT INTO qk_sessions VALUES ('token','alice',4000000000000);
        INSERT INTO qk_sessions SELECT uid||'-token',uid,4000000000000 FROM players;
        INSERT INTO qk_rooms
            SELECT 'g'||i,uid,true,'public','{}',json_build_object('turns',i%70,'fields','[]'::json,'moreFields',false)
            FROM generate_series(1,36500) i JOIN players ON n=i%50;
        INSERT INTO qk_matches(room,finished_ms,preset,label,ranked,official,plays,people,has_bot)
            SELECT 'g'||i,1700000000000+i::bigint*864000,'standard','"test"',i%3=0,true,10,2,false
            FROM generate_series(1,36500) i;
        INSERT INTO qk_results(room,match_seq,position,actor,place,won,departed)
            SELECT room,seq,abs(pos-seq%2),uid,abs(pos-seq%2)+1,pos=(seq%2),false
            FROM qk_matches CROSS JOIN generate_series(0,1) pos
            JOIN players ON true WHERE n=(seq+pos)%50;
        INSERT INTO qk_hands(room,step,actor,number,cards,prime,penalty,went_out,factors,used_joker,cut,field_play)
            SELECT room,i,actor,CASE WHEN i<=2 THEN '7' ELSE ((match_seq*10+i)%30000+100)::text END,
                CASE WHEN i<=2 THEN '7' ELSE '1234' END,true,false,false,false,false,false,
                CASE WHEN i%2=0 THEN json_build_object('answered', i%4=0) ELSE
                    json_build_object('starter',true,'opening',i=1,'firstCards',1,'outcome','other') END
            FROM qk_results CROSS JOIN generate_series(1,10) i WHERE position=i%2;
        INSERT INTO qk_encounters(uid,at_ms,kind,number,prime,cards,link,hnp,discovery)
            SELECT actor,finished_ms,'play',number,true,cards,'/replay/'||room||'/'||step,false,false
            FROM qk_hands JOIN qk_matches USING(room) ORDER BY seq, step;
        ANALYZE qk_rooms; ANALYZE qk_matches; ANALYZE qk_results; ANALYZE qk_hands; ANALYZE qk_encounters;
    "#).await?;
    for (op, data) in [
        ("stats.history", json!({})),
        (
            "stats.history",
            json!({"scope":"all","filter":{"sort":"old"}}),
        ),
        (
            "stats.history",
            json!({"scope":"all","filter":{"sort":"turns"}}),
        ),
        (
            "stats.history",
            json!({"scope":"all","filter":{"q":"not-found"}}),
        ),
        ("stats.detail", json!({"number":"7"})),
        ("stats.book", json!({"scope":"all","view":"summary"})),
        (
            "stats.book",
            json!({"scope":"all","view":"page","filter":{"order":"frequent"}}),
        ),
        ("stats.numbers", json!({"scope":"all"})),
    ] {
        let started = std::time::Instant::now();
        let result = read(&app, op, &data).await;
        let bytes = serde_json::to_vec(&result)?.len();
        eprintln!("{op} {data} {:?}, {bytes} bytes", started.elapsed());
        match op {
            "stats.history" if data["filter"]["q"].is_string() => assert_eq!(result, json!([])),
            "stats.history" => {
                let rows = result.as_array().unwrap();
                assert_eq!(rows.len(), 100);
                let mut next = data.clone();
                next["before"] = rows[99]["id"].clone();
                let more = read(&app, op, &next).await;
                let more = more.as_array().unwrap();
                assert_eq!(more.len(), 100);
                assert!(
                    more.iter()
                        .all(|g| !rows.iter().any(|p| p["id"] == g["id"]))
                );
                if data["filter"]["sort"] == "old" {
                    assert_eq!(more[0]["id"], "g101")
                }
                if data["filter"]["sort"] == "turns" {
                    assert_eq!(more[0]["turns"], 69)
                }
            }
            "stats.detail" => {
                assert_eq!(result["total"], 1460);
                assert_eq!(result["personal"].as_array().unwrap().len(), 50);
                assert_eq!(result["site"].as_array().unwrap().len(), 100);
                let next = read(&app, op, &json!({"number":"7","offset":1450})).await;
                assert_eq!(next["personal"][9], result["earliest"]);
                assert_eq!(next["recipes"], json!(["7"]));
            }
            "stats.book" => {
                assert_eq!(result["matched"], 24001);
                assert_eq!(result["entries"].as_array().unwrap().len(), 36);
                if data["view"] == "page" {
                    assert_eq!(result["entries"][0]["count"], 73000)
                }
            }
            _ => {
                assert_eq!(result["games"], 36500);
                assert_eq!(result["wins"], 1460);
                assert!(!result["leads"].as_array().unwrap().is_empty());
                assert!(!result["replySizes"].as_array().unwrap().is_empty());
            }
        }
    }
    // Query the same aggregate from independent sessions. The shared index
    // must not include the identity attached to any earlier response.
    let started = std::time::Instant::now();
    let mut clients = tokio::task::JoinSet::new();
    for i in 0..50 {
        let app = app.clone();
        clients.spawn(async move {
            let uid = if i == 0 {
                "alice".to_owned()
            } else {
                format!("u{i}")
            };
            let token = format!("{uid}-token");
            let data = json!({"scope":"all","view":"page","filter":{"offset":36*i}});
            let (_, response) = app
                .snapshot(&token, Some(&uid), "stats.book", &data)
                .await
                .unwrap();
            let page = response.unwrap().unwrap();
            assert_eq!(page["owner"]["id"], uid);
            let (_, summary) = app
                .snapshot(&token, Some(&uid), "stats.numbers", &json!({"scope":"all"}))
                .await
                .unwrap();
            assert_eq!(
                summary.unwrap().unwrap()["wins"],
                if i % 2 == 0 { 1460 } else { 0 }
            );
            assert_eq!(page["matched"], 24001);
            assert_eq!(page["entries"].as_array().unwrap().len(), 36);
        });
    }
    while let Some(result) = clients.join_next().await {
        result?;
    }
    eprintln!(
        "50 concurrent site book pages and reports (cached) {:?}",
        started.elapsed()
    );
    drop(app);
    control
        .batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
        .await?;
    Ok(())
}
