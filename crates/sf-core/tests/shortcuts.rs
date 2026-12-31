//! 快捷鍵的設定：同一組按鍵只能指定一次、哪些不能用，以及改變時放開按住的按鈕。
#![allow(non_snake_case)]

mod support;

use sf_core::{
    ELSEWHERE, Error, Function, Item, KeyProblem, Keys, Layout, PadChoice, Pressed, Reason,
    Session, ShortcutPatch, Target, Until,
};
use sf_protocol::Value;
use support::*;

const UNDO: &str = "undo";

fn set(desk: &mut Desk, id: &str, keys: &str) -> Result<(), Error> {
    let patch = ShortcutPatch {
        keys: Some(Some(keys.to_owned())),
        ..ShortcutPatch::default()
    };
    let result = desk.core.set_shortcut(id, patch);
    desk.run();
    result
}

fn take(desk: &mut Desk, id: &str, keys: &str) -> Result<(), Error> {
    let patch = ShortcutPatch {
        keys: Some(Some(keys.to_owned())),
        replace: true,
        ..ShortcutPatch::default()
    };
    let result = desk.core.set_shortcut(id, patch);
    desk.run();
    result
}

fn clear(desk: &mut Desk, id: &str) {
    let patch = ShortcutPatch {
        keys: Some(None),
        ..ShortcutPatch::default()
    };
    desk.core.set_shortcut(id, patch).unwrap();
    desk.run();
}

fn keys(desk: &Desk, id: &str) -> Option<String> {
    let keys = desk.core.layout().keys_of(id);
    keys.map(|keys| keys.to_string())
}

fn mute_to(id: &str, on: bool) -> Item {
    Item::Faders {
        target: Target::Faders(vec![id.to_owned()]),
        level: None,
        mute: Some(on),
    }
}

/// 平常靜音的麥克風，以及按住才開的按鈕。
fn talking(desk: &mut Desk) -> String {
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.mute(&mic, true);
    desk.pad(Until::Release, vec![mute_to(&mic, false)])
}

fn mic_muted(desk: &Desk) -> bool {
    *desk.value(MIXER, "mic>main.mute") == Value::Switch(true)
}

