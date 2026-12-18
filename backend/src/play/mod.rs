//! Server-authoritative online rooms. Never serialize Play/Room directly onto
//! a socket: the public projections in room.rs hide the deck and private hands.
mod bot;
mod clock;
pub(crate) mod postgres;
mod room;
mod turns;

use crate::{Db, Shared, id, notify, now, social::rules};
use clock::Mode;
use qk_engine::events::bot::Policy;
use qk_engine::{Action, Field, Game, Settings, events::Table};
use room::{Access, Config, Message, Player, Room};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

type Reply = Result<Value, String>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Play {
    rooms: Shared<HashMap<String, Shared<Room>>>,
    templates: Shared<HashMap<String, Vec<Template>>>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Template {
    id: String,
    name: String,
    config: Config,
    #[serde(
        default,
        rename = "eventBundle",
        skip_serializing_if = "Option::is_none"
    )]
    event_bundle: Option<qk_engine::events::Bundle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rule_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    publications: Vec<Option<rules::PublishedBot>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bot_hashes: Vec<Option<String>>,
    bots: Vec<u8>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "saved_policies"
    )]
    policies: Vec<Policy>,
}

fn saved_policies<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Policy>, D::Error> {
    Vec::<Value>::deserialize(d)?
        .into_iter()
        .map(room::saved_policy)
        .collect::<Result<_, _>>()
        .map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct Position {
    settings: Settings,
    hands: Vec<Vec<String>>,
    deck: Vec<String>,
    field: Option<Field>,
    turn: usize,
    revolution: bool,
}

fn parse<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone())
        .map_err(|_| "入力の形式を読み取れません。値を確認してもう一度お試しください。".into())
}

fn string<'a>(data: &'a Value, field: &str) -> &'a str {
    data[field].as_str().unwrap_or_default()
}

fn review_level(data: &Value) -> Result<u8, String> {
    let level = data.get("level").map(parse::<u8>).transpose()?.unwrap_or(5);
    if !(1..=5).contains(&level) {
        return Err("候補手のレベルは1〜5で指定してください。".into());
    }
    Ok(level)
}

fn find<'a>(db: &'a Db, uid: &str, data: &Value) -> Result<&'a Room, String> {
    db.play
        .rooms
        .get(string(data, "id"))
        .filter(|r| r.visible(db, uid, string(data, "key")))
        .map(|r| &**r)
        .ok_or_else(|| "部屋が見つかりません。招待リンクかロビーをご確認ください。".into())
}

/// Minimal, spoiler-free context for a personal bookmark. The bookmark must
/// work without retaining a bearer invitation in the user's account.
pub(crate) fn replay_context(db: &Db, uid: &str, id: &str, index: usize) -> Option<Value> {
    let room = db.play.rooms.get(id)?;
    if !room.done() || !room.visible(db, uid, "") {
        return None;
    }
    let table = room.event_game.as_ref()?;
    if index > table.revision() {
        return None;
    }
    let names = room.names(db);
    Some(json!({
        "label": room.label(),
        "round": room.round,
        "total": table.revision(),
        "names": names.iter().take(8).collect::<Vec<_>>(),
        "count": names.len(),
        "player": table.actor(index).and_then(|seat| names.get(seat)),
    }))
}

/// Persist only actions the author could have tried in this replay. In
/// particular, a bookmark must still work without a private invitation key.
pub(crate) fn checked_line(
    db: &Db,
    uid: &str,
    id: &str,
    index: usize,
    data: &Value,
) -> Result<Vec<Action>, String> {
    let game = db
        .play
        .rooms
        .get(id)
        .filter(|r| r.done() && r.visible(db, uid, ""))
        .and_then(|r| r.record())
        .ok_or("この対局の手順は保存できません。")?;
    let tested = variation(&game, index, data)?.ok_or("手順を1手以上選んでください。")?;
    Ok(tested
        .log
        .into_iter()
        .skip(index)
        .map(|m| m.action)
        .collect())
}

pub fn public(db: &Db, room: &str) -> bool {
    if db.stats.is_public(room) {
        return true;
    }
    db.play
        .rooms
        .get(room)
        .is_some_and(|r| r.config.access == Access::Public)
}

/// Searches receive the original moves only if this viewer can open the
/// finished table without an invitation key. Never expose the raw game.
pub(crate) fn finished_record(db: &Db, uid: &str, id: &str) -> Option<Arc<Game>> {
    let room = db.play.rooms.get(id)?;
    if !room.done() || !room.visible(db, uid, "") {
        return None;
    }
    room.record()
}

