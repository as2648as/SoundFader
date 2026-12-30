//! 接孔怎麼切成來源與輸出，接通的點怎麼分給推桿。
#![allow(non_snake_case)]

use sf_plugin_matrix::devices::{ActiveSide, Devices};
use sf_plugin_matrix::split::{Sound, Sounds, Spans, Split, Splits, auto, learn};
use sf_plugin_matrix::vban::{Point, Side};
use sf_plugin_matrix::{Target, page};
use sf_protocol::FieldKind;

fn side(id: &str) -> Side {
    Side::parse(id).unwrap()
}

fn device(id: &str, channels: u16) -> ActiveSide {
    ActiveSide {
        side: side(id),
        channels,
        running: true,
        device: None,
    }
}

/// 把 `1>3 2>4` 換成兩個插槽之間接通的點。
fn links(input: &str, output: &str, jacks: &str) -> Vec<Point> {
    let link = |jacks: &str| {
        let (from, to) = jacks.split_once('>').unwrap();
        Point {
            input: side(input).channel(from.parse().unwrap()),
            output: side(output).channel(to.parse().unwrap()),
        }
    };
    jacks.split_whitespace().map(link).collect()
}

fn chosen(splits: &[(&str, &str)]) -> Splits {
    let split = |(id, text): &(&str, &str)| {
        let split = Split {
            chosen: Spans::parse(text).unwrap(),
            learned: None,
        };
        (side(id), split)
    };
    splits.iter().map(split).collect()
}

/// 插槽都讀完後判斷。
fn settle(splits: &mut Splits, sides: &[ActiveSide], linked: &[Point]) -> Sounds {
    learn(splits, sides, linked, |_| true);
    Sounds::new(sides, splits, linked)
}

fn auto_text(splits: &Splits, id: &str) -> Option<String> {
    auto(&device(id, 8), splits).map(|spans| spans.to_string())
}

/// 代號與名稱後面的接孔。
fn names<'a>(sounds: &'a [Sound]) -> Vec<(String, &'a str)> {
    let name = |sound: &'a Sound| (sound.id(), sound.suffix.as_deref().unwrap_or(""));
    sounds.iter().map(name).collect()
}

fn named<const N: usize>(names: [(&str, &'static str); N]) -> Vec<(String, &'static str)> {
    names.map(|(id, suffix)| (id.to_owned(), suffix)).into()
}

/// 每支推桿的來源、輸出與接點數。
fn routes(sounds: &Sounds) -> Vec<(&str, &str, usize)> {
    let route = sounds.routes.iter();
    route
        .map(|route| (&*route.source, &*route.output, route.points.len()))
        .collect()
}

fn find<'a>(sounds: &'a [Sound], id: &str) -> &'a Sound {
    sounds.iter().find(|sound| sound.id() == id).unwrap()
}

/// 麥克風的 1→1 與 1→2 (有的輸出還有 2→2)，音樂的 1→1 與 2→2。
#[test]
fn 使用者的Matrix_麥克風與空軌道分開_每個來源在每個輸出各一支() {
    let sides = [
        device("ASIO64A.IN", 2),
        device("VAIO1.IN", 8),
        device("ASIO32.OUT", 2),
        device("WIN1.OUT", 8),
        device("ASIO64A.OUT", 2),
    ];
    let mut linked = links("ASIO64A.IN", "ASIO32.OUT", "1>1 1>2");
    linked.extend(links("ASIO64A.IN", "WIN1.OUT", "1>1 1>2 2>2"));
    linked.extend(links("ASIO64A.IN", "ASIO64A.OUT", "1>1 1>2 2>2"));
    linked.extend(links("VAIO1.IN", "ASIO32.OUT", "1>1 2>2"));
    linked.extend(links("VAIO1.IN", "WIN1.OUT", "1>1 2>2"));
    let sounds = settle(&mut Splits::new(), &sides, &linked);
    assert_eq!(
        names(&sounds.sources),
        named([("ASIO64A.IN", "1"), ("ASIO64A.IN/2", "2"), ("VAIO1.IN", "")])
    );
    assert_eq!(
        names(&sounds.outputs),
        named([("ASIO32.OUT", ""), ("WIN1.OUT", ""), ("ASIO64A.OUT", "")])
    );
    assert_eq!(
        routes(&sounds),
        [
            ("ASIO64A.IN", "ASIO32.OUT", 2),
            ("ASIO64A.IN", "ASIO64A.OUT", 2),
            ("ASIO64A.IN", "WIN1.OUT", 2),
            ("ASIO64A.IN/2", "ASIO64A.OUT", 1),
            ("ASIO64A.IN/2", "WIN1.OUT", 1),
            ("VAIO1.IN", "ASIO32.OUT", 2),
            ("VAIO1.IN", "WIN1.OUT", 2),
        ]
    );
}

