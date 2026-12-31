use std::process::Command;

fn main() {
    // 紀錄檔要看得出是哪一次建置；提交或切換分支後重新讀取
    let commit = git(&["rev-parse", "--short=12", "HEAD"]);
    println!(
        "cargo:rustc-env=SOUNDFADER_COMMIT={}",
        commit.as_deref().unwrap_or("unknown")
    );
    if let Some(log) = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "logs/HEAD",
    ]) {
        println!("cargo:rerun-if-changed={log}");
    }
    tauri_build::build()
}

/// 不是 Git 的資料夾，或沒有安裝 Git 時是 `None`。
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}
