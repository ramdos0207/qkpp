//! Human-readable explanations for the local rule lab. These describe
//! observed inputs and decisions. A replacement's name never certifies
//! that it still implements any of the original part's conditions.

use super::{DrawFor, Facts, Reads, SystemRule, Trace};
use serde_json::{json, Value};
use SystemRule::*;

impl Trace for Vec<Value> {
    const ENABLED: bool = true;

    fn draw(
        &mut self,
        module: usize,
        flags: i32,
        draw: Option<DrawFor>,
        unchanged: bool,
        reads: &Reads,
    ) {
        let mut data = json!({"module":module,"before":flags,"after":flags});
        let reason = if unchanged {
            "ほかの席が札を引く指定は変更しません。".to_owned()
        } else if let Some(draw) = draw {
            draw.write(&mut data);
            let seat = draw.seat + 1;
            if draw.count == draw.requested {
                format!("席{seat}が山から{}枚引きます。", draw.count)
            } else {
                format!(
                    "席{seat}が{}枚引く指定ですが、引けるのは{}枚です。",
                    draw.requested, draw.count
                )
            }
        } else {
            "ほかの席が札を引く指定を取り消します。".to_string()
        };
        data["reason"] = Value::String(reason);
        reads.write(&mut data);
        self.push(data);
    }

    fn step(
        &mut self,
        (id, module): (Option<SystemRule>, Option<usize>),
        before: i32,
        after: i32,
        skipped: bool,
        penalty: Option<i32>,
        facts: &Facts,
    ) {
        let mut data = json!({"before":before,"after":after});
        if let Some(id) = id {
            data["id"] = json!(id);
        }
        if let Some(module) = module {
            data["module"] = json!(module);
        }
        let reason = if skipped {
            data["skipped"] = json!(true);
            "先に拒否されたため、この判定は行いません。".into()
        } else if let Some(amount) = penalty {
            data["penalty"] = json!(amount);
            if amount == 0 {
                "誤宣言で札は引きません。".into()
            } else {
                format!("誤宣言で引く枚数は{amount}枚です。")
            }
        } else if let (Some(id), None) = (id, module) {
            explain(id, before, after, facts)
        } else {
            match after & 255 {
                _ if before == after => "判定も効果も変わりません。",
                2 => "誤宣言の判定になりました。",
                128..=131 => "このルールで出せない手になりました。",
                1 if before & 255 != 1 => "このルールで出せる手になりました。",
                _ => "このルールで手の効果や強さが変わりました。",
            }
            .into()
        };
        data["reason"] = Value::String(reason);
        if module.is_some() && !skipped {
            facts.reads.write(&mut data);
        }
        self.push(data);
    }
}

fn explain(id: SystemRule, before: i32, after: i32, facts: &Facts) -> String {
    let f = &facts.slots;
    let code = after & 255;
    let stair = after & (1 << 20) != 0;
    match id {
        SameCount if f[3] == 0 => "空の場なので枚数は自由です。",
        SameCount if f[0] != f[3] => {
            return format!("場は{}枚ですが、出す札は{}枚です。", f[3], f[0])
        }
        SameCount => return format!("場と同じ{}枚です。", f[3]),
        JokerCut if f[12] != 0 => "Xを1枚だけ出したので、すぐに場を流します。",
        JokerCut => "Xの1枚出しではありません。",
        NumberOrder | ClassicOrder if f[3] == 0 => "空の場なので大小の制限はありません。",
        NumberOrder if f[13] != 0 && code == 129 => "場がXなので、それより強い札はありません。",
        NumberOrder if f[12] != 0 => "Xの1枚出しは数より強い手です。",
        NumberOrder if f[4] == 0 => "場と同じ数は出せません。",
        NumberOrder if f[5] == 1 && code == 129 => "革命中なので、場より小さい数が必要です。",
        NumberOrder if f[5] == 1 => "革命中に、場より小さい数を出しました。",
        NumberOrder if code == 129 => "場より大きい数が必要です。",
        NumberOrder => "場より大きい数です。",
        NumberKind if f[12] != 0 => "Xの1枚出しは数の判定を受けません。",
        NumberKind if f[11] != 0 => "式のある手なので素因数分解で判定します。",
        NumberKind => {
            let kind = match f[9] {
                1 => "素数",
                6 => "半素数",
                4 => "合成数",
                _ => "1",
            };
            return if code == 2 {
                format!("{kind}は、この設定ではそのまま出せません。")
            } else {
                format!("{kind}は出せる数です。")
            };
        }
        Factors if code == 131 => "合成数出しが有効ではないため、式は使えません。",
        Factors if f[11] == 0 => "素因数分解の式はありません。",
        Factors if f[14] != 0 => "素因数分解の式が左辺と一致しました。",
        Factors => "素因数分解の式が正しくありません。",
        Cut57 if f[11] != 0 => "式を付けた手には57の効果が付きません。",
        Cut57 if f[8] == 57 => "57を式なしで出したので、受理して場を流します。",
        Cut57 => "10進数で57ではありません。",
        Revolution1729 if f[11] != 0 => "式を付けた手には1729の効果が付きません。",
        Revolution1729 if f[8] == 1729 => "1729を式なしで出したので、受理して革命を起こします。",
        Revolution1729 => "10進数で1729ではありません。",
        ClassicGroups if code == 130 => "数字がそろっていないので、同じ数字の組にはなりません。",
        ClassicGroups if f[0] == 1 => "1枚の札として出せます。",
        ClassicGroups => "同じ数字の組として出せます。",
        Stairs if code == 130 && f[23] != 0 => "場の階段に返せる階段ではありません。",
        Stairs if code == 130 && f[3] != 0 => "場は同じ数字の組なので、階段では返せません。",
        Stairs if code == 130 => "同じスートの連続した3枚以上にはなりません。",
        Stairs if stair => "同じスートの連続した札を階段として受理します。",
        Stairs => "同じ数字の組の判定を保ちます。",
        ClassicOrder if code == 129 => "場より強い組ではありません。",
        ClassicOrder => "場より強い組です。",
        Spade3
            if code == 1 && f[22] == 13 && f[0] == 1 && f[3] == 1 && facts.cards[0] == (3, 1) =>
        {
            "Xをスペードの3で返したので場を流します。"
        }
        Spade3 => "Xにスペードの3を返す手ではありません。",
        Cut8 if ((before >> 16) & 15) <= 5
            && ((before >> 16) & 15) + (if stair { f[0] } else { 1 }) > 5 =>
        {
            "8を含むので場を流します。"
        }
        Cut8 => "8を含む組ではありません。",
        ClassicRevolution if f[0] >= (if stair { 5 } else { 4 }) => {
            "革命に必要な枚数に達したので強さを逆転します。"
        }
        ClassicRevolution => "革命に必要な枚数に届きません。",
        id => {
            debug_assert!(id.policy());
            "対局の進行に適用します。"
        }
    }
    .into()
}
