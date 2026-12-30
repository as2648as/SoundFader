//! 設定、版面與狀態的存檔：先寫暫存檔再替換，不能用時改用最近的備份。

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sf_api::{Files, MessagesFile, SessionFile, SettingsFile};
use sf_core::Layout;

use crate::listing::Progress;

/// 版面、狀態與訊息目前的格式；設定的是 [`SettingsFile::VERSION`]。改變格式時加一，並在讀取時轉換舊版。
pub const VERSION: u64 = 1;
const MAX_BACKUPS: usize = 5;
/// 檔案可能剛好被防毒或備份軟體占用，開啟時全部最多等這麼久。
const PATIENCE: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_millis(100);

const LAYOUT: &str = "layout";
const SETTINGS: &str = "settings";
const SESSION: &str = "session";
const MESSAGES: &str = "messages";

pub struct Storage {
    dir: PathBuf,
    /// 開啟的時間，用在備份與另外保留的檔名
    opened: u64,
    /// 上次寫入的內容；沒有變化時不必再寫
    written: BTreeMap<&'static str, Arc<Vec<u8>>>,
    /// 內容不能用，但還在原位的檔案；要先改名保留才能寫入
    unread: BTreeSet<&'static str>,
}

/// 一個檔案要寫入的內容。
#[derive(Clone, Debug)]
pub struct Content {
    pub(crate) name: &'static str,
    pub(crate) json: Arc<Vec<u8>>,
    /// `session.json` 是第幾次的還原紀錄，其他檔案是 0
    pub(crate) number: u64,
}

/// 開啟時讀到的內容。
#[derive(Default)]
pub struct Loaded {
    pub files: Files,
    pub listing: Progress,
    /// `listing` 由舊版的紀錄轉換而來，要馬上存檔，之後才不會再轉換一次
    pub is_converted: bool,
    /// 沒有可以用的設定：第一次開啟，或損壞而且沒有備份
    pub is_new: bool,
    /// 內容和磁碟上的不同，要馬上寫回
    pub unsaved: Vec<sf_api::File>,
    pub damaged: Vec<Damaged>,
    pub window: Option<WindowPlace>,
    pub views: SavedViews,
}

/// 畫面裡的外部插件要接續到下一次開啟的事。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedViews {
    /// 使用時畫面沒有回應，先不載入
    pub stuck: BTreeSet<String>,
    /// 使用者選擇先不使用
    pub skipped: BTreeSet<String>,
    /// 畫面的瀏覽器結束，所以重新開啟；內容是連續失敗了幾次
    pub page_failures: u32,
}

/// 視窗沒有最大化時的位置與大小，單位是實際像素。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub maximized: bool,
}

/// 不能用的檔案。原檔還在時會改名保留。
#[derive(Debug, PartialEq, Eq)]
pub struct Damaged {
    pub file: String,
    /// 用備份恢復；沒有備份時是 false，使用預設值
    pub restored: bool,
}

/// 設定或版面讀不到。內容可能還是好的，所以不能換成別的內容開啟。
#[derive(Debug)]
pub struct Unreadable {
    path: PathBuf,
    error: io::Error,
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\n{}", self.path.display(), self.error)
    }
}

impl Error for Unreadable {}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct LayoutOnDisk {
    version: u64,
    #[serde(flatten)]
    layout: Layout,
}

/// `session.json` 除了控制接口的還原紀錄，還有主程式自己的狀態。
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SessionOnDisk {
    queried: Option<Progress>,
    /// 舊版的紀錄，裝置停止時也會記成查過。更舊的存檔兩個欄位都沒有，會全部重查一次
    listed: Progress,
    window: Option<WindowPlace>,
    #[serde(flatten)]
    views: SavedViews,
    #[serde(flatten)]
    session: SessionFile,
}

