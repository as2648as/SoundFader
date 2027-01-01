//! 把裝置與程式整理成群組與推桿，並處理設定、移動程式與讀回確認。

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use sf_protocol::plugin::{Notifier, Result};
use sf_protocol::{
    Availability, AvailabilityItem, Catalog, Changed, Choice, ChoiceItem, ChoiceState, Command,
    Connection, Db, DisplaySet, Fader, Group, Icon, Info, ItemState, Label, Level, Meter,
    MeterItem, Notice, NoticeAction, NoticeButton, Range, RpcError, Scope, Set, SetItem,
    SettingValues, Source, State, StateItem, Status, Text, Usability, Value, Watch, Withdraw,
};

use crate::audio::{
    Assigned, Audio, Device, DeviceStatus, Event, FormatKind, Lost, OpenApp, Program, Provider,
    Role, Session, SessionId, SessionStatus, Spatial, SpatialError, SpatialFormat,
};
use crate::page;

/// 還沒播放過、不知道有幾個聲道的程式
const STEREO: usize = 2;
/// 移動程式後，多久內要在新裝置上播放。
const MOVE_TIMEOUT: Duration = Duration::from_secs(2);
/// 剛移動完，舊裝置上的播放狀態還不可信。
const MOVE_SETTLE: Duration = Duration::from_millis(200);
const SPATIAL_TIMEOUT: Duration = Duration::from_millis(2500);
/// 裝置的音訊重建後，隔多久重新取得一次介面；做完就只靠通知，不會一直讀取。
///
/// Windows 沒有說明何時重建完成，太早取得的介面會跟著失效，所以要試幾次。
const REOPEN_DELAYS: [Duration; 5] = [
    Duration::from_millis(100),
    Duration::from_millis(400),
    Duration::from_secs(1),
    Duration::from_millis(2500),
    Duration::from_secs(4),
];
/// 連線結束的通知可能比裝置重建的先到，程式還在執行時先等一下再移除。
const LOST_GRACE: Duration = Duration::from_millis(300);
/// 程式結束時沒有通知，只在有提醒要收回時才檢查。
const STRANDED_CHECK: Duration = Duration::from_secs(5);

const DEFAULT_DEVICE: &str = "defaultDevice";
const COMMUNICATIONS_DEVICE: &str = "communicationsDevice";
const FOLLOW_DEFAULT: &str = "default";
const SPATIAL_OFF: &str = "off";
const DEFAULT_ICON: &str = "option:default";
const COMMUNICATIONS_ICON: &str = "option:communications";
const SPATIAL_ICON: &str = "option:spatial";
/// 選項的圖示；內容改變時要換代號，否則 SoundFader 會沿用舊的。
const OPTION_ICONS: [(&str, &str); 3] = [
    (DEFAULT_ICON, include_str!("../icons/default.svg")),
    (
        COMMUNICATIONS_ICON,
        include_str!("../icons/communications.svg"),
    ),
    (SPATIAL_ICON, include_str!("../icons/spatial.svg")),
];
/// 所有裝置共用一份「要顯示哪些格式」
const SPATIAL_FORMATS: &str = "spatialFormats";

pub struct Mixer<A> {
    audio: A,
    notifier: Notifier,
    devices: Vec<DeviceState>,
    default_device: Option<String>,
    communications_device: Option<String>,
    /// 在 SoundFader 改預設輸出時，通訊裝置一起改
    follows_default: bool,
    /// 每個程式被指定到哪裡；沒有的代表這個功能不能用
    assigned: BTreeMap<String, Assigned>,
    moves: BTreeMap<String, Move>,
    /// 每個裝置正在切換的虛擬音效
    spatial_changes: BTreeMap<String, SpatialChange>,
    /// 下次回報時一起送出
    choices: Vec<ChoiceState>,
    /// 提供虛擬音效格式的 App；不知道時是 `None`，只看 Windows 的回答
    providers: Option<Vec<Provider>>,
    /// 打不開、已經提醒的指令
    unopened: BTreeSet<String>,
    /// 音訊正在重建的裝置
    rebuilding: BTreeMap<String, Rebuild>,
    /// 連線已經結束，但仍被指定到某個裝置的程式
    stranded: BTreeMap<String, Stranded>,
    next_stranded_check: Duration,
    /// 已經移除的裝置；仍有程式指定到它時要列出
    removed: BTreeMap<String, RemovedDevice>,
    /// 為了安全照抄的靜音，內容是照抄了哪一個項目；回報一次就清掉
    copied_mutes: BTreeMap<Place, String>,
    /// 已經送出的提醒
    noticed: BTreeSet<String>,
    /// 最後一次處理工作的時間
    now: Duration,

    /// 最後一次送出的設定頁資訊
    info: Option<Info>,
    view: View,
    watched: BTreeSet<String>,
    meters: Vec<(String, MeterTarget)>,
    /// 最後一次回報的值
    reported: BTreeMap<String, Value>,
}

struct DeviceState {
    device: Device,
    status: DeviceStatus,
    spatial: Option<Spatial>,
    sessions: Vec<SessionState>,
}

struct SessionState {
    session: Session,
    status: SessionStatus,
    /// 程式移走後留下的殘影，不顯示。內容是從什麼時候開始可以相信它又在播放
    ghost: Option<Duration>,
    /// 已經斷線，等程式重新連線到這個時間；裝置正在重建時等到重建完成。
    /// 推桿先留著，畫面才不會閃掉再出現
    lost: Option<Duration>,
}

/// 重新取得裝置介面的進度。
#[derive(Default)]
struct Rebuild {
    /// 已經重新取得幾次
    done: usize,
    /// 下一次的時間；切換還沒完成時是 `None`
    due: Option<Duration>,
    /// 重建期間斷線的連線，完成時一起寫進紀錄檔
    affected: BTreeSet<SessionId>,
}

/// 還沒確認結果的移動。
struct Move {
    target: Assigned,
    previous: Vec<(u32, Assigned)>,
    /// 確認前不顯示新裝置上的連線，推桿才不會出現兩支
    hidden_device: Option<String>,
    was_playing: bool,
    /// 等著回答的設定編號
    batch: Option<u64>,
    /// 已經回報成功，但程式還沒播放過，不確定實際在哪裡
    accepted: bool,
    deadline: Duration,
}

/// 不論有沒有改變都要回報的項目。
struct Answer {
    id: String,
    reason: Option<Text>,
    /// 回答哪一次設定
    batch: Option<u64>,
}

/// 最後一次的樣子；從沒看過的裝置只能問到名稱，或什麼都不知道。
struct RemovedDevice {
    name: Option<String>,
    status: Option<DeviceStatus>,
}

struct Stranded {
    program: Program,
    process_ids: BTreeSet<u32>,
}

/// 目前的清單，以及每個代號代表什麼。
#[derive(Default)]
struct View {
    catalog: Catalog,
    items: BTreeMap<String, Target>,
    meters: BTreeMap<String, MeterTarget>,
}

#[derive(Clone, Debug, PartialEq)]
enum Target {
    DeviceVolume(String),
    DeviceMute(String),
    ProgramVolume(Place),
    ProgramMute(Place),
    Output(String),
    DefaultDevice,
    CommunicationsDevice,
    Spatial(String),
}

/// 某個裝置上的某個程式。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    program: String,
    device: String,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum MeterSource {
    Device(String),
    Program(Place),
}

#[derive(Clone)]
struct MeterTarget {
    source: MeterSource,
    channel: usize,
}

impl<A: Audio> Mixer<A> {
    pub fn new(audio: A, notifier: Notifier) -> Self {
        let mut mixer = Self {
            audio,
            notifier,
            devices: Vec::new(),
            default_device: None,
            communications_device: None,
            follows_default: page::FOLLOWS_DEFAULT,
            assigned: BTreeMap::new(),
            moves: BTreeMap::new(),
            spatial_changes: BTreeMap::new(),
            choices: Vec::new(),
            providers: None,
            unopened: BTreeSet::new(),
            rebuilding: BTreeMap::new(),
            stranded: BTreeMap::new(),
            next_stranded_check: Duration::ZERO,
            removed: BTreeMap::new(),
            copied_mutes: BTreeMap::new(),
            noticed: BTreeSet::new(),
            now: Duration::ZERO,
            info: None,
            view: View::default(),
            watched: BTreeSet::new(),
            meters: Vec::new(),
            reported: BTreeMap::new(),
        };
        mixer.providers = mixer.audio.providers();
        mixer.refresh_devices();
        mixer.identify_removed();
        mixer.view = mixer.build_view();
        mixer.notifier.send(&Status {
            connection: Connection::Connected,
            ..Status::default()
        });
        mixer.notifier.send(&page::form());
        mixer.publish_info();
        mixer
    }

