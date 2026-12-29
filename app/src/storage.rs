//! 設定、版面與狀態的存檔：先寫暫存檔再替換，損壞時用最近的備份。

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sf_api::{Files, MessagesFile, SessionFile, SettingsFile};
use sf_core::Layout;

use crate::listing::Progress;

/// 目前的檔案格式。改變格式時加一，並在讀取時轉換舊版。
pub const VERSION: u64 = 1;
const MAX_BACKUPS: usize = 5;

const LAYOUT: &str = "layout";
const SETTINGS: &str = "settings";
const SESSION: &str = "session";
const MESSAGES: &str = "messages";

pub struct Storage {
    dir: PathBuf,
    /// 上次寫入的內容；沒有變化時不必再寫
    written: BTreeMap<&'static str, Vec<u8>>,
}

/// 開啟時讀到的內容。
#[derive(Default)]
pub struct Loaded {
    pub files: Files,
    pub listing: Progress,
    /// `listing` 由舊版的紀錄轉換而來，要馬上存檔，之後才不會再轉換一次
    pub is_converted: bool,
    /// 還沒有設定檔，也就是第一次開啟
    pub is_new: bool,
    pub damaged: Vec<Damaged>,
    pub window: Option<WindowPlace>,
    /// 上次結束時，畫面還在第一次執行這些外部插件的程式
    pub trials: BTreeSet<String>,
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

/// 讀不出來的檔案。原檔已經改名保留。
#[derive(Debug, PartialEq, Eq)]
pub struct Damaged {
    pub file: String,
    /// 用備份恢復；沒有備份時是 false，使用預設值
    pub restored: bool,
}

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
    trials: BTreeSet<String>,
    #[serde(flatten)]
    session: SessionFile,
}

impl Storage {
    /// 讀取所有檔案。`now` 是 UTC 毫秒，用在備份的檔名。
    pub fn open(dir: &Path, now: u64) -> io::Result<(Self, Loaded)> {
        fs::create_dir_all(dir.join("backups"))?;
        let storage = Self {
            dir: dir.to_owned(),
            written: BTreeMap::new(),
        };
        let mut damaged = Vec::new();
        let mut loaded = Loaded {
            is_new: !storage.path(SETTINGS).exists(),
            ..Loaded::default()
        };
        let layout: LayoutOnDisk = storage.load(LAYOUT, true, now, &mut damaged);
        loaded.files.layout = layout.layout;
        loaded.files.settings = storage.load(SETTINGS, true, now, &mut damaged);
        // 設定壞掉的人已經用過，不必從頭設定
        let is_reset = |damaged: &Damaged| damaged.file == "settings.json" && !damaged.restored;
        if damaged.iter().any(is_reset) {
            loaded.files.settings.settings.tour_seen = true;
        }
        // 舊的還原紀錄不能用：軟體之後的值已經不同，所以沒有備份
        let session: SessionOnDisk = storage.load(SESSION, false, now, &mut damaged);
        loaded.files.session = session.session;
        loaded.window = session.window;
        loaded.trials = session.trials;
        // 版面不見或換成較舊的備份後，推桿可能比紀錄少，要重新查
        let is_same_layout = !loaded.files.layout.groups.is_empty()
            && damaged.iter().all(|damaged| damaged.file != "layout.json");
        if is_same_layout {
            loaded.is_converted = session.queried.is_none();
            loaded.listing = session.queried.unwrap_or_else(|| {
                let mut listed = session.listed;
                listed.recheck_empty(&loaded.files.layout, &storage.older_layouts());
                listed
            });
        }
        loaded.files.messages = storage.load(MESSAGES, false, now, &mut damaged);
        loaded.damaged = damaged;
        Ok((storage, loaded))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn save_layout(&mut self, layout: &Layout) -> io::Result<()> {
        #[derive(Serialize)]
        struct Versioned<'a> {
            version: u64,
            #[serde(flatten)]
            layout: &'a Layout,
        }
        let version = VERSION;
        self.save(LAYOUT, &Versioned { version, layout })
    }

    pub fn save_settings(&mut self, settings: &SettingsFile) -> io::Result<()> {
        self.save(SETTINGS, settings)
    }

    pub fn save_messages(&mut self, messages: &MessagesFile) -> io::Result<()> {
        self.save(MESSAGES, messages)
    }

