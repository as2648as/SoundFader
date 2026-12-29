//! 插件的即時狀態，不存檔。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sf_protocol::{
    Catalog, Form, Info, Label, Notice, SetResult, State, Status, Text, Value, Watch, Withdraw,
};

use crate::Key;
use crate::layout::Id;

/// 插件目前的狀況。只有 `Connected` 能操作。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Disabled,
    Starting,
    Connected,
    Offline,
    Restarting,
    /// 失敗太多次
    Failed,
    Incompatible,
}

/// 主程式把插件管理員的事件與回覆轉成這個格式。
#[derive(Clone, Debug)]
pub enum PluginEvent {
    Starting,
    /// 可以送出要求了，但不一定連上軟體
    Running,
    /// 意外結束或沒有回覆，等待自動重啟
    Restarting,
    /// 不再執行：`Disabled`、`Failed` 或 `Incompatible`
    Stopped(Phase),
    Status(Status),
    /// 設定頁要顯示的資訊
    Info(Info),
    /// 設定頁可以調整的設定
    Form(Form),
    /// 清單變了
    Changed,
    State(State),
    Notice(Notice),
    Withdraw(Withdraw),
    /// `list` 的回覆。被拒絕時由插件管理員重新啟動插件
    Listed(Catalog),
    /// `resolve` 的回覆
    Resolved {
        tag: u64,
        result: Result<sf_protocol::Resolved, Option<Text>>,
    },
    /// `set` 的回覆
    SetDone {
        batch: u64,
        result: Result<SetResult, Option<Text>>,
    },
    /// `run` 的回覆
    RunDone {
        batch: u64,
        result: Result<(), Option<Text>>,
    },
    /// 套用設定或開啟插件視窗的回覆；和核心的狀態無關，由控制接口處理
    Answered {
        ticket: Option<u64>,
        result: Result<(), Option<Text>>,
    },
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Plugin {
    pub phase: Phase,
    pub reason: Option<Text>,
    pub info: Info,
    pub form: Form,
    pub catalog: Catalog,
    /// 這次連線已經收過清單；之後才出現的推桿要套用記住的設定
    pub listed: bool,
    pub items: BTreeMap<String, Item>,
    /// 插件可能剛照抄了靜音的程式；它們的靜音不全是使用者設定的
    pub copied_mutes: BTreeSet<Key>,
    pub notices: BTreeMap<String, Notice>,
    pub queue: VecDeque<Outgoing>,
    /// 同一時間只等一個回覆；等待期間只保留最新的值，不會排長隊
    pub in_flight: Option<InFlight>,
    pub watch: Option<Watch>,
}

#[derive(Clone, Debug)]
pub(crate) enum Outgoing {
    /// 項目代號。值通常在送出時才從 `Item::pending` 取得，所以一定是最新的；
    /// 後面接著指令時先固定下來，才不會被指令之後的設定取代
    Set(Vec<(String, Option<Value>)>),
    Run {
        command: String,
        pad: Option<Id>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct InFlight {
    pub batch: u64,
    /// 指令與按下的按鈕；`None` 代表設定項目
    pub command: Option<(Key, Option<Id>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Volume,
    Mute,
    /// 選項或開關
    Free,
}

/// 插件的一個音量、靜音、開關或選項。
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub kind: Kind,
    /// 所屬的推桿或群組；空的代表選項、開關，或推桿剛刪除但還在等確認
    pub strip: Option<Id>,
    /// 最後一次讀回並採用的值
    pub actual: Option<Value>,
    /// 插件替讀回的音量附上的顯示文字
    pub display: Option<Label>,
    /// 依規則算出來的值。只有它改變時才送出，所以在軟體裡另外改的不會被搶回去
    pub target: Option<Value>,
    pub pending: Option<Pending>,
    /// 等待確認時收到的其他值，可能是較舊的讀回值
    pub latest: Option<Value>,
    /// 插件對 `latest` 的說明；拖曳期間先記著，放開後才判斷有沒有失敗
    pub latest_reason: Option<Text>,
    /// 選項與開關的基本值
    pub base: Option<Value>,
    /// 軟體裡還不存在，設定時要求建立
    pub create: bool,
    /// 剛收到、還沒算到推桿上的值
    pub news: Option<News>,
}

#[derive(Clone, Debug)]
pub(crate) struct News {
    pub value: Value,
    pub from: NewsFrom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NewsFrom {
    /// 連線後第一次讀到
    First,
    /// 上次異常結束留下的值，要還原
    Recovered,
    /// 在軟體裡另外改的，或沒有照設定改變
    Outside,
}

#[derive(Clone, Debug)]
pub(crate) struct Pending {
    pub value: Value,
    pub batch: Option<u64>,
    /// 過了這個時間還不相符，就以實際狀態為準
    pub deadline: Option<u64>,
    /// 失敗時要通知誰；沒有時是獨奏、還原等連帶的改變
    pub cause: Option<Cause>,
}

/// 使用者操作了什麼，才會改變這個項目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    Pad(Id),
    /// 直接調整推桿或總推桿；總推桿會連帶改變其他推桿的項目
    Strip(Id),
}

impl Cause {
    pub fn pad(&self) -> Option<&Id> {
        match self {
            Self::Pad(id) => Some(id),
            Self::Strip(_) => None,
        }
    }
}

impl Item {
    pub fn new(kind: Kind, strip: Option<Id>) -> Self {
        Self {
            kind,
            strip,
            actual: None,
            display: None,
            target: None,
            pending: None,
            latest: None,
            latest_reason: None,
            base: None,
            create: false,
            news: None,
        }
    }

    /// 忘記讀到的值，下次重新讀。
    pub fn forget(&mut self) {
        self.actual = None;
        self.display = None;
        self.target = None;
        self.pending = None;
        self.latest = None;
        self.latest_reason = None;
        self.create = false;
    }

    pub fn accepts(&self, value: &Value) -> bool {
        match (self.kind, value) {
            (Kind::Volume, Value::Level(db)) => !db.0.is_nan() && db.0 < f64::INFINITY,
            (Kind::Mute, Value::Switch(_)) | (Kind::Free, Value::Switch(_) | Value::Choice(_)) => {
                true
            }
            _ => false,
        }
    }
}

impl Plugin {
    pub fn connected(&self) -> bool {
        self.phase == Phase::Connected
    }

    /// 排在已經排入的指令之後；同一段內只排一次。
    pub fn enqueue(&mut self, id: &str) {
        if let Some(Outgoing::Set(ids)) = self.queue.back_mut() {
            if !ids.iter().any(|(queued, _)| queued == id) {
                ids.push((id.to_owned(), None));
            }
        } else {
            self.queue
                .push_back(Outgoing::Set(vec![(id.to_owned(), None)]));
        }
    }

    pub fn enqueue_command(&mut self, command: String, pad: Option<Id>) {
        if let Some(Outgoing::Set(ids)) = self.queue.back_mut() {
            for (id, value) in ids {
                let pending = self.items.get(id).and_then(|item| item.pending.as_ref());
                *value = pending.map(|pending| pending.value.clone());
            }
        }
        self.queue.push_back(Outgoing::Run { command, pad });
    }
}