pub fn read(db: &Db, uid: &str, op: &str, data: &Value) -> Reply {
    match op {
        "play.lobby" => {
            let mut rooms: Vec<_> = db
                .play
                .rooms
                .values()
                .filter(|r| !r.done() && r.visible(db, uid, ""))
                .collect();
            rooms.sort_by_key(|r| std::cmp::Reverse((r.seat(uid).is_some(), r.created)));
            let rooms: Vec<_> = rooms.into_iter().map(|r| r.summary(db, uid)).collect();
            Ok(json!({"online":db.online.len(),"rooms":rooms}))
        }
        "play.templates" => Ok(Value::Array(
            db.play
                .templates
                .get(uid)
                .into_iter()
                .flatten()
                .map(|t| {
                    let mut row =
                        json!({"id":t.id, "name":t.name, "config":t.config, "bots":t.bots});
                    if t.publications.iter().any(Option::is_some) {
                        row["publications"] = json!(t.publications);
                    }
                    if let Some(bundle) = &t.event_bundle {
                        row["eventBundle"] = json!({"preset":bundle.preset});
                    }
                    row
                })
                .collect(),
        )),
        "play.room" => {
            let room = find(db, uid, data)?;
            // Streaming overlays may be running in the player's own browser.
            let viewer = if data["spectator"] == true { "" } else { uid };
            let mut out = room.view(db, viewer);
            out["restriction"] = json!(room.restriction(db, uid));
            if let Some(preset) = room
                .event_game
                .as_ref()
                .map(|g| g.preset())
                .or_else(|| room.event_bundle.as_ref().map(|b| &b.preset))
            {
                out["eventPreset"] = preset.clone();
                if let Some(g) = &room.event_game {
                    let mut table = g.clone();
                    table.restore()?;
                    let seat = room.seat(viewer);
                    let mut view = if let Some(index) = data.get("replayIndex") {
                        table.replay(seat, parse(index)?)?
                    } else if room.config.spectator_hands
                        && !table.finished()
                        && room.seat(uid).is_none()
                    {
                        // Opening a watch or overlay link cannot grant a seated
                        // account the other players' hands.
                        table.spectator_with_hands()?
                    } else {
                        let form = data.get("form").map(parse).transpose()?.unwrap_or_default();
                        table.view(seat, form)?
                    };
                    view["names"] = json!(room.names(db));
                    out["eventView"] = view;
                }
            }
            out["now"] = json!(now());
            Ok(out)
        }
        "play.hint" => {
            let room = find(db, uid, data)?;
            let index: usize = parse(&data["index"])?;
            let game = room
                .record()
                .filter(|game| {
                    room.practice
                        && !game.finished()
                        && room.seat(uid) == Some(game.turn)
                        && game.log.len() == index
                })
                .ok_or(
                    "指し直しの自分の手番でだけ、候補を調べられます。手番を確認してください。",
                )?;
            // Even in a practice game do not send the rest of Review: it
            // contains the exact draw order and all the bots' hands.
            Ok(json!(game.hints()))
        }
        "play.decisions" => {
            let room = find(db, uid, data)?;
            let game = room
                .record()
                .filter(|g| g.finished())
                .ok_or("まだ対局中です。終局後に検討できます。")?;
            let indices: Vec<usize> = parse(&data["indices"])?;
            let limit = 8;
            if indices.is_empty()
                || indices.len() > limit
                || indices.windows(2).any(|pair| pair[0] >= pair[1])
                || indices.last().is_some_and(|i| *i >= game.log.len())
            {
                return Err(format!(
                    "検討する手を対局順に1〜{limit}件指定してください。"
                ));
            }
            Ok(json!(game.review_decisions(&indices, review_level(data)?)))
        }
        "play.estimates" => {
            let room = find(db, uid, data)?;
            let table = room
                .event_game
                .as_ref()
                .filter(|t| t.finished())
                .ok_or("まだ対局中です。終局後に検討できます。")?;
            if let Some(game) = room.record() {
                return Ok(json!(game.win_estimates()));
            }
            // A custom table may only have a strategy on a bot seat. Never
            // take a program from the viewer or return a seat's private view.
            let (policy, level) = room
                .players
                .iter()
                .find(|p| p.level > 0 && p.policy != Policy::Auto)
                .map_or((&Policy::Auto, 3), |p| (&p.policy, p.level));
            Ok(json!(table.win_estimates(policy, level)?))
        }
        "play.review" => {
            let room = find(db, uid, data)?;
            if !room.done() {
                return Err("まだ対局中です。終局後に検討できます。".into());
            }
            let game = room
                .record()
                .ok_or("この卓の数譜は対局画面から確認してください。")?;
            let game = game.as_ref();
            let index = parse(&data["index"])?;
            if index > game.log.len() {
                return Err("指定した手がありません。手数を確認してください。".into());
            }
            let hypothetical = variation(game, index, data)?;
            let (game, end) = match &hypothetical {
                Some(alternate) => (alternate, alternate.log.len()),
                None => (game, index),
            };
            let mut review = json!(game.review_at_level(end, review_level(data)?));
            if data["history"] == true {
                review["history"] = json!(game.win_history());
            }
            Ok(review)
        }
        _ => Err("unknown".into()),
    }
}

