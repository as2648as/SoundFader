//! 每支推桿的最大音量：從 `SoundFader` 送出的都不超過它，在軟體裡調得更高時照實顯示。
#![allow(non_snake_case)]

mod support;

use sf_core::{FaderPatch, Id, Until};
use sf_protocol::Value;
use support::*;

const MUSIC: [&str; 2] = ["music>main.left", "music>main.right"];

struct Limited {
    desk: Desk,
    music: Id,
    master: Id,
}

impl Limited {
    fn new() -> Self {
        let mut desk = Desk::new();
        desk.connect(MIXER);
        let music = desk.add("music", "main");
        let master = desk.master(MIXER, "main");
        desk.volume(&music, 0.0);
        desk.forget_sent();
        Self {
            desk,
            music,
            master,
        }
    }

    fn limit(&mut self, id: &Id, max: Option<f64>) {
        let patch = FaderPatch {
            max_db: Some(max),
            ..FaderPatch::default()
        };
        self.desk.core.update_fader(ME, id, patch).unwrap();
        self.desk.run();
    }

    fn outside(&mut self, value: f64) {
        self.desk.change_all(MIXER, &MUSIC, db(value));
    }

    /// 推桿、總推桿，以及軟體裡的音量。
    fn levels(&self) -> (f64, f64, f64) {
        let Value::Level(actual) = *self.desk.value(MIXER, MUSIC[0]) else {
            panic!("不是音量")
        };
        let shown = |id| self.desk.shown(id).unwrap();
        (shown(&self.music), shown(&self.master), actual.0)
    }

    fn sends_nothing(&self) {
        assert!(self.desk.sent(MIXER).is_empty());
    }
}

/// 每一種調整的方式都要求很大的音量，傳回送出的最高值。
fn loudest_sent(max: Option<f64>) -> f64 {
    let mut loudest = f64::NEG_INFINITY;
    for way in 0..6 {
        let mut it = Limited::new();
        let (music, master) = (it.music.clone(), it.master.clone());
        it.limit(&music, max);
        let press = |it: &mut Limited, until, items| {
            let pad = it.desk.pad(until, items);
            it.desk.press(&pad);
        };
        match way {
            0 => it.desk.volume(&music, 100.0),
            1 => press(&mut it, Until::Stay, vec![level_action(&music, 40.0)]),
            2 => press(&mut it, Until::Press, vec![level_action(&music, 40.0)]),
            3 => {
                let up = || adjust_item(faders(&[&music]), 30.0);
                press(&mut it, Until::Release, vec![up(), up()]);
            }
            4 => {
                it.limit(&master, Some(48.0));
                it.desk.volume(&music, 10.0);
                it.desk.volume(&master, 48.0);
            }
            _ => {
                it.desk.volume(&music, 10.0);
                it.limit(&master, Some(48.0));
                press(&mut it, Until::Press, vec![level_action(&master, 40.0)]);
            }
        }
        let sent = it.desk.sent(MIXER).iter();
        let levels = sent.filter_map(|item| match item.value {
            Value::Level(db) => Some(db.0),
            _ => None,
        });
        let highest = levels.fold(f64::NEG_INFINITY, f64::max);
        assert!(highest > 0.0, "第 {way} 種沒有送出");
        loudest = loudest.max(highest);
    }
    loudest
}

#[test]
fn 每一種調整方式_都不超過最大音量與軟體的上限() {
    // 軟體的上限是 24
    for (max, expected) in [
        (None, 12.0),
        (Some(6.0), 6.0),
        (Some(20.0), 20.0),
        (Some(48.0), 24.0),
    ] {
        assert!((loudest_sent(max) - expected).abs() < 1e-9, "{max:?}");
    }
}

#[test]
fn 在軟體裡調得比最大音量高_照實顯示而且不送回去_使用者調整才降下來() {
    let mut it = Limited::new();
    it.outside(20.0);
    assert_eq!(it.levels(), (20.0, 0.0, 20.0));
    // 其他操作與重新連線、重新開啟都不會動到它
    let mic = it.desk.add("mic", "main");
    it.desk.forget_sent();
    it.desk.solo(&mic, true);
    it.desk.solo(&mic, false);
    it.desk.mute(&it.music.clone(), true);
    it.desk.mute(&it.music.clone(), false);
    it.desk.status(MIXER, sf_protocol::Connection::Offline);
    it.desk = it.desk.reopen();
    it.desk.connect(MIXER);
    assert_eq!(it.levels(), (20.0, 0.0, 20.0));
    let sent = it.desk.sent(MIXER).iter();
    assert!(
        !sent
            .into_iter()
            .any(|item| matches!(item.value, Value::Level(_)))
    );

    let music = it.music.clone();
    it.desk.volume(&music, 19.0);
    assert_eq!(it.levels(), (12.0, 0.0, 12.0));
}