    pub fn save_session(
        &mut self,
        session: &SessionFile,
        listed: &Progress,
        window: Option<WindowPlace>,
        trials: &BTreeSet<String>,
    ) -> io::Result<()> {
        #[derive(Serialize)]
        struct Combined<'a> {
            queried: &'a Progress,
            window: Option<WindowPlace>,
            trials: &'a BTreeSet<String>,
            #[serde(flatten)]
            session: &'a SessionFile,
        }
        self.save(
            SESSION,
            &Combined {
                queried: listed,
                window,
                trials,
                session,
            },
        )
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// 返回時內容已經寫到磁碟，程式或電腦突然關閉也不會遺失。
    fn save(&mut self, name: &'static str, value: &impl Serialize) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(value)?;
        if self.written.get(name) == Some(&json) {
            return Ok(());
        }
        let path = self.path(name);
        let draft = path.with_extension("json.tmp");
        let mut file = File::create(&draft)?;
        file.write_all(&json)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&draft, &path)?;
        self.written.insert(name, json);
        Ok(())
    }

    fn load<T: Default + DeserializeOwned>(
        &self,
        name: &str,
        has_backups: bool,
        now: u64,
        damaged: &mut Vec<Damaged>,
    ) -> T {
        let path = self.path(name);
        let json = match fs::read(&path) {
            Ok(json) => json,
            Err(error) if error.kind() == ErrorKind::NotFound => return T::default(),
            Err(_) => Vec::new(),
        };
        if let Some(value) = parse(&json) {
            if has_backups {
                self.back_up(name, &json, now);
            }
            return value;
        }
        // 留著原檔，之後還能手動救回；改名失敗時也不能因此打不開程式
        let _ = fs::rename(&path, self.dir.join(format!("{name}.damaged-{now}.json")));
        let backup = self
            .backups(name)
            .iter()
            .rev()
            .find_map(|path| parse(&fs::read(path).ok()?));
        damaged.push(Damaged {
            file: format!("{name}.json"),
            restored: backup.is_some(),
        });
        backup.unwrap_or_default()
    }

    fn older_layouts(&self) -> Vec<Layout> {
        let backups = self.backups(LAYOUT).into_iter();
        let layouts = backups.filter_map(|path| parse::<LayoutOnDisk>(&fs::read(path).ok()?));
        layouts.map(|file| file.layout).collect()
    }

    /// 由舊到新。
    fn backups(&self, name: &str) -> Vec<PathBuf> {
        let prefix = format!("{name}.");
        let mut backups: Vec<(u64, PathBuf)> = fs::read_dir(self.dir.join("backups"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let file = entry.file_name().into_string().ok()?;
                let time = file.strip_prefix(&prefix)?.strip_suffix(".json")?;
                Some((time.parse().ok()?, entry.path()))
            })
            .collect();
        backups.sort();
        backups.into_iter().map(|(_, path)| path).collect()
    }

    /// 每次開啟時備份能正確讀取的檔案，內容沒變就不重複。備份失敗不影響使用。
    fn back_up(&self, name: &str, json: &[u8], now: u64) {
        let mut backups = self.backups(name);
        let is_same = |path: &PathBuf| fs::read(path).is_ok_and(|old| old == json);
        if backups.last().is_some_and(is_same) {
            return;
        }
        let path = self.dir.join(format!("backups/{name}.{now}.json"));
        if fs::write(&path, json).is_ok() {
            backups.push(path);
        }
        for old in backups.iter().rev().skip(MAX_BACKUPS) {
            let _ = fs::remove_file(old);
        }
    }
}

/// 內容不正確，或由更新的版本寫入時是 `None`。
fn parse<T: DeserializeOwned>(json: &[u8]) -> Option<T> {
    #[derive(Deserialize)]
    struct Version {
        version: u64,
    }
    let Version { version } = serde_json::from_slice(json).ok()?;
    if version > VERSION {
        return None;
    }
    serde_json::from_slice(json).ok()
}

#[cfg(test)]
mod tests {
    use sf_core::Id;
    use sf_protocol::{Db, Group, Label, Master};

    use super::*;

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
            .save_session(&session, &listed, Some(window), &BTreeSet::new())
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
                &BTreeSet::new(),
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

    #[test]
    fn 由更新的版本寫入_不使用也不覆蓋() {
        let dir = folder("newer");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.json"), b"{\"version\":2}").unwrap();

        let (_, loaded) = Storage::open(&dir, 5).unwrap();
        assert!(!loaded.damaged[0].restored);
        let kept = fs::read(dir.join("settings.damaged-5.json")).unwrap();
        assert_eq!(kept, b"{\"version\":2}");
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
