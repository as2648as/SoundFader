//! 只看訊息內容就能判斷的規則。

use std::collections::{BTreeMap, BTreeSet};

use sf_protocol::{
    Availability, Catalog, ChoiceState, FieldKind, Form, Info, ItemState, Label, Notice,
    NoticeAction, Range, Scope, Text, Value, parse_split,
};

/// 可以設定的項目，以及它能接受的值。
pub enum Kind {
    Volume(Range),
    Mute,
    Switch,
    Choice(Vec<String>),
}

impl Kind {
    pub fn accepts(&self, value: &Value) -> bool {
        match (self, value) {
            (Self::Volume(_), Value::Level(_)) | (Self::Mute | Self::Switch, Value::Switch(_)) => {
                true
            }
            (Self::Choice(items), Value::Choice(item)) => items.contains(item),
            _ => false,
        }
    }
}

/// 所有可以設定的項目；同一個代號出現多次時一併列出，由呼叫端判斷。
pub fn settable(catalog: &Catalog) -> Vec<(&str, Kind)> {
    let mut items = Vec::new();
    for fader in &catalog.faders {
        items.extend(
            fader
                .volumes
                .iter()
                .map(|id| (id.as_str(), Kind::Volume(fader.range))),
        );
        items.extend(fader.mutes.iter().map(|id| (id.as_str(), Kind::Mute)));
    }
    items.extend(
        catalog
            .switches
            .iter()
            .map(|switch| (switch.id.as_str(), Kind::Switch)),
    );
    items.extend(catalog.options.iter().map(|option| {
        let choices = option.items.iter().map(|item| item.id.clone()).collect();
        (option.id.as_str(), Kind::Choice(choices))
    }));
    items
}

/// 裝置或來源不在，所以沒有值可以回報的項目。
pub fn absent(catalog: &Catalog) -> BTreeSet<&str> {
    let mut items = BTreeSet::new();
    let mut gone = BTreeSet::new();
    for group in catalog
        .groups
        .iter()
        .filter(|it| !it.availability.is_present())
    {
        gone.insert(&group.id);
    }
    let sources = catalog.sources.iter();
    let sources = sources.filter(|source| !source.availability.is_present());
    let sources: BTreeSet<&String> = sources.map(|source| &source.id).collect();
    for fader in &catalog.faders {
        let is_gone = !fader.availability.is_present()
            || gone.contains(&fader.group)
            || fader.source.as_ref().is_some_and(|it| sources.contains(it));
        if is_gone {
            items.extend(fader.volumes.iter().chain(&fader.mutes).map(String::as_str));
        }
    }
    items
}

/// 所有電平；同一個電平可以給多個地方使用。
pub fn meters(catalog: &Catalog) -> BTreeSet<&str> {
    let faders = catalog.faders.iter().flat_map(|fader| &fader.meters);
    let sources = catalog.sources.iter().flat_map(|source| &source.meters);
    faders.chain(sources).map(String::as_str).collect()
}

/// 接通後才會有的項目，設定它們要加上 `create`。
pub fn unlinked(catalog: &Catalog) -> Vec<String> {
    let faders = catalog.faders.iter();
    let faders = faders.filter(|fader| fader.availability == Availability::Unlinked);
    let items = faders.flat_map(|fader| fader.volumes.iter().chain(&fader.mutes));
    items.cloned().collect()
}

