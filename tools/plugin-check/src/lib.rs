//! 插件檢查工具：用真正的插件管理員執行插件，逐項列出不符合協定的地方。

mod locales;
mod report;
mod rules;
mod session;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sf_host::{End, PluginHost, PluginPackage, RequestError, Timing};
use sf_protocol::{
    Catalog, Configure, Connection, Db, Done, Form, GetIcon, Info, KnownRoute, Label, List,
    Request, RpcError, Run, Value, Watch,
};
use tokio::time::{Instant, sleep};

use locales::Locales;
pub use report::{Outcome, Report};
use rules::Kind;
use session::Session;

/// 用來測試插件怎麼回應不存在的代號。
const UNKNOWN: &str = "sf-plugin-check/unknown";

pub struct Options {
    /// 試著降低音量與靜音再恢復；沒開時只寫回目前的值，不會影響正在使用的軟體
    pub change_values: bool,
    /// 內建插件的要求：四種語言都要齊全
    pub builtin: bool,
    /// 等插件回報的時限
    pub wait: Duration,
    /// 確認插件不再送出電平時，要觀察多久
    pub quiet: Duration,
    pub timing: Timing,
    pub log_dir: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            change_values: false,
            builtin: false,
            wait: Duration::from_secs(3),
            quiet: Duration::from_millis(200),
            timing: Timing {
                // 當掉一次就算不符合，不需要重啟
                max_failures: 1,
                ..Timing::default()
            },
            log_dir: std::env::temp_dir().join("sf-plugin-check"),
        }
    }
}

/// 只檢查檔案：`plugin.json`、執行檔的位置與語言檔。不會執行插件。
pub fn check_files(dir: &Path) -> Report {
    let mut report = Report::default();
    load(dir, &Options::default(), &mut report);
    report
}

fn load(dir: &Path, options: &Options, report: &mut Report) -> Option<(PluginPackage, Locales)> {
    let package = match PluginPackage::load(dir) {
        Ok(package) => package,
        Err(error) => {
            report.add("plugin.json", vec![error.to_string()]);
            return None;
        }
    };
    report.add("plugin.json", Outcome::Passed);

    let default_locale = &package.manifest.locale;
    let locales = match Locales::load(&package.dir, default_locale, options.builtin) {
        Some((locales, mut problems)) => {
            if let Label::Text(name) = &package.manifest.name {
                problems.extend(locales.problem(name));
            }
            report.add("語言檔", problems);
            locales
        }
        None if options.builtin => {
            report.add("語言檔", vec!["沒有 locales 資料夾".to_owned()]);
            Locales::empty()
        }
        None => {
            report.add("語言檔", Outcome::Skipped("沒有 locales 資料夾".to_owned()));
            Locales::empty()
        }
    };
    Some((package, locales))
}

/// 檢查一個插件資料夾。不會執行插件提供的指令，因為可能中斷使用中的聲音。
pub async fn check(dir: &Path, options: &Options) -> Report {
    let mut report = Report::default();
    let Some((package, locales)) = load(dir, options, &mut report) else {
        return report;
    };
    if !package.has_device() {
        report.add("裝置", Outcome::Skipped("插件沒有裝置能力".to_owned()));
        return report;
    }

    let mut host = match PluginHost::new(options.log_dir.clone(), options.timing.clone()) {
        Ok(host) => host,
        Err(error) => {
            report.add("啟動", vec![format!("無法建立紀錄檔資料夾：{error}")]);
            return report;
        }
    };
    let id = package.manifest.id.clone();
    let (plugin, events) = host
        .start(package)
        .expect("剛建立的插件管理員裡沒有其他插件");
    let mut session = Session::new(plugin, events, options.wait);

    // 插件管理員有自己的啟動時限，一定會等到其中一種結果
    let _ = session
        .observed
        .wait_for(|observed| observed.running || observed.end.is_some())
        .await;
    if session.observed.borrow().running {
        report.add("啟動與版本交換", Outcome::Passed);
        check_running(&mut session, options, &locales, &mut report).await;
    }
    host.stop(&id).await;
    let _ = session
        .observed
        .wait_for(|observed| observed.end.is_some())
        .await;

    let observed = session.observed.borrow();
    let ending = match &observed.end {
        Some(End::Stopped { forced: false }) => vec![],
        Some(End::Stopped { forced: true }) => {
            vec!["收到 shutdown 後沒有在時限內結束".to_owned()]
        }
        Some(End::Incompatible { protocol }) => vec![format!(
            "插件使用協定 {protocol}，和目前的 {} 不相容",
            sf_protocol::PROTOCOL_VERSION
        )],
        Some(End::GaveUp(failure)) => vec![failure.to_string()],
        None => vec!["沒有取得結束的原因".to_owned()],
    };
    let name = if observed.running {
        "正常結束"
    } else {
        "啟動與版本交換"
    };
    report.add("訊息格式", observed.skipped.clone());
    report.add(name, ending);
    report
}