impl Content {
    pub fn layout(layout: &Layout) -> serde_json::Result<Self> {
        #[derive(Serialize)]
        struct Versioned<'a> {
            version: u64,
            #[serde(flatten)]
            layout: &'a Layout,
        }
        let version = VERSION;
        Self::new(LAYOUT, &Versioned { version, layout })
    }

    pub fn settings(settings: &SettingsFile) -> serde_json::Result<Self> {
        Self::new(SETTINGS, settings)
    }

    pub fn messages(messages: &MessagesFile) -> serde_json::Result<Self> {
        Self::new(MESSAGES, messages)
    }

    pub fn session(
        number: u64,
        session: &SessionFile,
        listed: &Progress,
        window: Option<WindowPlace>,
        views: &SavedViews,
    ) -> serde_json::Result<Self> {
        #[derive(Serialize)]
        struct Combined<'a> {
            queried: &'a Progress,
            window: Option<WindowPlace>,
            #[serde(flatten)]
            views: &'a SavedViews,
            #[serde(flatten)]
            session: &'a SessionFile,
        }
        let combined = Combined {
            queried: listed,
            window,
            views,
            session,
        };
        let content = Self::new(SESSION, &combined)?;
        Ok(Self { number, ..content })
    }

    fn new(name: &'static str, value: &impl Serialize) -> serde_json::Result<Self> {
        let json = Arc::new(serde_json::to_vec_pretty(value)?);
        let number = 0;
        Ok(Self { name, json, number })
    }
}

/// 設定的「開啟時隱藏到系統匣」。要在顯示視窗之前就知道，所以不等 [`Storage::open`]，也不更動檔案。
/// 讀不到或損壞時當作關閉，即使備份裡是打開的，使用者才看得到發生了什麼事。
pub fn starts_hidden(dir: &Path) -> bool {
    fs::read(dir.join(format!("{SETTINGS}.json")))
        .ok()
        .and_then(|json| SettingsFile::read(&json))
        .is_some_and(|file| file.settings.start_hidden)
}

impl Storage {
    /// 讀取所有檔案。`now` 是 UTC 毫秒。
    ///
    /// 設定與版面讀不到時回傳 [`Unreadable`]，不更動任何檔案。
    pub fn open(dir: &Path, now: u64) -> io::Result<(Self, Loaded)> {
        Self::open_within(dir, now, PATIENCE)
    }

    fn open_within(dir: &Path, now: u64, patience: Duration) -> io::Result<(Self, Loaded)> {
        fs::create_dir_all(dir.join("backups"))?;
        let mut storage = Self {
            dir: dir.to_owned(),
            opened: now,
            written: BTreeMap::new(),
            unread: BTreeSet::new(),
        };
        let deadline = Instant::now() + patience;
        let mut damaged = Vec::new();
        let layout = read(&storage.path(LAYOUT), deadline)?;
        let settings = read(&storage.path(SETTINGS), deadline)?;
        // 設定壞掉的人已經用過，不必從頭設定
        let was_used = settings.is_some();
        let layout: Option<LayoutOnDisk> =
            storage.recover(LAYOUT, layout, parse, deadline, &mut damaged)?;
        let settings: Option<SettingsFile> = storage.recover(
            SETTINGS,
            settings,
            SettingsFile::read,
            deadline,
            &mut damaged,
        )?;
        let is_replaced = |name: &str| damaged.iter().any(|it: &Damaged| it.is(name));
        // 版面不見或換成較舊的備份後，推桿可能比紀錄少，要重新查
        let is_same_layout = !is_replaced(LAYOUT);

        let mut loaded = Loaded {
            is_new: settings.is_none(),
            ..Loaded::default()
        };
        if !is_same_layout {
            loaded.unsaved.push(sf_api::File::Layout);
        }
        loaded.files.layout = layout.unwrap_or_default().layout;
        loaded.files.settings = settings.unwrap_or_default();
        // 轉換過的馬上存成新的格式，之後才不會再轉換一次
        if is_replaced(SETTINGS) || loaded.files.settings.is_converted() {
            loaded.unsaved.push(sf_api::File::Settings);
        }
        if loaded.is_new && was_used {
            loaded.files.settings.settings.first_run = false;
            loaded.files.settings.settings.tour_seen = true;
        }
        // 舊的還原紀錄不能用：軟體之後的值已經不同，所以沒有備份
        let session: SessionOnDisk = storage.load(SESSION, deadline, &mut damaged);
        loaded.files.session = session.session;
        loaded.window = session.window;
        loaded.views = session.views;
        if is_same_layout && !loaded.files.layout.groups.is_empty() {
            loaded.is_converted = session.queried.is_none();
            loaded.listing = session.queried.unwrap_or_else(|| {
                let mut listed = session.listed;
                listed.recheck_empty(&loaded.files.layout, &storage.older_layouts());
                listed
            });
        }
        loaded.files.messages = storage.load(MESSAGES, deadline, &mut damaged);
        loaded.damaged = damaged;
        Ok((storage, loaded))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// 返回時內容已經寫到磁碟，程式或電腦突然關閉也不會遺失。
    pub fn write(&mut self, content: &Content) -> io::Result<()> {
        let Content { name, json, .. } = content;
        if self.written.get(name) == Some(json) {
            return Ok(());
        }
        if self.unread.contains(name) {
            self.set_aside(name)?;
            self.unread.remove(name);
        }
        let path = self.path(name);
        let draft = path.with_extension("json.tmp");
        let mut file = File::create(&draft)?;
        file.write_all(json)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&draft, &path)?;
        self.written.insert(name, json.clone());
        Ok(())
    }

