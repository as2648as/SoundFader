//! 插件的設定頁：把插件描述的資訊與設定，加上使用者改過的值。

use serde::Serialize;
use sf_core::{Action, Key};
use sf_protocol::{
    Field, FieldGroup, FieldKind, Form, Info, InfoRow, InfoSection, Label, NoticeAction,
    SettingValue, SettingValues, Text,
};

use crate::Say;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PageView {
    pub software: Option<Say>,
    pub summary: Option<SummaryView>,
    pub info: Vec<InfoSectionView>,
    pub settings: Vec<FieldGroupView>,
    /// 插件有自己的視窗可以開啟
    pub window: bool,
    /// 插件啟動時不接受存檔的設定，目前使用預設值；內容是原因
    pub refused: Option<Say>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SummaryView {
    pub name: Say,
    pub value: Say,
    pub icon: Option<String>,
    pub note: Option<Say>,
    /// 和自訂按鈕的動作相同的格式
    pub action: Option<Action>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InfoSectionView {
    pub title: Option<Say>,
    pub rows: Vec<InfoRowView>,
    pub note: Option<Say>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InfoRowView {
    pub name: Say,
    pub note: Option<Say>,
    pub value: Say,
    pub detail: Option<Say>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FieldGroupView {
    pub title: Option<Say>,
    pub button: Option<Say>,
    pub fields: Vec<FieldView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FieldView {
    pub id: String,
    pub name: Say,
    pub note: Option<Say>,
    pub when: SettingValues,
    pub value: SettingValue,
    #[serde(flatten)]
    pub kind: FieldKindView,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FieldKindView {
    Switch,
    Choice {
        items: Vec<FieldChoiceView>,
    },
    Number {
        min: f64,
        max: f64,
        step: f64,
        unit: Option<Say>,
        auto: Option<Say>,
    },
    Text {
        #[serde(rename = "maxLength")]
        max_length: u16,
    },
    Split {
        size: u16,
        auto: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FieldChoiceView {
    pub id: String,
    pub name: Say,
    pub note: Option<Say>,
    pub icon: Option<String>,
}

impl PageView {
    pub(crate) fn new(
        plugin: &str,
        info: &Info,
        form: &Form,
        configured: Option<&SettingValues>,
        refused: Option<&Option<Text>>,
    ) -> Self {
        let say = |label: &Label| Say::label(plugin, label);
        let maybe = |label: &Option<Label>| label.as_ref().map(say);
        let row = |row: &InfoRow| InfoRowView {
            name: say(&row.name),
            note: maybe(&row.note),
            value: say(&row.value),
            detail: maybe(&row.detail),
        };
        let section = |section: &InfoSection| InfoSectionView {
            title: maybe(&section.title),
            rows: section.rows.iter().map(row).collect(),
            note: maybe(&section.note),
        };
        let field = |field: &Field| FieldView {
            id: field.id.clone(),
            name: say(&field.name),
            note: maybe(&field.note),
            when: field.when.clone(),
            // 插件更新後，存檔的值可能已經不適用
            value: configured
                .and_then(|values| values.get(&field.id))
                .filter(|value| field.accepts(value))
                .cloned()
                .unwrap_or_else(|| field.default_value()),
            kind: match &field.kind {
                FieldKind::Switch { .. } => FieldKindView::Switch,
                FieldKind::Choice { items, .. } => FieldKindView::Choice {
                    items: items
                        .iter()
                        .map(|item| FieldChoiceView {
                            id: item.id.clone(),
                            name: say(&item.name),
                            note: maybe(&item.note),
                            icon: item.icon.clone(),
                        })
                        .collect(),
                },
                FieldKind::Number {
                    min,
                    max,
                    step,
                    unit,
                    auto,
                    ..
                } => FieldKindView::Number {
                    min: *min,
                    max: *max,
                    step: *step,
                    unit: maybe(unit),
                    auto: maybe(auto),
                },
                FieldKind::Text { max_length, .. } => FieldKindView::Text {
                    max_length: *max_length,
                },
                FieldKind::Split { size, auto } => FieldKindView::Split {
                    size: *size,
                    auto: auto.clone(),
                },
            },
        };
        let group = |group: &FieldGroup| FieldGroupView {
            title: maybe(&group.title),
            button: maybe(&group.button),
            fields: group.fields.iter().map(field).collect(),
        };
        Self {
            software: maybe(&info.software),
            summary: info.summary.as_ref().map(|summary| SummaryView {
                name: say(&summary.name),
                value: say(&summary.value),
                icon: summary.icon.clone(),
                note: maybe(&summary.note),
                action: summary.action.as_ref().map(|action| match action {
                    NoticeAction::Command { id } => Action::Command {
                        command: Key::new(plugin, id),
                    },
                    NoticeAction::Option { id, item } => Action::Option {
                        option: Key::new(plugin, id),
                        item: item.clone(),
                    },
                }),
            }),
            info: info.sections.iter().map(section).collect(),
            settings: form.groups.iter().map(group).collect(),
            window: form.window.is_some(),
            refused: refused.map(|reason| match reason {
                Some(reason) => Say::plugin_text(plugin, reason),
                None => Say::key("plugin.refused"),
            }),
        }
    }
}
