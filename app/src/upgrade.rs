//! 把第 1 版的版面與還原紀錄轉成目前的格式。只在讀到舊檔時轉換一次，其他程式只認得目前的格式。
//!
//! 只搬動資料：音量與靜音和更新前相同，也不會寫入任何軟體。
//! 同一份舊檔每次轉換的結果都相同，所以轉換到一半中斷時，重新轉換就好。

mod jacks;
mod old;
mod targets;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as Json;
use sf_core::{
    FaderLayout, GroupLayout, Id, Key, Layout, Level, Look, Restore, Scene, SceneValue, Session,
    SourceLayout, Target,
};
use sf_protocol::{Db, Fader, Group, ItemState, Label, Range, Source, Usability};

use jacks::{Point, Span, Splits, Wiring};
use old::{Master, Origin, Part, WhenAbsent};
use targets::{Item, Link, Program, Targets};

/// 程式的推桿在這個插件裡改成每一支的代號都包含裝置。
const PROGRAMS: &str = "soundfader.windows";
/// 由 `SoundFader` 計算的總音量沒有軟體的範圍。
const TOTAL_RANGE: Range = Range {
    min: Db::SILENCE,
    max: Db(sf_core::MAX_DB),
};

/// 轉換的結果。
#[derive(Debug, Default)]
pub struct Upgraded {
    pub layout: Layout,
    pub session: Session,
    /// 合併掉的推桿現在是哪一支
    pub merged: BTreeMap<Id, Id>,
    /// 插件的設定要加上的內容，鍵是插件
    pub learned: BTreeMap<String, BTreeMap<String, String>>,
    pub chosen: BTreeMap<String, BTreeMap<String, String>>,
    /// 使用者改過，但只能和別支合併的推桿原本的名稱
    pub joined: Vec<Label>,
    /// 同一個裝置拆開後多出來、先隱藏的推桿
    pub hidden: Vec<Id>,
}

/// `layout` 與 `session` 是第 1 版的檔案內容；版面不正確時是 `None`。
/// 還原紀錄不正確時當成沒有，和其他讀不到還原紀錄的情況相同。
pub fn upgrade(layout: Json, session: Option<Json>) -> Option<Upgraded> {
    let mut old: old::Layout = serde_json::from_value(layout).ok()?;
    let core = session.and_then(|mut session| serde_json::from_value(session["core"].take()).ok());
    let session: old::Session = core.unwrap_or_default();
    // 受按鈕影響的推桿，原本的值以還原紀錄的為準
    for (id, level) in &session.levels {
        let own = match (old.faders.get_mut(id), old.groups.get_mut(id)) {
            (Some(fader), _) => &mut fader.level,
            (_, Some(group)) => &mut group.level,
            _ => continue,
        };
        if level.db.is_some() {
            own.db = level.db;
            own.offsets.clone_from(&level.offsets);
        }
        if level.mute.is_some() {
            own.mute = level.mute;
            own.muted.clone_from(&level.muted);
        }
    }
    Upgrade::new(&old).finish(&old, session)
}

/// 識別碼是連號，依建立的先後比較。
fn number(id: &str) -> (u64, &str) {
    let digits = id.trim_start_matches(|c: char| !c.is_ascii_digit());
    (digits.parse().unwrap_or(u64::MAX), id)
}

/// 舊的推桿裡的一個來源。
struct Bound<'a> {
    id: &'a Id,
    fader: &'a old::Fader,
    source: String,
    name: Label,
    part: Option<Part>,
    /// 使用者接的；插件列出的是 `false`
    is_route: bool,
    wiring: Option<Wiring>,
}

/// 新的一支推桿，合併之前。
struct Strip<'a> {
    id: Id,
    from: &'a Id,
    /// 插件原本的推桿代號
    code: String,
    fader: FaderLayout,
    name: Label,
    icon: Option<String>,
    shift: Db,
    is_program: bool,
    is_route: bool,
    /// 用到來源最前面的哪個接孔
    first_jack: u16,
    is_custom: bool,
    /// 以前和同一個裝置的其他接孔是同一支
    is_extra: bool,
}

