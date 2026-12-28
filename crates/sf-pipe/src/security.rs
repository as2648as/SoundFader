//! 誰可以打開管道，以及管道是誰建立的。

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    EqualSid, GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, Owned, PWSTR};

/// 由系統配置的記憶體。
struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: 指標由要求我們用 LocalFree 釋放的 API 取得，而且只釋放一次。
        unsafe { LocalFree(Some(HLOCAL(self.0))) };
    }
}

pub struct Security(Local);

// SAFETY: 建立後只會讀取，可以在任何執行緒使用。
unsafe impl Send for Security {}

impl Security {
    /// 只有目前的使用者能連線。
    ///
    /// 另外拒絕從網路登入的連線，並擋下權限較低的沙箱程式 (例如瀏覽器分頁)，它們也以同一位使用者執行。
    pub fn current_user_only() -> io::Result<Self> {
        let user = User::current()?.to_text()?;
        let rules = format!("O:{user}D:P(D;;GA;;;NU)(A;;GA;;;{user})S:(ML;;NWNR;;;ME)");
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: 成功時 descriptor 指向新配置的記憶體，由 Local 釋放。
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(rules),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;
        }
        Ok(Self(Local(descriptor.0)))
    }

    /// 只在 `self` 存在期間有效。
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }
}

/// 目前的使用者。用 u64 存放，`TOKEN_USER` 的位址才會對齊。
struct User(Vec<u64>);

impl User {
    fn current() -> io::Result<Self> {
        let mut token = HANDLE::default();
        let mut length = 0;
        // SAFETY: token 由 Owned 關閉；緩衝區的長度由系統提供。
        unsafe {
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
            let token = Owned::new(token);
            // 第一次只詢問需要多長，一定會回報長度不足
            let _ = GetTokenInformation(*token, TokenUser, None, 0, &mut length);
            let mut buffer = vec![0_u64; (length as usize).div_ceil(size_of::<u64>())];
            let target = buffer.as_mut_ptr().cast();
            GetTokenInformation(*token, TokenUser, Some(target), length, &mut length)?;
            Ok(Self(buffer))
        }
    }

    fn sid(&self) -> PSID {
        // SAFETY: 內容由 GetTokenInformation 填入，開頭就是 TOKEN_USER。
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    fn to_text(&self) -> io::Result<String> {
        let mut text = PWSTR::null();
        // SAFETY: SID 在 self 存在期間有效；text 由 Local 釋放。
        unsafe {
            ConvertSidToStringSidW(self.sid(), &mut text)?;
            let _owner = Local(text.0.cast());
            text.to_string().map_err(io::Error::other)
        }
    }
}

pub fn is_owned_by_current_user(pipe: &impl AsRawHandle) -> io::Result<bool> {
    let user = User::current()?;
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: owner 指向 descriptor 內部，descriptor 在比較完之後才釋放。
    unsafe {
        let result = GetSecurityInfo(
            HANDLE(pipe.as_raw_handle()),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            Some(&mut descriptor),
        );
        if result != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(result.0 as i32));
        }
        let _owner = Local(descriptor.0);
        Ok(EqualSid(owner, user.sid()).is_ok())
    }
}
