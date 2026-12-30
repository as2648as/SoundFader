//! 選項的項目要不要列在選單，以及插件說的狀態。

use sf_protocol::{Choice, ChoiceState, ItemState, Usability, Value};

use crate::core::Core;
use crate::layout::is_shown;
use crate::{Error, Key};

impl Core {
    pub fn option(&self, key: &Key) -> Option<&Choice> {
        let catalog = self.catalog(&key.plugin)?;
        catalog.options.iter().find(|option| option.id == key.id)
    }

    /// 設定成列在選單，不管是不是使用中。
    pub fn is_item_listed(&self, key: &Key, item: &str) -> bool {
        self.is_item_shown(key, item, false)
    }

    /// 不列在選單；使用中的一定列出。
    pub fn is_item_hidden(&self, key: &Key, item: &str) -> bool {
        !self.is_item_shown(key, item, self.is_chosen(key, item))
    }

    fn is_item_shown(&self, key: &Key, item: &str, in_use: bool) -> bool {
        let option = self.option(key);
        let entry = option.and_then(|option| option.items.iter().find(|entry| entry.id == item));
        let is_unusable = self
            .item_state(key, item)
            .is_some_and(|it| it.state == Usability::Unusable);
        let by_default = !is_unusable && !entry.is_some_and(|entry| entry.hidden);
        let chosen = self.layout().items.get(&self.display_of(key));
        let chosen = chosen.and_then(|items| items.get(item).copied());
        is_shown(in_use, chosen, by_default)
    }

    fn is_chosen(&self, key: &Key, item: &str) -> bool {
        matches!(self.tuning(key).value, Some(Value::Choice(value)) if value == item)
    }

    /// 插件說的狀態；沒有時是可以用。選項自己的優先於共用的。
    pub fn item_state(&self, key: &Key, item: &str) -> Option<&ItemState> {
        let states = &self.layout().item_states;
        let find = |key: &Key| states.get(key)?.get(item);
        find(key).or_else(|| find(&self.display_of(key)))
    }

    fn display_of(&self, key: &Key) -> Key {
        self.option(key)
            .map_or_else(|| key.clone(), |option| display_key(&key.plugin, option))
    }

    /// 選擇要不要列出一個項目，有 `displaySet` 時套用到共用的所有選項。
    pub fn update_option_item(&mut self, key: &Key, item: &str, hidden: bool) -> Result<(), Error> {
        let display = self.display_of(key);
        let items = self.layout.items.get(&display);
        // 裝置不在時沒有這個選項，仍要能重新顯示
        if !self.has_item(key, item) && !items.is_some_and(|items| items.contains_key(item)) {
            return Err(Error::NotFound(format!("{key}#{item}")));
        }
        let items = self.layout.items.entry(display).or_default();
        self.layout_changed |= items.insert(item.to_owned(), !hidden) != Some(!hidden);
        Ok(())
    }

    fn has_item(&self, key: &Key, item: &str) -> bool {
        self.option(key)
            .is_some_and(|option| option.items.iter().any(|entry| entry.id == item))
    }

    /// 記住插件說的狀態。回傳因此不再列出的項目。
    pub(crate) fn set_choices(
        &mut self,
        plugin: &str,
        choices: Vec<ChoiceState>,
    ) -> Vec<(Key, String)> {
        let mut hidden = Vec::new();
        for ChoiceState {
            within,
            item,
            state,
        } in choices
        {
            let within = Key::new(plugin, &within);
            let options = self.catalog(plugin).into_iter();
            let affected: Vec<Key> = options
                .flat_map(|catalog| &catalog.options)
                .map(|option| Key::new(plugin, &option.id))
                .filter(|key| *key == within || self.display_of(key) == within)
                .filter(|key| self.has_item(key, &item))
                .collect();
            if affected.is_empty() {
                continue;
            }
            let listed: Vec<Key> = affected
                .into_iter()
                .filter(|key| self.is_item_listed(key, &item))
                .collect();
            let states = &mut self.layout.item_states;
            self.layout_changed |= if state.state == Usability::Usable {
                let removed = states.get_mut(&within).and_then(|own| own.remove(&item));
                states.retain(|_, own| !own.is_empty());
                removed.is_some()
            } else {
                let own = states.entry(within).or_default();
                own.insert(item.clone(), state.clone()) != Some(state)
            };
            let listed = listed.into_iter();
            let gone = listed.filter(|key| !self.is_item_listed(key, &item));
            hidden.extend(gone.map(|key| (key, item.clone())));
        }
        hidden
    }
}

/// 使用者的選擇存在哪個代號底下。
pub fn display_key(plugin: &str, option: &Choice) -> Key {
    let set = option.display_set.as_ref();
    Key::new(plugin, set.map_or(&option.id, |set| &set.id))
}
