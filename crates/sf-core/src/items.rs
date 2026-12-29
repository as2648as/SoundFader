//! 選項的項目要不要列在選單，以及插件標示的狀態。

use std::collections::{BTreeMap, BTreeSet};

use sf_protocol::{Catalog, Choice, ChoiceItem, MarkedItem, Value};

use crate::core::Core;
use crate::{Error, Key};

type Items = BTreeMap<Key, BTreeSet<String>>;

impl Core {
    pub fn option(&self, key: &Key) -> Option<&Choice> {
        let catalog = self.catalog(&key.plugin)?;
        catalog.options.iter().find(|option| option.id == key.id)
    }

    /// 設定成列在選單。使用中的項目不論結果都要顯示，由呼叫端判斷。
    pub fn is_item_listed(&self, key: &Key, item: &str) -> bool {
        let layout = self.layout();
        let Some((set, entry)) = self.option(key).and_then(|option| {
            let entry = option.items.iter().find(|entry| entry.id == item)?;
            Some((display_key(&key.plugin, option)?, entry))
        }) else {
            return !layout.is_item_hidden(key, item);
        };
        if contains(&layout.unusable_items, key, item) {
            return false;
        }
        match layout.item_display.get(&set) {
            Some(display) if display.shown.contains(item) => true,
            Some(display) if display.hidden.contains(item) => false,
            _ => !entry.hidden,
        }
    }

    pub fn is_item_marked(&self, plugin: &str, option: &Choice, item: &ChoiceItem) -> bool {
        item.mark.is_some()
            && contains(
                &self.layout().marked_items,
                &mark_key(plugin, option),
                &item.id,
            )
    }

    /// 隱藏或重新顯示選項的一個項目，有 `displaySet` 時套用到共用的所有選項。
    ///
    /// 沒有共用的選項不能隱藏使用中的項目；共用的可以，使用它的選項仍會顯示。
    pub fn update_option_item(&mut self, key: &Key, item: &str, hidden: bool) -> Result<(), Error> {
        let missing = || Error::NotFound(format!("{key}#{item}"));
        let option = self.option(key);
        let entry = option.and_then(|option| option.items.iter().find(|entry| entry.id == item));
        if let Some(set) = option.and_then(|option| display_key(&key.plugin, option)) {
            if entry.ok_or_else(missing)?.off && hidden {
                return Err(Error::Invalid("代表關閉的項目不能隱藏"));
            }
            self.display_item(&set, item, hidden);
            return Ok(());
        }
        // 裝置不在時沒有這個選項，仍要能重新顯示
        if entry.is_none() && !self.layout.is_item_hidden(key, item) {
            return Err(missing());
        }
        if !hidden {
            self.show_item(key, item);
            return Ok(());
        }
        if self.tuning(key).value == Some(Value::Choice(item.to_owned())) {
            return Err(Error::Invalid("使用中的項目不能隱藏"));
        }
        self.layout_changed |= insert(&mut self.layout.hidden_items, key, item);
        Ok(())
    }

    fn display_item(&mut self, set: &Key, item: &str, hidden: bool) {
        let display = self.layout.item_display.entry(set.clone()).or_default();
        let (to, from) = if hidden {
            (&mut display.hidden, &mut display.shown)
        } else {
            (&mut display.shown, &mut display.hidden)
        };
        self.layout_changed |= from.remove(item) | to.insert(item.to_owned());
        if hidden {
            return;
        }
        // 重新顯示時，之前不能用的裝置也再給一次機會
        let same: Vec<Key> = self
            .catalog(&set.plugin)
            .into_iter()
            .flat_map(|catalog| &catalog.options)
            .filter(|option| display_key(&set.plugin, option).as_ref() == Some(set))
            .map(|option| Key::new(&set.plugin, &option.id))
            .collect();
        for key in same {
            self.show_item(&key, item);
        }
    }

    /// 這個選項實際用到了這一項，或使用者要重新顯示。
    pub(crate) fn show_item(&mut self, key: &Key, item: &str) {
        self.layout_changed |= remove(&mut self.layout.hidden_items, key, item)
            | remove(&mut self.layout.unusable_items, key, item);
    }

    pub(crate) fn has_item(&self, key: &Key, item: &str) -> bool {
        self.option(key)
            .is_some_and(|option| option.items.iter().any(|entry| entry.id == item))
    }

    /// 插件回報不能用；`is_shared` 是這個選項有 `displaySet`。
    pub(crate) fn set_unusable(&mut self, key: &Key, item: &str, is_shared: bool) {
        let items = if is_shared {
            &mut self.layout.unusable_items
        } else {
            &mut self.layout.hidden_items
        };
        self.layout_changed |= insert(items, key, item);
    }

    pub(crate) fn set_marks(&mut self, plugin: &str, marks: Vec<MarkedItem>) {
        for MarkedItem { option, item, on } in marks {
            let Some(option) = self.option(&Key::new(plugin, &option)) else {
                continue;
            };
            let key = mark_key(plugin, option);
            if !on {
                self.layout_changed |= remove(&mut self.layout.marked_items, &key, &item);
            } else if option
                .items
                .iter()
                .any(|entry| entry.id == item && entry.mark.is_some())
            {
                self.layout_changed |= insert(&mut self.layout.marked_items, &key, &item);
            }
        }
    }

    /// 0.1.0 在每個選項各自隱藏；改成共用後，那些紀錄不再代表使用者的選擇。
    pub(crate) fn drop_old_hidden_items(&mut self, plugin: &str, catalog: &Catalog) {
        for option in catalog.options.iter().filter(|it| it.display_set.is_some()) {
            let key = Key::new(plugin, &option.id);
            self.layout_changed |= self.layout.hidden_items.remove(&key).is_some();
        }
    }
}

pub fn display_key(plugin: &str, option: &Choice) -> Option<Key> {
    let set = option.display_set.as_ref()?;
    Some(Key::new(plugin, &set.id))
}

fn mark_key(plugin: &str, option: &Choice) -> Key {
    display_key(plugin, option).unwrap_or_else(|| Key::new(plugin, &option.id))
}

pub(crate) fn is_shared(catalog: &Catalog, option: &str) -> bool {
    let mut options = catalog.options.iter();
    options.any(|other| other.id == option && other.display_set.is_some())
}

fn contains(items: &Items, key: &Key, item: &str) -> bool {
    items.get(key).is_some_and(|items| items.contains(item))
}

fn insert(items: &mut Items, key: &Key, item: &str) -> bool {
    items
        .entry(key.clone())
        .or_default()
        .insert(item.to_owned())
}

fn remove(items: &mut Items, key: &Key, item: &str) -> bool {
    let Some(entry) = items.get_mut(key) else {
        return false;
    };
    let removed = entry.remove(item);
    if entry.is_empty() {
        items.remove(key);
    }
    removed
}
