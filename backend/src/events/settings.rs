use super::*;
use crate::social::member;

pub(super) fn save(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    let old = if op == "events.update" {
        let e = db
            .events
            .list
            .iter()
            .find(|e| e.id == field(data, "id"))
            .ok_or_else(missing)?;
        if !e.host(uid) || e.status() != "open" || data["version"] != e.version {
            return Err("大会を更新できません。設定と進行状況を確認してください。".into());
        }
        Some(e)
    } else {
        None
    };
    let target = data
        .get("target")
        .map_or(Some(1), Value::as_u64)
        .unwrap_or_default() as usize;
    let preset = field(data, "preset");
    let mode = field(data, "mode");
    let club = field(data, "club");
    let team_size = data
        .get("teamSize")
        .map_or(Some(1), Value::as_u64)
        .unwrap_or(0) as usize;
    let start = data["start"].as_i64().unwrap_or_default();
    let rounds = data["rounds"].as_u64().unwrap_or(5) as usize;
    if !matches!(mode, "swiss" | "league" | "knockout")
        || qk_engine::Settings::preset(preset).preset != preset
        || !(1..=32).contains(&rounds)
        || !(1..=99).contains(&target)
        || !matches!(team_size, 1 | 3 | 5)
        || (team_size > 1 && !club.is_empty())
        || start <= 0
        || start > now() + 10 * 366 * 86_400_000_i64
        || (!club.is_empty() && !member(db, club, uid) && !old.is_some_and(|e| e.club == club))
    {
        return Err("大会形式、ルール、日程と参加条件を確認してください。".into());
    }
    let about = field(data, "about");
    let venue = field(data, "venue");
    if about.chars().count() > 1000 || venue.chars().count() > 80 {
        return Err("大会説明は1000文字、会場名は80文字以内にしてください。".into());
    }
    let setup = play::Tournament::configure(db, uid, data, old.and_then(|e| e.setup.as_ref()))?;
    let version = id();
    let id = old.map_or_else(id, |e| e.id.clone());
    let name = text(data, "name", 48)?;
    let mut event = Event {
        version,
        target,
        hosts: vec![],
        chat: vec![],
        bots: HashMap::new(),
        withdrawn: vec![],
        spectator_hands: setup.config.spectator_hands,
        setup: Some(setup),
        id: id.clone(),
        name,
        owner: uid.into(),
        about: about.into(),
        start,
        mode: mode.into(),
        onsite: data["onsite"] == true,
        venue: venue.into(),
        rounds,
        preset: preset.into(),
        club: club.into(),
        team_size,
        teams: vec![],
        entries: vec![],
        checked: vec![],
        players: vec![],
        tables: vec![],
        round: 0,
        ended: false,
        cancelled: false,
    };
    if let Some(old) = old {
        let reset = old.team_size != team_size;
        if reset && !old.entries.is_empty() && data["resetEntries"] != json!(old.entries) {
            return Err(
                "参加単位の変更で登録が取り消されます。最新の登録を確認してください。".into(),
            );
        }
        if !reset && event.onsite && !old.bots.is_empty() {
            return Err("対面に変更するには先にbotを外してください。".into());
        }
        event.owner = old.owner.clone();
        event.hosts = old.hosts.clone();
        event.chat = old.chat.clone();
        if !reset {
            event.bots = old.bots.clone();
            event.entries = old.entries.clone();
            event.teams = old.teams.clone();
            event.checked = old.checked.clone();
        }
        if old.setup() != event.setup()
            || old.onsite != event.onsite
            || old.club != event.club
            || old.target != target
            || old.mode != mode
            || old.rounds != rounds
            || old.start != start
            || old.venue != venue
        {
            event.checked.retain(|p| event.bots.contains_key(p));
        }
        let message = if reset {
            format!(
                "{}の参加単位が変更されました。出場する場合は再登録してください。",
                event.name
            )
        } else {
            format!(
                "{}の設定が変更されました。大会ページで設定と受付状況を確認してください。",
                event.name
            )
        };
        for user in old.entries.clone() {
            notify(db, &user, "event", &message, &format!("/events/{id}"));
        }
        *db.events.list.iter_mut().find(|e| e.id == id).unwrap() = event;
    } else {
        db.events.list.push(event);
    }
    Ok(json!({"id":id}))
}