fn insert(db: &mut Db, room: Room) -> Reply {
    let answer = json!({"id":room.id});
    db.play.rooms.insert(room.id.clone(), room.into());
    Ok(answer)
}

fn waiting_tournament<'a>(db: &'a mut Db, room: &str) -> Result<&'a mut Room, String> {
    let target = db
        .play
        .rooms
        .get_mut(room)
        .ok_or("大会卓が見つかりません。組み合わせを確認してください。")?;
    if !target.tournament || target.started() {
        return Err("待合室にいる大会卓だけが対象です。卓の状態を確認してください。".into());
    }
    Ok(target)
}

/// Tournament cancellation is only available to the event organizer through
/// the event module. Never erase a live game or a historical replay.
pub fn cancel_tournament(db: &mut Db, room: &str) -> Result<(), String> {
    waiting_tournament(db, room)?;
    db.play.rooms.remove(room);
    Ok(())
}

pub fn tournament_title(db: &mut Db, room: &str, title: &str) -> Result<(), String> {
    let target = waiting_tournament(db, room)?;
    if title.trim().is_empty() || title.chars().count() > 40 || title.contains(char::is_control) {
        return Err("大会卓の名前は改行なしで1〜40文字にしてください。".into());
    }
    target.config.title = title.trim().to_owned();
    Ok(())
}

pub fn tournament(
    db: &mut Db,
    players: &[String],
    preset: &str,
    spectator_hands: bool,
) -> Result<String, String> {
    if players.len() < 2 {
        return Err("参加者が不足しています。2人以上で組み合わせを作ってください。".into());
    }
    let mut room = Room::new(&players[0], now());
    room.tournament = true;
    room.config.spectator_hands = spectator_hands;
    room.config.settings = Settings::preset(preset);
    room.config.capacity = players.len();
    room.config.title = "大会卓".into();
    room.players = players
        .iter()
        .map(|uid| Player::human(uid, false))
        .collect();
    room.validate(db)?;
    let id = room.id.clone();
    insert(db, room)?;
    Ok(id)
}

fn add_selected(
    db: &Db,
    uid: &str,
    room: &mut Room,
    data: &Value,
    count: usize,
) -> Result<(), String> {
    let mut publication = None;
    let mut fixed = None;
    let (policy, hash) = match data.get("policy") {
        None => (Policy::Auto, None),
        Some(v) if v == "auto" => (Policy::Auto, None),
        Some(v)
            if v.as_object()
                .is_some_and(|o| o.len() == 1 && o.contains_key("official"))
                && room.standard() =>
        {
            let profile = qk_engine::events::bot::profiles()
                .iter()
                .find(|p| v["official"] == p.id)
                .ok_or("公式botを選び直してください。")?;
            fixed = Some(profile.level);
            (Policy::Auto, None)
        }
        Some(v)
            if v.as_object()
                .is_some_and(|p| p.len() == 1 && p.contains_key("buildId")) =>
        {
            let build = db.build(uid, v)?;
            publication = rules::bot_info(db, string(v, "buildId"));
            if let Some(bot) = &publication {
                if Some(bot.target.as_str()) != room.bot_target() {
                    return Err("このプリセットに対応するbotを選んでください。".into());
                }
                fixed = Some(bot.level);
            }
            (
                Policy::Custom(build.bot()?.to_owned()),
                build.hash().map(str::to_owned),
            )
        }
        _ => return Err("公式botかbotのビルドIDを指定してください。".into()),
    };
    let level = data
        .get("level")
        .map(parse::<u8>)
        .transpose()?
        .or(fixed)
        .ok_or("botを選んでください。")?;
    if fixed.is_some_and(|n| n != level) {
        return Err("このbotのlevelは固定されています。".into());
    }
    policy.validate()?;
    let from = room.players.len();
    room.add_bots(std::iter::repeat_n(level, count))?;
    for index in from..room.players.len() {
        if let Some(bot) = &publication {
            room.set_publication(index, bot);
        }
        let player = &mut room.players[index];
        player.bot_hash = hash.clone();
        player.policy = policy.clone()
    }
    Ok(())
}

