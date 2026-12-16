//! A batch of row changes. Keys are separate SQL parameters, never JSON paths.
//! Keep application-owned keys independent from player-provided values.
use super::Failure;
use crate::{Db, Shared};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub(crate) struct Changes {
    pub sections: Vec<&'static str>,
    pub keys: Vec<String>,
    pub bytes: Vec<Option<Vec<u8>>>,
}

impl Changes {
    pub fn between(before: &Db, next: &Db) -> Result<Self, serde_json::Error> {
        let mut diff = Self::default();
        diff.entries("users", &before.users, &next.users, PartialEq::eq)?;
        diff.entries("sessions", &before.sessions, &next.sessions, PartialEq::eq)?;
        diff.section("learning", &before.learning, &next.learning)?;
        diff.section("events", &before.events, &next.events)?;
        diff.section("social", &before.social, &next.social)?;
        next.play.changes(&before.play, &mut diff)?;
        if !before.stats.same(&next.stats) {
            next.stats.changes(&before.stats, &mut diff)?;
        }
        Ok(diff)
    }
    fn push(&mut self, section: &'static str, key: &str, bytes: Option<Vec<u8>>) {
        self.sections.push(section);
        self.keys.push(key.to_owned());
        self.bytes.push(bytes);
    }
    pub fn put<T: Serialize>(
        &mut self,
        section: &'static str,
        key: &str,
        value: &T,
    ) -> Result<(), serde_json::Error> {
        self.push(section, key, Some(serde_json::to_vec(value)?));
        Ok(())
    }
    pub fn section<T: Serialize>(
        &mut self,
        section: &'static str,
        before: &Shared<T>,
        after: &Shared<T>,
    ) -> Result<(), serde_json::Error> {
        if !before.same(after) {
            self.put(section, "", after)?;
        }
        Ok(())
    }
    pub fn entries<T: Serialize>(
        &mut self,
        section: &'static str,
        before: &Shared<HashMap<String, T>>,
        next: &Shared<HashMap<String, T>>,
        same: impl Fn(&T, &T) -> bool,
    ) -> Result<(), serde_json::Error> {
        if before.same(next) {
            return Ok(());
        }
        for key in before.keys() {
            if !next.contains_key(key) {
                self.push(section, key, None);
            }
        }
        for (key, value) in next.iter() {
            if !before.get(key).is_some_and(|v| same(v, value)) {
                self.put(section, key, value)?;
            }
        }
        Ok(())
    }
}

// Deserialize each row once at startup. The in-process and JSON development
// formats are deliberately the same, including serde defaults on new fields.
pub(super) fn restore(
    rows: impl IntoIterator<Item = (String, String, Vec<u8>)>,
) -> Result<Db, Failure> {
    let mut root = json!({});
    let mut games = BTreeMap::new();
    for (section, key, bytes) in rows {
        let value: Value = serde_json::from_slice(&bytes)?;
        match section.as_str() {
            "stats.games" => {
                games.insert(key.parse::<usize>()?, value);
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
    if games.keys().copied().ne(0..games.len()) {
        return Err("Missing rows in match history".into());
    }
    root["stats"]["games"] = Value::Array(games.into_values().collect());
    super::decode_snapshot(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{User, encounter, play};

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
    fn rollback_does_not_touch_old_records_and_reconstruction_matches_full_snapshot() {
        let mut base = Db::default();
        let mut merged = HashMap::new();
        for step in 0..6 {
            let mut next = base.clone();
            let uid = "example";
            match step {
                0 => {
                    next.users.insert(
                        uid.into(),
                        User {
                            id: uid.into(),
                            handle: uid.into(),
                            ..Default::default()
                        },
                    );
                }
                1 => {
                    next.write(uid, "play.create", &json!({})).unwrap();
                }
                2 => encounter(&mut next, uid, "play", "47", "47", "/replay/1"),
                3 => {
                    next.users.get_mut(uid).unwrap().name = "新しい名前".into();
                }
                4 => play::withdraw(&mut next, uid),
                _ => encounter(&mut next, uid, "lookup", "1213", "QK", ""),
            }
            let diff = Changes::between(&base, &next).unwrap();
            if step == 3 {
                assert_eq!(diff.sections, ["users"]);
                assert!(base.users[uid].name.is_empty());
            }
            if step == 5 {
                assert_eq!(diff.sections, ["stats.logs"]);
            }
            for ((s, k), b) in diff.sections.into_iter().zip(diff.keys).zip(diff.bytes) {
                let key = (s.to_owned(), k);
                if let Some(bytes) = b {
                    merged.insert(key, bytes);
                } else {
                    assert!(merged.remove(&key).is_some());
                }
            }
            let reloaded =
                restore(merged.clone().into_iter().map(|((s, k), b)| (s, k, b))).unwrap();
            assert_eq!(
                serde_json::to_value(reloaded).unwrap(),
                serde_json::to_value(&next).unwrap()
            );
            base = next;
        }
        assert!(
            Changes::between(&base, &base.clone())
                .unwrap()
                .keys
                .is_empty()
        );
    }
    #[test]
    fn invalid_saved_rows_stop_startup() {
        assert!(restore([("stats.games".into(), "1".into(), b"{}".to_vec())]).is_err());
        assert!(restore([("unsupported".into(), "".into(), b"{}".to_vec())]).is_err());
    }
}
