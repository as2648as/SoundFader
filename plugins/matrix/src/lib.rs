//! VB-Audio Matrix 插件。
//!
//! - [`vban`]：指令與回覆的文字格式，只有這裡能產生送給 Matrix 的內容。
//! - [`devices`]：把 Matrix 的插槽換成群組、來源與推桿。
//! - [`engine`]：排程、讀回與離線判斷。不碰網路與時鐘，所以能用虛擬時間測試。
//! - [`system`]：向 Windows 查詢 Matrix 是否在執行，以及音效裝置識別碼。

pub mod devices;
pub mod engine;
pub mod system;
pub mod vban;

/// 真的 Matrix 使用的連接埠。
const MATRIX_PORT: u16 = 6980;

/// 依啟動參數決定連到哪裡。沒有預設值，開發與測試才不會不小心連到使用中的 Matrix。
pub fn target_port(arguments: impl IntoIterator<Item = String>) -> Result<u16, String> {
    let arguments: Vec<String> = arguments.into_iter().collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["--real"] => Ok(MATRIX_PORT),
        ["--port", port] => match port.parse() {
            Ok(MATRIX_PORT) => Err(format!(
                "{MATRIX_PORT} 是真的 Matrix 使用的連接埠，要連到它請改用 --real"
            )),
            Ok(port) if port > 0 => Ok(port),
            _ => Err(format!("--port 的「{port}」不是連接埠")),
        },
        _ => Err("請加上 --real 連到真的 Matrix，或用 --port <連接埠> 連到假的 Matrix".to_owned()),
    }
}
