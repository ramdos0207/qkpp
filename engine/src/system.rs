//! Independently selectable official rules. The discriminants are bits of
//! the immutable AssemblyScript dispatch mask, never part of the JSON ABI.
//! Older games omit systemRules to retain both their rules and rating status.

use crate::Settings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum SystemRule {
    DealAll,
    DiamondStart,
    Exchange,
    Draw,
    Refill,
    PassLock,
    Penalty,
    SameCount,
    JokerCut,
    NumberOrder,
    NumberKind,
    Factors,
    Cut57,
    Revolution1729,
    ClassicGroups,
    Stairs,
    ClassicOrder,
    Spade3,
    Cut8,
    ClassicRevolution,
    FirstWin,
    Give,
    Discard,
    ExchangeOrder,
}

use SystemRule::*;

impl SystemRule {
    pub(crate) const fn bit(self) -> i32 {
        1 << self as u8
    }
    pub(crate) fn policy(self) -> bool {
        POLICY_RULES.contains(&self)
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn example_settings(m: &crate::Module) -> Settings {
        let classic = m.replaces.is_some_and(|id| {
            (GROUPS | CLASSIC | PassLock.bit() | ExchangeOrder.bit()) & id.bit() != 0
                && id != SameCount
        });
        let mut settings = Settings::preset(if classic { "classic" } else { "standard" });
        if let Some(id) = m.replaces.filter(|&id| !settings.has_rule(id)) {
            let mut rules: Vec<_> = POLICY_RULES
                .iter()
                .chain(&HAND_RULES)
                .copied()
                .filter(|&r| settings.has_rule(r))
                .collect();
            rules.push(id);
            settings.system_rules = Some(rules);
        }
        settings
    }
}

const POLICY_RULES: &[SystemRule] = &[
    DealAll,
    DiamondStart,
    Exchange,
    Draw,
    Refill,
    PassLock,
    Penalty,
    FirstWin,
    Give,
    Discard,
    ExchangeOrder,
];

pub(crate) const HAND_RULES: [SystemRule; 13] = [
    SameCount,
    JokerCut,
    NumberOrder,
    NumberKind,
    Factors,
    Cut57,
    Revolution1729,
    ClassicGroups,
    Stairs,
    ClassicOrder,
    Spade3,
    Cut8,
    ClassicRevolution,
];
const NUMERIC: i32 =
    NumberOrder.bit() | NumberKind.bit() | Factors.bit() | Cut57.bit() | Revolution1729.bit();
const GROUPS: i32 = ClassicGroups.bit()
    | Stairs.bit()
    | ClassicOrder.bit()
    | Spade3.bit()
    | Cut8.bit()
    | ClassicRevolution.bit();
const CLASSIC: i32 = DealAll.bit() | DiamondStart.bit() | Exchange.bit() | SameCount.bit() | GROUPS;
const NUMBERS: i32 = Draw.bit()
    | Refill.bit()
    | Penalty.bit()
    | SameCount.bit()
    | JokerCut.bit()
    | NumberOrder.bit()
    | NumberKind.bit();

impl Settings {
    /// Explicit configurations start with a blank table. Only omitted lists
    /// use the legacy switches, including for archived custom presets.
    pub(crate) fn rule_mask(&self) -> i32 {
        // Before this slot existed, explicit configurations could use
        // firstWin directly. A saved true value still enables the slot.
        let finish = self.first_win as i32 * FirstWin.bit();
        if let Some(ids) = &self.system_rules {
            return ids.iter().fold(finish, |mask, id| mask | id.bit());
        }
        let mut enabled = if self.preset == "classic" {
            CLASSIC
        } else {
            NUMBERS
                | (self.factors as i32 * Factors.bit())
                | (self.cut57 as i32 * Cut57.bit())
                | (self.revolution1729 as i32 * Revolution1729.bit())
        };
        if self.lock_pass {
            enabled |= PassLock.bit();
        }
        enabled | finish
    }
    pub fn has_rule(&self, id: SystemRule) -> bool {
        self.rule_mask() & id.bit() != 0
    }
    pub fn is_classic(&self) -> bool {
        self.has_rule(ClassicGroups)
    }
    pub fn is_raw(&self) -> bool {
        self.rule_mask() & (NUMERIC | ClassicGroups.bit()) == 0
    }
    /// A card declaration has exactly one representation. Switching to
    /// groups suspends number rules without removing them from the draft.
    pub(crate) fn applicable_mask(&self) -> i32 {
        let bits = self.rule_mask();
        bits & if bits & ClassicGroups.bit() != 0 {
            !NUMERIC
        } else {
            !GROUPS
        }
    }
}