/// 同一台虛擬 ASIO：Mic、Default、Chat、Browser 送到 Headphone、Screen、Output。
/// 每一列是接法、來源與輸出。
#[test]
fn 同一台ASIO的各種接法_判斷成來源與輸出() {
    let stereo = "1>1 2>2 1>3 2>4 1>5 2>6 3>1 4>2 3>3 4>4 3>5 4>6 \
                  5>1 6>2 5>3 6>4 5>5 6>6 7>1 8>2 7>3 8>4 7>5 8>6";
    let mono = "1>1 1>2 1>3 1>4 1>5 1>6 3>1 4>2 3>3 4>4 3>5 4>6 \
                5>1 6>2 5>3 6>4 5>5 6>6 7>1 8>2 7>3 8>4 7>5 8>6";
    let partial = "1>1 1>2 1>3 1>4 1>5 1>6 3>1 4>2 3>3 4>4 3>5 4>6 \
                   5>1 6>2 5>3 6>4 5>5 6>6 7>1 8>2 7>3 8>4";
    let straight = "1>1 2>2 3>3 4>4 5>5 6>6 7>7 8>8";
    for (jacks, sources, outputs) in [
        (stereo, "1-2,3-4,5-6,7-8", "1-2,3-4,5-6"),
        (mono, "1,3-4,5-6,7-8", "1-2,3-4,5-6"),
        (partial, "1,3-4,5-6,7-8", "1-2,3-4,5-6"),
        (straight, "1-8", "1-8"),
        // 後一個接孔多接了別的去處，或多了別的來源
        ("1>1 2>2 2>1", "1,2", "1-2"),
        ("1>1 2>2 5>2", "1-2,5", "1,2"),
        // 分不出是四聲道還是兩組雙聲道
        ("1>1 2>2 3>3 4>4", "1-4", "1-4"),
    ] {
        let sides = [device("VASIO8.IN", 8), device("VASIO8.OUT", 8)];
        let linked = links("VASIO8.IN", "VASIO8.OUT", jacks);
        let mut splits = Splits::new();
        learn(&mut splits, &sides, &linked, |_| true);
        assert_eq!(auto_text(&splits, "VASIO8.IN").unwrap(), sources, "{jacks}");
        assert_eq!(
            auto_text(&splits, "VASIO8.OUT").unwrap(),
            outputs,
            "{jacks}"
        );
    }
}

#[test]
fn 沒有接線的插槽_裝置列出整個_ASIO不列出() {
    let stopped = ActiveSide {
        running: false,
        ..device("WIN2.OUT", 2)
    };
    let sides = [device("VAIO4.IN", 8), device("ASIO64B.OUT", 64), stopped];
    let mut splits = Splits::new();
    let sounds = settle(&mut splits, &sides, &[]);
    assert_eq!(names(&sounds.sources), named([("VAIO4.IN", "")]));
    assert_eq!(names(&sounds.outputs), named([("WIN2.OUT", "")]));
    assert!(!find(&sounds.outputs, "WIN2.OUT").is_active);
    assert_eq!(auto_text(&splits, "VAIO4.IN").unwrap(), "1-8");
    assert_eq!(auto_text(&splits, "ASIO64B.OUT").unwrap(), "");
}

