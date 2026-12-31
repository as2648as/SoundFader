//! 插件管理員：啟動、監看與重啟插件。
//!
//! 只透過 `sf-protocol` 的訊息和插件溝通，不認識插件控制的軟體。

mod connection;
mod deadline;
mod host;
mod job;
mod log;
mod package;
mod private;
mod process;
mod restart;
mod supervisor;

pub use connection::RequestError;
pub use host::{AlreadyRunning, Plugin, PluginHost, Timing};
pub use log::{Log, Logs};
pub use package::{PackageError, PluginPackage};
pub use supervisor::{End, Failure, PluginEvent, PluginEvents, PluginMessage};
