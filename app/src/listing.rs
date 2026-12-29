//! 來源或群組第一次出現時，找出已經接通的「來源 → 群組」。
//!
//! 插件的清單只有來源與群組，不會列出路由，所以要用 `resolve` 逐一詢問。
//! `resolve` 只查詢，不會建立路由，也不會改變軟體。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sf_core::{Key, Layout, RouteSpec};
use sf_protocol::{Availability, Catalog, ChannelPair, Fader, Resolve, Resolved};

/// 來源的相鄰兩個聲道算一支推桿，通常是左右聲道。
const STEREO: usize = 2;

/// 已經接通的一支推桿，要加到插件的哪個群組。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// 插件自己的群組代號
    pub group: String,
    pub route: RouteSpec,
}

/// 一個群組與一個來源，都是插件自己的代號。
pub type Pair = (String, String);

/// 每一輪要送出的查詢。先查每個來源的前兩個聲道，常用的推桿才會先出現。
pub type Rounds = Vec<Vec<Resolve>>;

/// 沒有找到路由的查詢。
#[derive(Debug, Default)]
pub struct Unconnected {
    pub rounds: Rounds,
    /// 裝置不在，還不能確定有沒有接通的組合
    pub absent: BTreeSet<Pair>,
}

/// 查過哪些組合，存在 `session.json`。
///
/// 每個組合只查一次，使用者刪除的推桿才不會在裝置重新上線時又出現。只記群組或只記來源都不夠：
/// 群組第一次上線時，某個來源可能剛好離線。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// 插件 → 群組 → 來源
    asked: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
    /// 還沒查完的組合裡，已經加到版面的推桿；重新查詢時略過
    found: Vec<Found>,
    /// 使用者選了「先不建立」的插件，不再自動列出
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    declined: BTreeSet<String>,
}

impl Progress {
    /// 清單裡還沒查過的組合，以及要送出的查詢。
    pub fn pending(&self, plugin: &str, catalog: &Catalog) -> (Vec<Pair>, Rounds) {
        if self.declined.contains(plugin) {
            return Default::default();
        }
        let asked = self.asked.get(plugin);
        let is_new = |group: &str, source: &str| {
            let sources = asked.and_then(|groups| groups.get(group));
            !sources.is_some_and(|sources| sources.contains(source))
        };
        let mut pairs = Vec::new();
        let mut rounds = Rounds::new();
        for source in &catalog.sources {
            for group in &catalog.groups {
                // 沒有聲道就不會有路由；裝置不在時查不到，等它回來再查
                let is_silent = source.channels.is_empty()
                    || group.channels.is_empty()
                    || group.availability == Availability::Absent;
                if is_silent || !is_new(&group.id, &source.id) {
                    continue;
                }
                pairs.push((group.id.clone(), source.id.clone()));
                for (round, from) in source.channels.chunks(STEREO).enumerate() {
                    let channels = from.iter().flat_map(|from| {
                        group.channels.iter().map(|to| ChannelPair {
                            from: from.id.clone(),
                            to: to.id.clone(),
                        })
                    });
                    let request = Resolve {
                        source: source.id.clone(),
                        group: group.id.clone(),
                        channels: channels.collect(),
                    };
                    if rounds.len() <= round {
                        rounds.push(Vec::new());
                    }
                    if !self.has_found(plugin, &request) {
                        rounds[round].push(request);
                    }
                }
            }
        }
        (pairs, rounds)
    }

    fn has_found(&self, plugin: &str, request: &Resolve) -> bool {
        self.found.iter().any(|found| {
            found.group == request.group
                && found.route.source == Key::new(plugin, &request.source)
                && found
                    .route
                    .channels
                    .iter()
                    .any(|pair| request.channels.contains(pair))
        })
    }

    pub fn decline(&mut self, plugin: String) {
        self.declined.insert(plugin);
    }

    /// 這些推桿已經加到版面。
    pub fn add(&mut self, found: Vec<Found>) {
        self.found.extend(found);
    }