    // ---- SoundFader 的要求 ----

    pub fn list(&self) -> Catalog {
        self.view.catalog.clone()
    }

    /// 回傳是否需要送出電平。
    pub fn watch(&mut self, watch: Watch) -> bool {
        self.watched = watch.items.into_iter().collect();
        self.meters = watch
            .meters
            .into_iter()
            .filter_map(|id| {
                let target = self.view.meters.get(&id)?.clone();
                Some((id, target))
            })
            .collect();
        self.reported.clear();
        self.report([]);
        !self.meters.is_empty()
    }

    /// 有一項不能接受時全部不套用。
    pub fn configure(&mut self, values: &SettingValues) -> Result<()> {
        self.follows_default = page::follows_default(values)?;
        Ok(())
    }

    pub fn set(&mut self, now: Duration, Set { batch, items }: Set) {
        self.now = now;
        let batch = Some(batch);
        let mut answers = Vec::new();
        // 一起指定時各自照指定的，和先後無關
        let has_own = items.iter().any(|item| item.id == COMMUNICATIONS_DEVICE);
        let follows = self.follows_default && !has_own;
        for SetItem { id, value, .. } in items {
            let result = match self.view.items.get(&id).cloned() {
                Some(Target::DefaultDevice) => self.set_default(value, follows),
                Some(target) => self.apply(now, &target, value, batch),
                None => Err(Text::new("error.unknown")),
            };
            let reason = match result {
                Ok(Applied::Done) => None,
                Ok(Applied::Pending) => continue,
                Err(reason) => Some(reason),
            };
            answers.push(Answer { id, reason, batch });
        }
        self.check_stranded(now);
        self.publish(answers);
    }

    pub fn icon(&self, id: &str) -> Result<Icon> {
        if let Some((_, svg)) = OPTION_ICONS.iter().find(|(name, _)| *name == id) {
            return Ok(Icon::svg(svg));
        }
        let mut programs = self.programs().into_values().chain(self.stranded());
        programs
            .find(|program| icon_id(program).as_deref() == Some(id))
            .and_then(|program| program.icon.as_ref())
            .and_then(|(path, _)| self.audio.icon(path))
            .map(|png| Icon::png(&png))
            .ok_or_else(|| RpcError::invalid_params(format!("unknown icon {id}")))
    }

    /// 執行指令要做的事；要等一段時間，所以交給呼叫端執行。
    pub fn command(&self, id: &str) -> Result<OpenApp> {
        self.openable()
            .find(|provider| open_id(provider) == id)
            .map(|provider| self.audio.open_app(&provider.id))
            .ok_or_else(|| RpcError::invalid_params(format!("unknown command {id}")))
    }

    /// 打不開的 App 不再提供指令，直到它重新安裝或更新。
    pub fn command_failed(&mut self, id: &str) {
        for provider in self.providers.iter_mut().flatten() {
            if open_id(provider) == id {
                provider.can_open = false;
                self.notifier.send(&Notice {
                    id: id.to_owned(),
                    level: Level::Warning,
                    title: Text::new("notice.open.title").arg("app", provider.name.as_str()),
                    body: Some(Text::new("notice.open.body")),
                    ..Notice::default()
                });
                self.unopened.insert(id.to_owned());
            }
        }
        self.publish([]);
    }

    fn openable(&self) -> impl Iterator<Item = &Provider> {
        let providers = self.providers.iter().flatten();
        providers.filter(|provider| provider.can_open)
    }

    /// 改預設輸出；`follows` 是通訊裝置一起改。
    fn set_default(&mut self, value: Value, follows: bool) -> Result<Applied, Text> {
        let Value::Choice(device) = value else {
            return Err(Text::new("error.value"));
        };
        self.device(&device).ok_or_else(gone)?;
        self.audio
            .set_default_device(&device, Role::General)
            .map_err(|error| failed(DEFAULT_DEVICE, &error))?;
        if follows && let Err(error) = self.audio.set_default_device(&device, Role::Communications)
        {
            eprintln!("通訊裝置沒有跟著更改：{error}");
        }
        self.refresh_defaults();
        if self.default_device.as_ref() != Some(&device) {
            return Err(Text::new("error.default"));
        }
        Ok(Applied::Done)
    }

    fn apply(
        &mut self,
        now: Duration,
        target: &Target,
        value: Value,
        batch: Option<u64>,
    ) -> Result<Applied, Text> {
        let failed = |error: String| failed(target, &error);
        match (target, value) {
            (Target::DeviceVolume(id), Value::Level(Db(volume))) => {
                let status = self.device(id).ok_or_else(gone)?.status;
                self.audio
                    .set_device_volume(id, volume.clamp(status.min, status.max))
                    .map_err(failed)?;
                self.refresh_device(id);
            }
            (Target::DeviceMute(id), Value::Switch(muted)) => {
                self.audio.set_device_mute(id, muted).map_err(failed)?;
                self.refresh_device(id);
            }
            (Target::ProgramVolume(place), Value::Level(volume)) => {
                let volume = amplitude(volume);
                self.set_sessions(
                    place,
                    |status| status.volume = volume,
                    |audio, id| audio.set_session_volume(id, volume),
                )
                .map_err(failed)?;
            }
            (Target::ProgramMute(place), Value::Switch(muted)) => {
                self.set_sessions(
                    place,
                    |status| status.muted = muted,
                    |audio, id| audio.set_session_mute(id, muted),
                )
                .map_err(failed)?;
            }
            (Target::Output(program), Value::Choice(item)) => {
                let assigned = if item == FOLLOW_DEFAULT {
                    Assigned::Default
                } else if self.device(&item).is_some() {
                    Assigned::Device(item)
                } else {
                    return Err(gone());
                };
                self.start_move(now, program, assigned, batch)
                    .map_err(failed)?;
                return match self.check_move(now, program) {
                    None => Ok(Applied::Pending),
                    Some(Answer { reason: None, .. }) => Ok(Applied::Done),
                    Some(Answer {
                        reason: Some(reason),
                        ..
                    }) => Err(reason),
                };
            }
            (Target::CommunicationsDevice, Value::Choice(device)) => {
                self.device(&device).ok_or_else(gone)?;
                self.audio
                    .set_default_device(&device, Role::Communications)
                    .map_err(failed)?;
                self.refresh_defaults();
                if self.communications_device.as_ref() != Some(&device) {
                    return Err(Text::new("error.communications"));
                }
            }
            (Target::Spatial(device), Value::Choice(item)) => {
                let supported = self
                    .device(device)
                    .and_then(|state| state.spatial.as_ref())
                    .is_some_and(|spatial| {
                        item == SPATIAL_OFF
                            || spatial.formats.iter().any(|format| format.id == item)
                    });
                if !supported {
                    return Err(Text::new("error.value"));
                }
                let format = (item != SPATIAL_OFF).then_some(item.as_str());
                // 切換時 Windows 會重建裝置的音訊，先準備好，斷線的程式才不會從畫面消失
                let rebuild = Rebuild::default();
                self.rebuilding.insert(device.clone(), rebuild);
                self.audio.set_spatial(device, format);
                let change = SpatialChange {
                    deadline: now + SPATIAL_TIMEOUT,
                    item,
                    batch,
                };
                self.spatial_changes.insert(device.clone(), change);
                return Ok(Applied::Pending);
            }
            _ => return Err(Text::new("error.value")),
        }
        Ok(Applied::Done)
    }

