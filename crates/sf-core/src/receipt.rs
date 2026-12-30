//! 操作有沒有真的送到軟體：記下它排入的項目，全部確認或失敗後回報一次。

use std::collections::BTreeMap;
use std::mem;

use sf_protocol::{Text, Value};

use crate::Key;
use crate::core::{Core, Effect, Event};
use crate::level::same_value;
use crate::pad::Prop;
use crate::plugin::Item;

/// 一項調整沒有生效的原因。
#[derive(Clone, Debug, PartialEq)]
pub enum Obstacle {
    /// 插件做不到，或軟體沒有照設定改變；附上插件說明的原因
    Refused(Option<Text>),
    /// 離線、正在重新啟動，或在確認前中斷
    Offline,
    /// 其他人正在拖曳
    Held,
    /// 確認前又被別的操作改掉
    Replaced,
}

/// 沒有生效的調整。
#[derive(Clone, Debug, PartialEq)]
pub struct Unapplied {
    /// 第幾項操作，從 0 開始
    pub op: usize,
    /// 推桿、群組、選項或開關的識別碼
    pub target: String,
    pub obstacle: Obstacle,
}

/// 一批操作排入的項目，等插件確認。用 [`Core::follow`] 取得結果。
#[derive(Clone, Debug, Default)]
pub struct Receipt {
    /// 同一批後面的操作改到同一個項目時，只等最後一個值
    waiting: BTreeMap<Key, Expected>,
    unapplied: Vec<Unapplied>,
    has_effect: bool,
}

#[derive(Clone, Debug)]
struct Expected {
    op: usize,
    target: String,
    value: Value,
}

impl Receipt {
    /// 左右聲道的原因相同時只說一次。
    fn fail(&mut self, op: usize, target: String, obstacle: Obstacle) {
        let unapplied = Unapplied {
            op,
            target,
            obstacle,
        };
        if !self.unapplied.contains(&unapplied) {
            self.unapplied.push(unapplied);
        }
    }

    pub(crate) fn expect(&mut self, op: usize, key: Key, item: &Item, value: &Value) {
        let target = item.strip.clone().unwrap_or_else(|| key.to_string());
        let value = value.clone();
        self.waiting.insert(key, Expected { op, target, value });
    }
}

impl Core {
    /// 接下來的操作算第 `op` 項，記下它們排入的項目；全部執行後用 [`Core::take_receipt`] 取出。
    pub fn track(&mut self, op: usize) {
        let receipt = self.take_receipt();
        self.tracked = Some((op, receipt));
    }

    pub fn take_receipt(&mut self) -> Receipt {
        // 有些操作還沒重算，排入的項目要算在這一項
        self.refresh();
        self.tracked
            .take()
            .map_or_else(Receipt::default, |(_, receipt)| receipt)
    }

    /// 全部確認或失敗後送出 [`Event::Settled`]；沒有要等的項目時，下一次取出要做的事就會送出。
    pub fn follow(&mut self, ticket: u64, receipt: Receipt) {
        self.receipts.insert(ticket, receipt);
    }

    /// 正在記錄的操作有一部分不能執行，所以略過了。
    pub(crate) fn skip(&mut self, prop: &Prop, obstacle: Obstacle) {
        if let Some((op, receipt)) = &mut self.tracked {
            receipt.fail(*op, prop.id.clone(), obstacle);
        }
    }

    /// 軟體接受了等待中的值。
    pub(crate) fn note_applied(&mut self, name: &str, id: &str, item: &Item) {
        self.prove(name, id, item);
        if self.receipts.is_empty() {
            return;
        }
        let key = Key::new(name, id);
        for receipt in self.receipts.values_mut() {
            receipt.has_effect |= receipt.waiting.remove(&key).is_some();
        }
    }

    pub(crate) fn note_refused(&mut self, name: &str, id: &str, reason: Option<&Text>) {
        if self.receipts.is_empty() {
            return;
        }
        let key = Key::new(name, id);
        for receipt in self.receipts.values_mut() {
            if let Some(Expected { op, target, .. }) = receipt.waiting.remove(&key) {
                receipt.fail(op, target, Obstacle::Refused(reason.cloned()));
            }
        }
    }

    /// 送出已經有結果的。不再等待、但也沒有確認的項目，代表插件中斷或被別的操作改掉。
    pub(crate) fn report_settled(&mut self) {
        for (ticket, mut receipt) in mem::take(&mut self.receipts) {
            for (key, expected) in mem::take(&mut receipt.waiting) {
                let pending = self.item(&key).and_then(|item| item.pending.as_ref());
                let obstacle = match pending {
                    Some(pending) if same_value(&pending.value, &expected.value) => {
                        receipt.waiting.insert(key, expected);
                        continue;
                    }
                    Some(_) => Obstacle::Replaced,
                    None => Obstacle::Offline,
                };
                receipt.fail(expected.op, expected.target, obstacle);
            }
            if !receipt.waiting.is_empty() {
                self.receipts.insert(ticket, receipt);
                continue;
            }
            self.effects.push(Effect::Event(Event::Settled {
                ticket,
                unapplied: receipt.unapplied,
                has_effect: receipt.has_effect,
            }));
        }
    }
}
