use std::fmt;

use serde::de::{Error as _, Visitor};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const SILENCE: &str = "-inf";

/// 音量或電平。音量是增益，單位 dB，0 是原樣通過；電平是取樣峰值，單位 dBFS，0 是數位滿刻度。
/// JSON 沒有負無限大，所以寫成 `"-inf"`。
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Db(pub f64);

impl Db {
    pub const SILENCE: Db = Db(f64::NEG_INFINITY);
}

impl fmt::Display for Db {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} dB", self.0)
    }
}

impl Serialize for Db {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if *self == Db::SILENCE {
            serializer.serialize_str(SILENCE)
        } else if self.0.is_finite() {
            serializer.serialize_f64(self.0)
        } else {
            Err(S::Error::custom("dB 必須是數字或負無限大"))
        }
    }
}

impl<'de> Deserialize<'de> for Db {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DbVisitor;

        impl Visitor<'_> for DbVisitor {
            type Value = Db;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("dB 數字或 \"-inf\"")
            }

            fn visit_f64<E>(self, value: f64) -> Result<Db, E> {
                Ok(Db(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Db, E> {
                Ok(Db(value as f64))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Db, E> {
                Ok(Db(value as f64))
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Db, E> {
                if value == SILENCE {
                    Ok(Db::SILENCE)
                } else {
                    Err(E::invalid_value(serde::de::Unexpected::Str(value), &self))
                }
            }
        }

        deserializer.deserialize_any(DbVisitor)
    }
}

/// 項目的值：推桿音量是 dB，靜音與開關是 true 或 false，選項是項目代號。
///
/// `"-inf"` 一律解讀成音量，所以選項的項目代號不能取這個名字。
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Value {
    Switch(bool),
    Level(Db),
    Choice(String),
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // 不用 serde 的 untagged：它的錯誤訊息只會說「都不符合」，插件作者看不出原因
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::Bool(value) => Ok(Value::Switch(value)),
            serde_json::Value::Number(value) => value
                .as_f64()
                .map(|value| Value::Level(Db(value)))
                .ok_or_else(|| D::Error::custom("數字超出範圍")),
            serde_json::Value::String(value) if value == SILENCE => Ok(Value::Level(Db::SILENCE)),
            serde_json::Value::String(value) => Ok(Value::Choice(value)),
            other => Err(D::Error::custom(format!(
                "值必須是 dB 數字、\"-inf\"、true、false 或選項的項目代號，收到 {other}"
            ))),
        }
    }
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for Db {
    fn schema_name() -> String {
        "Db".to_owned()
    }

    fn json_schema(_: &mut schemars::r#gen::SchemaGenerator) -> schemars::schema::Schema {
        serde_json::from_value(serde_json::json!({
            "description": "音量是增益，單位 dB，0 是原樣通過；電平是取樣峰值，單位 dBFS，0 是數位滿刻度。負無限大寫成 \"-inf\"",
            "anyOf": [{ "type": "number" }, { "const": SILENCE }],
        }))
        .expect("固定的 schema 一定能解析")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 負無限大的音量_寫成文字並能讀回() {
        let json = serde_json::to_string(&Db::SILENCE).unwrap();
        assert_eq!(json, r#""-inf""#);
        assert_eq!(serde_json::from_str::<Db>(&json).unwrap(), Db::SILENCE);
    }

    #[test]
    fn 項目的值_依內容分辨音量_開關與選項() {
        let values: Vec<Value> =
            serde_json::from_str(r#"[-6, -6.5, "-inf", true, "hall"]"#).unwrap();
        assert_eq!(
            values,
            [
                Value::Level(Db(-6.0)),
                Value::Level(Db(-6.5)),
                Value::Level(Db::SILENCE),
                Value::Switch(true),
                Value::Choice("hall".to_owned()),
            ]
        );
    }
}