async fn check_running(
    session: &mut Session,
    options: &Options,
    locales: &Locales,
    report: &mut Report,
) {
    // SoundFader 一定先送出設定，插件可能等到這時才連線。沒有設定頁的插件可以不認得這個方法
    let configured = session.plugin.request(&Configure::default()).await;

    let has_status = session
        .wait_until(|observed| observed.status.is_some())
        .await;
    let status = if has_status {
        vec![]
    } else {
        vec!["initialize 之後沒有主動送出 status".to_owned()]
    };
    report.add("連線狀態", status);

    let mut catalog = match found_catalog(session, options.wait).await {
        Ok(catalog) => catalog,
        Err(error) => {
            report.add("清單", vec![format!("list：{error}")]);
            return;
        }
    };
    report.add("清單", rules::catalog_problems(&catalog));
    report.add("圖示", check_icons(session, &catalog).await);

    let outcome = match check_route(session, &catalog).await {
        Ok(Some(with_route)) => {
            catalog = with_route;
            rules::catalog_problems(&catalog).into()
        }
        Ok(None) => Outcome::Skipped("沒有可以接到群組的來源".to_owned()),
        Err(problem) => vec![problem].into(),
    };
    report.add("路由", outcome);
    let missing = rules::unlinked(&catalog);

    let connected = session
        .observed
        .borrow()
        .status
        .as_ref()
        .is_some_and(|status| status.connection == Connection::Connected);
    if connected {
        report.add("回報目前的值", check_watch(session, &catalog).await);
        report.add(
            "取消後停止電平",
            check_unwatch(session, options.quiet).await,
        );
        report.add("設定後回報", check_set(session, &catalog).await);
        if options.change_values {
            report.add("改變並恢復", check_change(session, &catalog).await);
            report.add("不擅自建立路由", check_no_create(session, &missing).await);
        } else {
            let reason = "會改變軟體的設定，要加上 --change-values";
            report.add("改變並恢復", Outcome::Skipped(reason.to_owned()));
        }
    } else {
        let reason = "插件沒有連上軟體，請開啟軟體後再檢查";
        report.add("回報與設定", Outcome::Skipped(reason.to_owned()));
    }
    report.add("不認得的要求", check_unknown(session).await);

    let observed = session.observed.borrow();
    let outcome = if observed.info == Info::default() && observed.form == Form::default() {
        Outcome::Skipped("插件沒有提供資訊與設定".to_owned())
    } else {
        let mut problems = rules::form_problems(&observed.form);
        if let Err(error) = configured
            && observed.form != Form::default()
        {
            problems.push(format!("不接受空的設定，應該使用預設值：{error}"));
        }
        problems.into()
    };
    report.add("設定頁", outcome);
    let notices = observed.notices.values();
    let outcome = if observed.notices.is_empty() {
        Outcome::Skipped("檢查期間沒有出現提醒".to_owned())
    } else {
        let problems = notices
            .clone()
            .flat_map(|notice| rules::notice_problems(notice, &catalog));
        problems.collect::<Vec<_>>().into()
    };
    report.add("提醒", outcome);
    let choices = observed.choices.iter();
    let outcome = if observed.choices.is_empty() {
        Outcome::Skipped("檢查期間沒有回報項目的狀態".to_owned())
    } else {
        let problems = choices
            .clone()
            .flat_map(|choice| rules::choice_problems(choice, &catalog));
        problems.collect::<Vec<_>>().into()
    };
    report.add("項目的狀態", outcome);
    let texts = rules::catalog_texts(&catalog)
        .into_iter()
        .chain(notices.flat_map(rules::notice_texts))
        .chain(choices.flat_map(rules::choice_texts))
        .chain(rules::page_texts(&observed.info, &observed.form))
        .chain(&observed.texts);
    let problems: BTreeSet<String> = texts.filter_map(|text| locales.problem(text)).collect();
    report.add("文字代號", Vec::from_iter(problems));
}

