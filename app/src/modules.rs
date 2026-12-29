//! 插件在畫面裡執行的檔案。讀進記憶體後才提供，所以畫面拿到的一定是檢查過的內容。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sf_protocol::Ability;

/// 網址是 `http://plugin.localhost/<插件識別碼>/<能力>/<編號>`，見 `ui/state/tauri-modules.ts`。
pub const SCHEME: &str = "plugin";

/// 目前開放給畫面的檔案；可以複製到其他執行緒使用。
#[derive(Clone, Default)]
pub struct Modules(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    last: u64,
    /// 網址的路徑對應到內容
    files: BTreeMap<String, Arc<[u8]>>,
}

impl Modules {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 提供新的內容，取代同一種能力先前的。回傳這次的編號。
    pub fn publish(&self, plugin: &str, ability: Ability, content: Vec<u8>) -> u64 {
        let mut state = self.state();
        state.last += 1;
        let load = state.last;
        let folder = folder(plugin, ability);
        state.files.retain(|path, _| !path.starts_with(&folder));
        state
            .files
            .insert(format!("{folder}{load}"), content.into());
        load
    }

    /// 停用後畫面就拿不到。
    pub fn withdraw(&self, plugin: &str) {
        let folder = format!("/{plugin}/");
        self.state()
            .files
            .retain(|path, _| !path.starts_with(&folder));
    }

    /// 有沒有開放這個插件的檔案。
    pub fn offers(&self, plugin: &str) -> bool {
        let folder = format!("/{plugin}/");
        let state = self.state();
        state.files.keys().any(|path| path.starts_with(&folder))
    }

    /// 沒有開放時是 `None`。
    pub fn get(&self, path: &str) -> Option<Arc<[u8]>> {
        self.state().files.get(path).cloned()
    }
}

fn folder(plugin: &str, ability: Ability) -> String {
    let ability = match ability {
        Ability::Device => "device",
        Ability::Layouts => "layouts",
        Ability::Styles => "styles",
        Ability::Widgets => "widgets",
    };
    format!("/{plugin}/{ability}/")
}