pub fn catalog_problems(catalog: &Catalog) -> Vec<String> {
    let mut problems = Vec::new();
    let mut check_ids = |kind: &str, ids: Vec<&str>| {
        let mut seen = BTreeSet::new();
        for id in ids {
            if id.is_empty() {
                problems.push(format!("{kind}的代號不能是空的"));
            } else if !seen.insert(id) {
                problems.push(format!("{kind}「{id}」重複"));
            }
        }
    };
    check_ids("群組", ids(&catalog.groups, |group| &group.id));
    check_ids("推桿", ids(&catalog.faders, |fader| &fader.id));
    check_ids("來源", ids(&catalog.sources, |source| &source.id));
    check_ids("指令", ids(&catalog.commands, |command| &command.id));
    let settable: Vec<&str> = settable(catalog).into_iter().map(|(id, _)| id).collect();
    check_ids("項目", settable.clone());
    for id in meters(catalog) {
        if settable.contains(&id) {
            problems.push(format!("電平「{id}」和可設定的項目用了相同代號"));
        }
    }

    let groups: BTreeSet<&str> = ids(&catalog.groups, |group| &group.id)
        .into_iter()
        .collect();
    let mut totals = BTreeSet::new();
    for fader in &catalog.faders {
        let id = &fader.id;
        if !groups.contains(fader.group.as_str()) {
            problems.push(format!("推桿「{id}」指向不存在的群組「{}」", fader.group));
        }
        let Some(source) = &fader.source else {
            if !totals.insert(&fader.group) {
                problems.push(format!("群組「{}」有多支總輸出", fader.group));
            }
            continue;
        };
        if !catalog.sources.iter().any(|it| it.id == *source) {
            problems.push(format!("推桿「{id}」的來源「{source}」不在清單裡"));
        }
        if fader.volumes.is_empty() && fader.mutes.is_empty() {
            problems.push(format!("推桿「{id}」沒有音量也沒有靜音"));
        }
    }
    for (id, kind) in self::settable(catalog) {
        if let Kind::Volume(range) = kind
            && range.min >= range.max
        {
            problems.push(format!("音量「{id}」的範圍下限不低於上限"));
        }
    }
    for option in &catalog.options {
        let id = &option.id;
        let mut sets = catalog
            .options
            .iter()
            .filter_map(|it| it.display_set.as_ref());
        if sets.any(|set| set.id == *id) {
            problems.push(format!("選項「{id}」和 displaySet 用了相同代號"));
        }
        let mut items = BTreeSet::new();
        if option.items.is_empty() {
            problems.push(format!("選項「{id}」沒有項目"));
        }
        if option.items.iter().filter(|item| item.off).count() > 1 {
            problems.push(format!("選項「{id}」有多個項目代表關閉"));
        }
        let mut groups = BTreeSet::new();
        for item in &option.items {
            if item.id.is_empty() || item.id == "-inf" {
                problems.push(format!("選項「{id}」的項目代號不能是空的或 -inf"));
            } else if !items.insert(&item.id) {
                problems.push(format!("選項「{id}」的項目「{}」重複", item.id));
            }
            if let Some(group) = &item.group {
                if !catalog.groups.iter().any(|other| other.id == *group) {
                    problems.push(format!(
                        "選項「{id}」的項目「{}」指向不存在的群組「{group}」",
                        item.id
                    ));
                }
                if !groups.insert(group) {
                    problems.push(format!("選項「{id}」有多個項目代表群組「{group}」"));
                }
            }
        }
        if !scope_exists(catalog, &option.scope) {
            problems.push(format!("選項「{id}」屬於不存在的群組、來源或推桿"));
        }
        if option.main {
            if option.scope != Scope::Plugin {
                problems.push(format!("選項「{id}」有 main，只能屬於整個插件"));
            }
            if option.items.iter().all(|item| item.group.is_none()) {
                problems.push(format!("選項「{id}」有 main，但沒有項目寫明代表哪個群組"));
            }
        }
    }
    problems
}

fn ids<T>(items: &[T], id: impl Fn(&T) -> &String) -> Vec<&str> {
    items.iter().map(|item| id(item).as_str()).collect()
}

fn scope_exists(catalog: &Catalog, scope: &Scope) -> bool {
    match scope {
        Scope::Plugin => true,
        Scope::Group { id } => catalog.groups.iter().any(|group| group.id == *id),
        Scope::Fader { id } => catalog.faders.iter().any(|fader| fader.id == *id),
        Scope::Source { id } => catalog.sources.iter().any(|source| source.id == *id),
    }
}

pub fn choice_problems(choice: &ChoiceState, catalog: &Catalog) -> Vec<String> {
    let ChoiceState {
        within,
        item,
        state,
    } = choice;
    let mut problems = Vec::new();
    let mut options = catalog.options.iter().filter(|option| {
        let set = option.display_set.as_ref();
        option.id == *within || set.is_some_and(|set| set.id == *within)
    });
    if !options.any(|option| option.items.iter().any(|other| other.id == *item)) {
        problems.push(format!("「{within}」沒有項目「{item}」"));
    }
    if let Some(command) = &state.command
        && !catalog.commands.iter().any(|other| other.id == *command)
    {
        problems.push(format!(
            "「{within}」的項目「{item}」指向不存在的指令「{command}」"
        ));
    }
    problems
}

pub fn choice_texts(choice: &ChoiceState) -> Vec<&Text> {
    let ItemState { label, note, .. } = &choice.state;
    texts(label.iter().chain(note).collect())
}