    /// 對這個程式在這個裝置上的每一條連線做同樣的設定，再讀回來。
    ///
    /// 等待重新連線的沒有對象可以寫入，只用 `keep` 記下使用者要的值。
    fn set_sessions(
        &mut self,
        place: &Place,
        keep: impl Fn(&mut SessionStatus),
        action: impl Fn(&mut A, SessionId) -> std::result::Result<(), String>,
    ) -> std::result::Result<(), String> {
        let mut result = Ok(());
        let mut invalidated = Vec::new();
        for device in &mut self.devices {
            for state in &mut device.sessions {
                if !place.contains(&state.session) || state.ghost.is_some() {
                    continue;
                }
                if state.lost.is_some() {
                    keep(&mut state.status);
                    continue;
                }
                // 其中一條失敗時，仍要設定其他的
                if let Err(error) = action(&mut self.audio, state.session.id) {
                    result = Err(error);
                }
                match self.audio.session_status(state.session.id) {
                    Ok(status) => state.status = status,
                    Err(Lost::Invalidated) => invalidated.push(state.session.id),
                    // 結束時會另外收到通知
                    Err(Lost::Ended) => {}
                }
            }
        }
        for id in invalidated {
            self.lose_session(id, Lost::Invalidated);
        }
        result
    }

    // ---- 系統通知與時間 ----

    pub fn signal(&mut self, now: Duration, signal: A::Signal) {
        let Some(event) = self.audio.translate(signal) else {
            return;
        };
        self.now = now;
        let mut reports = Vec::new();
        match event {
            Event::DevicesChanged => self.refresh_devices(),
            Event::DeviceChanged(id) => self.refresh_device(&id),
            Event::DeviceReset(id) => self.start_rebuild(now, &id),
            Event::SessionAdded(session) => {
                self.mute_like_others(&session);
                self.add_session(session);
            }
            Event::SessionChanged(id) => self.refresh_session(id),
            Event::SpatialChanged(id) => {
                // 可能是在 Windows 設定或其他程式切換的
                self.start_rebuild(now, &id);
                self.refresh_spatial(&id);
            }
            Event::ProvidersChanged => {
                for id in std::mem::take(&mut self.unopened) {
                    self.notifier.send(&Withdraw { id });
                }
                self.providers = self.audio.providers();
            }
            Event::SpatialFinished(id, format, result) => {
                let item = format.unwrap_or_else(|| SPATIAL_OFF.to_owned());
                // 已經改選別的格式時，這個結果不代表後來選的
                let is_current = |change: &SpatialChange| change.item == item;
                if self.spatial_changes.get(&id).is_some_and(is_current) {
                    let change = self.spatial_changes.remove(&id);
                    let kind = self.format_kind(&id, &item);
                    reports.push(Answer {
                        id: spatial_id(&id),
                        reason: result.err().map(|error| spatial_reason(error, kind)),
                        batch: change.and_then(|change| change.batch),
                    });
                }
                match result {
                    Ok(()) => self.allow(&id, &item),
                    // 授權屬於整台電腦，之後可能取得，所以仍可再試
                    Err(error @ SpatialError::License) => {
                        self.restrict(SPATIAL_FORMATS, &id, &item, error);
                    }
                    // 再試也一樣，只和這個裝置有關
                    Err(error @ SpatialError::Unsupported) => {
                        self.restrict(&spatial_id(&id), &id, &item, error);
                    }
                    Err(_) => {}
                }
                self.start_rebuild(now, &id);
                self.refresh_spatial(&id);
            }
        }
        reports.extend(self.check_time(now));
        self.publish(reports);
    }

    /// 檢查等待中的移動與切換有沒有完成或逾時。
    pub fn advance(&mut self, now: Duration) {
        if self.next_deadline().is_some_and(|deadline| now >= deadline) {
            let reports = self.check_time(now);
            self.publish(reports);
        }
    }

    pub fn next_deadline(&self) -> Option<Duration> {
        let ghosts = self
            .sessions()
            .filter(|state| state.status.playing)
            .filter_map(|state| state.ghost);
        self.moves
            .iter()
            .filter(|(program, pending)| {
                !pending.accepted || !self.playing_devices(program).is_empty()
            })
            .map(|(_, pending)| pending.deadline)
            .chain(self.spatial_changes.values().map(|change| change.deadline))
            .chain(self.rebuilding.values().filter_map(|rebuild| rebuild.due))
            .chain(ghosts)
            .chain(self.waiting_sessions().map(|(_, until)| until))
            .chain((!self.noticed.is_empty()).then_some(self.next_stranded_check))
            .min()
    }

    fn check_time(&mut self, now: Duration) -> Vec<Answer> {
        self.now = now;
        let mut reports = Vec::new();
        for program in self.moves.keys().cloned().collect::<Vec<_>>() {
            reports.extend(self.check_move(now, &program));
        }
        let expired: Vec<_> = self
            .spatial_changes
            .extract_if(.., |_, change| now >= change.deadline)
            .collect();
        for (device, change) in expired {
            self.start_rebuild(now, &device);
            reports.push(Answer {
                id: spatial_id(&device),
                reason: Some(Text::new("error.spatial")),
                batch: change.batch,
            });
        }
        self.continue_rebuilds(now);
        self.remove_lost(now);
        for device in &mut self.devices {
            for state in &mut device.sessions {
                // 殘影又開始播放，代表程式真的在這個裝置上
                if state.status.playing && state.ghost.is_some_and(|trusted| now >= trusted) {
                    state.ghost = None;
                }
            }
        }
        self.check_stranded(now);
        reports
    }

    fn refresh_devices(&mut self) {
        let current = self.audio.devices();
        self.rebuilding
            .retain(|id, _| current.iter().any(|device| device.id == *id));
        let mut old = std::mem::take(&mut self.devices);
        let mut added = Vec::new();
        for device in current {
            let known = old.iter().position(|state| state.device.id == device.id);
            let known = known.map(|index| old.swap_remove(index));
            let status = self.audio.device_status(&device.id);
            if status.is_none() {
                // 裝置還在但讀不到，代表正在重建。完成時不一定有通知，所以要自己再試
                let due = Some(self.now + REOPEN_DELAYS[0]);
                self.rebuilding
                    .entry(device.id.clone())
                    .or_insert_with(|| Rebuild {
                        due,
                        ..Rebuild::default()
                    });
            }
            // 原本就有的沿用之前的值，裝置才不會消失
            let Some(status) = status.or(known.as_ref().map(|state| state.status)) else {
                continue;
            };
            let spatial = self.audio.spatial(&device.id);
            let (spatial, sessions) = match known {
                Some(state) if self.rebuilding.contains_key(&device.id) => {
                    (spatial.or(state.spatial), state.sessions)
                }
                Some(state) => (spatial, state.sessions),
                None => {
                    added.push(device.id.clone());
                    (spatial, Vec::new())
                }
            };
            self.devices.push(DeviceState {
                spatial,
                device,
                status,
                sessions,
            });
        }
        for id in added {
            self.refresh_sessions(&id);
        }
        self.refresh_defaults();
        self.strand_all(old);
    }

    /// 裝置不再列出時，記下它的樣子與仍被指定到它的程式。
    fn strand_all(&mut self, removed: Vec<DeviceState>) {
        for state in removed {
            let device = RemovedDevice {
                name: Some(state.device.name),
                status: Some(state.status),
            };
            self.removed.insert(state.device.id, device);
            for state in state.sessions {
                self.strand(state.session);
            }
        }
    }

    /// 有程式指定、但不在的裝置。
    fn missing_devices(&self) -> BTreeSet<&String> {
        let programs = self.programs().into_values().chain(self.stranded());
        let assigned = programs.filter_map(|program| match self.assigned.get(&program.id)? {
            Assigned::Device(id) => Some(id),
            Assigned::Default => None,
        });
        assigned.filter(|id| self.device(id).is_none()).collect()
    }

    /// 開啟前就移除的裝置沒有看過，向 Windows 查名稱。
    fn identify_removed(&mut self) {
        let missing = self.missing_devices().into_iter();
        let unknown = missing.filter(|id| !self.removed.contains_key(*id));
        for id in unknown.cloned().collect::<Vec<_>>() {
            let device = RemovedDevice {
                name: self.audio.device_name(&id),
                status: None,
            };
            self.removed.insert(id, device);
        }
    }

    fn refresh_defaults(&mut self) {
        self.default_device = self.audio.default_device(Role::General);
        self.communications_device = self.audio.default_device(Role::Communications);
    }

