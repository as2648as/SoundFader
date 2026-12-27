//! 切換預設裝置與移動程式。
//!
//! Windows 沒有公開這兩項功能，這裡使用未公開的介面。介面的識別碼不符時，取得介面就會失敗，
//! 只停用該項功能，不影響音量與靜音。

#![allow(non_snake_case)]

use std::ffi::c_void;

use windows::Win32::Media::Audio::{
    ERole, IMMDeviceEnumerator, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, Result};
use windows_core::interface;

use super::{device_id, device_path, pcwstr, take_string, wide};
use crate::audio::Assigned;

const POLICY_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// 切換預設裝置。前面的方法只佔位置，不會呼叫。
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn Reserved0(&self) -> HRESULT;
    fn Reserved1(&self) -> HRESULT;
    fn Reserved2(&self) -> HRESULT;
    fn Reserved3(&self) -> HRESULT;
    fn Reserved4(&self) -> HRESULT;
    fn Reserved5(&self) -> HRESULT;
    fn Reserved6(&self) -> HRESULT;
    fn Reserved7(&self) -> HRESULT;
    fn Reserved8(&self) -> HRESULT;
    fn Reserved9(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
}

/// 指定程式的輸出裝置，Windows 11 的版本。前面的方法只佔位置，不會呼叫。
#[interface("ab3d4648-e242-459f-b02f-541c70306324")]
unsafe trait IAudioPolicyConfig: IUnknown {
    // IInspectable 的三個方法
    fn Inspectable0(&self) -> HRESULT;
    fn Inspectable1(&self) -> HRESULT;
    fn Inspectable2(&self) -> HRESULT;
    fn Reserved0(&self) -> HRESULT;
    fn Reserved1(&self) -> HRESULT;
    fn Reserved2(&self) -> HRESULT;
    fn Reserved3(&self) -> HRESULT;
    fn Reserved4(&self) -> HRESULT;
    fn Reserved5(&self) -> HRESULT;
    fn Reserved6(&self) -> HRESULT;
    fn Reserved7(&self) -> HRESULT;
    fn Reserved8(&self) -> HRESULT;
    fn Reserved9(&self) -> HRESULT;
    fn Reserved10(&self) -> HRESULT;
    fn Reserved11(&self) -> HRESULT;
    fn Reserved12(&self) -> HRESULT;
    fn Reserved13(&self) -> HRESULT;
    fn Reserved14(&self) -> HRESULT;
    fn Reserved15(&self) -> HRESULT;
    fn Reserved16(&self) -> HRESULT;
    fn Reserved17(&self) -> HRESULT;
    fn Reserved18(&self) -> HRESULT;
    fn SetPersistedDefaultAudioEndpoint(
        &self,
        process_id: u32,
        flow: i32,
        role: i32,
        device: *mut c_void,
    ) -> HRESULT;
    fn GetPersistedDefaultAudioEndpoint(
        &self,
        process_id: u32,
        flow: i32,
        role: i32,
        device: *mut *mut c_void,
    ) -> HRESULT;
}

pub struct Policy {
    default: Option<IPolicyConfig>,
    programs: Option<IAudioPolicyConfig>,
}

impl Policy {
    pub fn open() -> Self {
        // SAFETY: 只取得介面。識別碼不符時會失敗，不會得到錯誤的介面
        unsafe {
            Self {
                default: CoCreateInstance(&POLICY_CLIENT, None, CLSCTX_ALL)
                    .inspect_err(|error| eprintln!("不能切換預設裝置：{error}"))
                    .ok(),
                programs: RoGetActivationFactory(&HSTRING::from(
                    "Windows.Media.Internal.AudioPolicyConfig",
                ))
                .inspect_err(|error| eprintln!("不能移動程式：{error}"))
                .ok(),
            }
        }
    }

    pub fn can_set_default(&self) -> bool {
        self.default.is_some()
    }

    pub fn set_default_device(&self, devices: &IMMDeviceEnumerator, device: &str) -> Result<()> {
        let Some(policy) = &self.default else {
            return Err(unsupported());
        };
        // SAFETY: 字串由 take_string 釋放；沒有預設裝置時得到 None
        let current = |role| unsafe {
            let device = devices.GetDefaultAudioEndpoint(eRender, role).ok()?;
            Some(take_string(device.GetId().ok()?))
        };
        // 使用者替通訊另外選了裝置時，不去更改它
        let shares_device = current(eCommunications) == current(eMultimedia);
        let id = wide(device);
        for role in [eConsole, eMultimedia, eCommunications] {
            if role != eCommunications || shares_device {
                // SAFETY: id 以零結尾，並在呼叫期間有效
                unsafe { policy.SetDefaultEndpoint(pcwstr(&id), role) }.ok()?;
            }
        }
        Ok(())
    }

    pub fn assigned_device(&self, process_id: u32) -> Option<Assigned> {
        let policy = self.programs.as_ref()?;
        let mut path = HSTRING::new();
        // SAFETY: HSTRING 和指標的大小相同，傳回的字串由 path 接手並釋放
        unsafe {
            policy.GetPersistedDefaultAudioEndpoint(
                process_id,
                eRender.0,
                eMultimedia.0,
                (&raw mut path).cast(),
            )
        }
        .ok()
        .ok()?;
        Some(if path.is_empty() {
            Assigned::Default
        } else {
            Assigned::Device(device_id(&path.to_string_lossy()).to_owned())
        })
    }

    pub fn assign_device(&self, process_id: u32, assigned: &Assigned) -> Result<()> {
        let Some(policy) = &self.programs else {
            return Err(unsupported());
        };
        // 空字串代表清除指定，回到跟隨 Windows 預設
        let path = match assigned {
            Assigned::Default => HSTRING::new(),
            Assigned::Device(id) => device_path(id),
        };
        for role in [eConsole, eMultimedia] {
            // SAFETY: 只借用 path 的 HSTRING，它在呼叫期間有效，也不會被接手
            unsafe {
                let device: *mut c_void = std::mem::transmute_copy(&path);
                policy.SetPersistedDefaultAudioEndpoint(process_id, eRender.0, role.0, device)
            }
            .ok()?;
        }
        Ok(())
    }
}

fn unsupported() -> windows::core::Error {
    windows::core::Error::from_hresult(windows::Win32::Foundation::E_NOTIMPL)
}