fn solo(db: &mut Db, uid: &str, data: &Value, practice: bool, now: i64) -> Reply {
    let mut room = Room::new(uid, now);
    room.config.access = Access::Private;
    room.config.clock.mode = Mode::None;
    if practice {
        let pos: Position = parse(&data["position"])?;
        let seat: usize = parse(&data["seat"])?;
        if seat >= pos.hands.len() {
            return Err("自分の席がありません。局面を確認してください。".into());
        }
        room.practice = true;
        room.config.settings = pos.settings.clone();
        pos.settings.validate()?;
        let count = pos.hands.len();
        let game = Game::position(
            pos.settings,
            pos.hands,
            pos.deck,
            pos.field,
            pos.turn,
            pos.revolution,
        )?;
        add_selected(db, uid, &mut room, data, count - 1)?;
        room.players.swap(0, seat);
        let table = Table::practice(&game, room.names(db))?;
        room.begin(db, table, now);
    } else {
        if let Some(settings) = data.get("settings") {
            room.config.settings = parse(settings)?;
        }
        let seats: usize = data.get("seats").map(parse).transpose()?.unwrap_or(2);
        if !(2..=16).contains(&seats) {
            return Err("bot対局は自分を含めて2〜16人で始められます。".into());
        }
        add_selected(db, uid, &mut room, data, seats - 1)?;
        room.config.ranked = !room.players[0].guest(db)
            && room.config.settings.official()
            && room.players[1..].iter().all(|p| p.policy == Policy::Auto);
        room.config.first = Some(0);
        room.start(db, now)?;
    }
    insert(db, room)
}

/// Evaluate the supplied variation against the same rules and draw order as
/// the actual game. Never accept a client-provided position, clock or seat.
fn variation(game: &Game, index: usize, data: &Value) -> Result<Option<Game>, String> {
    if data["line"].is_null() {
        return Ok(None);
    }
    let actions = data["line"]
        .as_array()
        .filter(|line| line.len() <= 32)
        .ok_or("検討手順は32手までです。短い手順を選んでください。")?;
    if actions.is_empty() {
        return Ok(None);
    }
    let mut alternate = game.branch(index)?;
    for (i, value) in actions.iter().enumerate() {
        let action = parse(value)?;
        if matches!(action, Action::Leave | Action::Timeout) {
            return Err("検討では退出と時間切れを指定できません。別の手を選んでください。".into());
        }
        alternate
            .act(alternate.turn, action)
            .map_err(|error| format!("検討の{}手目　{error}", i + 1))?;
    }
    Ok(Some(alternate))
}

/// An exact replay branch is private practice, never a rated match. Rebuild
/// from the original log on the server so a drawn card cannot be drawn again
/// and no private card data has to enter the shared URL or the request.
fn branch(db: &mut Db, uid: &str, data: &Value, now: i64) -> Reply {
    let original = find(db, uid, data)?;
    let index: usize = parse(&data["index"])?;
    let (game, table) = original
        .record()
        .zip(original.event_game.as_ref())
        .filter(|(game, _)| game.finished())
        .ok_or("まだ終局していません。対局終了後に指し直してください。")?;
    // Check the line against the score sheet first for its precise message,
    // then continue the authoritative table from the same committed frame.
    let game = match variation(&game, index, data)? {
        Some(alternate) => alternate,
        None => game.branch(index)?,
    };
    if game.finished() {
        return Err("この手順は終局しています。1手戻してから指し直してください。".into());
    }
    let seat: usize = if data["seat"].is_null() {
        game.turn
    } else {
        parse(&data["seat"])?
    };
    if seat >= game.hands.len() || game.rank.contains(&seat) || game.left.contains(&seat) {
        return Err("その席は指せません。まだ対局に参加している席を選んでください。".into());
    }
    let mut table = table.branch(index)?;
    table.use_builtin_bot(&game.settings.preset)?;
    for record in &game.log[index..] {
        table.play_action(record.seat, record.action.clone())?;
    }
    let mut room = Room::new(uid, now);
    room.practice = true;
    room.practice_from = index;
    room.config.access = Access::Private;
    room.config.clock.mode = Mode::None;
    room.config.settings = game.settings.clone();
    room.previous = original.previous.clone();
    add_selected(db, uid, &mut room, data, game.hands.len() - 1)?;
    room.players.swap(0, seat);
    table.set_names(room.names(db))?;
    room.begin(db, table, now);
    insert(db, room)
}

fn saved_template<'a>(db: &'a Db, uid: &str, template: &str) -> Result<&'a Template, String> {
    db.play
        .templates
        .get(uid)
        .and_then(|entries| entries.iter().find(|x| x.id == template))
        .ok_or_else(|| "テンプレートがありません。一覧を更新してください。".into())
}

fn apply_template(db: &Db, uid: &str, template: &str, room: &mut Room) -> Result<(), String> {
    let t = saved_template(db, uid, template)?;
    if room.players.iter().any(|p| p.level == 0 && p.uid != uid) {
        return Err("ほかの参加者がいます。テンプレートは1人のときに適用してください。".into());
    }
    room.config = t.config.clone();
    room.event_bundle = t.event_bundle.clone();
    room.rule_id = t.rule_id.clone();
    room.rule_hash = t.rule_hash.clone();
    room.players.retain(|p| p.level == 0);
    room.add_bots(t.bots.iter().copied())?;
    for (index, policy) in t.policies.iter().take(t.bots.len()).enumerate() {
        if let Some(Some(bot)) = t.publications.get(index) {
            room.set_publication(index + 1, bot);
        }
        let p = &mut room.players[index + 1];
        p.bot_hash = t.bot_hashes.get(index).cloned().flatten();
        p.policy = policy.clone()
    }
    room.validate_saved_builds()?;
    if room.config.first.is_some_and(|i| i >= room.players.len()) {
        room.config.first = None;
    }
    room.validate(db)
}

