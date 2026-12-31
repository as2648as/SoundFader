//! 插件的即時狀態，不存檔。

use std::collections::{BTreeMap, VecDeque};

use sf_protocol::{
    Catalog, Form, Info, KnownRoute, Label, Notice, RunEvent, State, Status, Text, Value, Watch,
    Withdraw,
};

use crate::core::Spot;
use crate::lamp::Countdown;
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
    /// `list` 的回覆，`tag` 是要求的編號。被拒絕時由插件管理員重新啟動插件
    Listed {
        tag: u64,
        catalog: Catalog,
    },
    /// `set` 的回覆
    SetDone {
        batch: u64,
        result: Result<(), Option<Text>>,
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
    /// 正在等的清單
    pub listing: Option<Listing>,
    pub items: BTreeMap<String, Item>,
    pub notices: BTreeMap<String, Notice>,
    pub reports: BTreeMap<String, Reported>,
    pub queue: VecDeque<Outgoing>,
    /// 同一時間只等一個回覆；等待期間只保留最新的值，不會排長隊
    pub in_flight: Option<InFlight>,
    pub watch: Option<Watch>,
}

/// 等待插件回覆的 `list`。
#[derive(Clone, Debug)]
pub(crate) struct Listing {
    pub tag: u64,
    pub known: Vec<KnownRoute>,
    /// 等待期間又需要清單
    pub again: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Outgoing {
    Set(Vec<Queued>),
    Run { command: SentCommand, wait: Wait },
}

/// 要插件執行的指令，或通知它放開了。
#[derive(Clone, Debug)]
pub(crate) struct SentCommand {
    pub id: String,
    pub event: RunEvent,
    /// 由哪裡執行
    pub spot: Option<Spot>,
}

/// 插件替指令回報的狀態。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Reported {
    pub lit: bool,
    pub busy: bool,
    pub text: Option<Label>,
    pub wait: Option<Countdown>,
    /// 不能按的原因
    pub blocked: Option<Text>,
}

/// 等著送出的項目。
#[derive(Clone, Debug)]
pub(crate) struct Queued {
    pub id: String,
    /// 通常在送出時才從 `Item::pending` 取得，所以一定是最新的；
    /// 後面接著指令時先固定下來，才不會被指令之後的設定取代
    pub value: Option<Value>,
    pub wait: Wait,
}

/// 送出前要先存好第幾次的還原紀錄。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wait {
    /// 0 是不必等
    pub save: u64,
    /// 這一步剛排入，還不知道要不要等
    pub is_new: bool,
}

impl Outgoing {
    pub fn waits(&mut self) -> impl Iterator<Item = &mut Wait> {
        let (queued, own) = match self {
            Self::Set(queued) => (Some(queued), None),
            Self::Run { wait, .. } => (None, Some(wait)),
        };
        let queued = queued.into_iter().flatten().map(|item| &mut item.wait);
        queued.chain(own)
    }
}

impl Wait {
    const NEW: Self = Self {
        save: 0,
        is_new: true,
    };
}

#[derive(Clone, Debug)]
pub(crate) struct InFlight {
    pub batch: u64,
    /// `None` 代表設定項目
    pub command: Option<SentCommand>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    /// 上次重算時，沒有獨奏的話應該是什麼值；選項與開關沒有
    pub own_target: Option<Value>,
    pub pending: Option<Pending>,
    /// `actual` 是軟體刻度比較粗的結果，和 `target` 不同也算是我們寫的
    pub is_rounded: bool,
    /// 等待確認時收到的其他值，可能是較舊的讀回值
    pub latest: Option<Value>,
    /// 插件對 `latest` 的說明；拖曳期間先記著，放開後才判斷有沒有失敗
    pub latest_reason: Option<Text>,
    /// 選項與開關的基本值
    pub base: Option<Value>,
    /// 軟體裡還不存在，設定時要求建立
    pub create: bool,
    /// 推桿其他的項目已經讀過，之後才多出來的
    pub is_added: bool,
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
    /// 推桿多出來的項目
    Added,
    /// 上次異常結束留下的值，要還原
    Recovered,
    /// 插件照抄的靜音，改成對象自己的
    Copied,
    /// 在軟體裡另外改的
    Outside,
    /// 沒有照我們的設定改變
    Answered,
}