pub fn notice_problems(notice: &Notice, catalog: &Catalog) -> Vec<String> {
    let id = &notice.id;
    let mut problems = Vec::new();
    if notice.buttons.len() > 2 {
        problems.push(format!("提醒「{id}」超過兩個按鈕"));
    }
    if notice
        .buttons
        .iter()
        .filter(|button| button.primary)
        .count()
        > 1
    {
        problems.push(format!("提醒「{id}」有多個主要按鈕"));
    }
    for button in &notice.buttons {
        let exists = match &button.action {
            NoticeAction::Command { id } => {
                catalog.commands.iter().any(|command| command.id == *id)
            }
            NoticeAction::Option { id, item } => catalog.options.iter().any(|option| {
                option.id == *id && option.items.iter().any(|choice| choice.id == *item)
            }),
        };
        if !exists {
            problems.push(format!("提醒「{id}」的按鈕指向不存在的指令或選項"));
        }
    }
    let targets = notice.items.iter().filter_map(|item| item.target.as_ref());
    for scope in targets.chain([&notice.scope]) {
        if !scope_exists(catalog, scope) {
            problems.push(format!("提醒「{id}」指向不存在的群組、來源或推桿"));
        }
    }
    problems
}

pub fn catalog_texts(catalog: &Catalog) -> Vec<&Text> {
    let mut labels: Vec<&Label> = Vec::new();
    for group in &catalog.groups {
        labels.push(&group.name);
    }
    for source in &catalog.sources {
        labels.push(&source.name);
    }
    for option in &catalog.options {
        labels.push(&option.name);
        labels.extend(&option.short_name);
        labels.extend(option.display_set.iter().map(|set| &set.label));
        for item in &option.items {
            labels.push(&item.name);
            labels.extend(item.short_name.iter().chain(&item.note));
        }
    }
    labels.extend(catalog.switches.iter().map(|switch| &switch.name));
    labels.extend(catalog.commands.iter().map(|command| &command.name));
    texts(labels)
}

fn texts(labels: Vec<&Label>) -> Vec<&Text> {
    labels
        .into_iter()
        .filter_map(|label| match label {
            Label::Text(text) => Some(text),
            Label::Literal(_) | Label::Languages(_) => None,
        })
        .collect()
}

/// 設定的代號、範圍與預設值。
pub fn form_problems(form: &Form) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for group in &form.groups {
        if group.button.is_some() && group.title.is_none() {
            problems.push("用按鈕開啟的設定要有標題，顯示在對話框".to_owned());
        }
        if group.fields.is_empty() {
            problems.push("有一組設定是空的".to_owned());
        }
        for field in &group.fields {
            let id = &field.id;
            if id.is_empty() {
                problems.push("設定的代號不能是空的".to_owned());
            } else if !seen.insert(id) {
                problems.push(format!("設定「{id}」重複"));
            }
            if let FieldKind::Number { step, .. } = field.kind
                && step <= 0.0
            {
                problems.push(format!("設定「{id}」的 step 要大於 0"));
            } else if !field.accepts(&field.default_value()) {
                problems.push(format!("設定「{id}」的預設值不在可以選的範圍內"));
            }
            if let FieldKind::Split {
                auto: Some(auto), ..
            } = &field.kind
                && parse_split(auto).is_none()
            {
                problems.push(format!("設定「{id}」的 auto 要寫成 1,2,3-4 這種格式"));
            }
        }
    }
    problems
}

pub fn page_texts<'a>(info: &'a Info, form: &'a Form) -> Vec<&'a Text> {
    let mut labels: Vec<&Label> = info.software.iter().collect();
    if let Some(summary) = &info.summary {
        labels.extend([&summary.name, &summary.value]);
        labels.extend(&summary.note);
    }
    for section in &info.sections {
        labels.extend(section.title.iter().chain(&section.note));
        for row in &section.rows {
            labels.extend([&row.name, &row.value]);
            labels.extend(row.note.iter().chain(&row.detail));
        }
    }
    for group in &form.groups {
        labels.extend(group.title.iter().chain(&group.button));
        for field in &group.fields {
            labels.push(&field.name);
            labels.extend(&field.note);
            match &field.kind {
                FieldKind::Choice { items, .. } => {
                    labels.extend(items.iter().map(|item| &item.name));
                    labels.extend(items.iter().filter_map(|item| item.note.as_ref()));
                }
                FieldKind::Number { unit, auto, .. } => {
                    labels.extend(unit.iter().chain(auto));
                }
                FieldKind::Switch { .. } | FieldKind::Text { .. } | FieldKind::Split { .. } => {}
            }
        }
    }
    texts(labels)
}

pub fn notice_texts(notice: &Notice) -> Vec<&Text> {
    let mut texts = vec![&notice.title];
    texts.extend(&notice.body);
    for item in &notice.items {
        texts.push(&item.title);
        texts.extend(&item.body);
    }
    texts.extend(notice.buttons.iter().map(|button| &button.label));
    texts
}

/// 每個項目能接受的值，依代號查詢。
pub fn kinds(catalog: &Catalog) -> BTreeMap<String, Kind> {
    settable(catalog)
        .into_iter()
        .map(|(id, kind)| (id.to_owned(), kind))
        .collect()
}
