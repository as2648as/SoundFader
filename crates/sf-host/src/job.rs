//! Windows Job Object：讓插件和它開啟的程式一起結束，主程式當掉時也一樣。

use std::os::windows::io::RawHandle;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};
use windows::core::{Error, Owned, PCWSTR, Result};

/// 關閉最後一個 handle 時，Windows 會結束裡面的所有程式；主程式不論怎麼結束都會關閉它。
pub struct Job(Owned<HANDLE>);

// SAFETY: Job Object 的 handle 可以在任何執行緒使用。
unsafe impl Send for Job {}
// SAFETY: 同上，所有操作都由系統同步。
unsafe impl Sync for Job {}

impl Job {
    pub fn new() -> Result<Self> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: 剛建立的 handle 只由 Job 持有；limits 在呼叫期間有效，長度與型別相符。
        unsafe {
            let job = Self(Owned::new(CreateJobObjectW(None, PCWSTR::null())?));
            SetInformationJobObject(
                *job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            Ok(job)
        }
    }

    /// 程式必須是暫停狀態，否則它可能已經開啟了不受管理的子程式。
    pub fn adopt(&self, process: RawHandle, process_id: u32) -> Result<()> {
        // SAFETY: process 由呼叫端持有，呼叫期間有效。
        unsafe { AssignProcessToJobObject(*self.0, HANDLE(process))? };
        resume(process_id)
    }

    /// 立刻結束裡面的所有程式。
    pub fn kill(&self) {
        // SAFETY: handle 由 self 持有。失敗只會發生在程式都已經結束時。
        let _ = unsafe { TerminateJobObject(*self.0, 1) };
    }
}

/// 標準函式庫不提供主執行緒的 handle，只能從系統的執行緒清單找。
fn resume(process_id: u32) -> Result<()> {
    // SAFETY: 所有 handle 都由 Owned 關閉；entry 在呼叫期間有效，dwSize 依規定先填好。
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?);
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        Thread32First(*snapshot, &mut entry)?;
        while entry.th32OwnerProcessID != process_id {
            Thread32Next(*snapshot, &mut entry)?;
        }
        let thread = Owned::new(OpenThread(
            THREAD_SUSPEND_RESUME,
            false,
            entry.th32ThreadID,
        )?);
        if ResumeThread(*thread) == u32::MAX {
            return Err(Error::from_thread());
        }
    }
    Ok(())
}