    /// 這些組合全部查完。
    pub fn finish(&mut self, plugin: &str, pairs: impl IntoIterator<Item = Pair>) {
        for (group, source) in pairs {
            self.found.retain(|found| {
                found.group != group || found.route.source != Key::new(plugin, &source)
            });
            let groups = self.asked.entry(plugin.to_owned()).or_default();
            groups.entry(group).or_default().insert(source);
        }
    }

    /// 舊版會把停止的裝置也記成查過，取消這些紀錄，之後才會重新查。
    ///
    /// 群組或來源連一支推桿都沒有，就可能是當時停止了。使用者刪除的推桿不能又出現，
    /// 所以下列情況維持查過：`older` (較舊的版面) 有這支推桿，或是有刪除過東西，
    /// 而且只有來源沒有推桿。刪掉來源唯一的一支很常見，刪掉整個群組的每一支則很少。
    pub fn recheck_empty(&mut self, layout: &Layout, older: &[Layout]) {
        let count =
            layout.groups.len() + layout.faders.len() + layout.pads.len() + layout.scenes.len();
        // 識別碼是連號，沒有刪除過任何東西時，數量就等於最後一個號碼
        let has_removed = layout.next_id != count as u64;
        for (plugin, groups) in &mut self.asked {
            let has = |layout: &Layout, group: Option<&str>, source: Option<&str>| {
                layout.faders.values().any(|fader| {
                    let place = layout.groups.get(&fader.group);
                    let sources = || fader.routes().iter().map(|route| route.source.as_str());
                    fader.plugin == *plugin
                        && group.is_none_or(|id| place.is_some_and(|place| place.last.id == id))
                        && sources().any(|other| source.is_none_or(|source| source == other))
                })
            };
            for (group, sources) in groups {
                let has_faders = has(layout, Some(group), None);
                sources.retain(|source| {
                    has_faders && (has_removed || has(layout, None, Some(source)))
                        || older.iter().any(|old| has(old, Some(group), Some(source)))
                });
            }
        }
    }
}

/// 向插件詢問一條路由。
pub trait Resolver: Sync {
    type Error: Send;

    fn resolve(
        &self,
        request: &Resolve,
    ) -> impl Future<Output = Result<Resolved, Self::Error>> + Send;
}

impl Resolver for sf_host::Plugin {
    type Error = sf_host::RequestError;

    fn resolve(
        &self,
        request: &Resolve,
    ) -> impl Future<Output = Result<Resolved, Self::Error>> + Send {
        self.request(request)
    }
}

/// 每查完一輪就交出找到的推桿。
pub async fn connected_routes<R: Resolver>(
    plugin: &str,
    rounds: Rounds,
    resolver: &R,
    mut found: impl FnMut(Vec<Found>) + Send,
) -> Result<Unconnected, R::Error> {
    let mut unconnected = Unconnected::default();
    for round in rounds {
        let mut routes = Vec::new();
        let mut rest = Vec::new();
        for request in round {
            let Some(channels) = connected_pairs(request.clone(), resolver).await? else {
                unconnected.absent.insert((request.group, request.source));
                continue;
            };
            if channels.is_empty() {
                rest.push(request);
                continue;
            }
            routes.push(Found {
                group: request.group,
                route: RouteSpec {
                    source: Key::new(plugin, request.source),
                    channels,
                },
            });
        }
        if !routes.is_empty() {
            found(routes);
        }
        unconnected.rounds.push(rest);
    }
    Ok(unconnected)
}