/// 使用者選的顯示或隱藏。
fn items(old: &old::Layout) -> BTreeMap<Key, BTreeMap<String, bool>> {
    let mut items: BTreeMap<Key, BTreeMap<String, bool>> = BTreeMap::new();
    let mut set = |key: &Key, names: &BTreeSet<String>, shown: bool| {
        let own = items.entry(key.clone()).or_default();
        own.extend(names.iter().map(|name| (name.clone(), shown)));
    };
    for (key, names) in &old.hidden_items {
        set(key, names, false);
    }
    for (key, display) in &old.item_display {
        set(key, &display.hidden, false);
        set(key, &display.shown, true);
    }
    items
}

/// 說明文字等插件第一次回報後才有。
fn item_states(old: &old::Layout) -> BTreeMap<Key, BTreeMap<String, ItemState>> {
    let mut states: BTreeMap<Key, BTreeMap<String, ItemState>> = BTreeMap::new();
    for (items, state) in [
        (&old.unusable_items, Usability::Unusable),
        (&old.marked_items, Usability::NeedsAction),
    ] {
        for (key, names) in items {
            let state = ItemState {
                state,
                ..ItemState::default()
            };
            let names = names.iter().map(|name| (name.clone(), state.clone()));
            states.entry(key.clone()).or_default().extend(names);
        }
    }
    states
}

struct Upgrade {
    layout: Layout,
    targets: Targets,
    /// 改了代號的音量與靜音項目
    items: BTreeMap<Key, Key>,
    merged: BTreeMap<Id, Id>,
    splits: Splits,
    joined: Vec<Label>,
    hidden: Vec<Id>,
}

impl Upgrade {
    fn new(old: &old::Layout) -> Self {
        let bound = bindings(old);
        let wirings: Vec<Wiring> = bound.iter().filter_map(|it| it.wiring.clone()).collect();
        let layout = Layout {
            next_id: old.next_id,
            items: items(old),
            item_states: item_states(old),
            layout_shared: old.layout_shared.clone(),
            ..Layout::default()
        };
        let mut upgrade = Self {
            layout,
            targets: Targets::default(),
            items: BTreeMap::new(),
            merged: BTreeMap::new(),
            splits: Splits::new(&wirings),
            joined: Vec::new(),
            hidden: Vec::new(),
        };
        let places = upgrade.add_groups(old, &bound);
        let strips = upgrade.strips(old, &bound, &places);
        let strips = upgrade.merge(strips);
        upgrade.add_sources(old, &strips);
        upgrade.add_faders(old, strips);
        upgrade
    }

    /// 回傳每個輸出切開後，各段是哪個群組。
    fn add_groups(&mut self, old: &old::Layout, bound: &[Bound]) -> BTreeMap<(Id, Span), Id> {
        let mut spans: BTreeMap<&Id, BTreeSet<Span>> = BTreeMap::new();
        for bound in bound {
            let pieces = bound.wiring.iter().flat_map(|it| self.splits.pieces(it));
            let own = spans.entry(&bound.fader.group).or_default();
            own.extend(pieces.map(|piece| piece.output));
        }
        let missing = |id: &&Id| !old.group_order.contains(id);
        let order = old
            .group_order
            .iter()
            .chain(old.groups.keys().filter(missing));
        let mut places = BTreeMap::new();
        for id in order {
            let Some(group) = old.groups.get(id) else {
                continue;
            };
            let spans = spans.remove(id).unwrap_or_default();
            let mut parts: Vec<Option<Span>> = spans.into_iter().map(Some).collect();
            if parts.is_empty() {
                parts.push(None);
            }
            let mut links = Vec::new();
            for (index, span) in parts.into_iter().enumerate() {
                let is_first = index == 0;
                let own = if is_first {
                    id.clone()
                } else {
                    self.layout.new_id('g')
                };
                let code = span.map_or_else(
                    || group.last.id.clone(),
                    |span| jacks::code(&group.last.id, span),
                );
                let suffix = span.and_then(jacks::suffix);
                self.add_group(&own, group, &code, suffix, is_first);
                if let Some(span) = span {
                    places.insert((id.clone(), span), own.clone());
                }
                if let Some(master) = master(group, &own, &code) {
                    // 舊的按鈕、場景與還原紀錄用群組的代號指到總推桿
                    let master_id = if is_first {
                        id.clone()
                    } else {
                        self.layout.new_id('f')
                    };
                    self.layout.faders.insert(master_id.clone(), master);
                    links.push(Link {
                        id: master_id,
                        shift: Db(0.0),
                        is_stale: false,
                    });
                }
            }
            self.targets.links.insert(id.clone(), links);
        }
        places
    }