fn guard_waiting(room: &Room, uid: &str) -> Result<(), String> {
    if room.started() || room.tournament || uid != room.host {
        return Err("この設定は待合室のホストだけが変更できます。部屋を確認してください。".into());
    }
    Ok(())
}

fn save_template(db: &mut Db, uid: &str, room: &Room, data: &Value) -> Reply {
    let name = string(data, "name").trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err("テンプレート名を1〜32文字で入力してください。".into());
    }
    room.validate_saved_builds()?;
    let list = db.play.templates.entry(uid.into()).or_default();
    list.retain(|t| t.name != name);
    if list.len() >= 30 {
        return Err("保存数が30件に達しました。不要なテンプレートを削除してください。".into());
    }
    list.push(Template {
        id: id(),
        name: name.into(),
        config: room.config.clone(),
        event_bundle: room.event_bundle.clone(),
        rule_hash: room.rule_hash.clone(),
        rule_id: room.rule_id.clone(),
        publications: room
            .players
            .iter()
            .filter(|p| p.level > 0)
            .map(|p| p.publication.clone())
            .collect(),
        bot_hashes: room
            .players
            .iter()
            .filter(|p| p.level > 0)
            .map(|p| p.bot_hash.clone())
            .collect(),
        policies: room
            .players
            .iter()
            .filter(|p| p.level > 0)
            .map(|p| p.policy.clone())
            .collect(),
        bots: room
            .players
            .iter()
            .filter(|p| p.level > 0)
            .map(|p| p.level)
            .collect(),
    });
    Ok(json!({}))
}

fn new_room(db: &mut Db, uid: &str, data: &Value, now: i64) -> Reply {
    let mut room = Room::new(uid, now);
    let template = string(data, "template");
    let invite = string(data, "invite");
    if data.get("buildId").is_some() {
        if !template.is_empty() || !invite.is_empty() || data.get("settings").is_some() {
            return Err("ルールの指定が重複しています。".into());
        }
        let build = db.build(uid, data)?;
        room.rule_id = rules::published(db, string(data, "buildId"))
            .map(|_| string(data, "buildId").to_owned());
        room.rule_hash = build.hash().map(str::to_owned);
        let bundle = build.rules()?.clone();
        bundle.validate()?;
        room.event_bundle = Some(bundle);
        room.config.access = Access::Private;
        room.config.capacity = 16;
        if let Some(clock) = data.get("clock") {
            room.config.clock = parse(clock)?;
        }
    }
    // Accept the rule editor's settings in a single transaction. Never open
    // a default public room and wait for a second request to protect it.
    if let Some(settings) = data.get("settings") {
        if !template.is_empty() || !invite.is_empty() {
            return Err(
                "作成したルールとテンプレート・通信対局の招待を同時に指定できません。".into(),
            );
        }
        room.config.settings = parse(settings)?;
        if let Some(clock) = data.get("clock") {
            room.config.clock = parse(clock)?;
        }
        room.config.access = Access::Private;
    }
    if !template.is_empty() {
        apply_template(db, uid, template, &mut room)?;
    }
    if let Some(title) = data.get("title") {
        room.config.title = parse::<String>(title)?.trim().to_owned();
    }
    if let Some(access) = data.get("access") {
        room.config.access = parse(access)?;
    }
    let club = string(data, "club");
    if !club.is_empty() {
        if data.get("access").is_some() && room.config.access != Access::Club {
            return Err("クラブを指定する場合は公開範囲をクラブ限定にしてください。".into());
        }
        room.config.access = Access::Club;
        room.config.club = club.into();
    }
    if !invite.is_empty() {
        room.config.access = Access::Private;
        room.config.clock.mode = Mode::Correspondence;
        room.config.clock.seconds = 86_400;
        room.config.capacity = 2;
        room.config.title = "通信対局".into();
        room.invite(db, uid, invite)?;
    }
    room.validate(db)?;
    insert(db, room)
}

impl Room {
    fn invite(&mut self, db: &mut Db, uid: &str, to: &str) -> Result<(), String> {
        if !crate::friends(db, uid, to) || self.seat(to).is_some() {
            return Err("招待先を確認してください。まだ参加していないフレンドを選べます。".into());
        }
        if self.config.access == Access::Club && !crate::member(db, &self.config.club, to) {
            return Err("クラブのメンバーだけを招待できます。名簿を確認してください。".into());
        }
        if self.invited.iter().any(|id| id == to) {
            return Err("すでに招待しています。参加をお待ちください。".into());
        }
        self.invited.push(to.into());
        let title = if self.config.clock.mode == Mode::Correspondence {
            "通信対局"
        } else {
            "対局"
        };
        let message = format!("{}さんから{title}への招待です。", db.users[uid].name);
        notify(db, to, "invite", &message, &format!("/room/{}", self.id));
        Ok(())
    }

