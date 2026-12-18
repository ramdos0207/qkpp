use super::*;

fn ensure(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err("操作、入力欄、選択した札を確認してください。".into())
    }
}
fn check_inputs(values: &Value, allow_rows: bool) -> Result<()> {
    ensure(values.is_null() || values.is_array())?;
    let mut seen = BTreeSet::new();
    for input in items(values) {
        let key = string(&input["name"]);
        ensure(
            !key.is_empty()
                && key.len() <= 64
                && !key.contains('.')
                && seen.insert(key)
                && seen.len() <= 32
                && !matches!(key, "__proto__" | "constructor" | "prototype"),
        )?;
        ensure(key != "cards" || input["type"] == "cards")?;
        match string(&input["type"]) {
            "repeat" if allow_rows => {
                ensure(!items(&input["fields"]).is_empty())?;
                check_inputs(&input["fields"], false)?
            }
            "cards" => {
                let decl = &input["declaration"];
                if !decl.is_null() {
                    ensure(
                        decl["rank"].as_u64().is_some_and(|n| (1..=14).contains(&n))
                            && decl["min"].as_u64().zip(decl["max"].as_u64()).is_some_and(
                                |(a, b)| a <= b && b - a <= 255 && b <= i32::MAX as u64,
                            ),
                    )?;
                }
            }
            "select" => ensure(input["options"].is_array() || input["options"]["fn"].is_string())?,
            "player" | "checkbox" | "integer" => (),
            _ => return Err("入力欄の種類を確認してください。".into()),
        }
    }
    Ok(())
}

pub(super) fn check(p: &Value) -> Result<()> {
    let name = string(&p["name"]);
    ensure(
        (1..=80).contains(&name.chars().count())
            && !name.chars().any(char::is_control)
            && (1..=32).contains(&items(&p["rules"]).len()),
    )?;
    let cards = &p["deck"]["cards"];
    if !cards.is_null() {
        for key in cards
            .as_object()
            .ok_or("deck.cards を確認してください。")?
            .keys()
        {
            if crate::cards::numeric_face(key).is_some() {
                continue;
            }
            let bytes = key.as_bytes();
            ensure(
                bytes.len() == 2
                    && b"A23456789TJQK".contains(&bytes[0])
                    && b"shdc".contains(&bytes[1]),
            )?;
        }
    }
    let mut ids = BTreeSet::new();
    for key in ["actions", "groups", "displays", "rules"] {
        ids.clear();
        for x in items(&p[key]) {
            let id = string(&x["id"]);
            ensure(
                (1..=64).contains(&id.len())
                    && !id.starts_with('$')
                    && ids.insert(id)
                    && ids.len() <= 64,
            )?;
            if key == "rules" {
                ensure(x["rule"].is_string() && x["version"].is_string())?;
            }
            if key == "displays" {
                ensure(
                    x["type"] == "text"
                        && matches!(
                            string(&x["position"]),
                            "game" | "field" | "player" | "hand" | "actions"
                        ),
                )?
            }
            if key == "actions" {
                check_inputs(&x["inputs"], true)?;
                ensure(x["perTurn"].is_null() || x["perTurn"].is_u64())?;
                ensure(
                    x["type"] == "button" && (id == "play" || !string(&x["onClick"]).is_empty()),
                )?
            }
        }
    }
    ensure(items(&p["actions"]).iter().any(|a| a["id"] == "play"))?;
    for g in items(&p["groups"]) {
        for k in ["actions", "displays"] {
            for id in items(&g[k]) {
                ensure(items(&p[k]).iter().any(|x| &x["id"] == id))?
            }
        }
    }
    let events = p["events"]
        .as_object()
        .ok_or("events を指定してください。")?;
    for (event, list) in events {
        ensure(
            matches!(
                event.as_str(),
                "onStart"
                    | "onTurnStart"
                    | "onPlay"
                    | "onTimeup"
                    | "OnLeave"
                    | "onResolve"
                    | "onGameEnd"
                    | "onView"
            ) && list.is_array(),
        )?;
        ensure(items(list).len() <= 32 && items(list).iter().all(|id| ids.contains(string(id))))?;
    }
    ensure(!items(&p["events"]["onPlay"]).is_empty())?;
    Ok(())
}