#[test]
fn 插槽還沒讀完_先不判斷也不列出() {
    let sides = [device("ASIO64A.IN", 2), device("VAIO1.OUT", 8)];
    let linked = links("ASIO64A.IN", "VAIO1.OUT", "1>1 1>2");
    let mut splits = Splits::new();
    assert!(!learn(&mut splits, &sides, &linked[..1], |_| false));
    assert_eq!(auto_text(&splits, "ASIO64A.IN"), None);
    assert!(
        Sounds::new(&sides, &splits, &linked[..1])
            .sources
            .is_empty()
    );
    assert!(learn(&mut splits, &sides, &linked, |_| true));
    assert!(!learn(&mut splits, &sides, &linked, |_| true));
    assert_eq!(auto_text(&splits, "ASIO64A.IN").unwrap(), "1");
}

/// 判斷成兩個來源之後，不因為接法變成左右對接就合併，全部拿掉也留著。
#[test]
fn 判斷過之後改接法_原本的聲音不變() {
    let sides = [device("ASIO64A.IN", 2), device("VAIO1.OUT", 8)];
    let mut splits = Splits::new();
    for jacks in ["1>1 1>2 2>2", "1>1 2>2", ""] {
        let linked = links("ASIO64A.IN", "VAIO1.OUT", jacks);
        let sounds = settle(&mut splits, &sides, &linked);
        assert_eq!(auto_text(&splits, "ASIO64A.IN").unwrap(), "1,2", "{jacks}");
        assert_eq!(sounds.sources.len(), 2);
    }
}

#[test]
fn 新出現的接孔_連著已有的聲音就加寬_否則另成一個() {
    let sides = [device("ASIO128.IN", 8), device("VAIO1.OUT", 8)];
    for (learned, jacks, expected) in [
        ("1-2", "1>1 2>2 3>3", "1-3"),
        ("2", "1>1 2>2", "1-2"),
        ("1-2", "1>1 2>2 3>1 4>2", "1-2,3-4"),
        // 已有的聲音之間不合併
        ("1,3", "1>1 2>2 3>3", "1-2,3"),
        ("1,2", "1>1 2>2 3>3", "1,2-3"),
    ] {
        let split = Split {
            chosen: Spans::default(),
            learned: Spans::parse(learned),
        };
        let mut splits = Splits::from([(side("ASIO128.IN"), split)]);
        let linked = links("ASIO128.IN", "VAIO1.OUT", jacks);
        learn(&mut splits, &sides, &linked, |_| true);
        assert_eq!(auto_text(&splits, "ASIO128.IN").unwrap(), expected);
    }
}

/// 改寬只吃掉重疊的部分，後面的起點不變；自動判斷的一直留著，所以拿掉指定就恢復。
#[test]
fn 使用者改寬_併入隔壁的接點_改回自動後恢復() {
    let sides = [device("ASIO128.IN", 8), device("ASIO32.OUT", 2)];
    let linked = links(
        "ASIO128.IN",
        "ASIO32.OUT",
        "1>1 2>2 3>1 4>2 5>1 6>2 7>1 8>2",
    );
    let mut splits = Splits::new();
    let before = settle(&mut splits, &sides, &linked);
    assert_eq!(before.sources.len(), 4);
    let split = splits.get_mut(&side("ASIO128.IN")).unwrap();
    split.chosen = Spans::parse("1-3").unwrap();
    let wide = settle(&mut splits, &sides, &linked);
    assert_eq!(auto_text(&splits, "ASIO128.IN").unwrap(), "1-2,3-4,5-6,7-8");
    assert_eq!(
        names(&wide.sources),
        named([
            ("ASIO128.IN", "1–3"),
            ("ASIO128.IN/4", "4"),
            ("ASIO128.IN/5", "5/6"),
            ("ASIO128.IN/7", "7/8"),
        ])
    );
    assert_eq!(
        routes(&wide),
        [
            ("ASIO128.IN", "ASIO32.OUT", 3),
            ("ASIO128.IN/4", "ASIO32.OUT", 1),
            ("ASIO128.IN/5", "ASIO32.OUT", 2),
            ("ASIO128.IN/7", "ASIO32.OUT", 2),
        ]
    );
    splits.get_mut(&side("ASIO128.IN")).unwrap().chosen = Spans::default();
    assert_eq!(settle(&mut splits, &sides, &linked), before);
}

