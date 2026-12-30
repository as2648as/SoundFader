//! 更新的時機：什麼時候檢查、提示、下載，以及能不能重新啟動。

use std::collections::BTreeSet;

use serde_json::{Value as Json, json};

use super::{Api, Output, Time};
use crate::message::{Message, MessageLevel};
use crate::settings::Settings;
use crate::update::{
    Release, UpdateAction, UpdateEvent, UpdateMode, UpdateProblem, UpdateRecord, UpdateSetup,
    UpdateState, UpdateStep, UpdateView,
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

/// 找到的一版走到哪一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// 第一次找到，要提示使用者
    New,
    /// 已經提示過，或使用者正在看關於頁
    Announced,
    Skipped,
    Downloading {
        percent: u8,
        /// 使用者按了「更新」，下載完就安裝
        install: bool,
    },
    /// 下載沒有完成，下次檢查時才自動再試
    Interrupted,
    Downloaded,
    Installing,
    /// 安裝沒有成功，只有使用者能再試
    Failed,
}

/// 最近找到的一版。
#[derive(Clone, Debug)]
struct Found {
    version: String,
    step: Step,
    /// 這次開啟後檢查到的內容；有它才能下載與安裝
    release: Option<Release>,
}

#[derive(Clone, Copy, Debug)]
struct Checking {
    beta: bool,
    is_manual: bool,
}

/// 上次檢查的結果。
#[derive(Clone, Copy, Debug)]
struct Checked {
    by: Checking,
    /// UTC 時間，以及之後要等多久。用時鐘計算，電腦睡眠的時間才會算在內
    at: u64,
    wait: u64,
    problem: Option<UpdateProblem>,
}

/// 更新的進度。更新方式與要不要測試版只看設定，這裡不另外記。
#[derive(Clone, Debug, Default)]
pub(super) struct Updates {
    /// 主程式沒有提供更新功能時是 `None`
    setup: Option<UpdateSetup>,
    found: Option<Found>,
    checking: Option<Checking>,
    checked: Option<Checked>,
    next_poll: Option<u64>,
    /// 上次確認時的 UTC 時間
    polled: u64,
    last_active: u64,
    /// 正在編輯版面或開著對話框的畫面
    busy: BTreeSet<ConnectionId>,
}

impl Updates {
    pub fn new(record: Option<UpdateRecord>) -> Self {
        let found = record.map(|UpdateRecord { version, step }| Found {
            version,
            step: match step {
                UpdateStep::Announced => Step::Announced,
                UpdateStep::Skipped => Step::Skipped,
                UpdateStep::Installing => Step::Installing,
                UpdateStep::Failed => Step::Failed,
            },
            release: None,
        });
        Self {
            found,
            ..Self::default()
        }
    }

    /// 存檔的內容。下載好的安裝檔只在記憶體裡，重新開啟後要重新下載。
    pub fn record(&self) -> Option<UpdateRecord> {
        self.found.as_ref().map(|found| UpdateRecord {
            version: found.version.clone(),
            step: match found.step {
                Step::Skipped => UpdateStep::Skipped,
                Step::Installing => UpdateStep::Installing,
                Step::Failed => UpdateStep::Failed,
                _ => UpdateStep::Announced,
            },
        })
    }

    pub fn next_deadline(&self) -> Option<u64> {
        self.next_poll
    }

    fn can_install(&self) -> bool {
        self.setup.as_ref().is_some_and(|setup| setup.can_install)
    }

    /// 免安裝版與測試時不自動下載與安裝。
    fn mode(&self, settings: &Settings) -> UpdateMode {
        let is_automatic = |setup: &UpdateSetup| setup.can_install && setup.automatic;
        match settings.update_mode {
            UpdateMode::OnQuit | UpdateMode::Auto
                if !self.setup.as_ref().is_some_and(is_automatic) =>
            {
                UpdateMode::Ask
            }
            mode => mode,
        }
    }