    fn refresh_device(&mut self, id: &str) {
        let status = self.audio.device_status(id);
        let is_rebuilding = self.rebuilding.contains_key(id);
        match (self.device_mut(id), status) {
            (Some(state), Some(status)) => state.status = status,
            // 介面已經失效，但還沒收到重建的通知
            (Some(_), None) if !is_rebuilding => self.start_rebuild(self.now, id),
            _ => {}
        }
    }

    fn refresh_spatial(&mut self, id: &str) {
        let spatial = self.audio.spatial(id);
        // 正在重建時讀不到，不代表不支援
        let is_rebuilding = self.rebuilding.contains_key(id);
        let Some(state) = self.device_mut(id) else {
            return;
        };
        if spatial.is_none() && is_rebuilding {
            return;
        }
        // 從別處換成這個格式，代表已經有授權。剛讀到的不算，授權過期後仍可能是目前的格式
        let changed = match (&state.spatial, &spatial) {
            (Some(old), Some(new)) if old.current != new.current => new.current.clone(),
            _ => None,
        };
        state.spatial = spatial;
        if let Some(format) = changed {
            self.allow(id, &format);
        }
    }

    /// 切換成功：有授權，這個裝置也支援。
    fn allow(&mut self, device: &str, item: &str) {
        for within in [SPATIAL_FORMATS.to_owned(), spatial_id(device)] {
            self.set_choice(within, item, ItemState::default());
        }
    }

    /// `within` 是所有裝置共用的代號，或這個裝置的選項。
    fn restrict(&mut self, within: &str, device: &str, item: &str, error: SpatialError) {
        let kind = self.format_kind(device, item);
        let is_license = error == SpatialError::License;
        // 製造商的授權不能在 App 裡取得
        let provider = self
            .provider(item)
            .filter(|provider| is_license && provider.can_open && kind == Some(FormatKind::App));
        let state = ItemState {
            state: if is_license {
                Usability::NeedsAction
            } else {
                Usability::Unusable
            },
            label: is_license.then(|| Text::new("spatial.license").into()),
            note: Some(spatial_reason(error, kind).into()),
            command: provider.map(open_id),
        };
        self.set_choice(within.to_owned(), item, state);
    }

    fn set_choice(&mut self, within: String, item: &str, state: ItemState) {
        if item == SPATIAL_OFF {
            return;
        }
        self.choices
            .retain(|other| other.within != within || other.item != item);
        self.choices.push(ChoiceState {
            within,
            item: item.to_owned(),
            state,
        });
    }

    fn format_kind(&self, device: &str, item: &str) -> Option<FormatKind> {
        let spatial = self.device(device)?.spatial.as_ref()?;
        let mut formats = spatial.formats.iter();
        Some(formats.find(|format| format.id == item)?.kind)
    }

    // ---- 裝置重建 ----

    /// 裝置的格式改變，原本的介面會失效：從頭開始重新取得。
    fn start_rebuild(&mut self, now: Duration, id: &str) {
        if self.device(id).is_none() {
            // 可能是之前一直讀不到、所以沒有列出的裝置
            self.refresh_devices();
            return;
        }
        // 切換還沒完成時，等完成後再開始
        if self.spatial_changes.contains_key(id) {
            return;
        }
        // 一次重建會收到很多通知，已經排好的時間不往後延
        let due = now + REOPEN_DELAYS[0];
        let rebuild = self.rebuilding.entry(id.to_owned()).or_default();
        rebuild.done = 0;
        rebuild.due = Some(rebuild.due.map_or(due, |planned| planned.min(due)));
    }

    fn continue_rebuilds(&mut self, now: Duration) {
        let is_due = |rebuild: &Rebuild| rebuild.due.is_some_and(|due| now >= due);
        let due: Vec<String> = self
            .rebuilding
            .iter()
            .filter(|(_, rebuild)| is_due(rebuild))
            .map(|(id, _)| id.clone())
            .collect();
        for id in due {
            // 這裡全部只讀取，不寫入音量或靜音
            self.audio.reopen(&id);
            if self.device(&id).is_none() {
                self.refresh_devices();
            }
            self.refresh_device(&id);
            self.refresh_spatial(&id);
            self.refresh_sessions(&id);
            let Some(rebuild) = self.rebuilding.get_mut(&id) else {
                continue;
            };
            rebuild.done += 1;
            if let Some(delay) = REOPEN_DELAYS.get(rebuild.done) {
                rebuild.due = Some(now + *delay);
            } else {
                self.finish_rebuild(&id);
            }
        }
    }

    /// 到期限還沒重新連線的程式不再等；之後才連線的會收到通知。
    fn finish_rebuild(&mut self, id: &str) {
        let rebuild = self.rebuilding.remove(id).unwrap_or_default();
        if self.audio.device_status(id).is_none() {
            // 繼續列出的話，會一直顯示重建前的音量
            let is_gone = |state: &mut DeviceState| state.device.id == id;
            let removed: Vec<_> = self.devices.extract_if(.., is_gone).collect();
            let name = removed.first().map_or(id, |state| &state.device.name);
            eprintln!("錯誤：無法重新取得裝置 {name}，不再列出，等下一次通知再試");
            self.strand_all(removed);
            return;
        }
        self.refresh_spatial(id);
        let Some(state) = self.device_mut(id) else {
            return;
        };
        let ended: Vec<SessionState> = state
            .sessions
            .extract_if(.., |state| state.lost.is_some())
            .collect();
        eprintln!(
            "{} 的音訊重建了，影響 {} 條連線，{} 條沒有再連線",
            state.device.name,
            rebuild.affected.len(),
            ended.len()
        );
        for ended in ended {
            self.strand(ended.session);
        }
    }

    /// 斷線後有期限的連線；正在重建的裝置由 [`Self::finish_rebuild`] 處理。
    fn waiting_sessions(&self) -> impl Iterator<Item = (SessionId, Duration)> {
        self.sessions()
            .filter(|state| !self.rebuilding.contains_key(&state.session.device))
            .filter_map(|state| Some((state.session.id, state.lost?)))
    }

    fn remove_lost(&mut self, now: Duration) {
        let expired: Vec<SessionId> = self
            .waiting_sessions()
            .filter(|(_, until)| now >= *until)
            .map(|(id, _)| id)
            .collect();
        for id in expired {
            self.remove_session(id);
        }
    }

    /// 重新讀取裝置上的所有連線。
    fn refresh_sessions(&mut self, id: &str) {
        let current = self.audio.sessions(id);
        let missing: Vec<SessionId> = self
            .device(id)
            .into_iter()
            .flat_map(|state| &state.sessions)
            .map(|state| state.session.id)
            .filter(|old| !current.iter().any(|session| session.id == *old))
            .collect();
        for session in current {
            let known = session.id;
            self.add_session(session);
            self.refresh_session(known);
        }
        for ended in missing {
            self.lose_session(ended, Lost::Ended);
        }
    }

    /// 靜音中的程式新增聲音時，讓新的聲音也靜音，才不會突然出聲，直到使用者解除。
    ///
    /// 只有這裡會在使用者沒有操作時寫入。啟動或裝置接上時已經有的聲音不處理。
    fn mute_like_others(&mut self, new: &Session) {
        let program = &new.program.id;
        let others: Vec<SessionId> = self
            .sessions()
            .filter(|state| state.session.program.id == *program)
            .map(|state| state.session.id)
            .collect();
        if others.contains(&new.id) {
            return;
        }
        // 使用者剛在 Windows 解除靜音，或舊的聲音剛結束時，通知可能還沒處理到
        for id in others {
            self.refresh_session(id);
        }
        let mut others: Vec<&SessionState> = self
            .sessions()
            .filter(|state| state.session.program.id == *program && state.ghost.is_none())
            .collect();
        // 每個裝置的推桿各自靜音；第一次用到這個裝置時，例如移動輸出，看其他裝置上的
        let is_here = |state: &&SessionState| state.session.device == new.device;
        let is_new_place = !others.iter().any(is_here);
        others.retain(|state| is_new_place || is_here(state));
        let Some(first) = others.first() else { return };
        if !others.iter().all(|state| state.status.muted) {
            return;
        }
        let copied = is_new_place.then(|| mute_id(&Place::of(&first.session)));
        let is_audible = |status: SessionStatus| !status.muted;
        if !self.audio.session_status(new.id).is_ok_and(is_audible) {
            return;
        }
        if let Err(error) = self.audio.set_session_mute(new.id, true) {
            eprintln!("無法讓 {program} 新增的聲音保持靜音：{error}");
        } else if let Some(copied) = copied {
            // 對方可能只是被獨奏或按鈕暫時靜音，由 SoundFader 判斷要不要維持
            self.copied_mutes.insert(Place::of(new), copied);
        }
    }

