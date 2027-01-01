//! 系統匣圖示上的滾輪。
//!
//! Windows 不會把滾輪送給圖示，所以滑鼠在圖示上時另外接收滑鼠的輸入 (Raw Input)。收到的只是副本，
//! 不會拖慢滑鼠，也不能阻止底下的視窗捲動。移開後馬上停止。

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::PtInRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::{
    GetRawInputData, GetRegisteredRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTDEVICE_FLAGS, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEMOUSE,
    RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, HWND_MESSAGE, RI_MOUSE_WHEEL, RegisterClassW,
    WHEEL_DELTA, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT, WNDCLASSW,
};
use windows::core::{Result, w};

/// HID 的滑鼠。
const MOUSE: (u16, u16) = (1, 2);

thread_local! {
    static WHEEL: RefCell<Option<Wheel>> = const { RefCell::new(None) };
}

struct Wheel {
    window: HWND,
    /// 正在接收時，圖示在桌面上的範圍
    icon: Option<RECT>,
    /// 原本接收滑鼠的視窗。一個程式只能登記一個，所以停止時要還給它
    before: Option<RAWINPUTDEVICE>,
    notches: Notches,
    turned: Rc<dyn Fn(i32)>,
}

/// 準備接收，`turned` 收到滾了幾格，往上是正的。
///
/// 之後的 [`enter`] 與 [`leave`] 要在同一個執行緒呼叫，而且它要處理視窗訊息。
pub fn listen(turned: impl Fn(i32) + 'static) -> Result<()> {
    let window = create_window()?;
    WHEEL.set(Some(Wheel {
        window,
        icon: None,
        before: None,
        notches: Notches::default(),
        turned: Rc::new(turned),
    }));
    Ok(())
}

/// 滑鼠在圖示上；`icon` 是它在桌面上的範圍。
pub fn enter(icon: RECT) {
    WHEEL.with_borrow_mut(|wheel| {
        let Some(wheel) = wheel else { return };
        if wheel.icon.replace(icon).is_none() {
            wheel.before = registered_mouse();
            // 收不到滾輪時，其他操作照常
            let _ = register(RAWINPUTDEVICE {
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: wheel.window,
                ..mouse()
            });
        }
    });
}

/// 滑鼠離開圖示。
pub fn leave() {
    WHEEL.with_borrow_mut(|wheel| {
        if let Some(wheel) = wheel {
            wheel.stop();
        }
    });
}

impl Wheel {
    fn stop(&mut self) {
        if self.icon.take().is_none() {
            return;
        }
        self.notches = Notches::default();
        let _ = register(self.before.take().unwrap_or(RAWINPUTDEVICE {
            dwFlags: RIDEV_REMOVE,
            ..mouse()
        }));
    }

    /// 收到滑鼠的輸入；回傳滿了幾格。
    fn input(&mut self, input: HRAWINPUT) -> i32 {
        // 只移動一下就停住時，離開圖示不會收到通知，所以每次都要確認
        if !self.icon.is_some_and(|icon| is_over(&icon)) {
            self.stop();
            return 0;
        }
        self.notches.add(wheel_of(input))
    }
}

/// 觸控板與高解析度滾輪一次送出的量不到一格，要累積。
#[derive(Default)]
struct Notches {
    rest: i32,
}

impl Notches {
    fn add(&mut self, delta: i32) -> i32 {
        self.rest += delta;
        let notches = self.rest / WHEEL_DELTA as i32;
        self.rest %= WHEEL_DELTA as i32;
        notches
    }
}

const fn mouse() -> RAWINPUTDEVICE {
    RAWINPUTDEVICE {
        usUsagePage: MOUSE.0,
        usUsage: MOUSE.1,
        dwFlags: RAWINPUTDEVICE_FLAGS(0),
        hwndTarget: HWND(std::ptr::null_mut()),
    }
}

fn register(device: RAWINPUTDEVICE) -> Result<()> {
    // SAFETY: 長度和型別相符；視窗由這個執行緒建立，或是原本就登記的。
    unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) }
}