    fn step(&self) -> Option<Step> {
        self.found.as_ref().map(|found| found.step)
    }

    fn set_step(&mut self, step: Step) {
        if let Some(found) = &mut self.found {
            found.step = step;
        }
    }

    /// 這次開啟後檢查到的新版。
    fn release(&self) -> Option<&Release> {
        self.found.as_ref()?.release.as_ref()
    }

    /// 不必問使用者就能下載與安裝。
    fn is_unattended(&self, settings: &Settings) -> bool {
        matches!(self.mode(settings), UpdateMode::OnQuit | UpdateMode::Auto)
            && self.release().is_some()
            && !matches!(self.step(), Some(Step::Skipped | Step::Failed))
    }

    /// 正在下載或安裝，這時不檢查。
    fn is_busy(&self) -> bool {
        matches!(
            self.step(),
            Some(Step::Downloading { .. } | Step::Installing)
        )
    }

    /// 上次的檢查；之後改變了要不要測試版時不算。
    fn checked(&self, settings: &Settings) -> Option<&Checked> {
        let checked = self.checked.as_ref();
        checked.filter(|checked| checked.by.beta == settings.beta_updates)
    }

    fn find(&mut self, release: Release, is_manual: bool) {
        match &mut self.found {
            Some(found) if found.version == release.version => {
                if found.step == Step::Interrupted {
                    found.step = Step::Announced;
                }
                found.release = Some(release);
            }
            found => {
                *found = Some(Found {
                    version: release.version.clone(),
                    step: if is_manual {
                        Step::Announced
                    } else {
                        Step::New
                    },
                    release: Some(release),
                });
            }
        }
    }

    /// 找到或下載好的內容不能再使用，要重新檢查；略過等使用者看過的步驟仍然記得。
    fn forget_release(&mut self) {
        self.checked = None;
        if let Some(found) = &mut self.found {
            found.release = None;
            if !matches!(found.step, Step::New | Step::Skipped | Step::Failed) {
                found.step = Step::Announced;
            }
        }
    }

    pub fn view(&self, settings: &Settings) -> UpdateView {
        let release = self.release();
        let checked = self.checked(settings).filter(|_| self.checking.is_none());
        let problem = checked.and_then(|checked| checked.problem);
        let has_failed = problem.is_some() && checked.is_some_and(|checked| checked.by.is_manual);
        let step = self.step().filter(|_| release.is_some());
        let mut percent = None;
        let state = match step {
            Some(Step::Installing) => UpdateState::Installing,
            Some(Step::Downloading { percent: done, .. }) => {
                percent = Some(done);
                UpdateState::Downloading
            }
            _ if self.checking.is_some() => UpdateState::Checking,
            _ if has_failed => UpdateState::Failed,
            Some(Step::Downloaded) => UpdateState::Ready,
            Some(_) => UpdateState::Available,
            None if checked.is_some() && problem.is_none() => UpdateState::Latest,
            None => UpdateState::Idle,
        };
        UpdateView {
            current: self.setup.as_ref().map(|setup| setup.version.clone()),
            can_install: self.can_install(),
            state,
            version: release.map(|release| release.version.clone()),
            beta: release.is_some_and(|release| release.beta),
            notes: release
                .map(|release| release.notes.clone())
                .filter(|notes| !notes.is_empty()),
            percent,
            problem: problem.map(UpdateProblem::say),
        }
    }