    fn chat(&mut self, uid: &str, data: &Value, now: i64) -> Result<(), String> {
        let body = string(data, "body").trim();
        if body.is_empty() || body.chars().count() > 280 || body.contains(char::is_control) {
            return Err("メッセージは改行なしで1〜280文字にしてください。".into());
        }
        if self
            .chat
            .iter()
            .rev()
            .find(|m| m.uid == uid)
            .is_some_and(|m| now - m.at < 500)
        {
            return Err("短時間に続けて送信されています。少し待ってから送ってください。".into());
        }
        self.chat.push(Message {
            uid: uid.into(),
            body: body.into(),
            at: now,
            spectators: self.spectator_chat(),
        });
        if self.chat.len() > 100 {
            self.chat.remove(0);
        }
        Ok(())
    }

    fn remove(&mut self, seat: usize) {
        self.players.remove(seat);
        self.config.first = self.config.first.and_then(|i| {
            if seat == i {
                None
            } else if seat < i {
                Some(i - 1)
            } else {
                Some(i)
            }
        });
        if let Some(p) = self.players.iter().find(|p| p.level == 0)
            && self.seat(&self.host).is_none()
        {
            self.host = p.uid.clone();
        }
        self.reset_series();
    }

    fn reset_series(&mut self) {
        self.round = 1;
        self.previous_id = None;
        self.previous.clear();
        for p in &mut self.players {
            p.wins = 0;
        }
        self.unready();
    }

    /// A new audience must not inherit the old invitations or conversation.
    fn reset_audience(&mut self) {
        self.key = id();
        self.invited.clear();
        self.chat.clear();
    }

    fn rematch(&mut self, db: &mut Db, uid: &str, now: i64) -> Reply {
        if !self.done() || self.tournament || self.practice || !self.can_repeat_seats(db) {
            return Err("この卓では再戦できません。新しい部屋を作ってください。".into());
        }
        if let Some(id) = &self.rematch
            && let Some(next) = db.play.rooms.get(id)
        {
            if !next.visible(db, uid, "") {
                return Err("再戦の部屋を開けません。新しい部屋を作ってください。".into());
            }
            return Ok(json!({"id":id}));
        }
        let mut next = Room::new(uid, now);
        next.config = self.config.clone();
        next.players = self.players.clone();
        next.round = self.round + 1;
        next.previous_id = Some(self.id.clone());
        let g = self.event_game.as_ref().unwrap();
        if g.series_finished() {
            return Err("この連戦は終了しました。新しい部屋を作ってください。".into());
        }
        next.event_bundle = self.event_bundle.clone();
        next.rule_id = self.rule_id.clone();
        next.rule_hash = self.rule_hash.clone();
        next.previous = (0..self.players.len()).collect();
        next.previous.sort_by_key(|&i| g.ranks()[i]);
        next.validate_players(db)?;
        next.validate_saved_builds()?;
        next.unready();
        for p in &next.players {
            if p.level == 0 && p.uid != uid {
                notify(
                    db,
                    &p.uid,
                    "invite",
                    "再戦の申し込みが届きました。",
                    &format!("/room/{}", next.id),
                );
            }
        }
        self.rematch = Some(next.id.clone());
        insert(db, next)
    }
}

pub fn write(db: &mut Db, uid: &str, op: &str, data: &Value) -> Reply {
    write_at(db, uid, op, data, now())
}

/// Account withdrawal must not strand a player on an untimed turn. Keep the
/// immutable result and seats for completed games. Their display names are
/// resolved against the current user record, including an anonymized account.
pub fn withdraw(db: &mut Db, uid: &str) {
    db.play.templates.remove(uid);
    let mut rooms = Vec::new();
    for room in db.play.rooms.values_mut() {
        if room.invited.iter().any(|id| id == uid) {
            room.invited.retain(|id| id != uid);
        }
        if room.chat.iter().any(|m| m.uid == uid) {
            room.chat.retain(|message| message.uid != uid);
        }
        let Some(seat) = room.seat(uid) else { continue };
        let leave = match &room.event_game {
            // Tournament organizers handle pre-game forfeits.
            None => !room.tournament,
            Some(game) => !game.finished() && game.active(seat),
        };
        if leave {
            rooms.push(room.id.clone());
        }
    }
    for room in rooms {
        let _ = write(db, uid, "play.leave", &json!({"id": room}));
    }
}