#[test]
fn 使用者指定的聲音_沒有接通也列出() {
    let sides = [device("VAIO1.IN", 8), device("ASIO32.OUT", 4)];
    let splits = chosen(&[("VAIO1.IN", "1-2,3"), ("ASIO32.OUT", "3-4")]);
    let sounds = Sounds::new(&sides, &splits, &[]);
    assert_eq!(
        names(&sounds.sources),
        named([("VAIO1.IN", "1/2"), ("VAIO1.IN/3", "3")])
    );
    assert_eq!(names(&sounds.outputs), named([("ASIO32.OUT/3", "")]));
}

#[test]
fn 切分的文字_依接孔排列_格式不對或重疊時不接受() {
    assert_eq!(Spans::parse("3-4, 1,2").unwrap().to_string(), "1,2,3-4");
    for text in ["0", "2-1", "1-3,3-4", "1,,2", "a", "1-", "01", "~1"] {
        assert_eq!(Spans::parse(text), None, "{text}");
    }
}

#[test]
fn 裝置的接孔變少_整段不在的未連線_剩一部分的照常使用() {
    let splits = chosen(&[("ASIO32.OUT", "1-2,3-6,7-8")]);
    let sounds = Sounds::new(&[device("ASIO32.OUT", 4)], &splits, &[]);
    let states = sounds.outputs.iter();
    let states: Vec<_> = states
        .map(|sound| (sound.id(), sound.is_active, sound.jacks().count()))
        .collect();
    assert_eq!(
        states,
        [
            ("ASIO32.OUT".to_owned(), true, 2),
            ("ASIO32.OUT/3".to_owned(), true, 2),
            ("ASIO32.OUT/7".to_owned(), false, 0),
        ]
    );
}

#[test]
fn 新增路由_單聲道接左右兩個_其他的依序接到較窄的一邊() {
    let sides = [
        device("ASIO64A.IN", 4),
        device("VAIO1.IN", 8),
        device("VAIO1.OUT", 8),
        device("ASIO32.OUT", 4),
    ];
    let splits = chosen(&[("ASIO64A.IN", "1,2,3-4"), ("ASIO32.OUT", "1,3-4")]);
    let sounds = Sounds::new(&sides, &splits, &[]);
    for (source, output, expected) in [
        ("ASIO64A.IN/2", "VAIO1.OUT", &[(2, 1), (2, 2)][..]),
        ("ASIO64A.IN/2", "ASIO32.OUT", &[(2, 1)]),
        ("ASIO64A.IN/3", "VAIO1.OUT", &[(3, 1), (4, 2)]),
        ("ASIO64A.IN/3", "ASIO32.OUT/3", &[(3, 3), (4, 4)]),
        ("VAIO1.IN", "ASIO32.OUT/3", &[(1, 3), (2, 4)]),
        ("VAIO1.IN", "ASIO32.OUT", &[(1, 1)]),
    ] {
        let points = find(&sounds.sources, source).connect(find(&sounds.outputs, output));
        let jacks: Vec<_> = points
            .iter()
            .map(|point| (point.input.number, point.output.number))
            .collect();
        assert_eq!(jacks, expected, "{source} → {output}");
    }
}

#[test]
fn 設定頁的切分_只列ASIO與使用者切過的插槽() {
    let devices = Devices {
        sides: ["ASIO32.IN", "ASIO32.OUT", "VAIO1.IN", "VAIO2.IN"]
            .map(|id| device(id, 8))
            .into(),
        ..Devices::default()
    };
    let chosen = Split {
        chosen: Spans::parse("1-2,3-4").unwrap(),
        learned: None,
    };
    let splits = Splits::from([(side("VAIO2.IN"), chosen)]);
    let target = Target {
        port: 1,
        is_real: false,
    };
    let form = page::form(target, &devices, &splits);
    let listed: Vec<&str> = form
        .groups
        .iter()
        .flat_map(|group| &group.fields)
        .filter(|field| matches!(field.kind, FieldKind::Split { .. }))
        .map(|field| field.id.as_str())
        .collect();
    assert_eq!(
        listed,
        ["split.ASIO32.IN", "split.ASIO32.OUT", "split.VAIO2.IN"]
    );
}