    /// 主檔損壞或不見時，改用最近的備份；沒有備份時是 `None`。`json` 是主檔的內容。
    fn recover<T>(
        &self,
        name: &str,
        json: Option<Vec<u8>>,
        parse: fn(&[u8]) -> Option<T>,
        deadline: Instant,
        damaged: &mut Vec<Damaged>,
    ) -> io::Result<Option<T>> {
        if let Some(json) = &json
            && let Some(value) = parse(json)
        {
            self.back_up(name, json);
            return Ok(Some(value));
        }
        let mut backup = None;
        for path in self.backups(name)?.iter().rev() {
            backup = read(path, deadline)?.and_then(|json| parse(&json));
            if backup.is_some() {
                break;
            }
        }
        if json.is_some() {
            patiently(deadline, || self.set_aside(name))
                .map_err(|error| unreadable(&self.path(name), error))?;
        }
        if json.is_some() || backup.is_some() {
            damaged.push(Damaged::new(name, backup.is_some()));
        }
        Ok(backup)
    }

    /// 沒有備份的檔案：不能用時從預設值開始，原檔留著。
    fn load<T: Default + DeserializeOwned>(
        &mut self,
        name: &'static str,
        deadline: Instant,
        damaged: &mut Vec<Damaged>,
    ) -> T {
        let value = match read(&self.path(name), deadline) {
            Ok(None) => return T::default(),
            Ok(Some(json)) => parse(&json),
            Err(_) => None,
        };
        value.unwrap_or_else(|| {
            if self.set_aside(name).is_err() {
                self.unread.insert(name);
            }
            damaged.push(Damaged::new(name, false));
            T::default()
        })
    }

    /// 改名保留，之後還能手動救回。
    fn set_aside(&self, name: &str) -> io::Result<()> {
        let kept = self
            .dir
            .join(format!("{name}.damaged-{}.json", self.opened));
        match fs::rename(self.path(name), kept) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    fn older_layouts(&self) -> Vec<Layout> {
        let backups = self.backups(LAYOUT).unwrap_or_default().into_iter();
        let layouts = backups.filter_map(|path| parse::<LayoutOnDisk>(&fs::read(path).ok()?));
        layouts.map(|file| file.layout).collect()
    }

    /// 由舊到新。
    fn backups(&self, name: &str) -> io::Result<Vec<PathBuf>> {
        let prefix = format!("{name}.");
        let dir = self.dir.join("backups");
        let mut backups: Vec<(u64, PathBuf)> = Vec::new();
        let failed = |error| unreadable(&dir, error);
        for entry in fs::read_dir(&dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let file = entry.file_name();
            let time = file.to_str().and_then(|file| {
                let time = file.strip_prefix(&prefix)?.strip_suffix(".json")?;
                time.parse().ok()
            });
            backups.extend(time.map(|time| (time, entry.path())));
        }
        backups.sort();
        Ok(backups.into_iter().map(|(_, path)| path).collect())
    }

    /// 每次開啟時備份能正確讀取的檔案，內容沒變就不重複。備份失敗不影響使用。
    fn back_up(&self, name: &str, json: &[u8]) {
        let Ok(mut backups) = self.backups(name) else {
            return;
        };
        let is_same = |path: &PathBuf| fs::read(path).is_ok_and(|old| old == json);
        if backups.last().is_some_and(is_same) {
            return;
        }
        let path = self
            .dir
            .join(format!("backups/{name}.{}.json", self.opened));
        if fs::write(&path, json).is_ok() {
            backups.push(path);
        }
        if backups.len() <= MAX_BACKUPS {
            return;
        }
        // 格式改變前的最後一份一直留著，換回舊版的程式時才有內容可以用
        let current = version(json);
        let is_older = |path: &&PathBuf| fs::read(path).is_ok_and(|old| version(&old) < current);
        let original = backups.iter().rev().find(is_older);
        for old in backups.iter().rev().skip(MAX_BACKUPS) {
            if Some(old) != original {
                let _ = fs::remove_file(old);
            }
        }
    }
}

impl Damaged {
    fn new(name: &str, restored: bool) -> Self {
        Self {
            file: format!("{name}.json"),
            restored,
        }
    }

