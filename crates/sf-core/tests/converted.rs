//! 舊版的版面第一次連上軟體：更新前沒有顯示的推桿先隱藏，之後才接通的照常出現。
#![allow(non_snake_case)]

mod support;

use std::collections::BTreeSet;

use sf_core::{Event, Id, Screen, Session};
use sf_protocol::Availability;
use support::*;

/// 舊的版面有麥克風，軟體裡另外接通了音樂。
fn converted(change: impl FnOnce(&mut Software)) -> (Desk, Id) {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let mut layout = desk.core.layout().clone();
    for group in layout.group_order.clone() {
        layout.unconverted.insert(group, None);
    }
    let mut desk = Desk::open(layout, Session::default());
    let software = desk.software.get_mut(MIXER).unwrap();
    software.found.insert("music>main".to_owned());
    change(software);
    desk.connect(MIXER);
    (desk, mic)
}

fn change(desk: &mut Desk, change: impl FnOnce(&mut Software)) {
    change(desk.software.get_mut(MIXER).unwrap());
    desk.relist(MIXER);
}

fn left_over(desk: &Desk) -> Vec<Vec<Id>> {
    let events = desk.events.iter();
    let own = events.filter_map(|event| match event {
        Event::LeftOver { found, .. } => Some(found.clone()),
        _ => None,
    });
    own.collect()
}

#[test]
fn 更新前就接通但沒有顯示的推桿_隱藏並說明_不寫入() {
    let (mut desk, mic) = converted(|_| {});
    let music = desk.route("music", "main").unwrap();
    assert!(desk.core.hidden(&music, Screen::Main));
    assert!(!desk.core.hidden(&mic, Screen::Main));
    assert_eq!(left_over(&desk), [vec![music]]);
    assert_eq!(desk.sent(MIXER), []);
    assert!(desk.core.layout().unconverted.is_empty());

    change(&mut desk, |software| {
        software.found.insert("web>main".to_owned());
    });
    let web = desk.route("web", "main").unwrap();
    assert!(!desk.core.hidden(&web, Screen::Main));
    assert_eq!(left_over(&desk).len(), 1);
}

#[test]
fn 還在尋找時_先找到的也隱藏_找完才說明一次() {
    let (mut desk, _) = converted(|software| software.catalog.searching = true);
    assert!(
        desk.core
            .hidden(&desk.route("music", "main").unwrap(), Screen::Main)
    );
    assert!(left_over(&desk).is_empty());
    change(&mut desk, |software| {
        software.found.insert("web>main".to_owned());
        software.catalog.searching = false;
    });
    assert!(
        desk.core
            .hidden(&desk.route("web", "main").unwrap(), Screen::Main)
    );
    assert_eq!(left_over(&desk).len(), 1);
    assert_eq!(left_over(&desk)[0].len(), 2);
}

#[test]
fn 找到一半就關閉_重新開啟後繼續隱藏() {
    let (desk, _) = converted(|software| software.catalog.searching = true);
    let mut desk = desk.reopen();
    let software = desk.software.get_mut(MIXER).unwrap();
    software.found.insert("web>main".to_owned());
    software.catalog.searching = false;
    desk.connect(MIXER);
    for source in ["music", "web"] {
        let fader = desk.route(source, "main").unwrap();
        assert!(desk.core.hidden(&fader, Screen::Main), "{source}");
    }
}

#[test]
fn 當時不在的來源_回來後也先隱藏_其他來源照常出現() {
    let is_there = |software: &mut Software, availability| {
        let mut sources = software.catalog.sources.iter_mut();
        let web = sources.find(|source| source.id == "web").unwrap();
        web.availability = availability;
    };
    let (mut desk, _) = converted(|software| is_there(software, Availability::Absent));
    let waiting = Some(BTreeSet::from(["web".to_owned()]));
    let main = desk.group(MIXER, "main");
    assert_eq!(desk.core.layout().unconverted[&main], waiting);

    change(&mut desk, |software| {
        software.found.insert("chat>main".to_owned());
    });
    assert!(
        !desk
            .core
            .hidden(&desk.route("chat", "main").unwrap(), Screen::Main)
    );

    change(&mut desk, |software| {
        is_there(software, Availability::Active);
        software.found.insert("web>main".to_owned());
    });
    assert!(
        desk.core
            .hidden(&desk.route("web", "main").unwrap(), Screen::Main)
    );
    assert!(desk.core.layout().unconverted.is_empty());
}

#[test]
fn 停止的輸出_等它恢復並找完才算處理過() {
    let set = |software: &mut Software, availability| {
        software.catalog.groups[0].availability = availability;
    };
    let (mut desk, _) = converted(|software| {
        software.found.clear();
        set(software, Availability::Absent);
    });
    assert_eq!(desk.core.layout().unconverted.len(), 1);
    change(&mut desk, |software| {
        set(software, Availability::Active);
        software.found.insert("music>main".to_owned());
    });
    assert!(
        desk.core
            .hidden(&desk.route("music", "main").unwrap(), Screen::Main)
    );
    assert!(desk.core.layout().unconverted.is_empty());
}

/// 同一個裝置的接孔切成兩個輸出時，舊的版面只有第一個。
#[test]
fn 更新時才分出來的輸出_整個隱藏_之後出現的照常顯示() {
    let add = |software: &mut Software, id: &str| {
        let mut group = software.catalog.groups[0].clone();
        group.id = id.to_owned();
        software.catalog.groups.push(group);
        software.catalog.faders.push(master(id));
    };
    let (mut desk, _) = converted(|software| {
        add(software, "main/2");
        software.found.insert("music>main/2".to_owned());
        software.found.remove("music>main");
    });
    let second = desk.group(MIXER, "main/2");
    assert!(desk.core.is_group_hidden(&second, Screen::Main));
    // 重新顯示輸出時，裡面的推桿一起出現
    assert!(
        !desk
            .core
            .hidden(&desk.route("music", "main/2").unwrap(), Screen::Main)
    );
    assert_eq!(left_over(&desk), [vec![second]]);
    change(&mut desk, |software| add(software, "usb"));
    assert!(
        !desk
            .core
            .is_group_hidden(&desk.group(MIXER, "usb"), Screen::Main)
    );
}

#[test]
fn 找完之前自己新增的推桿_照常顯示() {
    let (mut desk, _) = converted(|software| software.catalog.searching = true);
    let web = desk.add("web", "main");
    assert!(!desk.core.hidden(&web, Screen::Main));
}
