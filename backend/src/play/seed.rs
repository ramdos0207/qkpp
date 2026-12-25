//! Run official strategies on registered seats. No live table, turn notices
//! or intermediate results are published while the bots are playing.
use super::{Mode, Player, Room, Settings};
use crate::{App, Db, Reply, User, auth, id, now, stats};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

pub(super) const HANDLES: [&str; 5] = ["alpha", "beta", "gamma", "delta", "epsilon"];
const DENIED: &str = "初期データをシードできるのは管理者だけです。";

pub(super) struct Fixture {
    pub id: String,
    preset: &'static str,
    seats: Vec<usize>,
}

pub(super) static SCHEDULE: LazyLock<Vec<Fixture>> = LazyLock::new(|| {
    let mut games = Vec::new();
    for preset in Settings::preset_ids() {
        // Normal rooms have random UUIDs. Stable keys make retries safe across restarts.
        for a in 0..HANDLES.len() {
            for b in a + 1..HANDLES.len() {
                games.push(Fixture {
                    id: format!("seed-{preset}-{a}-{b}"),
                    preset,
                    seats: vec![a, b],
                });
            }
        }
        games.push(Fixture {
            id: format!("seed-{preset}-all"),
            preset,
            seats: (0..HANDLES.len()).collect(),
        });
    }
    games
});

struct Participant {
    user: User,
    create: bool,
}

fn roster(db: &Db) -> Result<Vec<Participant>, String> {
    HANDLES
        .iter()
        .map(|&handle| {
            let existing = db.users.values().find(|u| u.handle == handle);
            if existing.is_some_and(|u| u.deleted || u.suspended) {
                return Err(format!(
                    "@{handle} は利用できません。アカウントの状態を確認してください。"
                ));
            }
            Ok(Participant {
                // No credentials or private settings go into the simulation.
                user: User {
                    id: existing.map_or_else(id, |u| u.id.clone()),
                    name: existing.map_or_else(|| handle.into(), |u| u.name.clone()),
                    handle: handle.into(),
                    created: existing.map_or_else(now, |u| u.created),
                    ..Default::default()
                },
                create: existing.is_none(),
            })
        })
        .collect()
}

fn add_missing(db: &mut Db, players: &[Participant]) -> Result<(), String> {
    for player in players {
        let user = &player.user;
        let current = db.users.values().find(|u| u.handle == user.handle);
        match current {
            None if player.create => {
                db.users.insert(user.id.clone(), user.clone());
            }
            Some(u) if !player.create && u.id == user.id && !u.suspended && !u.deleted => {}
            _ => return Err("参加者が変わりました。確認してから再度お試しください。".into()),
        }
    }
    Ok(())
}

impl Fixture {
    fn saved(&self, db: &Db) -> bool {
        stats::finished_at(db, &self.id).is_some()
    }

    fn play(&self, players: &[Participant], deal: u64) -> Result<Room, String> {
        // Defer conclusion until the real transaction has loaded current ratings,
        // discoveries and awards. The temporary turn notifications stay here.
        let mut scratch = Db {
            pending: Some(Default::default()),
            ..Default::default()
        };
        for &index in &self.seats {
            let user = &players[index].user;
            scratch.users.insert(user.id.clone(), user.clone());
        }
        let mut room = Room::new(&players[self.seats[0]].user.id, now());
        room.id.clone_from(&self.id);
        room.config.settings = Settings::preset(self.preset);
        room.config.capacity = self.seats.len();
        room.config.ranked = true;
        room.config.clock.mode = Mode::None;
        for &index in &self.seats[1..] {
            room.players
                .push(Player::human(&players[index].user.id, true));
        }
        room.start_with_seed(&mut scratch, room.created, deal)?;
        while !room.done() {
            let table = room.event_game.as_ref().unwrap();
            let seat = table.turn();
            let index = table.revision();
            let level = self.seats[seat] as u8 + 1;
            let (action, _) = table.sandbox().bot_turn_in_room(
                seat,
                level,
                deal * 1051 + index as u64,
                &room.players[seat].policy,
                true,
            )?;
            room.event_step(&mut scratch, seat, Some((index, action)), false, now())?;
        }
        room.record().ok_or("数譜を復元できませんでした。")?;
        Ok(room)
    }
}

#[derive(Default, Serialize)]
pub(crate) struct Progress {
    running: bool,
    completed: usize,
    total: usize,
    error: Option<String>,
}

fn authorize(db: &Db, uid: &str, token: &str) -> Result<(), String> {
    if auth::identify(db, token).as_deref() != Some(uid) || !db.users[uid].admin() {
        return Err(DENIED.into());
    }
    Ok(())
}