/// 等插件找完接通的路由；一直沒找完時用當時的清單。
async fn found_catalog(session: &Session, wait: Duration) -> Result<Catalog, RequestError> {
    let started = Instant::now();
    loop {
        let catalog = session.plugin.request(&List::default()).await?;
        if !catalog.searching || started.elapsed() >= wait {
            return Ok(catalog);
        }
        sleep(Duration::from_millis(100)).await;
    }
}

async fn check_icons(session: &Session, catalog: &Catalog) -> Outcome {
    let groups = catalog
        .groups
        .iter()
        .filter_map(|group| group.icon.as_ref());
    let sources = catalog
        .sources
        .iter()
        .filter_map(|source| source.icon.as_ref());
    let options = catalog
        .options
        .iter()
        .filter_map(|option| option.icon.as_ref());
    let icons: BTreeSet<&String> = groups.chain(sources).chain(options).collect();
    if icons.is_empty() {
        return Outcome::Skipped("插件沒有圖示".to_owned());
    }
    let mut problems = Vec::new();
    for id in icons {
        let problem = match session.plugin.request(&GetIcon { id: id.clone() }).await {
            Ok(icon) => icon.decode().err(),
            Err(error) => Some(error.to_string()),
        };
        problems.extend(problem.map(|problem| format!("圖示「{id}」：{problem}")));
    }
    problems.into()
}

/// 問一條路由目前的狀態，回傳包含它的清單。
async fn check_route(session: &Session, catalog: &Catalog) -> Result<Option<Catalog>, String> {
    let mut sources = catalog.sources.iter();
    let Some(source) = sources.find(|source| source.routable) else {
        return Ok(None);
    };
    let mut groups = catalog.groups.iter();
    let group = groups
        .find(|group| group.routable)
        .ok_or("有可以接的來源，但沒有可以接收來源的群組")?;
    let route = KnownRoute {
        group: group.id.clone(),
        source: source.id.clone(),
    };
    let request = List { known: vec![route] };
    let list = async || {
        let answer = session.plugin.request(&request).await;
        let catalog = answer.map_err(|error| format!("list：{error}"))?;
        let mut faders = catalog.faders.iter();
        let fader = faders
            .find(|fader| fader.group == group.id && fader.source.as_ref() == Some(&source.id));
        let id = fader.map(|fader| fader.id.clone()).ok_or_else(|| {
            format!(
                "known 問了「{}」接到「{}」，但清單沒有這支推桿",
                source.id, group.id
            )
        })?;
        Ok::<_, String>((id, catalog))
    };
    let (first, _) = list().await?;
    let (second, catalog) = list().await?;
    if first != second {
        return Err("同樣的路由，兩次 list 的推桿代號不同".to_owned());
    }
    Ok(Some(catalog))
}

async fn check_watch(session: &mut Session, catalog: &Catalog) -> Vec<String> {
    let kinds = rules::kinds(catalog);
    let absent = rules::absent(catalog);
    let items: Vec<String> = kinds
        .keys()
        .filter(|id| !absent.contains(id.as_str()))
        .cloned()
        .collect();
    let meters: Vec<String> = rules::meters(catalog)
        .into_iter()
        .map(String::from)
        .collect();
    let watch = Watch {
        items: items.clone(),
        meters: meters.clone(),
    };
    if let Err(error) = session.plugin.request(&watch).await {
        return vec![format!("watch：{error}")];
    }
    session
        .wait_until(|observed| {
            items.iter().all(|id| observed.values.contains_key(id))
                && meters.iter().all(|id| observed.meters.contains_key(id))
        })
        .await;

    let observed = session.observed.borrow();
    let mut problems = Vec::new();
    for id in &items {
        match observed.value(id) {
            None => problems.push(format!("沒有回報「{id}」目前的值")),
            Some(value) if !kinds[id].accepts(value) => {
                problems.push(format!("「{id}」回報了不符合類型的值 {value:?}"));
            }
            Some(_) => {}
        }
    }
    for id in &meters {
        if !observed.meters.contains_key(id) {
            problems.push(format!("沒有回報「{id}」的電平"));
        }
    }
    problems
}