    fn add_session(&mut self, session: Session) {
        if self.sessions().any(|state| state.session.id == session.id) {
            return;
        }
        let Ok(mut status) = self.audio.session_status(session.id) else {
            return;
        };
        if status.channels == 0 {
            status.channels = STEREO;
        }
        self.stranded.remove(&session.program.id);
        self.refresh_assigned(&session.program.id, session.process_id);
        if let Some(device) = self.device_mut(&session.device) {
            // 程式已經重新連線，不用再留著斷線的
            device
                .sessions
                .retain(|old| old.lost.is_none() || old.session.program.id != session.program.id);
            device.sessions.push(SessionState {
                session,
                status,
                ghost: None,
                lost: None,
            });
        }
    }

    fn refresh_session(&mut self, id: SessionId) {
        let mut status = match self.audio.session_status(id) {
            Ok(status) => status,
            Err(lost) => {
                self.lose_session(id, lost);
                return;
            }
        };
        let mut sessions = self
            .devices
            .iter_mut()
            .flat_map(|state| &mut state.sessions);
        if let Some(state) = sessions.find(|state| state.session.id == id) {
            if status.channels == 0 {
                status.channels = state.status.channels;
            }
            state.status = status;
            state.lost = None;
        }
    }

    /// 連線不能用了。程式還在執行時先留著，可能是裝置重建造成的，等它重新連線。
    fn lose_session(&mut self, id: SessionId, lost: Lost) {
        let find = |state: &&SessionState| state.session.id == id;
        let Some(device) = self.sessions().find(find) else {
            return;
        };
        let device = device.session.device.clone();
        if lost == Lost::Invalidated && !self.rebuilding.contains_key(&device) {
            // 重建的通知還沒到，也可能不會有
            self.start_rebuild(self.now, &device);
        }
        if let Some(rebuild) = self.rebuilding.get_mut(&device) {
            rebuild.affected.insert(id);
        }
        let Some(state) = self.sessions().find(find) else {
            return;
        };
        let session = &state.session;
        // 同一個程式已經有其他連線時，推桿不會消失，不用留
        let is_back = self.sessions().any(|other| {
            other.lost.is_none()
                && other.session.id != id
                && other.session.device == session.device
                && other.session.program.id == session.program.id
        });
        let is_running = session.process_id == 0 || self.audio.is_running(session.process_id);
        if is_back || !is_running {
            self.remove_session(id);
            return;
        }
        let until = self.now + LOST_GRACE;
        let mut sessions = self
            .devices
            .iter_mut()
            .flat_map(|state| &mut state.sessions);
        if let Some(state) = sessions.find(|state| state.session.id == id) {
            state.lost.get_or_insert(until);
        }
    }

    fn remove_session(&mut self, id: SessionId) {
        for device in &mut self.devices {
            let is_ended = |state: &SessionState| state.session.id == id;
            if let Some(index) = device.sessions.iter().position(is_ended) {
                let ended = device.sessions.remove(index);
                self.strand(ended.session);
                return;
            }
        }
    }

    // ---- 移動程式 ----

    fn refresh_assigned(&mut self, program: &str, process_id: u32) {
        // 移動確認前維持原本的顯示
        let is_moving = self
            .moves
            .get(program)
            .is_some_and(|pending| !pending.accepted);
        if process_id == 0 || is_moving {
            return;
        }
        match self.audio.assigned_device(process_id) {
            Some(assigned) => self.assigned.insert(program.to_owned(), assigned),
            None => self.assigned.remove(program),
        };
    }

    fn process_ids(&self, program: &str) -> BTreeSet<u32> {
        let stranded = self
            .stranded
            .get(program)
            .into_iter()
            .flat_map(|stranded| stranded.process_ids.iter().copied());
        self.sessions()
            .filter(|state| state.session.program.id == program)
            .map(|state| state.session.process_id)
            .chain(stranded)
            .collect()
    }

    fn start_move(
        &mut self,
        now: Duration,
        program: &str,
        target: Assigned,
        batch: Option<u64>,
    ) -> std::result::Result<(), String> {
        // 上一次移動還沒確認又改選時，失敗要回到最早的位置
        let previous = match self.moves.remove(program) {
            Some(pending) if !pending.accepted => pending.previous,
            _ => self
                .process_ids(program)
                .into_iter()
                .filter_map(|id| Some((id, self.audio.assigned_device(id)?)))
                .collect(),
        };
        // 同一個程式的所有程序一起移動
        for (process_id, _) in &previous {
            if let Err(error) = self.audio.assign_device(*process_id, &target) {
                self.restore(&previous);
                return Err(error);
            }
        }
        let expected = self.expected_device(&target);
        let is_there = self.sessions().any(|state| {
            state.session.program.id == program
                && Some(&state.session.device) == expected.as_ref()
                && state.ghost.is_none()
        });
        self.moves.insert(
            program.to_owned(),
            Move {
                target,
                previous,
                hidden_device: expected.filter(|_| !is_there),
                was_playing: !self.playing_devices(program).is_empty(),
                batch,
                accepted: false,
                deadline: now + MOVE_TIMEOUT,
            },
        );
        Ok(())
    }

    fn playing_devices(&self, program: &str) -> Vec<&String> {
        self.sessions()
            .filter(|state| {
                state.session.program.id == program && state.status.playing && state.lost.is_none()
            })
            .map(|state| &state.session.device)
            .collect()
    }

    /// 移動有結果時回傳回答。
    ///
    /// Windows 會回報成功但程式不一定移動，所以要看它實際在哪裡播放。
    fn check_move(&mut self, now: Duration, program: &str) -> Option<Answer> {
        let answer = |reason, batch| Answer {
            id: output_id(program),
            reason,
            batch,
        };
        let pending = self.moves.get(program)?;
        let expected = self.expected_device(&pending.target);
        let playing = self.playing_devices(program);
        let is_there = playing
            .iter()
            .any(|device| Some(*device) == expected.as_ref());
        let is_elsewhere = playing
            .iter()
            .any(|device| Some(*device) != expected.as_ref());
        let timed_out = now >= pending.deadline;
        let assigned = pending.previous.iter().all(|(process_id, _)| {
            self.audio.assigned_device(*process_id).as_ref() == Some(&pending.target)
        });

        if assigned && is_there && (!is_elsewhere || timed_out || pending.accepted) {
            // 部分聲音移過去也算成功，其餘的留在原本的裝置顯示
            let pending = self.moves.remove(program)?;
            self.assigned.insert(program.to_owned(), pending.target);
            self.hide_ghosts(now, program, expected.as_deref());
            return (!pending.accepted).then(|| answer(None, pending.batch));
        }
        if pending.accepted && !(is_elsewhere && timed_out) {
            return None;
        }
        let can_wait = pending.was_playing || !assigned || is_elsewhere;
        if can_wait && !timed_out {
            return None;
        }
        if assigned && playing.is_empty() {
            // 沒有在播放時無從確認，先相信讀回的指定，等它播放時再看
            let pending = self.moves.get_mut(program)?;
            pending.accepted = true;
            pending.deadline = now + MOVE_SETTLE;
            let batch = pending.batch.take();
            self.assigned
                .insert(program.to_owned(), pending.target.clone());
            return Some(answer(None, batch));
        }
        let pending = self.moves.remove(program)?;
        self.restore(&pending.previous);
        if let Some((_, assigned)) = pending.previous.into_iter().next() {
            self.assigned.insert(program.to_owned(), assigned);
        }
        Some(answer(Some(Text::new("error.move")), pending.batch))
    }

