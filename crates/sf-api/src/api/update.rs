//! 更新的時機：什麼時候檢查、提示、下載，以及能不能重新啟動。

use std::collections::BTreeSet;

use serde_json::{Value as Json, json};

use super::{Api, Output, Time};
use crate::message::{Message, MessageLevel};
use crate::update::{
    Release, UpdateAction, UpdateEvent, UpdateFile, UpdateMode, UpdateProblem, UpdateSetup,
    UpdateState, UpdateView,
};
use crate::{ApiError, ConnectionId, ErrorCode, Say};

const MINUTE_MS: u64 = 60 * 1000;
/// 多久確認一次該做什麼。開啟後的第一次檢查也等這麼久，不拖慢啟動。
const POLL_MS: u64 = MINUTE_MS;
const DAY_MS: u64 = 24 * 60 * MINUTE_MS;
/// 檢查或下載失敗後，隔多久再試。
const RETRY_MS: u64 = 30 * MINUTE_MS;
/// 沒有操作這麼久才能自動重新啟動。畫面最多隔 30 秒才回報一次操作，所以多等這段時間。
const IDLE_MS: u64 = 10 * MINUTE_MS + 30 * 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Work {
    #[default]
    Idle,
    Checking {
        beta: bool,
    },
    Downloading(u8),
    Installing,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Updates {
    pub file: UpdateFile,
    /// 也接收測試版
    beta: bool,
    /// 主程式沒有提供更新功能時是 `None`
    setup: Option<UpdateSetup>,
    work: Work,
    release: Option<Release>,
    downloaded: bool,
    is_latest: bool,
    /// 上次的檢查沒有結果
    problem: Option<UpdateProblem>,
    is_manual: bool,
    /// 使用者按了「更新」，下載完就安裝
    wants_install: bool,
    /// 這一版已經提示過，或使用者正在看關於頁，不必再跳出
    is_known: bool,
    next_poll: Option<u64>,
    /// 上次確認時的 UTC 時間
    polled: u64,
    /// 上次檢查的 UTC 時間，以及之後要等多久。用時鐘計算，電腦睡眠的時間才會算在內。
    /// 只看正式版與連測試版一起找的分開記，改變開關才會重新檢查，來回切換也不會多檢查
    checked: [Option<(u64, u64)>; 2],
    last_active: u64,
    /// 正在編輯版面或開著對話框的畫面
    busy: BTreeSet<ConnectionId>,
}

impl Updates {
    pub fn new(file: UpdateFile, beta: bool) -> Self {
        Self {
            file,
            beta,
            ..Self::default()
        }
    }

    pub fn next_deadline(&self) -> Option<u64> {
        self.next_poll
    }

    /// 免安裝版與測試時不自動下載與安裝。
    fn mode(&self) -> UpdateMode {
        let is_automatic = |setup: &UpdateSetup| setup.can_install && setup.automatic;
        match self.file.mode {
            UpdateMode::OnQuit | UpdateMode::Auto
                if !self.setup.as_ref().is_some_and(is_automatic) =>
            {
                UpdateMode::Ask
            }
            mode => mode,
        }
    }

    fn is(&self, version: &Option<String>) -> bool {
        version.is_some()
            && *version == self.release.as_ref().map(|release| release.version.clone())
    }

    /// 不必問使用者就能下載與安裝。
    fn is_unattended(&self) -> bool {
        matches!(self.mode(), UpdateMode::OnQuit | UpdateMode::Auto)
            && self.release.is_some()
            && !self.is(&self.file.skipped)
            && !self.is(&self.file.failed)
    }

    /// 目前的開關上次檢查的時間。
    fn checked(&mut self) -> &mut Option<(u64, u64)> {
        &mut self.checked[usize::from(self.beta)]
    }

    /// 找到或下載好的版本不能再使用。
    fn forget_release(&mut self) {
        self.release = None;
        self.downloaded = false;
        self.wants_install = false;
        if matches!(self.work, Work::Downloading(_) | Work::Installing) {
            self.work = Work::Idle;
        }
    }

    pub fn view(&self) -> UpdateView {
        let release = self.release.as_ref();
        let percent = match self.work {
            Work::Downloading(percent) => Some(percent),
            _ => None,
        };
        UpdateView {
            mode: self.file.mode,
            current: self.setup.as_ref().map(|setup| setup.version.clone()),
            can_install: self.setup.as_ref().is_some_and(|setup| setup.can_install),
            state: match self.work {
                Work::Checking { .. } => UpdateState::Checking,
                Work::Downloading(_) => UpdateState::Downloading,
                Work::Installing => UpdateState::Installing,
                Work::Idle if self.problem.is_some() && self.is_manual => UpdateState::Failed,
                Work::Idle if release.is_some() && self.downloaded => UpdateState::Ready,
                Work::Idle if release.is_some() => UpdateState::Available,
                Work::Idle if self.is_latest => UpdateState::Latest,
                Work::Idle => UpdateState::Idle,
            },
            version: release.map(|release| release.version.clone()),
            beta: release.is_some_and(|release| release.beta),
            notes: release
                .map(|release| release.notes.clone())
                .filter(|notes| !notes.is_empty()),
            percent,
            problem: self.problem.map(UpdateProblem::say),
        }
    }

    /// 有新版時的訊息；使用者處理或略過後就移除。
    pub fn message(&self) -> Option<(String, Message)> {
        let release = self.release.as_ref()?;
        if self.is(&self.file.skipped) {
            return None;
        }
        let mut message = if self.is_unattended() {
            // 完全自動時不必通知；結束時才安裝的，下載完再說明
            if self.mode() == UpdateMode::Auto || !self.downloaded {
                return None;
            }
            let title = Say::key("update.ready").with("version", release.say());
            Message::new("update.ready", title).button("install", true)
        } else {
            if self.mode() == UpdateMode::Off {
                return None;
            }
            let title = Say::key("update.available").with("version", release.say());
            let can_install = self.setup.as_ref().is_some_and(|setup| setup.can_install);
            let mut message = Message::new("update.available", title)
                .button("skip", false)
                .button(if can_install { "install" } else { "openPage" }, true);
            message.attention = true;
            message.read = self.is_known;
            message
        };
        if !release.notes.is_empty() {
            message.body = Some(release.notes.as_str().into());
        }
        let key = format!("{}:{}", message.kind, release.version);
        Some((key, message))
    }
}

impl Api {
    /// 開始檢查更新。上次結束前有安裝更新時，說明有沒有成功。
    pub fn set_updater(&mut self, setup: UpdateSetup, time: Time) -> Vec<Output> {
        let updates = &mut self.updates;
        updates.next_poll = setup.automatic.then_some(time.ticks + POLL_MS);
        updates.last_active = time.ticks;
        updates.polled = time.utc;
        if let Some(version) = updates.file.installing.take() {
            self.settings_changed = true;
            let is_done = version == setup.version;
            let kind = if is_done {
                "update.done"
            } else {
                "update.failed"
            };
            let mut message = Message::new(kind, Say::key(kind).with("version", version.clone()));
            if is_done {
                updates.file.failed = None;
            } else {
                message.level = MessageLevel::Warning;
                message.attention = true;
                message.body =
                    Some(Say::key("update.failed.body").with("version", setup.version.clone()));
                updates.file.failed = Some(version);
            }
            self.messages.post(message, time.utc);
        }
        self.updates.setup = Some(setup);
        self.flush(time)
    }

    pub fn update_event(&mut self, event: UpdateEvent, time: Time) -> Vec<Output> {
        let updates = &mut self.updates;
        match (updates.work, event) {
            (Work::Downloading(_), UpdateEvent::Progress(percent)) => {
                updates.work = Work::Downloading(percent.min(100));
            }
            (Work::Checking { beta }, UpdateEvent::Checked(result)) => {
                updates.work = Work::Idle;
                let wait = if result.is_ok() { DAY_MS } else { RETRY_MS };
                updates.checked[usize::from(beta)] = Some((time.utc, wait));
                match result {
                    // 檢查期間改變了開關，結果不能用；使用者按的才馬上重新檢查
                    _ if beta != updates.beta => {
                        updates.forget_release();
                        if updates.is_manual {
                            self.check_updates(true);
                        }
                    }
                    Ok(release) => self.found(release),
                    Err(problem) => {
                        updates.problem = Some(problem);
                        self.proceed();
                    }
                }
            }
            (Work::Downloading(_), UpdateEvent::Downloaded(result)) => {
                updates.work = Work::Idle;
                match result {
                    Ok(()) => {
                        updates.downloaded = true;
                        self.proceed();
                    }
                    Err(problem) => {
                        *updates.checked() = Some((time.utc, RETRY_MS));
                        if std::mem::take(&mut updates.wants_install) {
                            self.post_download_failed(problem, time);
                        }
                    }
                }
            }
            _ => {}
        }
        self.flush(time)
    }

    fn found(&mut self, release: Option<Release>) {
        let updates = &mut self.updates;
        updates.is_latest = release.is_none();
        let version = release.as_ref().map(|release| release.version.clone());
        if version != updates.release.as_ref().map(|old| old.version.clone()) {
            updates.downloaded = false;
            updates.wants_install = false;
            updates.is_known = updates.is_manual || version == updates.file.announced;
        }
        updates.release = release;
        if version.is_some() && version != updates.file.announced {
            updates.file.announced = version;
            self.settings_changed = true;
        }
        self.proceed();
    }

    /// 接著該做的事：下載，或安裝使用者要的更新。
    fn proceed(&mut self) {
        let updates = &mut self.updates;
        if updates.work != Work::Idle || updates.release.is_none() {
            return;
        }
        if !updates.downloaded && (updates.wants_install || updates.is_unattended()) {
            updates.work = Work::Downloading(0);
            self.outputs.push(Output::Update(UpdateAction::Download));
        } else if updates.downloaded && updates.wants_install {
            self.install_update(false);
        }
    }

    fn install_update(&mut self, quiet: bool) {
        self.updates.work = Work::Installing;
        self.note_installing();
        self.outputs
            .push(Output::Update(UpdateAction::Install { quiet }));
    }

    fn note_installing(&mut self) {
        let updates = &mut self.updates;
        updates.file.installing = updates.release.as_ref().map(|r| r.version.clone());
        self.settings_changed = true;
    }

    /// 結束程式時要不要安裝已經下載的更新。之後還要存檔，下次開啟才知道有沒有成功。
    /// 電腦正在關機時 `may_install` 是 `false`。
    pub fn installs_on_quit(&mut self, may_install: bool) -> bool {
        let updates = &mut self.updates;
        let is_wanted =
            updates.work == Work::Installing || updates.downloaded && updates.is_unattended();
        if is_wanted && may_install {
            self.note_installing();
        } else if updates.file.installing.take().is_some() {
            self.settings_changed = true;
        }
        is_wanted && may_install
    }

    pub(super) fn poll_updates(&mut self, time: Time) {
        let updates = &mut self.updates;
        let Some(planned) = updates.next_poll.filter(|at| *at <= time.ticks) else {
            return;
        };
        updates.next_poll = Some(time.ticks + POLL_MS);
        let elapsed = time
            .utc
            .abs_diff(std::mem::replace(&mut updates.polled, time.utc));
        // 睡眠期間 `ticks` 不一定會前進，所以也看時鐘
        if time.ticks - planned > POLL_MS || elapsed > 3 * POLL_MS {
            // 電腦剛從睡眠恢復：使用者才剛回來，網路也可能還沒接上
            updates.last_active = time.ticks;
            return;
        }
        if updates.work != Work::Idle {
            return;
        }
        // 使用者可能往回調整時鐘，所以看差距
        let is_due = updates
            .checked()
            .is_none_or(|(at, wait)| time.utc.abs_diff(at) >= wait);
        if is_due && updates.mode() != UpdateMode::Off {
            self.check_updates(false);
        } else if updates.mode() == UpdateMode::Auto
            && updates.downloaded
            && updates.is_unattended()
            && self.is_idle(time)
        {
            self.install_update(true);
        }
    }

    fn check_updates(&mut self, is_manual: bool) {
        let beta = self.updates.beta;
        self.updates.work = Work::Checking { beta };
        self.updates.is_manual = is_manual;
        self.updates.problem = None;
        self.outputs
            .push(Output::Update(UpdateAction::Check { beta }));
    }

    /// 現在重新啟動不會打斷使用者。
    fn is_idle(&self, time: Time) -> bool {
        self.updates.busy.is_empty()
            && time.ticks.saturating_sub(self.updates.last_active) >= IDLE_MS
            && !self.state.core.has_temporary()
            // 開著選檔視窗，或插件還沒回覆
            && !self.is_waiting()
            // 重新啟動後，等待決定的提案會消失
            && self.proposals.is_empty()
    }

    pub(super) fn note_activity(&mut self, time: Time) {
        self.updates.last_active = time.ticks;
    }

    pub(super) fn set_busy(&mut self, connection: ConnectionId, busy: bool) {
        if busy {
            self.updates.busy.insert(connection);
        } else {
            self.updates.busy.remove(&connection);
        }
    }

    pub(super) fn request_check(&mut self) -> Result<Json, ApiError> {
        if self.updates.setup.is_none() {
            return Err(ApiError::new(ErrorCode::Unsupported, "這個版本不能更新"));
        }
        if self.updates.work == Work::Idle {
            self.check_updates(true);
        }
        Ok(json!({}))
    }

    pub(super) fn request_install(&mut self) -> Result<Json, ApiError> {
        let updates = &mut self.updates;
        if updates.release.is_none() {
            return Err(ApiError::new(ErrorCode::NotFound, "目前沒有新版"));
        }
        if !updates
            .setup
            .as_ref()
            .is_some_and(|setup| setup.can_install)
        {
            self.outputs.push(Output::Update(UpdateAction::OpenPage));
            return Ok(json!({}));
        }
        updates.wants_install = true;
        if updates.is(&updates.file.skipped) {
            updates.file.skipped = None;
            self.settings_changed = true;
        }
        self.proceed();
        Ok(json!({}))
    }

    /// 設定可能由視窗、同意的提案或復原改變，所以每次處理完都在這裡比對。
    pub(super) fn sync_update_settings(&mut self) {
        let (mode, beta) = {
            let settings = &self.state.settings;
            (settings.update_mode, settings.beta_updates)
        };
        let updates = &mut self.updates;
        if (updates.file.mode, updates.beta) == (mode, beta) {
            return;
        }
        updates.file.mode = mode;
        if updates.beta != beta {
            updates.beta = beta;
            updates.is_latest = false;
            updates.problem = None;
            if !beta && updates.release.as_ref().is_some_and(|found| found.beta) {
                updates.forget_release();
                self.outputs.push(Output::Update(UpdateAction::Discard));
            }
        }
        self.proceed();
    }

    /// 訊息上的按鈕；呼叫的人要先確認是本機視窗。
    pub(super) fn press_update(&mut self, button: &str) -> Result<Json, ApiError> {
        if button != "skip" {
            return self.request_install();
        }
        let updates = &mut self.updates;
        updates.file.skipped = updates.release.as_ref().map(|r| r.version.clone());
        updates.wants_install = false;
        self.settings_changed = true;
        Ok(json!({}))
    }

    fn post_download_failed(&mut self, problem: UpdateProblem, time: Time) {
        let version = self
            .updates
            .release
            .as_ref()
            .map_or_else(|| "".into(), Release::say);
        let title = Say::key("update.failed").with("version", version);
        let mut message = Message::new("update.failed", title);
        message.level = MessageLevel::Warning;
        message.attention = true;
        message.body = Some(problem.say());
        self.messages.post(message, time.utc);
    }
}