    /// 切開後多出來的輸出沿用收合與隱藏，但位置與名稱不能相同。
    fn add_group(
        &mut self,
        id: &Id,
        old: &old::Group,
        code: &str,
        suffix: Option<String>,
        is_first: bool,
    ) {
        let last = &old.last;
        let is_routable = !last.channels.is_empty();
        let group = GroupLayout {
            plugin: old.plugin.clone(),
            name: old.name.clone().filter(|_| is_first),
            shown: old.hidden.map(|hidden| !hidden),
            folded: old.folded,
            layout_data: if is_first {
                old.layout_data.clone()
            } else {
                BTreeMap::new()
            },
            order: Vec::new(),
            last: Group {
                id: code.to_owned(),
                name: named(&last.name, suffix),
                icon: last.icon.clone(),
                routable: is_routable,
                availability: last.availability,
                hidden: last.hidden,
            },
            listed: last.when_absent != WhenAbsent::Unlisted,
        };
        self.layout.groups.insert(id.clone(), group);
        self.layout.group_order.push(id.clone());
        if is_routable {
            self.layout.unconverted.insert(id.clone(), None);
        }
    }

    fn strips<'a>(
        &mut self,
        old: &old::Layout,
        bound: &[Bound<'a>],
        places: &BTreeMap<(Id, Span), Id>,
    ) -> Vec<Strip<'a>> {
        let used = targets::used(old);
        let mut strips: Vec<Strip> = Vec::new();
        for bound in bound {
            let pieces = match &bound.wiring {
                Some(wiring) if !wiring.points.is_empty() => self.splits.pieces(wiring),
                _ => Vec::new(),
            };
            if pieces.is_empty() {
                let group = bound.fader.group.clone();
                let mut strip = strip(bound, &group, &bound.source, &old.groups[&group].last.id);
                if strip.is_program {
                    let key = strip.fader.source_key();
                    let hidden = key.and_then(|key| old.hidden.get(&key));
                    strip.fader.shown = hidden.map(|hidden| !hidden);
                }
                self.rename_items(&mut strip, bound);
                strips.push(strip);
                continue;
            }
            for piece in pieces {
                let group = &places[&(bound.fader.group.clone(), piece.output)];
                let code = &self.layout.groups[group].last.id;
                let source = jacks::code(&bound.source, piece.source);
                let mut strip = strip(bound, group, &source, code);
                strip.name = named(&bound.name, jacks::suffix(piece.source));
                strip.first_jack = piece.points.first().map_or(0, |point| point.from);
                let is_own = |item: &String| {
                    Point::parse(item).is_some_and(|point| piece.points.contains(&point))
                };
                let last = &mut strip.fader.last;
                last.volumes.retain(is_own);
                last.mutes.retain(is_own);
                last.meters.retain(is_own);
                // 以前看不到的那幾支：同一個裝置多出來的接孔，更新後先隱藏
                if strip_exists(&strips, bound, group) {
                    strip.fader.shown = Some(false);
                    strip.is_extra = true;
                }
                strips.push(strip);
            }
        }
        self.name_strips(old, &used, &mut strips);
        strips
    }

    /// 第一支沿用原本的代號、名稱、位置與鎖定，其他的取新代號；各自的音量不變。
    fn name_strips(&mut self, old: &old::Layout, used: &BTreeSet<Id>, strips: &mut [Strip]) {
        let mut counts: BTreeMap<&Id, usize> = BTreeMap::new();
        for strip in strips.iter() {
            *counts.entry(strip.from).or_default() += 1;
        }
        let mut seen = BTreeSet::new();
        for strip in strips {
            strip.is_custom = is_custom(&old.faders[strip.from], strip.from, used);
            if counts[strip.from] == 1 {
                continue;
            }
            if !seen.insert(strip.from) {
                strip.id = self.layout.new_id('f');
                strip.fader.look.name = None;
                strip.fader.slot = None;
            }
            let Fader { volumes, mutes, .. } = &strip.fader.last;
            let offsets = &strip.fader.level.offsets;
            let offset = |id| offsets.get(id).map_or(0.0, |offset| offset.0);
            let loudest = volumes.iter().map(offset).reduce(f64::max);
            strip.shift = Db(loudest.unwrap_or_default());
            strip.fader.level.keep_only(volumes, mutes);
        }
    }

    /// 程式主要的那支推桿以前不包含裝置，現在每一支都包含。
    fn rename_items(&mut self, strip: &mut Strip, bound: &Bound) {
        if !strip.is_program || bound.fader.plugin != PROGRAMS {
            return;
        }
        let device = strip.fader.last.group.trim_start_matches("device:");
        let suffix = format!("@{device}");
        if strip.code.ends_with(&suffix) {
            return;
        }
        let (old, new) = (&strip.code, format!("{}{suffix}", strip.code));
        let rename = |item: &String| match item.strip_prefix(old.as_str()) {
            Some(rest) => format!("{new}{rest}"),
            None => item.clone(),
        };
        let Fader {
            id,
            volumes,
            mutes,
            meters,
            ..
        } = &mut strip.fader.last;
        for item in volumes.iter().chain(mutes.iter()) {
            let key = |item: &str| Key::new(PROGRAMS, item);
            self.items.insert(key(item), key(&rename(item)));
        }
        for item in volumes.iter_mut().chain(mutes).chain(meters) {
            *item = rename(item);
        }
        id.clone_from(&new);
        let level = &mut strip.fader.level;
        level.offsets = std::mem::take(&mut level.offsets)
            .into_iter()
            .map(|(item, offset)| (rename(&item), offset))
            .collect();
        level.muted = level.muted.iter().map(rename).collect();
    }

    /// 插件、群組與來源都相同的就是同一支。
    fn merge<'a>(&mut self, strips: Vec<Strip<'a>>) -> Vec<Strip<'a>> {
        let mut same: BTreeMap<(String, Id, Option<String>), Vec<Strip>> = BTreeMap::new();
        let mains = mains(&strips);
        for strip in strips {
            let fader = &strip.fader;
            let key = (
                fader.plugin.clone(),
                fader.group.clone(),
                fader.source.clone(),
            );
            same.entry(key).or_default().push(strip);
        }
        let mut merged: Vec<Strip> = Vec::new();
        for mut strips in same.into_values() {
            let strip = if strips.len() == 1 {
                let strip = strips.remove(0);
                self.link(&strip, &strip.id, strip.shift, false);
                strip
            } else if strips.iter().all(|strip| strip.is_route) {
                self.join(strips)
            } else {
                self.replace(strips, &mains)
            };
            merged.push(strip);
        }
        merged.sort_by(|a, b| number(&a.id).cmp(&number(&b.id)));
        for strip in merged.iter().filter(|strip| strip.is_program) {
            let is_same = |other: &&Strip| {
                other.fader.source_key() == strip.fader.source_key() && other.id != strip.id
            };
            let is_main = self.targets.links.iter().any(|(old, links)| {
                mains.contains(old) && links.iter().any(|link| link.id == strip.id)
            });
            if let Some(key) = strip.fader.source_key().filter(|_| is_main) {
                let others = merged.iter().filter(is_same);
                let others = others.map(|other| other.id.clone()).collect();
                let program = Program { key, others };
                self.targets.programs.insert(strip.id.clone(), program);
            }
        }
        merged
    }

    fn link(&mut self, strip: &Strip, id: &Id, shift: Db, is_stale: bool) {
        let links = self.targets.links.entry(strip.from.clone()).or_default();
        links.push(Link {
            id: id.clone(),
            shift,
            is_stale,
        });
        if strip.id != *id && strip.id == *strip.from {
            self.merged.insert(strip.id.clone(), id.clone());
        }
    }

    /// 程式換過裝置時留下兩筆。畫面上的是主要的那一筆，另一筆只補上缺少的外觀。
    fn replace<'a>(&mut self, mut strips: Vec<Strip<'a>>, mains: &BTreeSet<Id>) -> Strip<'a> {
        strips.sort_by(|a, b| number(&a.id).cmp(&number(&b.id)));
        let id = strips[0].id.clone();
        let live = strips.iter().position(|strip| mains.contains(strip.from));
        let mut kept = strips.remove(live.unwrap_or(0));
        self.link(&kept, &id, kept.shift, false);
        for stale in strips {
            self.link(&stale, &id, stale.shift, true);
            kept.fader.look = kept.fader.look.or(&stale.fader.look);
        }
        kept.id = id;
        kept
    }

    /// 切分後成為同一支的，每個項目維持自己的音量與靜音。
    fn join<'a>(&mut self, mut strips: Vec<Strip<'a>>) -> Strip<'a> {
        strips.sort_by(|a, b| {
            let order = |strip: &Strip| strip.first_jack;
            (order(a), number(&a.id)).cmp(&(order(b), number(&b.id)))
        });
        if strips.iter().any(|strip| strip.is_custom) {
            let names = strips.iter().map(|strip| {
                let own = strip.fader.look.name.as_deref();
                own.map_or_else(|| strip.name.clone(), Label::from)
            });
            self.joined.extend(names);
        }
        let own = |strip: &Strip, item: &String| -> Option<f64> {
            let level = &strip.fader.level;
            let offset = level.offsets.get(item).map_or(0.0, |offset| offset.0);
            Some(level.db?.0 + offset)
        };
        let (mut volumes, mut muted) = (BTreeMap::new(), BTreeSet::new());
        for strip in &strips {
            let last = &strip.fader.last;
            for item in &last.volumes {
                volumes.extend(own(strip, item).map(|db| (item.clone(), db)));
            }
            let level = &strip.fader.level;
            let is_muted = |item: &&String| level.mute == Some(true) || level.muted.contains(*item);
            muted.extend(last.mutes.iter().filter(is_muted).cloned());
        }
        let loudest = volumes.values().copied().reduce(f64::max);
        for strip in &strips {
            let db = strip.fader.level.db.zip(loudest);
            // 讓合併後的音量不會大於原本各支的
            let shift = db.map_or(0.0, |(db, loudest)| {
                if db.0 == f64::NEG_INFINITY {
                    0.0
                } else {
                    loudest - db.0
                }
            });
            self.link(strip, &strips[0].id, Db(strip.shift.0 + shift), false);
        }
        let mut strips = strips.into_iter();
        // 至少有兩支才會合併
        let mut kept = strips.next().expect("合併的推桿");
        for other in strips {
            let (last, fader) = (&mut kept.fader.last, other.fader);
            last.volumes.extend(fader.last.volumes);
            last.mutes.extend(fader.last.mutes);
            last.meters.extend(fader.last.meters);
            last.availability = last.availability.min(fader.last.availability);
            kept.fader.guarded |= fader.guarded;
            kept.fader.look = kept.fader.look.or(&fader.look);
            // 其中一支原本看得到，就仍要看得到
            if fader.shown != Some(false) && kept.fader.shown == Some(false) {
                kept.fader.shown = fader.shown;
            }
        }
        let mutes = &kept.fader.last.mutes;
        let is_silent = !mutes.is_empty() && mutes.iter().all(|item| muted.contains(item));
        kept.fader.level = Level {
            db: loudest.map(Db).or(kept.fader.level.db),
            mute: Some(is_silent),
            offsets: volumes
                .into_iter()
                .filter_map(|(item, db)| {
                    let offset = db - loudest?;
                    (offset < 0.0).then_some((item, Db(offset)))
                })
                .collect(),
            muted: if is_silent { BTreeSet::new() } else { muted },
        };
        kept
    }

    fn add_sources(&mut self, old: &old::Layout, strips: &[Strip]) {
        for strip in strips {
            let Some(key) = strip.fader.source_key() else {
                continue;
            };
            let before = Key::new(&key.plugin, key.id.split('/').next().unwrap_or(&key.id));
            if strip.is_route && key.plugin == jacks::PLUGIN {
                let keys = self.targets.sources.entry(before).or_default();
                if !keys.contains(&key) {
                    keys.push(key.clone());
                }
            }
            // 依識別碼的順序，所以顏色採用最早建立的那一支
            self.layout.sources.entry(key.clone()).or_insert_with(|| {
                let last = Source {
                    id: key.id,
                    name: strip.name.clone(),
                    icon: strip.icon.clone(),
                    routable: strip.is_route,
                    ..Source::default()
                };
                SourceLayout {
                    look: Look::default(),
                    tint: old.faders[strip.from].tint.clone(),
                    last,
                }
            });
        }
    }

    fn add_faders(&mut self, old: &old::Layout, mut strips: Vec<Strip>) {
        self.share_looks(old, &mut strips);
        for strip in strips {
            if strip.is_extra && strip.fader.shown == Some(false) {
                self.hidden.push(strip.id.clone());
            }
            self.layout.faders.insert(strip.id, strip.fader);
        }
        for (id, group) in &old.groups {
            for old_id in &group.order {
                // 總推桿用群組的代號；曾經在這裡，後來換到別的群組的不再記位置
                let is_here = old_id == id
                    || (old.faders.get(old_id)).is_some_and(|fader| fader.group == *id);
                let links = self.targets.links.get(old_id).filter(|_| is_here);
                for link in links.into_iter().flatten().filter(|link| !link.is_stale) {
                    let Some(fader) = self.layout.faders.get(&link.id) else {
                        continue;
                    };
                    let own = self.layout.groups.get_mut(&fader.group);
                    if let Some(own) = own.filter(|own| !own.order.contains(&link.id)) {
                        own.order.push(link.id.clone());
                    }
                }
            }
        }
        let rest: Vec<(Id, Id)> = self
            .layout
            .faders
            .iter()
            .map(|(id, fader)| (fader.group.clone(), id.clone()))
            .collect();
        for (group, id) in rest {
            self.layout.join(&group, &id);
        }
    }

    /// 程式主要那支的外觀放到來源，其他支只留下不同的。其他來源在每支都相同時才放到來源。
    fn share_looks(&mut self, old: &old::Layout, strips: &mut [Strip]) {
        let mut same: BTreeMap<Key, Vec<&mut Strip>> = BTreeMap::new();
        for strip in strips {
            if let Some(key) = strip.fader.source_key() {
                same.entry(key).or_default().push(strip);
            }
        }
        for (key, mut strips) in same {
            let main = strips
                .iter()
                .find(|strip| self.targets.programs.contains_key(&strip.id));
            let shared = match main {
                // 補上的外觀只屬於那一支，所以用原本的
                Some(main) => old.faders[main.from].look.clone(),
                None if strips
                    .iter()
                    .all(|strip| strip.fader.look == strips[0].fader.look) =>
                {
                    strips[0].fader.look.clone()
                }
                None => continue,
            };
            for strip in &mut strips {
                strip.fader.look = different(&strip.fader.look, &shared);
            }
            if let Some(source) = self.layout.sources.get_mut(&key) {
                source.look = shared;
            }
        }
    }

    fn finish(mut self, old: &old::Layout, session: old::Session) -> Option<Upgraded> {
        let pads = old.pads.iter();
        let pads = pads.map(|(id, pad)| (id.clone(), self.targets.pad(pad.clone())));
        self.layout.pads = serde_json::from_value(Json::Object(pads.collect())).ok()?;
        for (id, scene) in &old.scenes {
            let scene = Scene {
                name: scene.name.clone(),
                values: self.scene_values(self.targets.scene(scene)),
                options: scene.options.clone(),
            };
            self.layout.scenes.insert(id.clone(), scene);
        }
        self.layout.scene_order.clone_from(&old.scene_order);
        let session = self.session(session);
        let settings = |settings: BTreeMap<String, String>| {
            let own = (!settings.is_empty()).then(|| (jacks::PLUGIN.to_owned(), settings));
            own.into_iter().collect()
        };
        Some(Upgraded {
            layout: self.layout,
            session,
            merged: self.merged,
            learned: settings(self.splits.learned),
            chosen: settings(self.splits.chosen),
            joined: self.joined,
            hidden: self.hidden,
        })
    }

    fn scene_values(&self, items: Vec<Item>) -> BTreeMap<Id, SceneValue> {
        let mut values: BTreeMap<Id, SceneValue> = BTreeMap::new();
        for Item { target, db, mute } in items {
            let ids = match target {
                Target::Faders(ids) => ids,
                Target::Kind(key) => {
                    let faders = self.layout.faders.iter();
                    let own = faders.filter(|(_, fader)| fader.source_key().as_ref() == Some(&key));
                    own.map(|(id, _)| id.clone()).collect()
                }
            };
            for id in ids {
                let value = values.entry(id).or_default();
                value.db = db.or(value.db);
                value.mute = mute.or(value.mute);
            }
        }
        values
    }

    fn session(&self, session: old::Session) -> Session {
        let mut levels = BTreeMap::new();
        for (id, level) in &session.levels {
            for link in self.targets.links.get(id).into_iter().flatten() {
                let Some(fader) = self.layout.faders.get(&link.id) else {
                    continue;
                };
                // 版面已經換成還原紀錄的值，這裡只留下受影響的部分
                let own: &mut Level = levels.entry(link.id.clone()).or_default();
                if level.db.is_some() {
                    own.db = fader.level.db;
                    own.offsets.clone_from(&fader.level.offsets);
                }
                if level.mute.is_some() {
                    own.mute = fader.level.mute;
                    own.muted.clone_from(&fader.level.muted);
                }
            }
        }
        // 代號換過的是目前使用的那一支，放在後面才會優先
        let (mut restore, renamed): (Vec<_>, Vec<_>) = session
            .restore
            .into_iter()
            .partition(|entry| !self.items.contains_key(&entry.item));
        let renamed: Vec<Restore> = renamed
            .into_iter()
            .map(|entry| Restore {
                item: self.items[&entry.item].clone(),
                ..entry
            })
            .collect();
        restore.retain(|entry| renamed.iter().all(|other| other.item != entry.item));
        restore.extend(renamed);
        let engaged = session.engaged.into_iter();
        Session {
            engaged: engaged.map(|pad| self.targets.engaged(pad)).collect(),
            levels,
            values: session.values,
            restore,
        }
    }
}

