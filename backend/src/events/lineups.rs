//! Club managers choose a fixed order. Being named is an invitation, not a
//! check-in. Moving a player to a different board invalidates their check-in.
use super::{Event, Team};
use crate::{
    Db, field, id, notify,
    social::{event_club, member},
};
use serde_json::Value;

pub(super) fn active(db: &Db, uid: &str) -> bool {
    db.users
        .get(uid)
        .is_some_and(|u| u.registered() && !u.suspended)
}

impl Event {
    pub(super) fn roles(&self) -> &'static [&'static str] {
        match self.team_size {
            3 => &["先鋒", "中堅", "大将"],
            5 => &["先鋒", "次鋒", "中堅", "副将", "大将"],
            _ => &[""],
        }
    }

    pub(super) fn team(&self, club: &str) -> Option<&Team> {
        self.teams.iter().find(|t| t.club == club)
    }

    pub(super) fn eligible(&self, db: &Db, uid: &str) -> bool {
        if self.round > 0 || self.bots.contains_key(uid) {
            return true;
        }
        if !active(db, uid) {
            return false;
        }
        if self.team_size > 1 {
            self.teams
                .iter()
                .any(|t| t.members.iter().any(|p| p == uid) && member(db, &t.club, uid))
        } else {
            self.club.is_empty() || member(db, &self.club, uid)
        }
    }

    pub(super) fn team_ready(&self, db: &Db, t: &Team) -> bool {
        if self.round > 0 {
            return self.players.contains(&t.club);
        }
        t.members.len() == self.team_size
            && t.members
                .iter()
                .all(|u| self.checked.contains(u) && active(db, u) && member(db, &t.club, u))
    }

    pub(super) fn entrants(&self, db: &Db) -> Vec<String> {
        if self.team_size == 1 {
            self.checked
                .iter()
                .filter(|p| self.eligible(db, p))
                .cloned()
                .collect()
        } else {
            self.teams
                .iter()
                .filter(|t| self.team_ready(db, t))
                .map(|t| t.club.clone())
                .collect()
        }
    }

    pub(super) fn players_at(&self, side: &str) -> &[String] {
        if let Some(team) = self.team(side) {
            &team.members
        } else {
            self.players
                .iter()
                .find(|p| *p == side)
                .map_or(&[], std::slice::from_ref)
        }
    }

    pub(super) fn remove_entry(&mut self, uid: &str) {
        self.entries.retain(|p| p != uid);
        self.checked.retain(|p| p != uid);
        for team in &mut self.teams {
            if let Some(slot) = team.members.iter_mut().find(|m| *m == uid) {
                slot.clear();
                team.version = id();
            }
        }
        self.teams
            .retain(|t| t.members.iter().any(|p| !p.is_empty()));
    }

    pub(super) fn register(&mut self, db: &mut Db, uid: &str, enter: bool) -> Result<(), String> {
        if !enter {
            if let Some(team) = self
                .teams
                .iter()
                .find(|t| t.members.iter().any(|p| p == uid))
                && let Some((_, manager)) = event_club(db, &team.club)
                && manager != uid
            {
                let manager = manager.to_string();
                notify(
                    db,
                    &manager,
                    "event",
                    &format!(
                        "{}で選手の辞退がありました。出場順を確認してください。",
                        self.name
                    ),
                    &format!("/events/{}", self.id),
                );
            }
            self.remove_entry(uid);
            return Ok(());
        }
        if self.team_size > 1 {
            return Err("団体戦です。クラブの管理者に選手登録を依頼してください。".into());
        }
        if !self.eligible(db, uid) {
            return Err(
                "この大会はクラブのメンバー専用です。先にクラブへ参加してください。".into(),
            );
        }
        if !self.entries.iter().any(|p| p == uid) {
            self.entries.push(uid.into())
        }
        Ok(())
    }

    pub(super) fn lineup(&mut self, db: &mut Db, uid: &str, data: &Value) -> Result<(), String> {
        let club = field(data, "club");
        let (name, manager) =
            event_club(db, club).ok_or("クラブが見つかりません。所属先を確認してください。")?;
        if uid != manager {
            return Err("選手登録はクラブの管理者に依頼してください。".into());
        }
        let name = name.to_string();
        let old = self.team(club).cloned();
        if field(data, "version") != old.as_ref().map_or("", |t| t.version.as_str()) {
            return Err("出場順が変わりました。最新の選手を確認してやり直してください。".into());
        }
        let members: Vec<String> = serde_json::from_value(data["members"].clone())
            .map_err(|_| "選手の一覧を確認してください。")?;
        if members.is_empty() && old.is_none() {
            return Err("登録されていないクラブです。先に出場順を登録してください。".into());
        }
        if !members.is_empty() && members.len() != self.team_size {
            return Err(format!("{}人の選手を選んでください。", self.team_size));
        }
        for (i, p) in members.iter().enumerate() {
            if !active(db, p) || !member(db, club, p) {
                return Err("クラブに所属する登録者を選んでください。".into());
            }
            if members[..i].contains(p)
                || self
                    .teams
                    .iter()
                    .any(|team| team.club != club && team.members.contains(p))
            {
                return Err("同じ大会に重複して登録できません。別の選手を選んでください。".into());
            }
        }
        let mut affected = Vec::new();
        if let Some(ref old) = old {
            for (i, p) in old.members.iter().enumerate() {
                if p.is_empty() || members.get(i) == Some(p) {
                    continue;
                }
                self.entries.retain(|u| u != p);
                self.checked.retain(|u| u != p);
                if !members.contains(p) {
                    affected.push((
                        p.clone(),
                        format!("{}の出場選手から外れました。", self.name),
                    ));
                }
            }
        }
        self.teams.retain(|t| t.club != club);
        if !members.is_empty() {
            for (i, p) in members.iter().enumerate() {
                if !self.entries.contains(p) {
                    self.entries.push(p.clone());
                    affected.push((
                        p.clone(),
                        format!(
                            "{}で{}の{}に登録されました。大会ページでチェックインしてください。",
                            self.name,
                            name,
                            self.roles()[i]
                        ),
                    ));
                }
            }
            self.teams.push(Team {
                club: club.into(),
                name,
                version: id(),
                members,
            });
        }
        for (p, message) in affected {
            notify(db, &p, "event", &message, &format!("/events/{}", self.id));
        }
        Ok(())
    }

    pub(super) fn check(&mut self, db: &Db, uid: &str, data: &Value) -> Result<(), String> {
        let checked = data["checked"]
            .as_bool()
            .ok_or("受付するか取り消すかを選んでください。")?;
        let club = field(data, "club");
        let user = field(data, "uid");
        let host = self.host(uid);
        let targets = if !club.is_empty() {
            if !(host && self.onsite && self.team_size > 1 && user.is_empty()) {
                return Err("まとめて受付できるのは対面団体戦の主催者だけです。1人ずつチェックインしてください。".into());
            }
            self.team(club)
                .ok_or("出場クラブを確認してください。")?
                .members
                .clone()
        } else {
            if !user.is_empty() && user != uid && !(host && (self.onsite || self.team_size == 1)) {
                return Err("選手本人がチェックインしてください。".into());
            }
            vec![if user.is_empty() {
                uid.into()
            } else {
                user.into()
            }]
        };
        for p in &targets {
            if !self.entries.contains(p) {
                return Err("先に選手を登録してください。".into());
            }
            if checked && !self.eligible(db, p) {
                return Err(
                    "選手が参加条件を満たしていません。登録と所属を確認してください。".into(),
                );
            }
        }
        for p in targets {
            self.checked.retain(|u| u != &p);
            if checked {
                self.checked.push(p);
            }
        }
        Ok(())
    }
}
