//! Club rosters are public. Membership requests are visible only to the
//! applicant and the current manager, and never unlock a room or lineup.
use super::*;
#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Admission {
    #[default]
    Open,
    Request,
    Closed,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Club {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) owner: String,
    pub(super) members: Vec<String>,
    #[serde(default)]
    pub(super) admission: Admission,
    #[serde(default)]
    pub(super) pending: Vec<String>,
}

impl Club {
    pub(super) fn view(&self, db: &Db, uid: &str, detail: bool) -> Value {
        let mut result = json!({
            "id":self.id,"name":self.name,"description":self.description,
            "owner":identity(db,&self.owner),"size":self.members.len(),
            "joined":self.members.iter().any(|id|id==uid),
            "admission":self.admission, "requested":self.pending.iter().any(|id|id==uid)
        });
        if detail {
            let mut people: Vec<_> = self
                .members
                .iter()
                .map(|id| {
                    let mut row = identity(db, id);
                    row["rating"] = json!(stats::club_rating(db, id));
                    row
                })
                .collect();
            people.sort_by_key(|v| std::cmp::Reverse(v["rating"].as_i64()));
            result["members"] = json!(people);
            if uid == self.owner {
                result["pending"] = json!(
                    self.pending
                        .iter()
                        .map(|id| identity(db, id))
                        .collect::<Vec<_>>()
                );
            }
        }
        result
    }
}

pub(super) fn save(db: &mut Db, uid: &str, key: &str, data: &Value) -> Reply {
    let name = text(data, "name", 32)?;
    let description = field(data, "description").to_string();
    if description.chars().count() > 600 {
        return Err("団体の説明は600文字以内で入力してください。".into());
    }
    let admission = data
        .get("admission")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|_| "参加方法を選び直してください。")?;
    if key.is_empty() {
        let id = id();
        db.social.clubs.push(Club {
            id: id.clone(),
            name,
            description,
            owner: uid.into(),
            members: vec![uid.into()],
            admission: admission.unwrap_or_default(),
            pending: vec![],
        });
        return Ok(json!({"id":id}));
    }
    let club = db
        .social
        .clubs
        .iter_mut()
        .find(|c| c.id == key && c.owner == uid)
        .ok_or("団体の管理者に変更を依頼してください。")?;
    club.name = name;
    club.description = description;
    // Changing admission should never enroll anybody without a decision.
    if let Some(mode) = admission {
        club.admission = mode;
    }
    Ok(json!({}))
}

pub(super) fn manage(db: &mut Db, uid: &str, key: &str, op: &str, data: &Value) -> Reply {
    let club = db
        .social
        .clubs
        .iter_mut()
        .find(|c| c.id == key)
        .ok_or("団体が見つかりません。一覧を確認してください。")?;
    let path = format!("/clubs/{key}");
    match op {
        "clubs.join" if club.members.iter().any(|m| m == uid) => (),
        "clubs.join" => match club.admission {
            Admission::Open => {
                club.pending.retain(|m| m != uid);
                club.members.push(uid.into());
            }
            Admission::Closed => {
                return Err("現在は募集していません。募集の再開をお待ちください。".into());
            }
            Admission::Request => {
                if !club.pending.iter().any(|m| m == uid) {
                    club.pending.push(uid.into());
                    let owner = club.owner.clone();
                    let message = format!("{}に参加申請が届きました。", club.name);
                    notify(db, &owner, "club", &message, &path);
                }
            }
        },
        "clubs.transfer" => {
            let successor = field(data, "uid");
            if club.owner != uid || !club.members.iter().any(|m| m == successor) {
                return Err("管理者が団体メンバーを指定してください。".into());
            }
            club.owner = successor.into();
            let message = format!("{}の管理者になりました。", club.name);
            notify(db, successor, "club", &message, &path);
        }
        "clubs.decide" => {
            let target = field(data, "uid");
            if club.owner != uid || !club.pending.iter().any(|m| m == target) {
                return Err("申請が見つかりません。管理者が申請一覧をご確認ください。".into());
            }
            let approve = data["approve"]
                .as_bool()
                .ok_or("承認するかどうかを選んでください。")?;
            club.pending.retain(|m| m != target);
            let message = if approve {
                club.members.push(target.into());
                format!("{}への参加が承認されました。", club.name)
            } else {
                format!("{}への参加申請は見送られました。", club.name)
            };
            notify(db, target, "club", &message, &path);
        }
        "clubs.leave" => {
            if club.owner == uid && club.members.len() > 1 {
                return Err("先に別のメンバーへ管理権限を譲ってください。".into());
            }
            club.members.retain(|m| m != uid);
            club.pending.retain(|m| m != uid);
            db.social.clubs.retain(|c| !c.members.is_empty());
        }
        _ => return Err("unknown".into()),
    }
    Ok(json!({}))
}