/// 把舊的推桿依來源分開，由早到晚。
fn bindings(old: &old::Layout) -> Vec<Bound<'_>> {
    let used = targets::used(old);
    let mut faders: Vec<_> = old.faders.iter().collect();
    faders.sort_by(|a, b| number(a.0).cmp(&number(b.0)));
    let mut bound = Vec::new();
    for (id, fader) in faders {
        let Some(group) = old.groups.get(&fader.group) else {
            continue;
        };
        let routes = match &fader.origin {
            Origin::Listed { fader: part } => {
                bound.push(Bound {
                    id,
                    fader,
                    source: part.identity.clone().unwrap_or_else(|| part.id.clone()),
                    name: part.name.clone(),
                    part: Some((**part).clone()),
                    is_route: false,
                    wiring: None,
                });
                continue;
            }
            Origin::Routes { routes } => routes,
        };
        let start = bound.len();
        for route in routes {
            let mut points: BTreeSet<Point> = route
                .channels
                .iter()
                .filter_map(|pair| {
                    Some(Point {
                        from: pair.from.parse().ok()?,
                        to: pair.to.parse().ok()?,
                    })
                })
                .collect();
            let volumes = route.fader.iter().flat_map(|part| &part.volumes);
            points.extend(volumes.filter_map(|item| Point::parse(item)));
            let wiring = (fader.plugin == jacks::PLUGIN).then(|| Wiring {
                source: route.source.clone(),
                output: group.last.id.clone(),
                points,
                is_custom: is_custom(fader, id, &used),
            });
            let mut own = bound[start..].iter_mut();
            // 同一個來源可能分成好幾條，其實是同一支
            if let Some(same) = own.find(|it: &&mut Bound| it.source == route.source) {
                if let (Some(own), Some(more)) = (&mut same.wiring, wiring) {
                    own.points.extend(more.points);
                }
                match (&mut same.part, &route.fader) {
                    (Some(own), Some(more)) => {
                        own.volumes.extend(more.volumes.iter().cloned());
                        own.mutes.extend(more.mutes.iter().cloned());
                        own.meters.extend(more.meters.iter().cloned());
                    }
                    (own, more) => *own = own.take().or_else(|| more.clone()),
                }
                continue;
            }
            bound.push(Bound {
                id,
                fader,
                source: route.source.clone(),
                name: route.name.clone(),
                part: route.fader.clone(),
                is_route: true,
                wiring,
            });
        }
    }
    bound
}