pub(crate) async fn request(server: &App, uid: &str, token: &str, op: &str) -> Reply {
    let (db, _) = server.snapshot(token, Some(uid), op, &Value::Null).await?;
    authorize(&db, uid, token)?;
    let mut progress = server.seed.lock().unwrap();
    if progress.total == 0 {
        progress.total = SCHEDULE.len();
        progress.completed = SCHEDULE.iter().filter(|g| g.saved(&db)).count();
    }
    if op == "admin.seed" && !progress.running && progress.completed < progress.total {
        let players = Arc::new(roster(&db)?);
        let games: Vec<_> = SCHEDULE
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.saved(&db))
            .collect();
        let saved = progress.total - games.len();
        progress.running = true;
        progress.error = None;
        progress.completed = saved;
        let server = server.clone();
        let uid = uid.to_owned();
        let token = token.to_owned();
        db.refresh_user(&uid);
        tokio::spawn(async move {
            let result = run(&server, &uid, &token, players, games).await;
            {
                let mut progress = server.seed.lock().unwrap();
                progress.running = false;
                if let Err(error) = result {
                    progress.error = Some(error);
                    progress.completed = saved;
                }
            }
            server.db.read().await.refresh_user(&uid);
        });
    }
    Ok(json!(&*progress))
}

async fn run(
    server: &App,
    uid: &str,
    token: &str,
    players: Arc<Vec<Participant>>,
    games: Vec<(usize, &'static Fixture)>,
) -> Result<(), String> {
    let mut rooms = Vec::with_capacity(games.len());
    for (index, fixture) in games {
        let roster = players.clone();
        // Fixed, distinct deals keep this initial set reproducible.
        let room = tokio::task::spawn_blocking(move || fixture.play(&roster, 57 + index as u64))
            .await
            .map_err(|_| "対局を生成できませんでした。もう一度お試しください。")??;
        rooms.push(room);
        server.seed.lock().unwrap().completed += 1;
        server.db.read().await.refresh_user(uid);
    }

    // Recheck authorization and the roster in the transaction. A concurrent
    // registration or withdrawal must never replace or resurrect an account.
    let mut current = server.db.write().await;
    let mut writer = server.store.writer().await;
    let mut change = writer.begin(&current).await?;
    change
        .load(token, uid, Some("admin.seed"), &Value::Null)
        .await?;
    authorize(&change.before, uid, token)?;
    let mut db = change.before.clone();
    add_missing(&mut db, &players)?;
    for mut room in rooms {
        if stats::finished_at(&db, &room.id).is_none() {
            room.finish(&mut db);
            db.play.rooms.insert(room.id.clone(), room.into());
        }
    }
    server.commit(&mut current, change, db, None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_keeps_existing_accounts_and_detects_concurrent_changes() {
        let mut db = Db::default();
        let original = User {
            id: id(),
            handle: "alpha".into(),
            name: "別の表示名".into(),
            email: "sample@example.invalid".into(),
            ..Default::default()
        };
        let empty = roster(&db).unwrap();
        db.users.insert(original.id.clone(), original.clone());
        assert!(add_missing(&mut db, &empty).is_err());

        let players = roster(&db).unwrap();
        let mut staged = db.clone();
        add_missing(&mut staged, &players).unwrap();
        assert_eq!(staged.users.len(), 5);
        assert!(staged.users[&original.id] == original);
        for player in &players[1..] {
            let u = &staged.users[&player.user.id];
            assert!(
                u.registered()
                    && u.email.is_empty()
                    && u.password.is_empty()
                    && u.identities.is_empty()
            );
        }
        db.users.remove(&original.id);
        assert!(add_missing(&mut db, &players).is_err());
    }

    #[test]
    fn seeded_game_uses_account_seats_and_only_scores_at_commit() {
        let mut db = Db::default();
        let players = roster(&db).unwrap();
        add_missing(&mut db, &players).unwrap();
        let fixture = &SCHEDULE[0];
        let mut room = fixture.play(&players, 57).unwrap();
        assert!(room.done());
        assert!(!room.record().unwrap().log.is_empty());
        assert!(room.players.iter().all(|p| p.level == 0 && p.wins == 0));
        assert!(!fixture.saved(&db));
        room.finish(&mut db);
        assert!(fixture.saved(&db));
        assert_eq!(room.players.iter().map(|p| p.wins).sum::<usize>(), 1);
        for p in &room.players {
            assert_eq!(stats::profile(&db, &p.uid)["ratedGames"], 1);
        }
    }
}
