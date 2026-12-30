//! 音量計算。負無限大加減任何數字仍是負無限大。

use sf_protocol::{Db, Range, Value};

/// 任何音量都不能超過這個值；插件也會再檢查一次。
pub const MAX_DB: f64 = 12.0;
/// 還不知道是哪一支推桿時使用；計算時再套用它自己的範圍。
pub const FULL: Range = Range {
    min: Db::SILENCE,
    max: Db(MAX_DB),
};
/// 推桿最底部的刻度；使用者設到這裡就是完全沒有聲音。
const FLOOR_DB: f64 = -60.0;
/// 使用者設定的最小單位是 0.1 dB，差不到一半就視為相同。
const TOLERANCE_DB: f64 = 0.05 + 1e-6;

pub fn add(a: Db, b: Db) -> Db {
    if a == Db::SILENCE || b == Db::SILENCE {
        Db::SILENCE
    } else {
        Db(a.0 + b.0)
    }
}

/// 從總和扣掉一部分；扣掉負無限大時算不出原本的值。
pub fn subtract(sum: Db, part: Db) -> Option<Db> {
    if part == Db::SILENCE {
        None
    } else {
        Some(Db(sum.0 - part.0))
    }
}

pub fn clamp(db: Db, range: Range) -> Db {
    let max = range.max.0.min(MAX_DB);
    Db(db.0.min(max).max(range.min.0.min(max)))
}

/// 使用者或按鈕設定的值：四捨五入到 0.1 dB，並套用上下限。
pub fn from_user(db: Db, range: Range) -> Db {
    if db.0 <= FLOOR_DB {
        clamp(Db::SILENCE, range)
    } else {
        clamp(Db((db.0 * 10.0).round() / 10.0), range)
    }
}

pub fn same(a: Db, b: Db) -> bool {
    a == b || (a.0 - b.0).abs() <= TOLERANCE_DB
}

pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Level(a), Value::Level(b)) => same(*a, *b),
        _ => a == b,
    }
}