/// `request` 的聲道中，已經接通的那些；裝置不在時是 `None`。
async fn connected_pairs<R: Resolver>(
    mut request: Resolve,
    resolver: &R,
) -> Result<Option<Vec<ChannelPair>>, R::Error> {
    let Resolved { fader, missing } = resolver.resolve(&request).await?;
    let pairs = std::mem::take(&mut request.channels);
    let exists = |item: &String| !missing.contains(item);
    if fader.availability == Availability::Absent {
        return Ok(None);
    }
    if !items(&fader).any(exists) {
        return Ok(Some(Vec::new()));
    }
    if missing.is_empty() {
        return Ok(Some(pairs));
    }
    // 協定沒有規定音量項目和聲道的順序，所以先當成相同，再問一次確認
    if fader.volumes.len() == pairs.len() {
        let (guess, volumes): (Vec<_>, Vec<_>) = pairs
            .iter()
            .cloned()
            .zip(&fader.volumes)
            .filter(|(_, volume)| exists(volume))
            .unzip();
        request.channels = guess;
        let check = resolver.resolve(&request).await?;
        if check.missing.is_empty() && check.fader.volumes.iter().eq(volumes) {
            return Ok(Some(request.channels));
        }
    }
    let mut connected = Vec::new();
    for pair in pairs {
        request.channels = vec![pair.clone()];
        if resolver.resolve(&request).await?.missing.is_empty() {
            connected.push(pair);
        }
    }
    Ok(Some(connected))
}

