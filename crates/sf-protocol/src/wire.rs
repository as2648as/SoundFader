//! JSON-RPC 2.0 的逐行收發，SoundFader 與插件共用。

use std::borrow::Cow;
use std::fmt;
use std::io::{self, BufRead};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

use crate::{Notification, Request, RpcError};

/// 單則訊息的上限，不含換行。
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

const VERSION: &str = "2.0";

/// 從輸入切出來的一行。
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Text(Vec<u8>),
    /// 超過上限而丟棄的長度
    TooLong(usize),
}

/// 把陸續收到的資料切成一行一行。超過上限的部分不會留在記憶體。
pub struct LineDecoder {
    limit: usize,
    line: Vec<u8>,
    length: usize,
}

impl LineDecoder {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            line: Vec::new(),
            length: 0,
        }
    }

    /// 回傳用掉多少資料；湊滿一行時附上那一行。
    pub fn decode(&mut self, input: &[u8]) -> (usize, Option<Line>) {
        let end = input.iter().position(|byte| *byte == b'\n');
        let part = &input[..end.unwrap_or(input.len())];
        self.length += part.len();
        if self.length <= self.limit {
            self.line.extend_from_slice(part);
        } else {
            self.line = Vec::new();
        }
        match end {
            Some(end) => (end + 1, Some(self.take())),
            None => (input.len(), None),
        }
    }

    /// 輸入結束時，取出沒有換行的最後一行。
    pub fn finish(&mut self) -> Option<Line> {
        (self.length > 0).then(|| self.take())
    }

    fn take(&mut self) -> Line {
        let length = std::mem::take(&mut self.length);
        let line = std::mem::take(&mut self.line);
        if length <= self.limit {
            Line::Text(line)
        } else {
            Line::TooLong(length)
        }
    }
}

/// 讀取下一行；輸入結束時回傳 `None`。
pub fn read_line(input: &mut impl BufRead, decoder: &mut LineDecoder) -> io::Result<Option<Line>> {
    loop {
        let available = match input.fill_buf() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if available.is_empty() {
            return Ok(decoder.finish());
        }
        let (used, line) = decoder.decode(available);
        input.consume(used);
        if line.is_some() {
            return Ok(line);
        }
    }
}

/// 收到的一則訊息。
#[derive(Debug)]
pub enum Incoming<'a> {
    /// 沒有 `id` 的是通知，不需要回覆
    Call {
        id: Option<u64>,
        method: Cow<'a, str>,
        params: Option<&'a RawValue>,
    },
    Reply {
        id: u64,
        result: Result<&'a RawValue, RpcError>,
    },
}

/// 解讀一行 JSON-RPC 2.0 訊息。不支援批次 (陣列)。
pub fn parse(line: &[u8]) -> Result<Incoming<'_>, String> {
    #[derive(Deserialize)]
    struct Envelope<'a> {
        #[serde(borrow)]
        jsonrpc: Cow<'a, str>,
        id: Option<u64>,
        #[serde(borrow)]
        method: Option<Cow<'a, str>>,
        #[serde(borrow)]
        params: Option<&'a RawValue>,
        #[serde(borrow, default, deserialize_with = "present")]
        result: Option<&'a RawValue>,
        error: Option<RpcError>,
    }

    /// 讓 `"result": null` 也算有結果，不會和沒寫混在一起。
    fn present<'de: 'a, 'a, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<&'a RawValue>, D::Error> {
        <&RawValue>::deserialize(deserializer).map(Some)
    }

    let envelope: Envelope = serde_json::from_slice(line).map_err(|error| error.to_string())?;
    if envelope.jsonrpc != VERSION {
        return Err(format!("jsonrpc 必須是 \"{VERSION}\""));
    }
    match envelope {
        Envelope {
            id,
            method: Some(method),
            params,
            result: None,
            error: None,
            ..
        } => Ok(Incoming::Call { id, method, params }),
        Envelope {
            id: Some(id),
            method: None,
            result: Some(result),
            error: None,
            ..
        } => Ok(Incoming::Reply {
            id,
            result: Ok(result),
        }),
        Envelope {
            id: Some(id),
            method: None,
            result: None,
            error: Some(error),
            ..
        } => Ok(Incoming::Reply {
            id,
            result: Err(error),
        }),
        _ => Err("不是要求、通知，也不是正確的回覆".to_owned()),
    }
}

