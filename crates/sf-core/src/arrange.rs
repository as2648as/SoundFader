//! 總覽的排列。排法要替每個群組記住什麼由它自己決定，這裡只保管，不認識內容。

use std::collections::BTreeMap;

use serde_json::Value as Json;
use sf_protocol::is_valid_id;

use crate::Error;
use crate::core::Core;
use crate::edit::{check_order, rearrange};
use crate::layout::{Id, Screen};

/// 一種排法存的內容寫成 JSON 的長度：每個群組的，以及整個排法共用的。
const MAX_DATA: usize = 2048;
const MAX_SHARED: usize = 16384;
const MAX_DEPTH: usize = 16;
/// 一個群組最多替幾種排法存內容；共用的內容也最多這麼多種。
const MAX_LAYOUTS: usize = 32;
const MAX_CODE: usize = 32;

/// 排法與推桿樣式的識別碼是「插件識別碼/代號」，代號只能用小寫英數與連字號。
/// 是不是真的有這一種由畫面判斷。
pub fn is_item_id(id: &str) -> bool {
    let is_plain = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
    id.split_once('/').is_some_and(|(plugin, code)| {
        is_valid_id(plugin) && (1..=MAX_CODE).contains(&code.len()) && code.bytes().all(is_plain)
    })
}

fn depth(json: &Json) -> usize {
    match json {
        Json::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Json::Object(fields) => 1 + fields.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

/// `saved` 是各種排法存的內容。
fn check(
    saved: &BTreeMap<String, Json>,
    layout: &str,
    value: &Json,
    limit: usize,
) -> Result<(), Error> {
    if value.to_string().len() > limit || depth(value) > MAX_DEPTH {
        return Err(Error::Invalid("排法存的內容太大或太多層"));
    }
    if !value.is_null() && !saved.contains_key(layout) && saved.len() >= MAX_LAYOUTS {
        return Err(Error::Invalid("已經存了太多種排法的內容"));
    }
    Ok(())
}

/// `null` 是清掉。
fn store(saved: &mut BTreeMap<String, Json>, layout: &str, value: Json) {
    if value.is_null() {
        saved.remove(layout);
    } else {
        saved.insert(layout.to_owned(), value);
    }
}

impl Core {
    /// 一次換好順序、折疊、多個群組的內容與整個排法共用的內容；有一項不正確就全部不變。
    ///
    /// `order` 沒列出的群組留在原位；`data` 與 `folded` 只列有改變的群組，`data` 的 `null` 是清掉；
    /// `shared` 是 `None` 時不變。
    ///
    /// 折疊與共用的內容只改這個畫面；順序與每個群組的內容每個畫面共用。
    pub fn arrange_groups(
        &mut self,
        screen: Screen,
        layout: &str,
        order: &[Id],
        data: BTreeMap<Id, Json>,
        shared: Option<Json>,
        folded: &BTreeMap<Id, bool>,
    ) -> Result<(), Error> {
        if !is_item_id(layout) {
            return Err(Error::Invalid("排法要寫成 插件識別碼/排法代號"));
        }
        check_order(&self.layout.group_order, order)?;
        for (id, value) in &data {
            let group = self
                .layout
                .groups
                .get(id)
                .ok_or_else(|| Error::NotFound(id.clone()))?;
            check(&group.layout_data, layout, value, MAX_DATA)?;
        }
        if let Some(id) = folded
            .keys()
            .find(|id| !self.layout.groups.contains_key(*id))
        {
            return Err(Error::NotFound(id.clone()));
        }
        if let Some(value) = &shared {
            check(
                &self.layout.saved[screen].layout_shared,
                layout,
                value,
                MAX_SHARED,
            )?;
        }
        rearrange(&mut self.layout.group_order, order);
        for (id, value) in data {
            if let Some(group) = self.layout.groups.get_mut(&id) {
                store(&mut group.layout_data, layout, value);
            }
        }
        for (id, folded) in folded {
            if let Some(group) = self.layout.groups.get_mut(id) {
                group.seen[screen].folded = *folded;
            }
        }
        if let Some(value) = shared {
            store(&mut self.layout.saved[screen].layout_shared, layout, value);
        }
        self.layout_changed = true;
        Ok(())
    }
}