    /// 程式移走後，舊裝置會留下沒有聲音的連線，先隱藏起來。
    fn hide_ghosts(&mut self, now: Duration, program: &str, expected: Option<&str>) {
        for device in &mut self.devices {
            if Some(device.device.id.as_str()) == expected {
                continue;
            }
            for state in &mut device.sessions {
                if state.session.program.id == program && !state.status.playing {
                    state.ghost = Some(now + MOVE_SETTLE);
                }
            }
        }
    }

    fn restore(&mut self, previous: &[(u32, Assigned)]) {
        for (process_id, assigned) in previous {
            if let Err(error) = self.audio.assign_device(*process_id, assigned) {
                eprintln!("無法還原程式 {process_id} 的輸出裝置：{error}");
            }
        }
    }

    fn expected_device(&self, assigned: &Assigned) -> Option<String> {
        match assigned {
            Assigned::Default => self.default_device.clone(),
            Assigned::Device(id) => Some(id.clone()),
        }
    }

    /// 連線結束時，記下仍被指定到那個裝置的程式。
    ///
    /// 裝置移除後，它會沒有聲音，也不出現在任何裝置。
    fn strand(&mut self, session: Session) {
        let program = session.program;
        if self.assigned.get(&program.id) != Some(&Assigned::Device(session.device)) {
            return;
        }
        let stranded = self
            .stranded
            .entry(program.id.clone())
            .or_insert_with(|| Stranded {
                program,
                process_ids: BTreeSet::new(),
            });
        stranded.process_ids.insert(session.process_id);
    }

    fn check_stranded(&mut self, now: Duration) {
        if self.stranded.is_empty() {
            return;
        }
        let (audio, assigned) = (&self.audio, &self.assigned);
        self.stranded.retain(|program, stranded| {
            stranded.process_ids.retain(|id| audio.is_running(*id));
            !stranded.process_ids.is_empty()
                && matches!(assigned.get(program), Some(Assigned::Device(_)))
        });
        self.next_stranded_check = now + STRANDED_CHECK;
    }

    /// 被指定到已移除的裝置，所以可能沒有聲音的程式。
    fn stranded(&self) -> impl Iterator<Item = &Program> {
        self.stranded
            .values()
            .map(|stranded| &stranded.program)
            .filter(|program| {
                let is_missing = match self.assigned.get(&program.id) {
                    Some(Assigned::Device(id)) => self.device(id).is_none(),
                    _ => false,
                };
                is_missing
                    && !self
                        .sessions()
                        .any(|state| state.session.program.id == program.id)
            })
    }

    // ---- 回報 ----

    /// 清單、狀態或值有改變時通知 SoundFader。`forced` 的項目不論有沒有改變都要回報。
    fn publish(&mut self, forced: impl IntoIterator<Item = Answer>) {
        self.identify_removed();
        let mut copied = std::mem::take(&mut self.copied_mutes);
        copied.retain(|place, _| self.sessions().any(|state| place.contains(&state.session)));
        self.copied_mutes = copied;
        let view = self.build_view();
        let old = std::mem::replace(&mut self.view, view);
        let new = &self.view;

        if without_availability(&old.catalog) != without_availability(&new.catalog) {
            self.notifier.send(&Changed {});
        }
        let faders: Vec<AvailabilityItem> = new
            .catalog
            .faders
            .iter()
            .filter(|fader| {
                old.catalog
                    .faders
                    .iter()
                    .any(|old| old.id == fader.id && old.availability != fader.availability)
            })
            .map(|fader| AvailabilityItem {
                id: fader.id.clone(),
                availability: fader.availability,
            })
            .collect();
        if !faders.is_empty() {
            self.notifier.send(&State {
                faders,
                ..State::default()
            });
        }
        self.publish_stranded();
        self.publish_info();
        // 項目可能因為這次設定而從清單消失，仍要回報結果
        let forced: Vec<_> = forced
            .into_iter()
            .map(|answer| {
                let target = self.view.items.get(&answer.id);
                (target.or(old.items.get(&answer.id)).cloned(), answer)
            })
            .collect();
        self.report(forced);
    }

    fn report(&mut self, forced: impl IntoIterator<Item = (Option<Target>, Answer)>) {
        let mut items = Vec::new();
        let mut done = BTreeSet::new();
        for (target, Answer { id, reason, batch }) in forced {
            if let Some(Target::ProgramMute(place)) = &target {
                self.copied_mutes.remove(place);
            }
            let value = target.as_ref().and_then(|target| self.value(target));
            if let Some(value) = &value {
                done.insert(id.clone());
                self.reported.insert(id.clone(), value.clone());
            }
            // 設定期間消失的項目沒有值，仍要說明原因
            let reason = reason.or_else(|| value.is_none().then(|| Text::new("error.unknown")));
            items.push(StateItem {
                id,
                display: target.as_ref().and_then(|target| self.display(target)),
                value,
                reason,
                batch,
                copied_from: None,
            });
        }
        for id in self.watched.difference(&done) {
            if let Some(target) = self.view.items.get(id)
                && let Some(value) = self.value(target)
                && self.reported.get(id) != Some(&value)
            {
                self.reported.insert(id.clone(), value.clone());
                items.push(StateItem {
                    id: id.clone(),
                    value: Some(value),
                    display: self.display(target),
                    copied_from: match target {
                        Target::ProgramMute(place) => self.copied_mutes.remove(place),
                        _ => None,
                    },
                    ..StateItem::default()
                });
            }
        }
        let choices = std::mem::take(&mut self.choices);
        if !items.is_empty() || !choices.is_empty() {
            self.notifier.send(&State {
                items,
                choices,
                ..State::default()
            });
        }
    }

    fn publish_info(&mut self) {
        let name = |id: &Option<String>| {
            let state = self.device(id.as_ref()?)?;
            Some(state.device.name.as_str())
        };
        let info = page::info(
            name(&self.default_device),
            name(&self.communications_device),
        );
        if self.info.as_ref() != Some(&info) {
            self.notifier.send(&info);
            self.info = Some(info);
        }
    }

    fn publish_stranded(&mut self) {
        let stranded: BTreeMap<String, String> = self
            .stranded()
            .map(|program| {
                let name = program.name.as_ref().unwrap_or(&program.id);
                (output_id(&program.id), name.clone())
            })
            .collect();
        for id in &self.noticed {
            if !stranded.contains_key(id) {
                self.notifier.send(&Withdraw { id: id.clone() });
            }
        }
        for (id, name) in &stranded {
            if self.noticed.contains(id) {
                continue;
            }
            self.notifier.send(&Notice {
                id: id.clone(),
                level: Level::Warning,
                title: Text::new("notice.stranded.title").arg("program", name.as_str()),
                body: Some(Text::new("notice.stranded.body")),
                buttons: vec![NoticeButton {
                    label: Text::new("output.default"),
                    action: NoticeAction::Option {
                        id: id.clone(),
                        item: FOLLOW_DEFAULT.into(),
                    },
                    primary: true,
                }],
                ..Notice::default()
            });
        }
        self.noticed = stranded.into_keys().collect();
    }

    fn value(&self, target: &Target) -> Option<Value> {
        Some(match target {
            Target::DeviceVolume(id) => Value::Level(round(self.device(id)?.status.volume)),
            Target::DeviceMute(id) => Value::Switch(self.device(id)?.status.muted),
            Target::ProgramVolume(place) => Value::Level(decibels(self.program_volume(place)?)),
            Target::ProgramMute(place) => {
                let mutes = self.visible(place).map(|state| state.status.muted);
                Value::Switch(mutes.reduce(|a, b| a && b)?)
            }
            Target::Output(program) => Value::Choice(match self.assigned.get(program)? {
                Assigned::Default => FOLLOW_DEFAULT.to_owned(),
                Assigned::Device(id) => id.clone(),
            }),
            Target::DefaultDevice => Value::Choice(self.default_device.clone()?),
            Target::CommunicationsDevice => Value::Choice(self.communications_device.clone()?),
            Target::Spatial(id) => Value::Choice(
                self.device(id)?
                    .spatial
                    .as_ref()?
                    .current
                    .clone()
                    .unwrap_or_else(|| SPATIAL_OFF.to_owned()),
            ),
        })
    }