    fn is(&self, name: &str) -> bool {
        self.file.strip_suffix(".json") == Some(name)
    }
}

/// 檔案不存在時是 `None`；讀不到和不存在不同，不能當成沒有。
fn read(path: &Path, deadline: Instant) -> io::Result<Option<Vec<u8>>> {
    match patiently(deadline, || fs::read(path)) {
        Ok(json) => Ok(Some(json)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unreadable(path, error)),
    }
}

/// 除了檔案不存在，其他錯誤都可能是暫時的，到期限前反覆再試。
fn patiently<T>(deadline: Instant, mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop {
        match work() {
            Err(error) if error.kind() != ErrorKind::NotFound && Instant::now() < deadline => {
                thread::sleep(RETRY);
            }
            result => return result,
        }
    }
}

fn unreadable(path: &Path, error: io::Error) -> io::Error {
    let path = path.to_owned();
    io::Error::other(Unreadable { path, error })
}

/// 內容不正確，或由更新的版本寫入時是 `None`。
fn parse<T: DeserializeOwned>(json: &[u8]) -> Option<T> {
    if version(json)? > VERSION {
        return None;
    }
    serde_json::from_slice(json).ok()
}

fn version(json: &[u8]) -> Option<u64> {
    #[derive(Deserialize)]
    struct Version {
        version: u64,
    }
    let Version { version } = serde_json::from_slice(json).ok()?;
    Some(version)
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use sf_core::Id;
    use sf_protocol::{Db, Group, Label, Master};

    use super::*;

    impl Storage {
        fn save_layout(&mut self, layout: &Layout) -> io::Result<()> {
            self.write(&Content::layout(layout)?)
        }

        fn save_settings(&mut self, settings: &SettingsFile) -> io::Result<()> {
            self.write(&Content::settings(settings)?)
        }

        fn save_session(
            &mut self,
            session: &SessionFile,
            listed: &Progress,
            window: Option<WindowPlace>,
            views: &SavedViews,
        ) -> io::Result<()> {
            self.write(&Content::session(0, session, listed, window, views)?)
        }
    }

    fn folder(test: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/tmp/storage")
            .join(test);
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// 只有一個群組的版面，總音量是 `db`。
    fn layout(db: f64) -> Layout {
        let mut layout = Layout {
            group_order: vec!["g1".to_owned()],
            next_id: 1,
            ..Layout::default()
        };
        let group = serde_json::from_value(serde_json::json!({
            "plugin": "test.a", "name": null, "hidden": null, "order": ["g1"],
            "look": {}, "slot": null, "level": { "db": db },
            "last": Group { name: Label::from("喇叭"), master: Some(Master::Host), ..Group::default() },
        }));
        layout.groups.insert(Id::from("g1"), group.unwrap());
        layout
    }

    fn master(loaded: &Loaded) -> Option<Db> {
        loaded.files.layout.groups.get("g1")?.level.db
    }

    #[test]
    fn 存檔後重新開啟_版面與還原紀錄不變() {
        let dir = folder("reopen");
        let (mut storage, first) = Storage::open(&dir, 1).unwrap();
        assert!(first.is_new);
        let mut session = SessionFile::default();
        session.core.restore = serde_json::from_value(serde_json::json!([
            { "item": "test.a/x:y/1", "wrote": [true, "-inf"], "original": false },
        ]))
        .unwrap();
        storage.save_layout(&layout(-3.5)).unwrap();
        storage.save_settings(&SettingsFile::default()).unwrap();
        let mut listed = Progress::default();
        listed.finish("test.a", [("speaker".to_owned(), "mic".to_owned())]);
        let window = WindowPlace {
            left: -1200,
            top: 40,
            right: -20,
            bottom: 840,
            maximized: true,
        };
        storage
            .save_session(&session, &listed, Some(window), &SavedViews::default())
            .unwrap();

        let (_, loaded) = Storage::open(&dir, 2).unwrap();
        assert!(!loaded.is_new);
        assert_eq!(loaded.files.layout, layout(-3.5));
        assert_eq!(loaded.files.session, session);
        assert_eq!(loaded.listing, listed);
        assert_eq!(loaded.window, Some(window));
        assert_eq!(loaded.damaged, []);

        assert!(!loaded.is_converted);

        // 只剩版面不見時，路由要重新查
        fs::remove_file(dir.join("layout.json")).unwrap();
        let (_, loaded) = Storage::open(&dir, 3).unwrap();
        assert_eq!(loaded.listing, Progress::default());
    }

    const HIDDEN: &str = r#"{"version":1,"settings":{"startHidden":true}}"#;

    #[test]
    fn 設定檔損壞_當作沒有要隱藏_內容照樣用備份恢復() {
        let dir = folder("hidden-damaged");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, HIDDEN).unwrap();
        let _ = Storage::open(&dir, 1).unwrap();
        assert!(starts_hidden(&dir));

        fs::write(&path, &HIDDEN[..HIDDEN.len() - 1]).unwrap();
        assert!(!starts_hidden(&dir));
        let (_, loaded) = Storage::open(&dir, 2).unwrap();
        assert!(loaded.damaged[0].restored);
        assert!(loaded.files.settings.settings.start_hidden);
    }

    #[test]
    fn 沒有設定檔_讀不到或沒有這個欄位_當作沒有要隱藏() {
        let dir = folder("hidden-unknown");
        fs::create_dir_all(&dir).unwrap();
        assert!(!starts_hidden(&dir));

        let path = dir.join("settings.json");
        fs::write(&path, HIDDEN).unwrap();
        let held = occupy(&path);
        assert!(!starts_hidden(&dir));
        drop(held);

        let old = r#"{"version":1,"settings":{"startWithWindows":true}}"#;
        fs::write(&path, old).unwrap();
        assert!(!starts_hidden(&dir));
    }

    /// `faders` 是「來源>群組」。
    fn routed(groups: &[&str], faders: &[&str]) -> Layout {
        let mut layout = Layout::default();
        for id in groups {
            let mut group = self::layout(0.0).groups.remove("g1").unwrap();
            group.last.id = (*id).to_owned();
            layout.groups.insert(format!("g-{id}"), group);
        }
        for id in faders {
            let (source, group) = id.split_once('>').unwrap();
            let fader = serde_json::from_value(serde_json::json!({
                "plugin": "test.a", "group": format!("g-{group}"), "look": {}, "tint": "",
                "hidden": null, "slot": null, "guarded": false, "level": {},
                "origin": { "type": "routes", "routes": [{ "source": source, "name": source, "fader": null }] },
            }));
            layout.faders.insert((*id).to_owned(), fader.unwrap());
        }
        layout.next_id = (groups.len() + faders.len()) as u64;
        layout
    }

    /// 舊版的紀錄：每個群組和每個來源都查過。
    fn mistaken_session(groups: &[&str], sources: &[&str]) -> String {
        let asked: BTreeMap<_, _> = groups.iter().map(|group| (group, sources)).collect();
        serde_json::json!({
            "version": 1, "core": SessionFile::default().core, "undo": [],
            "listed": { "found": [], "asked": { "test.a": asked } },
        })
        .to_string()
    }

    /// 仍算查過的組合，寫成「來源>群組」。
    fn asked(listing: &Progress) -> Vec<String> {
        let listing = serde_json::to_value(listing).unwrap();
        let groups = listing["asked"]["test.a"].as_object().unwrap();
        let pairs = groups.iter().flat_map(|(group, sources)| {
            let sources = sources.as_array().unwrap().iter();
            sources.map(move |source| format!("{}>{group}", source.as_str().unwrap()))
        });
        pairs.collect()
    }

    #[test]
    fn 舊版把停止的裝置記成查過_重查沒有推桿的群組與來源() {
        let dir = folder("mistaken");
        let groups = ["dac", "screen"];
        let (mut storage, _) = Storage::open(&dir, 1).unwrap();
        storage
            .save_layout(&routed(&groups, &["game>dac", "music>dac"]))
            .unwrap();
        let session = mistaken_session(&groups, &["game", "mic", "music"]);
        fs::write(dir.join("session.json"), session).unwrap();

        let (mut storage, loaded) = Storage::open(&dir, 2).unwrap();
        assert!(loaded.is_converted);
        assert_eq!(asked(&loaded.listing), ["game>dac", "music>dac"]);

        // 轉換過就不再轉換
        storage
            .save_session(
                &SessionFile::default(),
                &loaded.listing,
                None,
                &SavedViews::default(),
            )
            .unwrap();
        let (_, again) = Storage::open(&dir, 3).unwrap();
        assert!(!again.is_converted);
        assert_eq!(again.listing, loaded.listing);
    }

    #[test]
    fn 舊版的紀錄_使用者刪除過的推桿不重查() {
        let dir = folder("mistaken-removed");
        let groups = ["dac", "phone", "screen"];
        // 上次開啟時 phone 還有推桿，之後全部刪除；麥克風唯一的推桿還沒備份就刪除
        let (mut storage, _) = Storage::open(&dir, 1).unwrap();
        let before = routed(&groups, &["music>dac", "music>phone"]);
        storage.save_layout(&before).unwrap();
        let (mut storage, _) = Storage::open(&dir, 2).unwrap();
        let mut layout = routed(&groups, &["music>dac"]);
        layout.next_id = before.next_id + 1;
        storage.save_layout(&layout).unwrap();
        let session = mistaken_session(&groups, &["mic", "music"]);
        fs::write(dir.join("session.json"), session).unwrap();

        let (_, loaded) = Storage::open(&dir, 3).unwrap();
        assert_eq!(
            asked(&loaded.listing),
            ["mic>dac", "music>dac", "music>phone"]
        );
    }

    #[test]
    fn 版面檔案損壞_用最近的備份並保留原檔() {
        let dir = folder("damaged");
        let (mut storage, _) = Storage::open(&dir, 1).unwrap();
        storage.save_layout(&layout(-1.0)).unwrap();
        let (mut storage, _) = Storage::open(&dir, 2).unwrap();
        storage.save_layout(&layout(-2.0)).unwrap();
        let (_, _) = Storage::open(&dir, 3).unwrap();
        fs::write(dir.join("layout.json"), b"{\"version\":1,\"groups\":").unwrap();

        let (_, loaded) = Storage::open(&dir, 4).unwrap();
        assert_eq!(master(&loaded), Some(Db(-2.0)));
        assert_eq!(
            loaded.damaged,
            [Damaged {
                file: "layout.json".to_owned(),
                restored: true,
            }]
        );
        assert!(dir.join("layout.damaged-4.json").exists());
    }

    /// 像防毒或備份軟體正在讀取，別的程式不能開啟。
    fn occupy(path: &Path) -> File {
        let mut options = fs::OpenOptions::new();
        options.read(true).share_mode(0).open(path).unwrap()
    }

    #[test]
    fn 用備份恢復後什麼都不改_再次開啟仍是備份的內容() {
        let dir = folder("restored");
        let (mut storage, _) = Storage::open(&dir, 1).unwrap();
        let mut settings = SettingsFile::default();
        settings.settings.accent = "#ff0000".to_owned();
        storage.save_settings(&settings).unwrap();
        let _ = Storage::open(&dir, 2).unwrap();
        fs::write(dir.join("settings.json"), b"{").unwrap();
        for time in [3, 4] {
            let (_, loaded) = Storage::open(&dir, time).unwrap();
            assert_eq!(loaded.files.settings.settings.accent, "#ff0000");
            assert!(!loaded.is_new);
        }
    }

    #[test]
    fn 版面一直被占用_不開啟也不更動檔案() {
        let dir = folder("occupied");
        let (mut storage, _) = Storage::open(&dir, 1).unwrap();
        storage.save_layout(&layout(-1.0)).unwrap();
        let (mut storage, _) = Storage::open(&dir, 2).unwrap();
        storage.save_layout(&layout(-2.0)).unwrap();
        let held = occupy(&dir.join("layout.json"));
        assert!(Storage::open_within(&dir, 3, Duration::ZERO).is_err());
        drop(held);
        let (_, loaded) = Storage::open(&dir, 4).unwrap();
        assert_eq!(master(&loaded), Some(Db(-2.0)));
        assert_eq!(loaded.damaged, []);
    }

    #[test]
    fn 版面只被占用一下_放開後正常開啟() {
        let dir = folder("occupied-briefly");
        let (mut storage, _) = Storage::open(&dir, 1).unwrap();
        storage.save_layout(&layout(-1.0)).unwrap();
        let held = occupy(&dir.join("layout.json"));
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        let (_, loaded) = Storage::open(&dir, 2).unwrap();
        assert_eq!(master(&loaded), Some(Db(-1.0)));
        assert_eq!(loaded.damaged, []);
        release.join().unwrap();
    }

    #[test]
    fn 還原紀錄被占用_照常開啟而且不覆蓋原檔() {
        const OLD: &[u8] = b"{\"version\":1,\"undo\":[]}";
        let dir = folder("occupied-session");
        let _ = Storage::open(&dir, 1).unwrap();
        let path = dir.join("session.json");
        fs::write(&path, OLD).unwrap();
        let held = occupy(&path);
        let (mut storage, _) = Storage::open_within(&dir, 2, Duration::ZERO).unwrap();
        let mut save = || {
            let (session, listed) = (SessionFile::default(), Progress::default());
            storage.save_session(&session, &listed, None, &SavedViews::default())
        };
        assert!(save().is_err());
        drop(held);
        save().unwrap();
        assert_eq!(fs::read(dir.join("session.damaged-2.json")).unwrap(), OLD);
    }

    #[test]
    fn 由更新的版本寫入_不使用也不覆蓋() {
        let dir = folder("newer");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.json"), b"{\"version\":3}").unwrap();

        let (_, loaded) = Storage::open(&dir, 5).unwrap();
        assert!(!loaded.damaged[0].restored);
        let kept = fs::read(dir.join("settings.damaged-5.json")).unwrap();
        assert_eq!(kept, b"{\"version\":3}");
    }

    #[test]
    fn 舊格式的設定_只轉換一次_轉換前的檔案一直保留() {
        const OLD: &str =
            r##"{"version":1,"settings":{"knob":"line","accent":"#ff0000"},"plugins":[]}"##;
        let dir = folder("converted");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.json"), OLD).unwrap();
        let (mut storage, loaded) = Storage::open(&dir, 1).unwrap();
        assert_eq!(loaded.unsaved, [sf_api::File::Settings]);
        assert_eq!(loaded.damaged, []);
        let mut settings = loaded.files.settings;
        settings.version = SettingsFile::VERSION;
        storage.save_settings(&settings).unwrap();

        for time in 2..=9 {
            let (mut storage, loaded) = Storage::open(&dir, time).unwrap();
            assert_eq!(loaded.unsaved, [], "{time}");
            assert_eq!(loaded.files.settings, settings);
            settings.settings.step = time as f64 / 2.0;
            storage.save_settings(&settings).unwrap();
        }
        let kept = fs::read_to_string(dir.join("backups/settings.1.json")).unwrap();
        assert_eq!(kept, OLD);
        assert_eq!(fs::read_dir(dir.join("backups")).unwrap().count(), 6);
    }

    #[test]
    fn 反覆開啟並修改_只保留最近五份備份() {
        let dir = folder("backups");
        for time in 1..=8 {
            let (mut storage, _) = Storage::open(&dir, time).unwrap();
            storage.save_layout(&layout(-(time as f64))).unwrap();
        }
        let mut names: Vec<_> = fs::read_dir(dir.join("backups"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        // 第 n 次開啟時備份的是第 n-1 次的內容
        assert_eq!(names, [4, 5, 6, 7, 8].map(|n| format!("layout.{n}.json")));
    }
}