impl Run<'_> {
    fn eval(&mut self, v: &Value, seat: usize, as_text: bool) -> Result<Value> {
        if let Some(name) = v["fn"].as_str() {
            let n = self.call(&format!("ui_{name}"), seat)?;
            return Ok(if as_text {
                json!(self.output)
            } else {
                json!(n)
            });
        }
        if let Some(zone) = v["state"].as_str() {
            let state = match zone {
                "gameState" => &self.p.game_state,
                "turnState" => &self.p.turn_state,
                "fieldState" => &self.p.field_state,
                "playerState" => &self.p.seats[seat].state,
                _ => return Err("State の指定を確認してください。".into()),
            };
            return Ok(json!(state
                .get(string(&v["key"]))
                .map_or("", String::as_str)));
        }
        Ok(v.clone())
    }
    fn flag(&mut self, v: &Value, seat: usize, default: bool) -> Result<bool> {
        match self.eval(v, seat, false)? {
            Value::Null => Ok(default),
            Value::Bool(b) => Ok(b),
            Value::Number(n) => Ok(n != 0.into()),
            _ => Err("条件には真偽値を指定してください。".into()),
        }
    }
    fn enabled(&mut self, a: &Value) -> Result<bool> {
        if let Some(limit) = a["perTurn"].as_u64() {
            let used = self
                .p
                .history
                .iter()
                .rev()
                .take_while(|record| record.turn == self.p.number)
                .filter(|record| record.input.id == a["id"])
                .count();
            if used as u64 >= limit {
                return Ok(false);
            }
        }
        self.flag(&a["enabled"], self.p.turn, true)
    }
    fn controls(&mut self, kind: &str) -> Result<Vec<Value>> {
        let controls = items(&self.preset[kind]);
        let mut used = BTreeSet::new();
        let mut result = vec![];
        for group in items(&self.preset["groups"]) {
            let visible = self.flag(&group["visible"], self.p.turn, true)?;
            for id in items(&group[kind]) {
                used.insert(string(id));
                if visible && !result.iter().any(|c: &Value| c["id"] == *id) {
                    if let Some(c) = controls.iter().find(|c| c["id"] == *id) {
                        result.push(c.clone())
                    }
                }
            }
        }
        result.extend(
            controls
                .iter()
                .filter(|c| !used.contains(string(&c["id"])))
                .cloned(),
        );
        Ok(result)
    }
    pub(super) fn prepare(&mut self) -> Result<()> {
        let f = &self.pending.input;
        ensure(f.rows.values().all(|&n| n <= 128) && f.rows.values().sum::<usize>() <= 128)?;
        let mut used = BTreeSet::new();
        for &id in f.cards.values().flatten() {
            ensure(
                self.p.seats[self.p.turn].hand.contains(&id)
                    && used.insert(id)
                    && used.len() <= 128,
            )?;
        }
        ensure(f.declarations.keys().all(|id| used.contains(id)))?;
        // Form callbacks and the committed action must see the same order,
        // including repeated rows. Never sort selections by opaque card ID.
        let mut all = f.cards.get("cards").cloned().unwrap_or_default();
        if let Some(action) = items(&self.preset["actions"])
            .iter()
            .find(|a| a["id"] == f.id)
        {
            for field in items(&action["inputs"]) {
                let key = string(&field["name"]);
                if field["type"] == "repeat" {
                    for row in 0..f.rows.get(key).copied().unwrap_or_default() {
                        for inner in items(&field["fields"]) {
                            let name = format!("{key}.{row}.{}", string(&inner["name"]));
                            all.extend(f.cards.get(&name).into_iter().flatten());
                        }
                    }
                } else if key != "cards" {
                    all.extend(f.cards.get(key).into_iter().flatten());
                }
            }
        }
        self.pending.all = all;
        Ok(())
    }
    fn fields(&mut self, a: &Value, submit: bool) -> Result<Vec<Value>> {
        let mut inputs = items(&a["inputs"]).to_vec();
        if a["id"] == "play" && !inputs.iter().any(|x| x["name"] == "cards") {
            inputs.insert(
                0,
                json!({"name":"cards","type":"cards","label":"出す札","min":1}),
            );
        }
        let mut fields = vec![];
        for field in &inputs {
            let key = string(&field["name"]);
            ensure(!key.is_empty() && !key.contains('.'))?;
            if field["type"] == "repeat" {
                if !self.flag(&field["visible"], self.p.turn, true)? {
                    continue;
                }
                let rows = self
                    .pending
                    .input
                    .rows
                    .get(key)
                    .copied()
                    .unwrap_or_default();
                fields.push(json!({"name":key,"type":"repeat","fields":field["fields"],"label":self.eval(&field["label"],self.p.turn,true)?,"rows":rows,
 "min":self.eval(&field["min"],self.p.turn,false)?,"max":self.eval(&field["max"],self.p.turn,false)?}));
                for row in 0..rows {
                    for inner in items(&field["fields"]) {
                        let name = string(&inner["name"]);
                        ensure(
                            !name.is_empty()
                                && !name.contains('.')
                                && inner["type"] != "repeat"
                                && fields.len() < 512,
                        )?;
                        self.field(inner, &format!("{key}.{row}.{name}"), &mut fields)?;
                    }
                }
            } else {
                self.field(field, key, &mut fields)?
            }
        }
        if submit {
            self.validate_fields(&fields)?
        }
        Ok(fields)
    }
    fn field(&mut self, field: &Value, key: &str, out: &mut Vec<Value>) -> Result<()> {
        let t = self.p.turn;
        if !self.flag(&field["visible"], t, true)? {
            return Ok(());
        }
        ensure(
            field.is_object()
                && (field["declaration"].is_null() || field["declaration"].is_object()),
        )?;
        let mut f = field.clone();
        if field["options"]["fn"].is_string() {
            let options = self.eval(&field["options"], t, true)?;
            f["options"] = json!(string(&options)
                .split(',')
                .filter(|v| !v.is_empty())
                .map(str::parse::<i32>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| "選択肢には整数を指定してください。")?);
        }
        for k in ["label", "min", "max"] {
            f[k] = self.eval(&field[k], t, k == "label")?;
        }
        f["name"] = json!(key);
        f["required"] = json!(self.flag(&field["required"], t, false)?);
        let decl = &field["declaration"];
        if !decl.is_null() {
            if !self.flag(&decl["visible"], t, true)? {
                f["declaration"] = Value::Null;
            } else {
                f["declaration"]["required"] = json!(self.flag(&decl["required"], t, false)?);
            }
        }
        out.push(f);
        Ok(())
    }
    fn validate_fields(&mut self, fields: &[Value]) -> Result<()> {
        let mut input = self.pending.input.clone();
        for f in fields {
            let key = string(&f["name"]);
            let min = f["min"].as_i64().unwrap_or(i32::MIN as i64);
            let max = f["max"].as_i64().unwrap_or(i32::MAX as i64);
            let required = f["required"] == true;
            match string(&f["type"]) {
                "cards" => {
                    let cards = input.cards.remove(key).unwrap_or_default();
                    ensure(
                        (min..=max).contains(&(cards.len() as i64))
                            && (!required || !cards.is_empty()),
                    )?;
                    for &id in &cards {
                        let d = &f["declaration"];
                        if d["rank"] == crate::cards::standard_rank(&self.p.cards[id]) {
                            let value = input.declarations.remove(&id);
                            ensure(
                                (value.is_some() || d["required"] != true)
                                    && value.is_none_or(|v| {
                                        v >= 0
                                            && (d["min"].as_i64().unwrap_or(0)
                                                ..=d["max"].as_i64().unwrap_or(13))
                                                .contains(&(v as i64))
                                    }),
                            )?;
                        }
                    }
                }
                "repeat" => ensure(
                    (min..=max).contains(&(input.rows.remove(key).unwrap_or_default() as i64)),
                )?,
                kind => {
                    if let Some(value) = input.values.remove(key) {
                        ensure((min..=max).contains(&(value as i64)))?;
                        match kind {
                            "player" => ensure(
                                value as usize != self.p.turn
                                    && self.p.seats.get(value as usize).is_some_and(Seat::active),
                            )?,
                            "checkbox" => ensure(value == 0 || value == 1)?,
                            "select" => ensure(
                                items(&f["options"])
                                    .iter()
                                    .any(|o| o == &json!(value) || o["value"] == value),
                            )?,
                            "integer" => (),
                            _ => return Err("入力の種類を確認してください。".into()),
                        }
                    } else {
                        ensure(!required)?
                    }
                }
            }
        }
        ensure(
            input.cards.is_empty()
                && input.declarations.is_empty()
                && input.rows.is_empty()
                && input.values.is_empty(),
        )?;
        if input.id == "play" {
            ensure(
                self.pending
                    .input
                    .cards
                    .get("cards")
                    .is_some_and(|c| !c.is_empty()),
            )?;
        }
        Ok(())
    }
    pub(super) fn validate(&mut self) -> Result<Value> {
        let a = self
            .controls("actions")?
            .into_iter()
            .find(|a| a["id"] == self.pending.input.id)
            .ok_or("現在の局面ではその操作を使えません。")?;
        ensure(self.flag(&a["visible"], self.p.turn, true)? && self.enabled(&a)?)?;
        self.fields(&a, true)?;
        Ok(a)
    }
    pub(super) fn project(
        &mut self,
        viewer: Option<usize>,
        form: Input,
        mode: Projection,
    ) -> Result<Value> {
        self.mask(viewer)?;
        self.phase = Phase::Query;
        let t = self.p.turn;
        let mine = matches!(mode, Projection::Live) && viewer == Some(t) && self.p.ranks.is_empty();
        if mine {
            self.pending.input = form;
            self.prepare()?;
        }
        let mut actions = vec![];
        if mine {
            for mut a in self.controls("actions")? {
                if !self.flag(&a["visible"], t, true)? {
                    continue;
                }
                a["label"] = self.eval(&a["label"], t, true)?;
                a["enabled"] = json!(self.enabled(&a)?);
                a["inputs"] = json!(self.fields(&a, false)?);
                actions.push(a);
            }
        }
        let mut displays = vec![];
        for d in self.controls("displays")? {
            let each = d["position"] == "player";
            for i in 0..if each { self.names.len() } else { 1 } {
                let seat = if each { i } else { t };
                if self.flag(&d["visible"], seat, true)? {
                    displays.push(json!({"id":d["id"],"seat":seat,"position":d["position"],"label":self.eval(&d["label"],seat,true)?,"value":self.eval(&d["value"],seat,true)?}));
                }
            }
        }
        let card = |id: usize| {
            if self.visible[id] {
                self.p.cards[id].as_str()
            } else {
                "?"
            }
        };
        let names = self.names;
        let hands: Vec<_> = self
            .p
            .seats
            .iter()
            .enumerate()
            .map(|(seat, p)| {
                p.hand
                    .iter()
                    .map(|&id| {
                        let face = if matches!(mode, Projection::SpectatorHands) {
                            self.p.cards[id].as_str()
                        } else {
                            card(id)
                        };
                        json!({"card": face, "id": (viewer == Some(seat)).then_some(id)})
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let field: Vec<_> = self.p.field.iter().map(|row|json!({
            "seat":row.owner,
            "cards":row.cards.iter().map(|&i|card(i)).collect::<Vec<_>>(),
            "declarations":row.cards.iter().map(|i|self.p.declarations.get(i)).collect::<Vec<_>>()
        })).collect();
        let log: Vec<_> = self
            .p
            .history
            .iter()
            .map(|rec| {
                let mut row = json!({
                    "seat":rec.actor, "turn":rec.turn, "joinNext":rec.join_next,
                    "text":rec.lines.get(viewer.unwrap_or(names.len()))
                });
                // Each seat knows its own buttons, even when notation omits them.
                if viewer == Some(rec.actor) {
                    row["id"] = json!(rec.input.id);
                }
                row
            })
            .collect();
        let players: Vec<_> = self
            .p
            .seats
            .iter()
            .map(|s| {
                json!({
                    "active":s.active(),"place":s.place,"left":s.left
                })
            })
            .collect();
        Ok(json!({
            "name":self.preset["name"],"names":names,"turn":t,
            "revision":self.p.history.len(),"turnNumber":self.p.number,
            "hands":hands,"field":field,"players":players,
            "deck":self.p.deck.iter().map(|&id|card(id)).collect::<Vec<_>>(),
            "discard":self.p.discard.iter().map(|&id|card(id)).collect::<Vec<_>>(),
            "displays":displays,"actions":actions,"log":log,"ranks":self.p.ranks,
        }))
    }
}