    /// 有多條連線時，以音量最高的那一條為準。
    fn program_volume(&self, place: &Place) -> Option<f32> {
        let volumes = self.visible(place).map(|state| state.status.volume);
        volumes.reduce(f32::max)
    }

    /// 音量在 Windows 顯示的百分比。
    fn display(&self, target: &Target) -> Option<Label> {
        let scalar = match target {
            Target::DeviceVolume(id) => self.device(id)?.status.scalar,
            Target::ProgramVolume(place) => self.program_volume(place)?,
            _ => return None,
        };
        let percent = f64::from((scalar * 100.0).round());
        Some(Text::new("volume.percent").arg("percent", percent).into())
    }

    pub fn tick_meters(&mut self) {
        if self.meters.is_empty() {
            return;
        }
        let mut peaks: BTreeMap<&MeterSource, Vec<f32>> = BTreeMap::new();
        for (_, meter) in &self.meters {
            if !peaks.contains_key(&meter.source) {
                peaks.insert(&meter.source, self.peaks(&meter.source));
            }
        }
        let items = self
            .meters
            .iter()
            .map(|(id, meter)| {
                let peaks = &peaks[&meter.source];
                // 沒有聲音時仍可能讀到極小的值
                let peak = peaks.get(meter.channel).filter(|peak| **peak > 1e-5);
                MeterItem {
                    id: id.clone(),
                    value: peak.map_or(Db::SILENCE, |peak| decibels(*peak)),
                }
            })
            .collect();
        self.notifier.send(&Meter { items });
    }

    fn peaks(&self, source: &MeterSource) -> Vec<f32> {
        let place = match source {
            MeterSource::Device(id) => return self.audio.device_peaks(id),
            MeterSource::Program(place) => place,
        };
        let mut loudest: Vec<f32> = Vec::new();
        for state in self
            .visible(place)
            .filter(|state| !state.status.muted && state.lost.is_none())
        {
            let peaks = self.audio.session_peaks(state.session.id);
            loudest.resize(loudest.len().max(peaks.len()), 0.0);
            for (loudest, peak) in loudest.iter_mut().zip(peaks) {
                *loudest = loudest.max(peak * state.status.volume);
            }
        }
        loudest
    }

    // ---- 清單 ----

    fn device(&self, id: &str) -> Option<&DeviceState> {
        self.devices.iter().find(|state| state.device.id == id)
    }

    fn device_mut(&mut self, id: &str) -> Option<&mut DeviceState> {
        self.devices.iter_mut().find(|state| state.device.id == id)
    }

    fn sessions(&self) -> impl Iterator<Item = &SessionState> {
        self.devices.iter().flat_map(|state| &state.sessions)
    }

    /// 要顯示的連線。
    fn visible<'a>(&'a self, place: &'a Place) -> impl Iterator<Item = &'a SessionState> {
        let is_hidden = self.moves.get(&place.program).is_some_and(|pending| {
            !pending.accepted && pending.hidden_device.as_ref() == Some(&place.device)
        });
        self.sessions().filter(move |state| {
            !is_hidden && state.ghost.is_none() && place.contains(&state.session)
        })
    }

    fn programs(&self) -> BTreeMap<&str, &Program> {
        self.sessions()
            .map(|state| (state.session.program.id.as_str(), &state.session.program))
            .collect()
    }

    fn build_view(&self) -> View {
        let mut view = View::default();
        for state in &self.devices {
            self.add_group(&mut view, state);
        }
        view.catalog.commands = self
            .openable()
            .map(|provider| Command {
                id: open_id(provider),
                name: Text::new("command.open")
                    .arg("app", provider.name.as_str())
                    .into(),
                ..Command::default()
            })
            .collect();
        for id in self.missing_devices() {
            self.add_missing_group(&mut view, id);
        }
        for program in self.programs().into_values() {
            let places = self.devices.iter().map(|state| Place {
                program: program.id.clone(),
                device: state.device.id.clone(),
            });
            let places = places.filter(|place| self.visible(place).next().is_some());
            self.add_program(&mut view, program, places.collect());
        }
        // 沒有聲音的程式留在它被指定的裝置，使用者才知道原因，也能拖到別的裝置
        for program in self.stranded() {
            if let Some(Assigned::Device(device)) = self.assigned.get(&program.id) {
                let place = Place {
                    program: program.id.clone(),
                    device: device.clone(),
                };
                self.add_program(&mut view, program, vec![place]);
            }
        }
        if self.audio.can_set_default() {
            if self.default_device.is_some() {
                view.items
                    .insert(DEFAULT_DEVICE.into(), Target::DefaultDevice);
                view.catalog.options.push(Choice {
                    id: DEFAULT_DEVICE.into(),
                    name: Text::new("option.default").into(),
                    short_name: Some(Text::new("option.default.short").into()),
                    // 沒有另外指定輸出的程式跟著換過去
                    moves: true,
                    icon: Some(DEFAULT_ICON.into()),
                    accent: true,
                    main: true,
                    items: self.device_items().collect(),
                    ..Choice::default()
                });
            }
            if self.communications_device.is_some() {
                view.items
                    .insert(COMMUNICATIONS_DEVICE.into(), Target::CommunicationsDevice);
                view.catalog.options.push(Choice {
                    id: COMMUNICATIONS_DEVICE.into(),
                    name: Text::new("option.communications").into(),
                    short_name: Some(Text::new("option.communications.short").into()),
                    icon: Some(COMMUNICATIONS_ICON.into()),
                    items: self.device_items().collect(),
                    ..Choice::default()
                });
            }
        }
        view
    }

    /// 每一項代表一個裝置的群組：群組才會標示自己是不是預設，程式的推桿才能拖過去。
    fn device_items(&self) -> impl Iterator<Item = ChoiceItem> {
        self.devices.iter().map(|state| ChoiceItem {
            id: state.device.id.clone(),
            name: state.device.name.clone().into(),
            group: Some(group_id(&state.device.id)),
            ..ChoiceItem::default()
        })
    }

    fn add_group(&self, view: &mut View, state: &DeviceState) {
        let id = &state.device.id;
        let group = Group {
            name: state.device.name.clone().into(),
            ..self.device_group(view, id, Some(&state.status))
        };
        view.catalog.groups.push(group);
        if let Some(spatial) = &state.spatial {
            let option = spatial_id(id);
            view.items
                .insert(option.clone(), Target::Spatial(id.clone()));
            let current = spatial.current.as_ref();
            // 使用中的格式一定要在清單裡，即使它的 App 已經移除
            let mut formats: Vec<SpatialFormat> = spatial
                .formats
                .iter()
                .filter(|format| Some(&format.id) == current || self.is_provided(format))
                .cloned()
                .collect();
            if let Some(current) = current
                && !formats.iter().any(|format| format.id == *current)
            {
                formats.push(SpatialFormat {
                    id: current.clone(),
                    name: None,
                    short_name: None,
                    kind: FormatKind::App,
                });
            }
            let off = ChoiceItem {
                id: SPATIAL_OFF.into(),
                name: Text::new("spatial.off").into(),
                off: true,
                ..ChoiceItem::default()
            };
            view.catalog.options.push(Choice {
                id: option,
                name: Text::new("option.spatial").into(),
                icon: Some(SPATIAL_ICON.into()),
                scope: Scope::Group { id: group_id(id) },
                items: std::iter::once(off)
                    .chain(formats.into_iter().map(|format| self.format_item(format)))
                    .collect(),
                in_title: true,
                display_set: Some(DisplaySet {
                    id: SPATIAL_FORMATS.to_owned(),
                    label: Text::new("spatial.choose").into(),
                }),
                ..Choice::default()
            });
        }
    }

    /// 有程式指定到已經移除的裝置：仍列出，接回後才會是同一組。
    fn add_missing_group(&self, view: &mut View, id: &str) {
        let removed = self.removed.get(id);
        let status = removed.and_then(|device| device.status.as_ref());
        let group = Group {
            name: self.missing_name(id),
            availability: Availability::Absent,
            ..self.device_group(view, id, status)
        };
        view.catalog.groups.push(group);
    }