#[test]
fn 在軟體裡調得比最大音量高時調整總推桿_一起降到最大音量以下() {
    for (total, actual) in [(-5.0, 7.0), (3.0, 12.0)] {
        let mut it = Limited::new();
        it.outside(20.0);
        let master = it.master.clone();
        it.desk.volume(&master, total);
        assert_eq!(it.levels(), (12.0, total, actual));
        it.desk.volume(&master, 0.0);
        assert_eq!(it.levels(), (12.0, 0.0, 12.0));
    }
}

#[test]
fn 總推桿不在0dB時在軟體裡調得比最大音量高_總推桿回到0dB_照實顯示() {
    for (total, value) in [(-5.0, 20.0), (3.0, 14.0)] {
        let mut it = Limited::new();
        let master = it.master.clone();
        it.desk.volume(&master, total);
        it.desk.forget_sent();
        it.outside(value);
        assert_eq!(it.levels(), (value, 0.0, value));
        it.sends_nothing();
    }
}

#[test]
fn 按鈕把總推桿固定在0dB時在軟體裡調得比最大音量高_不送回去_按鈕不再生效() {
    let mut it = Limited::new();
    let master = it.master.clone();
    it.desk.volume(&master, -5.0);
    let pad = it.desk.pad(Until::Press, vec![level_action(&master, 0.0)]);
    it.desk.press(&pad);
    it.desk.forget_sent();
    it.outside(20.0);
    assert_eq!(it.levels(), (20.0, 0.0, 20.0));
    it.sends_nothing();
    it.desk.press(&pad);
    assert!(it.levels().2 <= 20.0);
}

#[test]
fn 按鈕暫時改變後結束_恢復軟體裡原本的音量() {
    for on_master in [false, true] {
        let mut it = Limited::new();
        it.outside(20.0);
        let target = if on_master { &it.master } else { &it.music }.clone();
        let pad = it
            .desk
            .pad(Until::Press, vec![level_action(&target, -10.0)]);
        it.desk.press(&pad);
        assert!(it.levels().2 <= 12.0);
        it.desk.press(&pad);
        assert_eq!(it.levels(), (20.0, 0.0, 20.0));
    }
}

#[test]
fn 改變最大音量_不會自己送出音量_下次調整才套用() {
    for total in [0.0, 5.0, -3.0] {
        let mut it = Limited::new();
        let (music, master) = (it.music.clone(), it.master.clone());
        it.desk.volume(&music, 10.0);
        it.desk.volume(&master, total);
        let (_, _, before) = it.levels();
        it.desk.forget_sent();
        for max in [Some(0.0), None, Some(24.0), Some(-30.0)] {
            it.limit(&music, max);
            it.limit(&master, max);
            // 顯示的加起來就是實際的音量
            let (own, total, actual) = it.levels();
            assert_eq!(actual, before, "{total} {max:?}");
            assert!((own + total - actual).abs() < 1e-9, "{total} {max:?}");
        }
        it.limit(&music, Some(0.0));
        it.sends_nothing();
        it.desk.volume(&music, 9.0);
        assert_eq!(it.desk.shown(&music), Some(0.0));
        assert!(it.levels().2 <= 0.0);
    }
}

#[test]
fn 沒有改過的不寫進存檔_超出範圍的不接受() {
    let mut it = Limited::new();
    let music = it.music.clone();
    let saved = |it: &Limited| serde_json::to_value(&it.desk.core.layout().faders[&music]).unwrap();
    assert!(saved(&it).get("maxDb").is_none());
    it.limit(&music, Some(18.04));
    assert_eq!(saved(&it)["maxDb"], 18.0);
    for wrong in [48.1, -60.1, f64::NAN] {
        let patch = FaderPatch {
            max_db: Some(Some(wrong)),
            ..FaderPatch::default()
        };
        assert!(it.desk.core.update_fader(ME, &music, patch).is_err());
    }
    it.limit(&music, None);
    assert!(saved(&it).get("maxDb").is_none());
}

/// 0.1.0 起的按鈕把好幾個調整依序算完，超過 +12 的部分不留下。
#[test]
fn 舊的按鈕依序增減_結果和以前相同() {
    for until in [Until::Stay, Until::Press] {
        let mut it = Limited::new();
        let target = || faders(&[&it.music]);
        let items = vec![
            level_item(target(), 10.0),
            adjust_item(target(), 5.0),
            adjust_item(target(), -5.0),
        ];
        let pad = it.desk.pad(until, items);
        it.desk.press(&pad);
        assert!((it.levels().2 - 7.0).abs() < 1e-9, "{until:?}");
    }
}