/// 使用者改過，或按鈕與場景有用到。
fn is_custom(fader: &old::Fader, id: &Id, used: &BTreeSet<Id>) -> bool {
    fader.look != Look::default()
        || fader.hidden.is_some()
        || fader.slot.is_some()
        || fader.guarded
        || used.contains(id)
}

/// 舊的這支推桿在這個輸出已經有一支。
fn strip_exists(strips: &[Strip], bound: &Bound, group: &Id) -> bool {
    let mut own = strips.iter().rev().take_while(|it| it.from == bound.id);
    own.any(|strip| {
        let source = strip.fader.source.as_deref().unwrap_or_default();
        let slot = source.split('/').next();
        strip.fader.group == *group && slot == Some(&bound.source)
    })
}

fn strip<'a>(bound: &Bound<'a>, group: &Id, source: &str, code: &str) -> Strip<'a> {
    let old = bound.fader;
    let part = bound.part.as_ref();
    let last = part.map_or_else(
        // 還沒取得過，所以不知道有沒有接通
        || Fader {
            group: code.to_owned(),
            source: Some(source.to_owned()),
            availability: sf_protocol::Availability::Absent,
            ..Fader::default()
        },
        |part| Fader {
            id: part.id.clone(),
            group: code.to_owned(),
            source: Some(source.to_owned()),
            range: part.range,
            volumes: part.volumes.clone(),
            mutes: part.mutes.clone(),
            meters: part.meters.clone(),
            availability: part.availability,
            hidden: part.hidden,
        },
    );
    Strip {
        id: bound.id.clone(),
        from: bound.id,
        code: last.id.clone(),
        name: bound.name.clone(),
        icon: part.and_then(|part| part.icon.clone()),
        shift: Db(0.0),
        is_program: part.is_some_and(|part| part.identity.is_some()),
        is_route: bound.is_route,
        first_jack: 0,
        is_custom: false,
        is_extra: false,
        fader: FaderLayout {
            plugin: old.plugin.clone(),
            group: group.clone(),
            source: Some(source.to_owned()),
            look: old.look.clone(),
            shown: old.hidden.map(|hidden| !hidden),
            slot: old.slot,
            guarded: old.guarded,
            level: old.level.clone(),
            listed: part.is_none_or(|part| part.when_absent != WhenAbsent::Unlisted),
            last,
        },
    }
}