#[derive(Clone, Debug)]
pub(crate) struct Pending {
    pub value: Value,
    pub batch: Option<u64>,
    /// 過了這個時間還沒有回答，就視為沒有成功
    pub deadline: Option<u64>,
    /// 拖曳期間已經有結果，但和設定不同；放開後才採用
    pub is_answered: bool,
    /// 失敗時要通知誰；沒有時是獨奏、還原等連帶的改變
    pub cause: Option<Cause>,
}

/// 使用者操作了什麼，才會改變這個項目。
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cause {
    /// 按鈕裡的功能
    Function(Spot),
    /// 直接調整推桿或總推桿；總推桿會連帶改變其他推桿的項目
    Strip(Id),
}

impl Pending {
    pub fn new(value: Value, cause: Option<Cause>) -> Self {
        Self {
            value,
            batch: None,
            deadline: None,
            is_answered: false,
            cause,
        }
    }
}

impl Cause {
    pub fn spot(&self) -> Option<&Spot> {
        match self {
            Self::Function(spot) => Some(spot),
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
            own_target: None,
            pending: None,
            is_rounded: false,
            latest: None,
            latest_reason: None,
            base: None,
            create: false,
            is_added: false,
            news: None,
        }
    }

    /// 忘記讀到的值，下次重新讀。
    pub fn forget(&mut self) {
        self.actual = None;
        self.display = None;
        self.target = None;
        self.own_target = None;
        self.pending = None;
        self.is_rounded = false;
        self.latest = None;
        self.latest_reason = None;
        self.create = false;
        self.is_added = false;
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
        let queued = Queued {
            id: id.to_owned(),
            value: None,
            wait: Wait::NEW,
        };
        let Some(Outgoing::Set(items)) = self.queue.back_mut() else {
            self.queue.push_back(Outgoing::Set(vec![queued]));
            return;
        };
        // 先前要等的仍然要等
        match items.iter_mut().find(|item| item.id == id) {
            Some(item) => item.wait.is_new = true,
            None => items.push(queued),
        }
    }

    pub fn enqueue_command(&mut self, command: SentCommand) {
        if let Some(Outgoing::Set(queued)) = self.queue.back_mut() {
            for Queued { id, value, .. } in queued {
                let pending = self.items.get(id).and_then(|item| item.pending.as_ref());
                *value = pending.map(|pending| pending.value.clone());
            }
        }
        self.queue.push_back(Outgoing::Run {
            command,
            wait: Wait::NEW,
        });
    }

    /// 取出下一段可以送出的；`stored` 是已經存好第幾次的還原紀錄。
    ///
    /// 同一段裡不必等的先送，要等的留在原位。指令前後的順序不能改變，所以前面還在等時，後面的都不送。
    pub fn take_ready(&mut self, stored: u64) -> Option<Outgoing> {
        match self.queue.front_mut()? {
            Outgoing::Set(queued) => {
                let ready: Vec<Queued> = queued
                    .extract_if(.., |item| item.wait.save <= stored)
                    .collect();
                if queued.is_empty() {
                    self.queue.pop_front();
                } else if ready.is_empty() {
                    return None;
                }
                Some(Outgoing::Set(ready))
            }
            Outgoing::Run { wait, .. } if wait.save > stored => None,
            Outgoing::Run { .. } => self.queue.pop_front(),
        }
    }

    pub fn is_waiting_for_save(&self, stored: u64) -> bool {
        self.queue.iter().any(|outgoing| match outgoing {
            Outgoing::Set(queued) => queued.iter().any(|item| item.wait.save > stored),
            Outgoing::Run { wait, .. } => wait.save > stored,
        })
    }
}