    /// 裝置的群組與總音量；名稱由呼叫端填。
    fn device_group(&self, view: &mut View, device: &str, status: Option<&DeviceStatus>) -> Group {
        let id = group_id(device);
        let volume = format!("{id}:volume");
        let mute = format!("{id}:mute");
        view.items
            .insert(volume.clone(), Target::DeviceVolume(device.to_owned()));
        view.items
            .insert(mute.clone(), Target::DeviceMute(device.to_owned()));
        let source = MeterSource::Device(device.to_owned());
        // 沒有程式用到的聲道不顯示，例如接著立體聲音樂的 8 聲道裝置；至少留左右兩個，才不會一直增減
        let used = self
            .sessions()
            .filter(|state| state.session.device == device);
        let used = used
            .map(|state| state.status.channels)
            .max()
            .unwrap_or_default();
        let channels = status.map_or(0, |status| status.channels.min(used.max(2)));
        let meters = add_meters(view, &id, &source, channels);
        view.catalog.faders.push(Fader {
            id: format!("{id}:total"),
            group: id.clone(),
            source: None,
            range: status.map_or_else(Range::default, |status| Range {
                min: round(status.min),
                max: round(status.max),
            }),
            volumes: vec![volume],
            mutes: vec![mute],
            meters,
            ..Fader::default()
        });
        Group {
            id,
            ..Group::default()
        }
    }

    fn missing_name(&self, id: &str) -> Label {
        let name = self.removed.get(id).and_then(|it| it.name.clone());
        name.map_or_else(|| Text::new("device.missing").into(), Into::into)
    }

    fn provider(&self, format: &str) -> Option<&Provider> {
        self.providers.iter().flatten().find(|provider| {
            let mut formats = provider.formats.iter();
            formats.any(|other| other.eq_ignore_ascii_case(format))
        })
    }

    fn is_provided(&self, format: &SpatialFormat) -> bool {
        format.kind == FormatKind::Builtin
            || self.providers.is_none()
            || self.provider(&format.id).is_some()
    }

    fn format_item(&self, format: SpatialFormat) -> ChoiceItem {
        let provider = self.provider(&format.id);
        ChoiceItem {
            note: match format.kind {
                FormatKind::Builtin => Some(Text::new("spatial.builtin")),
                FormatKind::Manufacturer => Some(Text::new("spatial.manufacturer")),
                FormatKind::App => provider
                    .map(|provider| Text::new("spatial.from").arg("app", provider.name.as_str())),
            }
            .map(Into::into),
            hidden: format.kind == FormatKind::Manufacturer,
            name: match format.name {
                Some(name) => name.into(),
                None => Text::new("spatial.other").into(),
            },
            id: format.id,
            short_name: format.short_name,
            ..ChoiceItem::default()
        }
    }

    /// 程式在每個裝置各有一支推桿，因為音量是分開的。
    fn add_program(&self, view: &mut View, program: &Program, places: Vec<Place>) {
        if places.is_empty() {
            return;
        }
        view.catalog.sources.push(Source {
            id: program.id.clone(),
            name: match &program.name {
                Some(name) => name.clone().into(),
                None => Text::new("program.systemSounds").into(),
            },
            icon: icon_id(program),
            ..Source::default()
        });
        for place in places {
            let id = fader_id(&place);
            let (volume, mute) = (format!("{id}:volume"), mute_id(&place));
            view.items
                .insert(volume.clone(), Target::ProgramVolume(place.clone()));
            view.items
                .insert(mute.clone(), Target::ProgramMute(place.clone()));
            let is_playing = self.visible(&place).any(|state| state.status.playing);
            let channels = self.visible(&place).map(|state| state.status.channels);
            let channels = channels.max().unwrap_or_default();
            let group = group_id(&place.device);
            let meters = add_meters(view, &id, &MeterSource::Program(place), channels);
            view.catalog.faders.push(Fader {
                id,
                group,
                source: Some(program.id.clone()),
                volumes: vec![volume],
                mutes: vec![mute],
                meters,
                availability: if is_playing {
                    Availability::Active
                } else {
                    Availability::Idle
                },
                ..Fader::default()
            });
        }
        self.add_output(view, program);
    }

    fn add_output(&self, view: &mut View, program: &Program) {
        let Some(assigned) = self.assigned.get(&program.id) else {
            return;
        };
        let id = output_id(&program.id);
        view.items
            .insert(id.clone(), Target::Output(program.id.clone()));
        let follow = ChoiceItem {
            id: FOLLOW_DEFAULT.into(),
            name: Text::new("output.default").into(),
            ..ChoiceItem::default()
        };
        // 指定的裝置已經移除時仍要列出，使用者才知道為什麼沒有聲音
        let missing = match assigned {
            Assigned::Device(id) if self.device(id).is_none() => Some(ChoiceItem {
                id: id.clone(),
                name: self.missing_name(id),
                group: Some(group_id(id)),
                ..ChoiceItem::default()
            }),
            _ => None,
        };
        view.catalog.options.push(Choice {
            id,
            name: Text::new("option.output").into(),
            scope: Scope::Source {
                id: program.id.clone(),
            },
            items: std::iter::once(follow)
                .chain(self.device_items())
                .chain(missing)
                .collect(),
            moves: true,
            ..Choice::default()
        });
    }
}

struct SpatialChange {
    item: String,
    batch: Option<u64>,
    deadline: Duration,
}

enum Applied {
    /// 已經讀回，要回報目前的值
    Done,
    /// 還要等一段時間才知道結果
    Pending,
}

impl Place {
    fn of(session: &Session) -> Self {
        Self {
            program: session.program.id.clone(),
            device: session.device.clone(),
        }
    }

    fn contains(&self, session: &Session) -> bool {
        session.device == self.device && session.program.id == self.program
    }
}

fn failed(target: impl std::fmt::Debug, error: &str) -> Text {
    eprintln!("設定 {target:?} 失敗：{error}");
    Text::new("error.failed")
}

fn gone() -> Text {
    Text::new("error.device")
}

fn group_id(device: &str) -> String {
    format!("device:{device}")
}

fn spatial_id(device: &str) -> String {
    format!("spatial:{device}")
}

fn open_id(provider: &Provider) -> String {
    format!("open:{}", provider.id)
}

fn fader_id(place: &Place) -> String {
    format!("app:{}@{}", place.program, place.device)
}

fn mute_id(place: &Place) -> String {
    format!("{}:mute", fader_id(place))
}

fn output_id(program: &str) -> String {
    format!("app:{program}:output")
}

/// 程式更新後修改時間會改變，圖示代號也跟著換。
fn icon_id(program: &Program) -> Option<String> {
    let (_, modified) = program.icon.as_ref()?;
    Some(format!("icon:{}:{modified}", program.id))
}

fn add_meters(view: &mut View, id: &str, source: &MeterSource, channels: usize) -> Vec<String> {
    (0..channels)
        .map(|channel| {
            let meter = format!("{id}:{}", channel + 1);
            let source = source.clone();
            view.meters
                .insert(meter.clone(), MeterTarget { source, channel });
            meter
        })
        .collect()
}

fn spatial_reason(error: SpatialError, kind: Option<FormatKind>) -> Text {
    let is_manufacturer = kind == Some(FormatKind::Manufacturer);
    Text::new(match error {
        SpatialError::License if is_manufacturer => "error.spatial.manufacturer",
        SpatialError::Denied => "error.spatial.denied",
        SpatialError::License => "error.spatial.license",
        SpatialError::Unsupported => "error.spatial.unsupported",
        SpatialError::Failed => "error.spatial",
    })
}

fn without_availability(catalog: &Catalog) -> Catalog {
    let mut catalog = catalog.clone();
    for fader in &mut catalog.faders {
        fader.availability = Availability::default();
    }
    catalog
}

/// 讀到的值有很多位小數，沒有意義而且會造成多餘的回報。
fn round(volume: f64) -> Db {
    Db((volume * 100.0).round() / 100.0)
}

fn decibels(amplitude: f32) -> Db {
    if amplitude <= 0.0 {
        Db::SILENCE
    } else {
        round(20.0 * f64::from(amplitude).log10())
    }
}

/// Windows 不能放大，所以最高是 1。
fn amplitude(Db(volume): Db) -> f32 {
    10_f64.powf(volume.min(0.0) / 20.0) as f32
}