/// 每個程式主要的那一支：代號是其他支開頭的那一個，分不出來時用最早建立的。
fn mains(strips: &[Strip]) -> BTreeSet<Id> {
    let mut programs: BTreeMap<Option<Key>, Vec<&Strip>> = BTreeMap::new();
    for strip in strips.iter().filter(|strip| strip.is_program) {
        let key = strip.fader.source_key();
        programs.entry(key).or_default().push(strip);
    }
    let mains = programs.into_values().filter_map(|strips| {
        let is_start = |strip: &&&Strip| {
            let mut others = strips.iter();
            others.any(|other| other.code != strip.code && other.code.starts_with(&strip.code))
        };
        let main = strips.iter().find(is_start);
        let first = || strips.iter().min_by_key(|strip| number(&strip.id));
        Some(main.or_else(first)?.from.clone())
    });
    mains.collect()
}

/// 總推桿；由 `SoundFader` 計算的沒有音量項目。
fn master(old: &old::Group, group: &Id, code: &str) -> Option<FaderLayout> {
    let (volumes, mutes, range) = match old.last.master.as_ref()? {
        Master::Host => (Vec::new(), Vec::new(), TOTAL_RANGE),
        Master::Plugin {
            volume,
            mute,
            range,
        } => (vec![volume.clone()], mute.iter().cloned().collect(), *range),
    };
    Some(FaderLayout {
        plugin: old.plugin.clone(),
        group: group.clone(),
        source: None,
        look: old.look.clone(),
        shown: None,
        slot: old.slot,
        guarded: false,
        level: old.level.clone(),
        last: Fader {
            id: code.to_owned(),
            group: code.to_owned(),
            range,
            volumes,
            mutes,
            meters: old.last.meters.clone(),
            ..Fader::default()
        },
        listed: true,
    })
}

fn named(name: &Label, suffix: Option<String>) -> Label {
    match (name, suffix) {
        (Label::Literal(name), Some(suffix)) => format!("{name} {suffix}").into(),
        _ => name.clone(),
    }
}

/// 和來源相同的不必留在推桿。
fn different(own: &Look, shared: &Look) -> Look {
    fn keep<T: Clone + PartialEq>(own: &Option<T>, shared: &Option<T>) -> Option<T> {
        own.clone().filter(|_| own != shared)
    }
    Look {
        name: keep(&own.name, &shared.name),
        color: keep(&own.color, &shared.color),
        icon: keep(&own.icon, &shared.icon),
        title: keep(&own.title, &shared.title),
        style: keep(&own.style, &shared.style),
    }
}