#[test]
fn 舊的版面沒有快捷鍵_只有復原綁定Ctrl_Z() {
    let layout: Layout = serde_json::from_str(r#"{ "nextId": 3 }"#).unwrap();
    let desk = Desk::open(layout, Session::default());
    let bound: Vec<_> = sf_core::FEATURES
        .iter()
        .filter(|feature| !feature.fixed)
        .filter_map(|feature| Some((feature.id, keys(&desk, feature.id)?)))
        .collect();
    assert_eq!(bound, [(UNDO, "Ctrl+KeyZ".to_owned())]);
}

#[test]
fn 組合鍵的順序不同_存成同一種寫法() {
    let mut desk = Desk::new();
    set(&mut desk, "settings", "Win+Shift+Alt+Ctrl+Comma").unwrap();
    assert_eq!(
        keys(&desk, "settings").as_deref(),
        Some("Ctrl+Alt+Shift+Win+Comma")
    );
}

#[test]
fn 不能指定的按鍵_說明原因且維持原本的() {
    let mut desk = Desk::new();
    set(&mut desk, "settings", "KeyS").unwrap();
    for wrong in ["Tab", "Shift+Tab", "ArrowUp", "Enter", "Space", "Escape"] {
        let problem = Error::Shortcut(KeyProblem::Navigation);
        assert_eq!(set(&mut desk, "settings", wrong), Err(problem), "{wrong}");
    }
    let problem = Error::Shortcut(KeyProblem::System);
    assert_eq!(set(&mut desk, "settings", "Alt+F4"), Err(problem));
    for wrong in ["", "Ctrl", "Ctrl+", "Hyper+KeyA", "ControlLeft", "M"] {
        let result = set(&mut desk, "settings", wrong);
        assert!(matches!(result, Err(Error::Invalid(_))), "{wrong}");
    }
    assert_eq!(keys(&desk, "settings").as_deref(), Some("KeyS"));
    // 加上組合鍵就可以
    set(&mut desk, "settings", "Ctrl+Enter").unwrap();
}

#[test]
fn 按鍵已經有別的用途_指出是誰_選擇換過來時原本的變成沒有設定() {
    let mut desk = Desk::new();
    let pad = desk.pad(Until::Stay, Vec::new());
    let taken = Err(Error::Conflict(UNDO.to_owned()));
    assert_eq!(set(&mut desk, &pad, "Ctrl+KeyZ"), taken);
    assert_eq!(keys(&desk, &pad), None);

    take(&mut desk, &pad, "Ctrl+KeyZ").unwrap();
    assert_eq!(keys(&desk, &pad).as_deref(), Some("Ctrl+KeyZ"));
    assert_eq!(keys(&desk, UNDO), None);
    // 重新開啟後，復原不會又變回預設值
    let desk = desk.reopen();
    assert_eq!(keys(&desk, UNDO), None);
    assert_eq!(keys(&desk, &pad).as_deref(), Some("Ctrl+KeyZ"));
}

#[test]
fn 固定的快捷鍵_不能更改也不能換走() {
    let mut desk = Desk::new();
    assert!(matches!(
        set(&mut desk, "reload", "F5"),
        Err(Error::Unsupported(_))
    ));
    let taken = Err(Error::Conflict("reload".to_owned()));
    assert_eq!(take(&mut desk, "settings", "Ctrl+KeyR"), taken);
}

#[test]
fn 刪除按鈕_它的按鍵可以給別人用() {
    let mut desk = Desk::new();
    let pad = desk.pad(Until::Stay, Vec::new());
    set(&mut desk, &pad, "KeyM").unwrap();
    desk.core.remove_pad(&pad).unwrap();
    // 存檔裡也不留下
    assert!(!desk.core.layout().shortcuts.contains_key(&pad));
    set(&mut desk, "mute", "KeyM").unwrap();
}

#[test]
fn 按住期間改掉_換走或清除快捷鍵_放開按鈕() {
    for change in ["set", "take", "clear"] {
        let mut desk = Desk::new();
        let pad = talking(&mut desk);
        set(&mut desk, &pad, "KeyT").unwrap();
        desk.press(&pad);
        assert!(!mic_muted(&desk), "{change}");
        match change {
            "set" => set(&mut desk, &pad, "KeyY").unwrap(),
            "take" => take(&mut desk, "settings", "KeyT").unwrap(),
            _ => clear(&mut desk, &pad),
        }
        assert!(mic_muted(&desk), "{change}");
    }
}

#[test]
fn 電腦鎖定或睡眠_放開所有人按住的按鈕() {
    let mut desk = Desk::new();
    let pad = talking(&mut desk);
    // 視窗按住一顆，另一顆由快捷鍵按住
    desk.press(&pad);
    let music = desk.add("music", "main");
    let other = desk.pad(Until::Release, vec![mute_to(&music, true)]);
    desk.core
        .press_pad(ELSEWHERE, &other, &[], desk.now)
        .unwrap();
    desk.run();
    assert!(desk.muted(&music));
    desk.core.drop_holds(None);
    desk.run();
    assert!(mic_muted(&desk) && !desk.muted(&music));
}

#[test]
fn 所有可以使用的按鍵_都能換成文字再讀回來() {
    for key in sf_core::KEYS {
        let text = format!("Ctrl+{key}");
        assert_eq!(Keys::parse(&text).unwrap().to_string(), text);
    }
}

fn set_global(desk: &mut Desk, id: &str, keys: &str) -> Result<(), Error> {
    let patch = ShortcutPatch {
        keys: Some(Some(keys.to_owned())),
        global: Some(true),
        ..ShortcutPatch::default()
    };
    let result = desk.core.set_shortcut(id, patch);
    desk.run();
    result
}

/// 要在其他程式中也有效的項目與按鍵。
fn global(desk: &Desk) -> Vec<(String, String)> {
    let shortcuts = desk.core.global_shortcuts().into_iter();
    shortcuts.map(|(id, keys)| (id, keys.to_string())).collect()
}

#[test]
fn 在其他程式中也有效_功能與按鈕都可以_重新開啟後不變() {
    let mut desk = Desk::new();
    let pad = desk.pad(Until::Stay, Vec::new());
    set(&mut desk, &pad, "Ctrl+KeyM").unwrap();
    assert_eq!(global(&desk), []);
    set_global(&mut desk, &pad, "Ctrl+KeyM").unwrap();
    set_global(&mut desk, "settings", "F13").unwrap();
    let expected = [
        (pad.clone(), "Ctrl+KeyM".to_owned()),
        ("settings".to_owned(), "F13".to_owned()),
    ];
    let mut desk = desk.reopen();
    assert_eq!(global(&desk), expected);
    // 清除後再指定，回到只在視窗內有效
    clear(&mut desk, &pad);
    set(&mut desk, &pad, "Ctrl+KeyM").unwrap();
    assert_eq!(global(&desk), expected[1..]);
}

#[test]
fn 在其他程式中也有效的按鍵_不能是打字用的() {
    let mut desk = Desk::new();
    let typing = Err(Error::Shortcut(KeyProblem::Typing));
    for wrong in ["KeyM", "Shift+KeyM", "F12", "Numpad1", "Delete"] {
        assert_eq!(set_global(&mut desk, "edit", wrong), typing, "{wrong}");
    }
    for allowed in ["Ctrl+KeyM", "Alt+KeyM", "Win+KeyM", "F13", "F24"] {
        assert_eq!(set_global(&mut desk, "edit", allowed), Ok(()), "{allowed}");
    }
    for allowed in ["MediaPlayPause", "AudioVolumeMute"] {
        assert_eq!(set_global(&mut desk, "edit", allowed), Ok(()), "{allowed}");
    }
    // 之後也不能換成打字用的
    assert_eq!(set(&mut desk, "edit", "KeyM"), typing);
    assert_eq!(keys(&desk, "edit").as_deref(), Some("AudioVolumeMute"));
}

#[test]
fn 在其他程式中沒有意義的功能_不能設定並說明原因() {
    let mut desk = Desk::new();
    for (id, problem) in [
        ("mute", KeyProblem::Pointer),
        ("solo", KeyProblem::Pointer),
        (UNDO, KeyProblem::Window),
    ] {
        let refused = Err(Error::Shortcut(problem));
        assert_eq!(set_global(&mut desk, id, "Ctrl+KeyM"), refused, "{id}");
    }
}

fn confirming(function: Function) -> Function {
    match function {
        Function::Set {
            until,
            items,
            capture,
            ..
        } => Function::Set {
            until,
            items,
            capture,
            confirm: true,
        },
        other => other,
    }
}

fn change(desk: &mut Desk, id: &str, function: Function) {
    let mut pad = desk.core.layout().pads[id].clone();
    pad.function = function;
    desk.core.update_pad(id, pad).unwrap();
    desk.run();
}

#[test]
fn 按鈕要在視窗確認_在其他程式中不再有效_改回來後恢復() {
    let mut desk = Desk::new();
    let id = desk.pad(Until::Stay, Vec::new());
    set_global(&mut desk, &id, "Ctrl+KeyM").unwrap();
    let plain = desk.core.layout().pads[&id].function.clone();
    change(&mut desk, &id, confirming(plain.clone()));
    assert_eq!(global(&desk), []);
    let problem = KeyProblem::Pad(Reason::Confirm);
    assert_eq!(desk.core.global_problem(&id), Some(problem));
    let refused = Err(Error::Shortcut(problem));
    assert_eq!(set_global(&mut desk, &id, "Ctrl+KeyM"), refused);
    // 換按鍵不受影響
    set(&mut desk, &id, "Ctrl+KeyN").unwrap();
    change(&mut desk, &id, plain);
    assert_eq!(global(&desk), [(id, "Ctrl+KeyN".to_owned())]);
}

#[test]
fn 按下會開啟選單的按鈕_不能在其他程式中使用_依序換的可以() {
    let mut desk = Desk::new();
    let choose = |next| Function::Choose {
        next,
        choices: ["一", "二"]
            .map(|name| PadChoice {
                name: name.to_owned(),
                function: Function::set(Until::Stay, Vec::new()),
            })
            .into(),
        confirm: false,
    };
    let id = desk.function(choose(false));
    let refused = Err(Error::Shortcut(KeyProblem::Pad(Reason::Menu)));
    assert_eq!(set_global(&mut desk, &id, "Ctrl+KeyM"), refused);
    change(&mut desk, &id, choose(true));
    set_global(&mut desk, &id, "Ctrl+KeyM").unwrap();
    assert_eq!(global(&desk).len(), 1);
}

#[test]
fn 要確認的切換按鈕_亮著時可以從其他程式關掉_沒亮時不行() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let id = desk.pad(Until::Press, vec![mute_to(&mic, true)]);
    set_global(&mut desk, &id, "F13").unwrap();
    change(
        &mut desk,
        &id,
        confirming(Function::set(Until::Press, vec![mute_to(&mic, true)])),
    );
    assert_eq!(global(&desk), []);
    desk.press(&id);
    desk.press(&id);
    assert!(desk.muted(&mic));
    assert_eq!(global(&desk).len(), 1);
    let pressed = desk.core.press_pad(ELSEWHERE, &id, &[], desk.now);
    assert_eq!(pressed, Ok(Pressed::Done));
    desk.run();
    assert!(!desk.muted(&mic));
    assert_eq!(global(&desk), []);
}

/// 複製就是用同樣的內容新增一顆。
#[test]
fn 複製有快捷鍵的按鈕_新的沒有快捷鍵_原本的不變() {
    let mut desk = Desk::new();
    let id = desk.pad(Until::Stay, Vec::new());
    set(&mut desk, &id, "KeyM").unwrap();
    let copy = desk.function(desk.core.layout().pads[&id].function.clone());
    assert_eq!(keys(&desk, &copy), None);
    assert_eq!(keys(&desk, &id).as_deref(), Some("KeyM"));
}
