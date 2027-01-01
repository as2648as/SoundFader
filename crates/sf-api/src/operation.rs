//! 操作清單與每個操作需要的權限。

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value as Json, json};
use sf_core::{Function, Id, Key, NewFader, Pad, PadPlace, Screen};
use sf_protocol::{Ability, Db, SettingValues};

use crate::meters::MeterFormat;
use crate::module::ModuleItem;
use crate::settings::AccessLevel;
use crate::{ApiError, ErrorCode};

/// 執行一個操作最低需要的權限。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    View,
    Control,
    /// 改版面或設定；外部連線要由使用者同意
    Edit,
    /// 只能在本機的 SoundFader 視窗
    Window,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Op {
    pub method: String,
    #[serde(default)]
    pub params: Option<Json>,
    /// 替新增的東西取代號，後面用 `"$代號"` 引用
    #[serde(default, rename = "as")]
    pub alias: Option<String>,
}

macro_rules! operations {
    ($($method:literal $level:ident $variant:ident { $($fields:tt)* })*) => {
        /// 參數多寫欄位時會拒絕，避免打錯字卻沒有反應。
        #[derive(Clone, Debug, Deserialize)]
        #[serde(tag = "method", content = "params", deny_unknown_fields)]
        pub(crate) enum Operation {
            $(#[serde(rename = $method)] $variant { $($fields)* },)*
            // 這幾個的參數就是整個物件
            #[serde(rename = "fader.update")]
            FaderUpdate(Json),
            #[serde(rename = "source.update")]
            SourceUpdate(Json),
            #[serde(rename = "pad.update")]
            PadUpdate(Json),
            #[serde(rename = "settings.update")]
            SettingsUpdate(Json),
            #[serde(rename = "fader.add")]
            FaderAdd(NewFader),
            #[serde(rename = "pad.add")]
            PadAdd(Pad),
        }

        impl Level {
            /// 不認得的方法是 `None`。
            pub fn of(method: &str) -> Option<Self> {
                Some(match method {
                    $($method => Self::$level,)*
                    "fader.update" | "fader.add" | "source.update" | "pad.update" | "pad.add"
                    | "settings.update" => Self::Edit,
                    _ => return None,
                })
            }
        }
    };
}

operations! {
    "state.get" View StateGet {}
    "state.subscribe" View StateSubscribe {}
    "state.unsubscribe" View StateUnsubscribe {}
    "meters.subscribe" View MetersSubscribe {
        faders: Vec<Id>,
        #[serde(default)]
        sources: Vec<Key>,
        #[serde(default)]
        format: MeterFormat,
    }
    "meters.unsubscribe" View MetersUnsubscribe {}
    "plugin.texts" View PluginTexts { plugin: String, language: String }
    "plugin.icon" View PluginIcon { plugin: String, icon: String }
    "plugin.check" View PluginCheck { id: String }
    "activity.get" View ActivityGet {}
    "changes.preview" View ChangesPreview { ops: Vec<Op> }

    "fader.set" Control FaderSet { id: Id, db: Db }
    "fader.mute" Control FaderMute { id: Id, mute: bool }
    "fader.solo" Control FaderSolo { id: Id, solo: bool }
    "fader.hold" Control FaderHold { id: Id, held: bool }
    // `at` 是選單的哪一項；沒寫是按鈕本身
    "pad.press" Control PadPress {
        id: Id,
        #[serde(default)]
        at: sf_core::Path,
    }
    "pad.release" Control PadRelease { id: Id }
    // 選單關掉而沒有選
    "pad.close" Control PadClose { id: Id }
    // 等於按一顆沒有畫面的按鈕，格式和按鈕的功能相同；內容相同就是同一顆
    "function.run" Control FunctionRun { function: Function }
    "message.act" Control MessageAct { id: String, button: String }
    "changes.apply" Control ChangesApply { ops: Vec<Op> }
    "changes.undo" Control ChangesUndo {
        #[serde(default)]
        undo: Option<String>,
    }

    "fader.remove" Edit FaderRemove { id: Id }
    "fader.order" Edit FaderOrder { group: Id, ids: Vec<Id> }
    // 名稱共用；隱藏與折疊只改一個畫面
    "group.update" Edit GroupUpdate {
        id: Id,
        #[serde(default)]
        screen: Screen,
        #[serde(default, deserialize_with = "written")]
        name: Option<Option<String>>,
        #[serde(default)]
        hidden: Option<bool>,
        #[serde(default)]
        folded: Option<bool>,
    }
    "option.item.update" Edit OptionItemUpdate { id: Key, item: String, hidden: bool }
    "group.order" Edit GroupOrder { ids: Vec<Id> }
    // 總覽的一次調整：順序、折疊、多個群組的內容與共用的內容一起換。內容由排法決定，核心不認識。
    // 折疊與共用的內容只改一個畫面，其他每個畫面共用
    "group.arrange" Edit GroupArrange {
        layout: String,
        #[serde(default)]
        screen: Screen,
        #[serde(default)]
        order: Vec<Id>,
        #[serde(default)]
        data: BTreeMap<Id, Json>,
        // 沒寫是不變，null 是清掉
        #[serde(default, deserialize_with = "present")]
        shared: Option<Json>,
        #[serde(default)]
        folded: BTreeMap<Id, bool>,
    }
    "pad.place" Edit PadsPlace { pads: Vec<PadPlace> }
    "pad.remove" Edit PadRemove { id: Id }
    // `keys` 是 null 時清除；`replace` 是按鍵已經有別的用途時換過來
    "shortcut.set" Edit ShortcutSet {
        id: String,
        #[serde(default, deserialize_with = "written")]
        keys: Option<Option<String>>,
        // 在其他程式中也有效
        #[serde(default)]
        global: Option<bool>,
        #[serde(default)]
        replace: bool,
    }
    "plugin.enable" Edit PluginEnable { id: String }
    "plugin.disable" Edit PluginDisable { id: String }

    // 訊息是給使用者看的；外部連線不能替使用者標成看過，或藉由清除讓 AI 改動不能復原
    "message.read" Window MessageRead {
        #[serde(default)]
        ids: Option<Vec<String>>,
    }
    "message.dismiss" Window MessageDismiss { id: String }
    "message.clear" Window MessageClear {}
    "plugin.restart" Window PluginRestart { id: String }
    "plugin.add" Window PluginAdd {}
    "plugin.remove" Window PluginRemove { id: String }
    // 設定可能決定連到哪裡，插件視窗會跳到最上層，所以只有本機視窗可以使用
    "plugin.configure" Window PluginConfigure { id: String, values: SettingValues }
    "plugin.window" Window PluginWindow { id: String }
    "image.choose" Window ImageChoose {}
    // 會開啟視窗，而且檔案要由使用者決定交給誰
    "logs.open" Window LogsOpen {}
    "logs.export" Window LogsExport {}
    "access.set" Window AccessSet { client: String, level: AccessLevel }
    "access.setup" Window AccessSetup {}
    // 安裝更新會執行下載的程式並重新啟動，只能由使用者決定
    "update.check" Window UpdateCheck {}
    "update.install" Window UpdateInstall {}
    // 編輯版面期間可以逐步復原。`edit.step` 之後的修改算新的一步，在那之前的合併成同一步
    "edit.begin" Window EditBegin {}
    "edit.end" Window EditEnd {}
    "edit.step" Window EditStep {}
    "edit.undo" Window EditUndo {}
    "window.toggle" Window WindowToggle {}
    // 使用者正在指定新的快捷鍵，這時先不登記，才不會按了就執行。連線結束時自動恢復
    "shortcut.record" Window ShortcutRecord { on: bool }
    // 使用者正在操作視窗；`busy` 是正在編輯版面或開著對話框，這時不能自動重新啟動
    "page.activity" Window PageActivity { busy: bool }
    // 程式記得的事：看過某一項說明，以及收合或展開某個區域
    "page.seen" Window PageSeen { guide: String }
    "page.fold" Window PageFold {
        section: String,
        folded: bool,
        #[serde(default)]
        screen: Screen,
    }
    // 畫面載入插件檔案的結果；`items` 是 null 時不能使用
    "page.module" Window PageModule {
        plugin: String,
        ability: Ability,
        load: u64,
        items: Option<Vec<ModuleItem>>,
    }
}

fn written<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

/// 寫了 null 也算有寫。
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Json>, D::Error> {
    Json::deserialize(deserializer).map(Some)
}

impl Operation {
    pub fn parse(method: &str, params: Option<Json>) -> Result<(Level, Self), ApiError> {
        let Some(level) = Level::of(method) else {
            return Err(ApiError::new(
                ErrorCode::UnknownMethod,
                format!("沒有 {method} 這個操作"),
            ));
        };
        let params = params.unwrap_or_else(|| json!({}));
        let operation = serde_json::from_value(json!({ "method": method, "params": params }))
            .map_err(ApiError::invalid)?;
        Ok((level, operation))
    }

    /// 改的是主畫面，或每個畫面共用的內容。編輯版面看不到小面板，所以小面板的不能在那裡逐步復原。
    pub fn is_on_main(&self) -> bool {
        match self {
            Self::GroupUpdate { screen, .. } | Self::GroupArrange { screen, .. } => {
                *screen == Screen::Main
            }
            Self::FaderUpdate(params) => params["screen"] != json!(Screen::Flyout),
            _ => true,
        }
    }

    /// 可以放進整批、也能復原的控制操作。編輯操作全部可以。
    pub fn batchable(method: &str) -> bool {
        match Level::of(method) {
            Some(Level::Edit) => !method.starts_with("plugin."),
            Some(Level::Control) => matches!(method, "fader.set" | "fader.mute" | "function.run"),
            _ => false,
        }
    }
}