    /// 有新版時的訊息；使用者處理或略過後就移除。
    pub fn message(&self, settings: &Settings) -> Option<(String, Message)> {
        let release = self.release()?;
        let step = self.step()?;
        if step == Step::Skipped {
            return None;
        }
        let mode = self.mode(settings);
        let mut message = if self.is_unattended(settings) {
            // 完全自動時不必通知；結束時才安裝的，下載完再說明
            if mode == UpdateMode::Auto || !matches!(step, Step::Downloaded | Step::Installing) {
                return None;
            }
            let title = Say::key("update.ready").with("version", release.say());
            Message::new("update.ready", title).button("install", true)
        } else {
            if mode == UpdateMode::Off {
                return None;
            }
            let title = Say::key("update.available").with("version", release.say());
            let button = if self.can_install() {
                "install"
            } else {
                "openPage"
            };
            let mut message = Message::new("update.available", title)
                .button("skip", false)
                .button(button, true);
            message.attention = true;
            message.read = step != Step::New;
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
    /// 改變進度；要存檔的部分有變時才存。
    fn change_update<T>(&mut self, change: impl FnOnce(&mut Updates) -> T) -> T {
        let before = self.updates.record();
        let result = change(&mut self.updates);
        self.settings_changed |= before != self.updates.record();
        result
    }

    fn set_update_step(&mut self, step: Step) {
        self.change_update(|updates| updates.set_step(step));
    }

    /// 開始檢查更新。上次結束前有安裝更新時，說明有沒有成功。
    pub fn set_updater(&mut self, setup: UpdateSetup, time: Time) -> Vec<Output> {
        let updates = &mut self.updates;
        updates.next_poll = setup.automatic.then_some(time.ticks + POLL_MS);
        updates.last_active = time.ticks;
        updates.polled = time.utc;
        let installed = updates.found.as_ref().map(|found| found.version.clone());
        if let Some(version) = installed.filter(|_| updates.step() == Some(Step::Installing)) {
            let message = if version == setup.version {
                self.change_update(|updates| updates.found = None);
                Message::new(
                    "update.done",
                    Say::key("update.done").with("version", version),
                )
            } else {
                self.set_update_step(Step::Failed);
                let reason = Say::key("update.failed.body").with("version", setup.version.clone());
                failed(version.into(), reason)
            };
            self.messages.post(message, time.utc);
        }
        self.updates.setup = Some(setup);
        self.flush(time)
    }

    pub fn update_event(&mut self, event: UpdateEvent, time: Time) -> Vec<Output> {
        match (self.updates.step(), event) {
            (Some(Step::Downloading { install, .. }), UpdateEvent::Progress(percent)) => {
                let percent = percent.min(100);
                self.updates
                    .set_step(Step::Downloading { percent, install });
            }
            (Some(Step::Downloading { install, .. }), UpdateEvent::Downloaded(result)) => {
                self.downloaded(result, install, time);
            }
            (_, UpdateEvent::Checked(result)) => {
                if let Some(by) = self.updates.checking.take() {
                    self.checked(by, result, time);
                }
            }
            _ => {}
        }
        self.flush(time)
    }

    fn checked(
        &mut self,
        by: Checking,
        result: Result<Option<Release>, UpdateProblem>,
        time: Time,
    ) {
        if by.beta != self.state.settings.beta_updates {
            // 檢查期間改變了開關，結果不能用；使用者按的才馬上重新檢查
            self.change_update(Updates::forget_release);
            if by.is_manual {
                self.check_updates(true);
            }
            return;
        }
        self.updates.checked = Some(Checked {
            by,
            at: time.utc,
            wait: if result.is_ok() { DAY_MS } else { RETRY_MS },
            problem: result.as_ref().err().copied(),
        });
        // 已經要安裝的不受影響
        if let Ok(release) = result
            && self.updates.step() != Some(Step::Installing)
        {
            self.change_update(|updates| match release {
                Some(release) => updates.find(release, by.is_manual),
                None => updates.found = None,
            });
        }
    }

    fn downloaded(&mut self, result: Result<(), UpdateProblem>, install: bool, time: Time) {
        match result {
            Ok(()) if install => self.install_update(false),
            Ok(()) => self.set_update_step(Step::Downloaded),
            Err(problem) => {
                self.set_update_step(Step::Interrupted);
                if let Some(checked) = &mut self.updates.checked {
                    (checked.at, checked.wait) = (time.utc, RETRY_MS);
                }
                if install && let Some(release) = self.updates.release() {
                    let message = failed(release.say(), problem.say());
                    self.messages.post(message, time.utc);
                }
            }
        }
    }

    /// 依目前的設定與進度，接著該做的事。每次處理完都會執行，所以設定不論由誰改變都算。
    pub(super) fn advance_update(&mut self) {
        let settings = &self.state.settings;
        let updates = &self.updates;
        if updates.release().is_some_and(|release| release.beta) && !settings.beta_updates {
            self.change_update(Updates::forget_release);
            self.outputs.push(Output::Update(UpdateAction::Discard));
        } else if updates.is_unattended(settings)
            && matches!(updates.step(), Some(Step::New | Step::Announced))
        {
            self.download_update(false);
        }
    }

    fn download_update(&mut self, install: bool) {
        self.set_update_step(Step::Downloading {
            percent: 0,
            install,
        });
        self.outputs.push(Output::Update(UpdateAction::Download));
    }

    fn install_update(&mut self, quiet: bool) {
        self.set_update_step(Step::Installing);
        self.outputs
            .push(Output::Update(UpdateAction::Install { quiet }));
    }

    /// 結束程式時要不要安裝已經下載的更新。之後還要存檔，下次開啟才知道有沒有成功。
    /// 電腦正在關機時 `may_install` 是 `false`。
    pub fn installs_on_quit(&mut self, may_install: bool) -> bool {
        let is_wanted = match self.updates.step() {
            Some(Step::Installing) => true,
            Some(Step::Downloaded) => self.updates.is_unattended(&self.state.settings),
            _ => return false,
        };
        let installs = is_wanted && may_install;
        self.set_update_step(if installs {
            Step::Installing
        } else {
            Step::Downloaded
        });
        installs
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
        if updates.checking.is_some() || updates.is_busy() {
            return;
        }
        let settings = &self.state.settings;
        // 使用者可能往回調整時鐘，所以看差距
        let is_due = updates
            .checked(settings)
            .is_none_or(|checked| time.utc.abs_diff(checked.at) >= checked.wait);
        let mode = updates.mode(settings);
        if is_due && mode != UpdateMode::Off {
            self.check_updates(false);
        } else if mode == UpdateMode::Auto
            && updates.step() == Some(Step::Downloaded)
            && self.is_idle(time)
        {
            self.install_update(true);
        }
    }

    fn check_updates(&mut self, is_manual: bool) {
        let beta = self.state.settings.beta_updates;
        self.updates.checking = Some(Checking { beta, is_manual });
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
        if self.updates.checking.is_none() && !self.updates.is_busy() {
            self.check_updates(true);
        }
        Ok(json!({}))
    }

    pub(super) fn request_install(&mut self) -> Result<Json, ApiError> {
        let updates = &mut self.updates;
        let Some(step) = updates.step().filter(|_| updates.release().is_some()) else {
            return Err(ApiError::new(ErrorCode::NotFound, "目前沒有新版"));
        };
        if !updates.can_install() {
            self.outputs.push(Output::Update(UpdateAction::OpenPage));
            return Ok(json!({}));
        }
        match step {
            Step::Installing => {}
            Step::Downloaded => self.install_update(false),
            Step::Downloading { percent, .. } => updates.set_step(Step::Downloading {
                percent,
                install: true,
            }),
            _ => self.download_update(true),
        }
        Ok(json!({}))
    }

    /// 訊息上的按鈕；呼叫的人要先確認是本機視窗。
    pub(super) fn press_update(&mut self, button: &str) -> Result<Json, ApiError> {
        if button != "skip" {
            return self.request_install();
        }
        self.set_update_step(Step::Skipped);
        Ok(json!({}))
    }
}

/// 沒有更新成功的訊息。
fn failed(version: Say, reason: Say) -> Message {
    let title = Say::key("update.failed").with("version", version);
    let mut message = Message::new("update.failed", title);
    message.level = MessageLevel::Warning;
    message.attention = true;
    message.body = Some(reason);
    message
}
