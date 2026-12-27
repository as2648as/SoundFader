//! 誰能連上管道，以及連線的格式。
#![allow(non_snake_case)]

use std::io;
use std::path::PathBuf;

use sf_pipe::{
    ConnectError, Hello, Listener, PROTOCOL, Refusal, Welcome, connect, pipe_name, read_line,
    write_line,
};
use tokio::io::BufReader;
use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::Security::{
    CREATE_RESTRICTED_TOKEN_FLAGS, CreateRestrictedToken, DuplicateToken, GetTokenInformation,
    ImpersonateLoggedOnUser, RevertToSelf, SID_AND_ATTRIBUTES, SecurityImpersonation,
    TOKEN_ALL_ACCESS, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::Owned;

fn data(test: &str) -> PathBuf {
    PathBuf::from(format!("C:/sf-pipe-test/{}/{test}", std::process::id()))
}

/// 以「不再具有目前使用者身分」的權杖執行，等於換成另一位使用者。
fn as_someone_else<T>(run: impl FnOnce() -> T) -> T {
    // SAFETY: 所有 handle 由 Owned 關閉；user 指向 buffer，呼叫期間有效。
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut token).unwrap();
        let token = Owned::new(token);
        let mut buffer = [0_u64; 32];
        let size = size_of_val(&buffer) as u32;
        let target = Some(buffer.as_mut_ptr().cast());
        GetTokenInformation(*token, TokenUser, target, size, &mut 0).unwrap();
        let user = [SID_AND_ATTRIBUTES {
            Sid: (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid,
            Attributes: 0,
        }];
        let mut restricted = HANDLE::default();
        let flags = CREATE_RESTRICTED_TOKEN_FLAGS(0);
        CreateRestrictedToken(*token, flags, Some(&user), None, None, &mut restricted).unwrap();
        let restricted = Owned::new(restricted);
        let mut other = HANDLE::default();
        DuplicateToken(*restricted, SecurityImpersonation, &mut other).unwrap();
        let other = Owned::new(other);
        ImpersonateLoggedOnUser(*other).unwrap();
        let result = run();
        RevertToSelf().unwrap();
        result
    }
}

#[tokio::test]
async fn 不是同一位使用者_不能連線() {
    let data = data("other-user");
    let _listener = Listener::bind(&data).unwrap();
    let name = pipe_name(&data);
    let error = as_someone_else(|| ClientOptions::new().open(&name)).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(ERROR_ACCESS_DENIED.0 as i32));
    // 同一位使用者可以
    ClientOptions::new().open(&name).unwrap();
}

#[tokio::test]
async fn 名稱已經被占用_不共用同一個管道() {
    let data = data("taken");
    let _other = ServerOptions::new().create(pipe_name(&data)).unwrap();
    assert!(Listener::bind(&data).is_err());
}

#[tokio::test]
async fn SoundFader沒有開_回報沒有執行() {
    let error = connect(&data("closed"), "ai").await.unwrap_err();
    assert!(matches!(error, ConnectError::NotRunning), "{error:?}");
}

#[tokio::test]
async fn 打招呼後_依回覆連線或得知被拒絕的原因() {
    let data = data("hello");
    let mut listener = Listener::bind(&data).unwrap();
    let refusal = Refusal {
        code: "denied".to_owned(),
        message: "沒有開放".to_owned(),
    };
    for error in [None, Some(refusal)] {
        let client = tokio::spawn({
            let data = data.clone();
            async move { connect(&data, "ai").await }
        });
        let mut server = BufReader::new(listener.accept().await.unwrap());
        let line = read_line(&mut server, 1024).await.unwrap().unwrap();
        let hello: Hello = serde_json::from_slice(&line).unwrap();
        assert_eq!((hello.client.as_str(), hello.protocol), ("ai", PROTOCOL));
        let welcome = Welcome {
            protocol: PROTOCOL,
            error: error.clone(),
        };
        write_line(&mut server, &welcome).await.unwrap();
        match (client.await.unwrap(), error) {
            (Ok(_), None) => {}
            (Err(ConnectError::Refused(actual)), Some(expected)) => assert_eq!(actual, expected),
            (result, _) => panic!("{:?}", result.map(|_| ())),
        }
    }
}

#[tokio::test]
async fn 一行太長_中斷而不是一直占用記憶體() {
    let mut line: &[u8] = b"0123456789";
    let error = read_line(&mut line, 5).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    let mut lines: &[u8] = b"01234\n56";
    assert_eq!(read_line(&mut lines, 5).await.unwrap().unwrap(), b"01234");
    // 沒寫完就結束的不算
    assert_eq!(read_line(&mut lines, 5).await.unwrap(), None);
}

#[test]
fn 同一個資料夾的不同寫法_管道名稱相同() {
    let name = |path: &str| pipe_name(&PathBuf::from(path));
    assert_eq!(
        name("C:/Users/Me/SoundFader"),
        name(r"c:\users\me\soundfader\")
    );
    assert_ne!(name("C:/Users/Me/SoundFader"), name("C:/Users/Me/Other"));
    // 分開建置的程式也要相同，所以寫死結果
    assert_eq!(name("C:/a"), r"\\.\pipe\SoundFader-7f89de91ebb8dc77");
}