fn write_at(db: &mut Db, uid: &str, op: &str, data: &Value, now: i64) -> Reply {
    if ["eventBundle", "bundle", "wasm", "botWasm"]
        .iter()
        .any(|k| data.get(k).is_some())
    {
        return Err("ビルドIDを指定してください。".into());
    }
    match op {
        "play.create" => return new_room(db, uid, data, now),
        "play.branch" => return branch(db, uid, data, now),
        "play.solo" | "play.practice" => return solo(db, uid, data, op == "play.practice", now),
        "play.deleteTemplate" => {
            if let Some(templates) = db.play.templates.get_mut(uid) {
                templates.retain(|t| t.id != string(data, "template"));
            }
            return Ok(json!({}));
        }
        _ => {}
    }
    let mut room = find(db, uid, data)?.clone();
    let mut answer = json!({"id":room.id});
    if op == "play.join" {
        if room.started() || room.tournament {
            return Err("この部屋には参加できません。観戦に切り替えてください。".into());
        }
        if room.seat(uid).is_some() {
            return Ok(answer);
        }
        room.players.push(Player::human(uid, false));
        room.validate_players(db)?;
        room.invited.retain(|id| id != uid);
        room.reset_series();
    } else {
        let me = room
            .seat(uid)
            .ok_or("参加者だけが操作できます。待合室で参加してください。")?;
        // A leave request sent from the lobby may arrive just after another
        // client starts the game. Never turn that request into a resignation.
        // Older clients and account withdrawal intentionally omit this guard.
        if op == "play.leave"
            && let Some(expected) = data.get("expectedPhase")
        {
            match (expected.as_str(), room.phase()) {
                (Some("waiting"), "waiting") | (Some("playing"), "playing") => {}
                (Some("waiting"), "playing") => {
                    return Err(
                        "対局が始まったため退室しませんでした。卓の状態を確認してください。".into(),
                    );
                }
                _ => {
                    return Err("退出できませんでした。現在の卓の状態を確認してください。".into());
                }
            }
        }
        // Readiness, configuration edits and messages refer to the room as
        // seen by the sender. A concurrent change can even open a private room.
        let ready = op == "play.ready" && data["ready"] == true;
        let check_setup = ready
            || matches!(
                op,
                "play.seat"
                    | "play.bot"
                    | "play.remove"
                    | "play.start"
                    | "play.config"
                    | "play.applyTemplate"
                    | "play.chat"
            );
        if check_setup
            && (data.get("setupRevision").is_some()
                || ready && (room.config.settings.open_hands || room.config.spectator_hands)
                || op == "play.bot" && data.get("seat").is_some())
            && data["setupRevision"].as_u64() != Some(room.setup_revision)
        {
            return Err(
                "部屋の設定か席順が変わりました。内容を確認してもう一度操作してください。".into(),
            );
        }
        match op {
            "play.chat" => room.chat(uid, data, now)?,
            "play.leave" if room.started() => room.event_step(db, me, None, false, now)?,
            "play.leave" if !room.tournament => {
                room.remove(me);
                if !room.players.iter().any(|p| p.level == 0) {
                    db.play.rooms.remove(&room.id);
                    return Ok(answer);
                }
            }
            "play.ready" if !room.started() => {
                room.players[me].ready = parse(&data["ready"])?;
                if room.tournament && room.players.iter().all(|p| p.ready) {
                    room.start(db, now)?;
                }
            }
            "play.resume" if room.paused => {
                room.resume(now);
            }
            "play.action" if room.started() => {
                if room.paused || room.timer.expired(now) {
                    return Err("手番が終了しています。".into());
                }
                let index = parse(&data["index"])?;
                // Standard tables still accept a score-sheet operation, for
                // example from older clients; the table decides its legality.
                let input = if room.standard() && data["action"].get("type").is_some() {
                    let action: Action = parse(&data["action"])?;
                    if matches!(action, Action::Timeout | Action::Leave) {
                        return Err("無効な操作です。卓を開き直してください。".into());
                    }
                    room.event_game.as_ref().unwrap().action_input(me, action)?
                } else {
                    parse(&data["action"])?
                };
                room.event_step(db, me, Some((index, input)), false, now)?;
            }
            "play.rematch" => answer = room.rematch(db, uid, now)?,
            "play.saveTemplate" => return save_template(db, uid, &room, data),
            _ => {
                guard_waiting(&room, uid)?;
                match op {
                    "play.config" => {
                        let config: Config = parse(&data["config"])?;
                        if room.config.access != config.access
                            || config.access == Access::Club && room.config.club != config.club
                        {
                            room.reset_audience();
                        }
                        let bundle = if data.get("ruleTemplate").is_some() {
                            // Copy only the reviewed rule snapshot. The host can do this
                            // with other players seated, even for an unpublished preset.
                            let t = saved_template(db, uid, string(data, "ruleTemplate"))?;
                            if data["keepPreset"] == true
                                || data.get("buildId").is_some()
                                || t.event_bundle.is_none()
                                || config.settings != t.config.settings
                            {
                                return Err(
                                    "テンプレートの自作プリセットを選び直してください。".into()
                                );
                            }
                            room.rule_id = t.rule_id.clone();
                            room.rule_hash = t.rule_hash.clone();
                            t.event_bundle.clone()
                        } else if data["keepPreset"] == true {
                            if data.get("buildId").is_some()
                                || config.settings != room.config.settings
                            {
                                return Err(
                                    "プリセットを保持する場合、ルールの変更はできません。".into()
                                );
                            }
                            room.event_bundle.clone()
                        } else if data.get("buildId").is_some() {
                            let build = db.build(uid, data)?;
                            room.rule_id = rules::published(db, string(data, "buildId"))
                                .map(|_| string(data, "buildId").to_owned());
                            room.rule_hash = build.hash().map(str::to_owned);
                            Some(build.rules()?.clone())
                        } else {
                            room.rule_id = None;
                            room.rule_hash = None;
                            None
                        };
                        if let Some(b) = &bundle {
                            b.validate()?;
                        }
                        let changed =
                            room.event_bundle != bundle || room.config.settings != config.settings;
                        room.event_bundle = bundle;
                        if data.get("ruleTemplate").is_some() {
                            room.validate_saved_builds()?;
                        }
                        room.config = config;
                        room.config.title = room.config.title.trim().to_owned();
                        if room.event_bundle.is_some() || !room.config.settings.official() {
                            room.config.ranked = false;
                        }
                        room.validate(db)?;
                        if changed {
                            room.reset_series()
                        } else {
                            room.unready()
                        }
                    }
                    "play.applyTemplate" => {
                        apply_template(db, uid, string(data, "template"), &mut room)?;
                        room.reset_audience();
                        room.reset_series();
                    }
                    "play.bot" if data.get("remote").is_some() => {
                        return Err("一覧からbotを選んでください。".into());
                    }
                    "play.bot" if data.get("seat").is_some() => {
                        if data.get("count").is_some_and(|n| n != 1) {
                            return Err("強さを変更するbotを1人選んでください。".into());
                        }
                        let seat = parse::<usize>(&data["seat"])?;
                        if data.get("policy").is_some() {
                            if room.config.ranked
                                || !room.players.get(seat).is_some_and(|p| p.level > 0)
                            {
                                return Err("非レート卓のbotの席を選んでください。".into());
                            }
                            add_selected(db, uid, &mut room, data, 1)?;
                            room.players.swap_remove(seat);
                            room.validate_players(db)?;
                            room.reset_series();
                        } else {
                            room.change_bot(seat, parse(&data["level"])?)?;
                        }
                    }
                    "play.bot" => {
                        let count: usize = data.get("count").map(parse).transpose()?.unwrap_or(1);
                        if !(1..=15).contains(&count) {
                            return Err(
                                "一度に追加できるbotは1〜15人です。人数を確認してください。".into(),
                            );
                        }
                        add_selected(db, uid, &mut room, data, count)?;
                        room.validate_players(db)?;
                        room.reset_series();
                    }
                    "play.invite" => room.invite(db, uid, string(data, "uid"))?,
                    "play.remove" => {
                        let seat: usize = parse(&data["seat"])?;
                        if seat >= room.players.len() || seat == me {
                            return Err("退出させる席を確認してください。".into());
                        }
                        if room.config.access == Access::Private && room.players[seat].level == 0 {
                            room.key = id();
                        }
                        room.remove(seat);
                    }
                    "play.seat" => {
                        let from: usize = parse(&data["from"])?;
                        let to: usize = parse(&data["to"])?;
                        if from.max(to) >= room.players.len() {
                            return Err("席が見つかりません。席順を確認してください。".into());
                        }
                        room.players.swap(from, to);
                        if let Some(seat) = &mut room.config.first {
                            if *seat == from {
                                *seat = to;
                            } else if *seat == to {
                                *seat = from;
                            }
                        }
                        if from != to {
                            room.reset_series();
                        }
                    }
                    "play.start" => room.start(db, now)?,
                    _ => return Err("今は操作できません。卓の状態を確認してください。".into()),
                }
            }
        }
    }
    // Practice games have no statistics entry. Preserve their completion time
    // for guest anonymization even if someone chats after the game.
    if !room.done() {
        room.modified = now;
    }
    db.play.rooms.insert(room.id.clone(), room.into());
    Ok(answer)
}

pub(crate) fn bot_level(db: &Db, id: &str, uid: &str) -> Option<u8> {
    db.play
        .rooms
        .get(id)?
        .players
        .iter()
        .find(|p| p.uid == uid && p.level > 0)
        .map(|p| p.level)
}

pub use turns::tick;

#[cfg(test)]
mod tests;