async fn check_unwatch(session: &mut Session, quiet: Duration) -> Vec<String> {
    if let Err(error) = session.plugin.request(&Watch::default()).await {
        return vec![format!("watch：{error}")];
    }
    // 取消前送出的電平可能還在路上，先等它們到齊
    sleep(quiet).await;
    let before = session.observed.borrow().meter_messages;
    sleep(quiet).await;
    if session.observed.borrow().meter_messages == before {
        vec![]
    } else {
        vec!["watch 清空後仍持續送出電平".to_owned()]
    }
}

/// 把每個項目設成目前的值，不會改變軟體，但插件仍要回報。
async fn check_set(session: &mut Session, catalog: &Catalog) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, _) in rules::settable(catalog) {
        let current = session.observed.borrow().value(id).cloned();
        if let Some(current) = current {
            problems.extend(session.set(id, &current).await.err());
        }
    }
    problems
}

/// 只降低音量或靜音，不會突然發出更大的聲音；開關與選項可能有其他影響，所以不動。
async fn check_change(session: &mut Session, catalog: &Catalog) -> Outcome {
    let mut problems = Vec::new();
    let mut changed = false;
    for (id, kind) in rules::settable(catalog) {
        let current = session.observed.borrow().value(id).cloned();
        let target = match (kind, &current) {
            (Kind::Volume(range), Some(Value::Level(level))) if level.0 - 6.0 >= range.min.0 => {
                Value::Level(Db(level.0 - 6.0))
            }
            (Kind::Mute, Some(Value::Switch(false))) => Value::Switch(true),
            _ => continue,
        };
        let Some(current) = current else { continue };
        // -inf 減 6 還是 -inf，等於沒有改變
        if target == current {
            continue;
        }
        changed = true;
        problems.extend(session.set(id, &target).await.err());
        if let Err(problem) = session.set(id, &current).await {
            problems.push(format!("沒有恢復原本的值，{problem}"));
        }
    }
    if changed {
        problems.into()
    } else {
        Outcome::Skipped("沒有可以降低的音量，也沒有可以開啟的靜音".to_owned())
    }
}

async fn check_no_create(session: &mut Session, missing: &[String]) -> Outcome {
    let Some(id) = missing.first() else {
        return Outcome::Skipped("沒有還沒建立的路由".to_owned());
    };
    // 就算插件做錯了，也只會建立一條沒有聲音的路由
    match refuses(session, id).await {
        true => Outcome::Passed,
        false => vec![format!("「{id}」還不存在，沒有 create 時應該回答原因")].into(),
    }
}

/// 沒有 `create` 時，插件是否說明不存在的項目不能設定。
async fn refuses(session: &mut Session, id: &str) -> bool {
    let answer = session.ask(id, &Value::Level(Db::SILENCE)).await;
    answer.is_ok_and(|answer| answer.reason.is_some())
}

#[derive(Serialize, Deserialize)]
struct UnknownMethod {}

impl Request for UnknownMethod {
    const METHOD: &'static str = UNKNOWN;
    type Result = Done;
}

async fn check_unknown(session: &mut Session) -> Vec<String> {
    let mut problems = Vec::new();
    let method = session.plugin.request(&UnknownMethod {}).await;
    if !matches!(
        method,
        Err(RequestError::Rejected(RpcError {
            code: RpcError::METHOD_NOT_FOUND,
            ..
        }))
    ) {
        problems.push("不認得的方法要回覆錯誤 -32601".to_owned());
    }
    let command = Run {
        command: UNKNOWN.to_owned(),
        ..Run::default()
    };
    if !matches!(
        session.plugin.request(&command).await,
        Err(RequestError::Rejected(_))
    ) {
        problems.push("執行不存在的指令要回覆錯誤".to_owned());
    }
    if !refuses(session, UNKNOWN).await {
        problems.push("設定不存在的項目要回答原因".to_owned());
    }
    problems
}