/// 這個程式目前登記來接收滑鼠的視窗。
fn registered_mouse() -> Option<RAWINPUTDEVICE> {
    let size = size_of::<RAWINPUTDEVICE>() as u32;
    let mut count = 0;
    // SAFETY: 第一次只詢問數量；第二次的緩衝區就是這個長度。
    let devices = unsafe {
        GetRegisteredRawInputDevices(None, &mut count, size);
        let mut devices = vec![RAWINPUTDEVICE::default(); count as usize];
        let read = GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &mut count, size);
        // 失敗時是 u32::MAX
        devices.truncate(if read == u32::MAX { 0 } else { read as usize });
        devices
    };
    let mut devices = devices.into_iter();
    devices.find(|device| (device.usUsagePage, device.usUsage) == MOUSE)
}

fn is_over(icon: &RECT) -> bool {
    let mut point = POINT::default();
    // SAFETY: point 在呼叫期間有效。
    unsafe { GetCursorPos(&mut point).is_ok() && PtInRect(icon, point).as_bool() }
}

/// 滾動的量；不是滾輪時是 0。
fn wheel_of(input: HRAWINPUT) -> i32 {
    let (mut data, mut size) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
    let header = size_of::<RAWINPUTHEADER>() as u32;
    // SAFETY: data 在呼叫期間有效，長度已填好；確認是滑鼠後才讀滑鼠的欄位。
    unsafe {
        let data_at = Some((&raw mut data).cast());
        let read = GetRawInputData(input, RID_INPUT, data_at, &mut size, header);
        if read == u32::MAX || data.header.dwType != RIM_TYPEMOUSE.0 {
            return 0;
        }
        let buttons = data.data.mouse.Anonymous.Anonymous;
        if u32::from(buttons.usButtonFlags) & RI_MOUSE_WHEEL == 0 {
            return 0;
        }
        // 往下時是負的，以無號的欄位送來
        i32::from(buttons.usButtonData.cast_signed())
    }
}

/// 只用來接收輸入，不會顯示。用到程式結束。
fn create_window() -> Result<HWND> {
    // SAFETY: 名稱都是常數；類別與視窗由系統在程式結束時收回。
    unsafe {
        let module = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle_message),
            hInstance: module,
            lpszClassName: w!("SoundFader Icon Wheel"),
            ..WNDCLASSW::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(module),
            None,
        )
    }
}

unsafe extern "system" fn handle_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INPUT {
        let turned = WHEEL.with_borrow_mut(|wheel| {
            let wheel = wheel.as_mut()?;
            let notches = wheel.input(HRAWINPUT(lparam.0 as _));
            (notches != 0).then(|| (wheel.turned.clone(), notches))
        });
        if let Some((turned, notches)) = turned {
            turned(notches);
        }
    }
    // SAFETY: 由系統以有效的 hwnd 呼叫；輸入的資料要由系統收回。
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 滾輪不到一格_累積到一格才算_往回滾先抵銷() {
        let mut notches = Notches::default();
        let turned = [40, 40, 40, -60, -60, 240, -30].map(|delta| notches.add(delta));
        assert_eq!(turned, [0, 0, 1, 0, -1, 2, 0]);
    }

    #[test]
    fn 離開圖示_滑鼠的輸入還給原本接收的視窗() {
        let other = create_window().unwrap();
        register(RAWINPUTDEVICE {
            hwndTarget: other,
            ..mouse()
        })
        .unwrap();
        listen(|_| {}).unwrap();
        let target = || registered_mouse().map(|device| device.hwndTarget);
        for _ in 0..2 {
            enter(RECT::default());
            // 移動時會再通知一次，不能把自己當成原本的
            enter(RECT::default());
            assert_ne!(target(), Some(other));
            leave();
            assert_eq!(target(), Some(other));
        }

        register(RAWINPUTDEVICE {
            dwFlags: RIDEV_REMOVE,
            ..mouse()
        })
        .unwrap();
        enter(RECT::default());
        leave();
        assert_eq!(target(), None);
    }
}