fn items(fader: &Fader) -> impl Iterator<Item = &String> {
    fader.volumes.iter().chain(&fader.mutes)
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use sf_protocol::{Channel, Group, Source};

    use super::*;

    fn channels(count: usize) -> Vec<Channel> {
        (1..=count)
            .map(|number| Channel {
                id: number.to_string(),
                ..Channel::default()
            })
            .collect()
    }

    /// 麥克風是單聲道接到左右兩邊，音樂是左右對左右，另外還用到第 7、8 聲道。
    const CONNECTED: [&str; 7] = [
        "mic1>main1",
        "mic1>main2",
        "music1>main1",
        "music2>main2",
        "music7>phone1",
        "music8>phone2",
        "music7>main1",
    ];

    fn catalog() -> Catalog {
        let source = |id: &str, count| Source {
            id: id.to_owned(),
            channels: channels(count),
            ..Source::default()
        };
        let group = |id: &str| Group {
            id: id.to_owned(),
            channels: channels(2),
            ..Group::default()
        };
        Catalog {
            sources: vec![source("mic", 2), source("music", 8)],
            groups: vec![group("main"), group("phone")],
            ..Catalog::default()
        }
    }

    struct Software {
        reversed: bool,
        asked: AtomicUsize,
    }

    impl Resolver for Software {
        type Error = Infallible;

        async fn resolve(&self, request: &Resolve) -> Result<Resolved, Infallible> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            Ok(answer(request, self.reversed))
        }
    }

    fn answer(request: &Resolve, reversed: bool) -> Resolved {
        let mut volumes: Vec<String> = request
            .channels
            .iter()
            .map(|pair| {
                format!(
                    "{}{}>{}{}",
                    request.source, pair.from, request.group, pair.to
                )
            })
            .collect();
        if reversed {
            volumes.reverse();
        }
        let missing = volumes
            .iter()
            .filter(|id| !CONNECTED.contains(&id.as_str()))
            .cloned()
            .collect();
        Resolved {
            fader: Fader {
                volumes,
                ..Fader::default()
            },
            missing,
        }
    }

    fn run(reversed: bool) -> (Vec<Vec<String>>, usize) {
        let mut rounds = Vec::new();
        let software = Software {
            reversed,
            asked: AtomicUsize::new(0),
        };
        let (_, requests) = Progress::default().pending("test.a", &catalog());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let found = |routes: Vec<Found>| {
            rounds.push(
                routes
                    .into_iter()
                    .map(|found| {
                        let pairs: Vec<String> = found
                            .route
                            .channels
                            .iter()
                            .map(|pair| format!("{}{}", pair.from, pair.to))
                            .collect();
                        let source = found.route.source;
                        format!("{source}>{} {}", found.group, pairs.join(" "))
                    })
                    .collect(),
            );
        };
        let work = connected_routes("test.a", requests, &software, found);
        let Ok(rest) = runtime.block_on(work);
        assert_eq!(rest.rounds.concat().len(), 6);
        (rounds, software.asked.into_inner())
    }

    const EXPECTED: [&[&str]; 2] = [
        &["test.a/mic>main 11 12", "test.a/music>main 11 22"],
        &["test.a/music>main 71", "test.a/music>phone 71 82"],
    ];

    #[test]
    fn 部分聲道已經接通_只列出接通的聲道() {
        let (rounds, asked) = run(false);
        assert_eq!(rounds, EXPECTED);
        // 每組來源與群組問一次，部分接通的再確認一次
        assert_eq!(asked, 14);
    }

    #[test]
    fn 插件回覆的順序和聲道不同_仍列出正確的聲道() {
        assert_eq!(run(true).0, EXPECTED);
    }

    fn pairs(pairs: &[(&str, &str)]) -> Vec<Pair> {
        let owned = |(group, source): &(&str, &str)| ((*group).to_owned(), (*source).to_owned());
        pairs.iter().map(owned).collect()
    }

    /// 只留下指定的群組與來源，其餘的不在線。
    fn online(groups: &[&str], sources: &[&str]) -> Catalog {
        let mut catalog = catalog();
        catalog.groups.retain(|group| groups.contains(&&*group.id));
        catalog
            .sources
            .retain(|source| sources.contains(&&*source.id));
        catalog
    }

    #[test]
    fn 群組上線時舊的來源剛好離線_來源回來後仍查這個組合() {
        let mut progress = Progress::default();
        for (catalog, expected) in [
            (
                online(&["main"], &["mic", "music"]),
                &[("main", "mic"), ("main", "music")][..],
            ),
            (
                online(&["main", "phone"], &["music"]),
                &[("phone", "music")],
            ),
            (catalog(), &[("phone", "mic")]),
            (catalog(), &[]),
        ] {
            let (pending, requests) = progress.pending("test.a", &catalog);
            assert_eq!(pending, pairs(expected));
            assert_eq!(requests.concat().is_empty(), expected.is_empty());
            progress.finish("test.a", pending);
        }
    }

    #[test]
    fn 群組停止但仍在清單中_恢復後才查() {
        let mut stopped = catalog();
        stopped.groups[0].availability = Availability::Absent;
        let mut progress = Progress::default();
        for (catalog, group) in [(stopped, "phone"), (catalog(), "main")] {
            let (pending, _) = progress.pending("test.a", &catalog);
            assert_eq!(pending, pairs(&[(group, "mic"), (group, "music")]));
            progress.finish("test.a", pending);
        }
    }

    /// 清單還沒更新，裝置就停止了。
    #[test]
    fn 查詢時裝置不在_這個組合不算查過() {
        struct Stopped;
        impl Resolver for Stopped {
            type Error = Infallible;

            async fn resolve(&self, request: &Resolve) -> Result<Resolved, Infallible> {
                let mut resolved = answer(request, false);
                if request.group == "phone" {
                    resolved.fader.availability = Availability::Absent;
                    resolved.missing.clear();
                }
                Ok(resolved)
            }
        }
        let (_, rounds) = Progress::default().pending("test.a", &catalog());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut found = Vec::new();
        let work = connected_routes("test.a", rounds, &Stopped, |routes| found.extend(routes));
        let Ok(rest) = runtime.block_on(work);
        assert!(found.iter().all(|found| found.group == "main"));
        assert_eq!(
            Vec::from_iter(rest.absent),
            pairs(&[("phone", "mic"), ("phone", "music")])
        );
    }

    #[test]
    fn 沒查完就中斷_重新查詢時略過已經找到的推桿() {
        let mut progress = Progress::default();
        let channels = [("7", "1"), ("8", "2")].map(|(from, to)| ChannelPair {
            from: from.to_owned(),
            to: to.to_owned(),
        });
        progress.add(vec![Found {
            group: "phone".to_owned(),
            route: RouteSpec {
                source: Key::new("test.a", "music"),
                channels: channels.to_vec(),
            },
        }]);
        let (pending, requests) = progress.pending("test.a", &online(&["phone"], &["music"]));
        assert_eq!(pending, pairs(&[("phone", "music")]));
        let from: Vec<&str> = requests
            .iter()
            .flatten()
            .map(|request| request.channels[0].from.as_str())
            .collect();
        assert_eq!(from, ["1", "3", "5"]);
    }
}