/// 解讀參數；沒寫參數等於空物件。
pub fn params<T: DeserializeOwned>(params: Option<&RawValue>) -> serde_json::Result<T> {
    serde_json::from_str(params.map_or("{}", RawValue::get))
}

/// 訊息無法送出。
#[derive(Debug)]
pub enum EncodeError {
    /// 超過 1 MB
    TooLong(usize),
    /// 內容無法轉成 JSON，例如音量不是數字
    Invalid(serde_json::Error),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong(length) => write!(f, "訊息有 {length} bytes，超過 1 MB"),
            Self::Invalid(error) => write!(f, "內容無法轉成 JSON：{error}"),
        }
    }
}

impl std::error::Error for EncodeError {}

fn encode(message: &impl Serialize) -> Result<Vec<u8>, EncodeError> {
    let mut line = serde_json::to_vec(message).map_err(EncodeError::Invalid)?;
    if line.len() > MAX_MESSAGE_BYTES {
        return Err(EncodeError::TooLong(line.len()));
    }
    line.push(b'\n');
    Ok(line)
}

#[derive(Serialize)]
struct Call<'a, P> {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    method: &'static str,
    params: &'a P,
}

/// 產生一行要求，包含換行。
pub fn request<R: Request>(id: u64, params: &R) -> Result<Vec<u8>, EncodeError> {
    encode(&Call {
        jsonrpc: VERSION,
        id: Some(id),
        method: R::METHOD,
        params,
    })
}

/// 產生一行通知，包含換行。
pub fn notification<N: Notification>(params: &N) -> Result<Vec<u8>, EncodeError> {
    encode(&Call {
        jsonrpc: VERSION,
        id: None,
        method: N::METHOD,
        params,
    })
}

/// 產生一行回覆，包含換行。
pub fn reply<T: Serialize>(id: u64, result: Result<&T, &RpcError>) -> Result<Vec<u8>, EncodeError> {
    #[derive(Serialize)]
    struct Reply<'a, T> {
        jsonrpc: &'static str,
        id: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<&'a T>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a RpcError>,
    }

    encode(&Reply {
        jsonrpc: VERSION,
        id,
        result: result.ok(),
        error: result.err(),
    })
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn lines(limit: usize, chunks: &[&str]) -> Vec<Line> {
        let mut decoder = LineDecoder::new(limit);
        let mut lines = Vec::new();
        for chunk in chunks {
            let mut rest = chunk.as_bytes();
            while !rest.is_empty() {
                let (used, line) = decoder.decode(rest);
                rest = &rest[used..];
                lines.extend(line);
            }
        }
        lines
    }

    #[test]
    fn 一行分成多段送達_組回完整的一行() {
        assert_eq!(
            lines(10, &["ab", "cd\nef", "\n"]),
            [Line::Text(b"abcd".to_vec()), Line::Text(b"ef".to_vec())]
        );
    }

    #[test]
    fn 一行超過上限_略過後繼續讀下一行() {
        assert_eq!(
            lines(4, &["1234\n123", "45\nok\n"]),
            [
                Line::Text(b"1234".to_vec()),
                Line::TooLong(5),
                Line::Text(b"ok".to_vec())
            ]
        );
    }

    #[test]
    fn 回覆的結果是null_視為成功() {
        let reply = parse(br#"{"jsonrpc":"2.0","id":3,"result":null}"#).unwrap();
        assert!(matches!(
            reply,
            Incoming::Reply {
                id: 3,
                result: Ok(_)
            }
        ));
    }

    #[test]
    fn 要送出的訊息超過1MB_不送出() {
        let notice = crate::Withdraw {
            id: "a".repeat(MAX_MESSAGE_BYTES),
        };
        assert!(matches!(
            notification(&notice),
            Err(EncodeError::TooLong(_))
        ));
    }
}
