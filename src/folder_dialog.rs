//! The Windows folder picker, opened from the Projects window.

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

const MAX_PATH: usize = 260;
const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
const BIF_NEWDIALOGSTYLE: u32 = 0x0040;
const COINIT_APARTMENTTHREADED: u32 = 0x2;

#[repr(C)]
struct BrowseInfoW {
    hwnd_owner: *mut c_void,
    pidl_root: *mut c_void,
    display_name: *mut u16,
    title: *const u16,
    flags: u32,
    callback: *const c_void,
    lparam: isize,
    image: i32,
}

#[link(name = "shell32")]
extern "system" {
    fn SHBrowseForFolderW(info: *mut BrowseInfoW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, path: *mut u16) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *const c_void, init: u32) -> i32;
    fn CoTaskMemFree(ptr: *const c_void);
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
}

/// Shows the folder dialog, modal to the window in front. Returns the chosen folder, or None if cancelled.
pub fn pick_folder() -> Option<PathBuf> {
    let title: Vec<u16> = "Choose the project folder\0".encode_utf16().collect();
    let mut display_name = [0u16; MAX_PATH];
    let mut info = BrowseInfoW {
        hwnd_owner: unsafe { GetForegroundWindow() },
        pidl_root: std::ptr::null_mut(),
        display_name: display_name.as_mut_ptr(),
        title: title.as_ptr(),
        flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        callback: std::ptr::null(),
        lparam: 0,
        image: 0,
    };
    unsafe {
        // The new-style dialog needs COM in a single-threaded apartment. The result is ignored:
        // S_FALSE and RPC_E_CHANGED_MODE both mean COM is already usable on this thread.
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED);
        let pidl = SHBrowseForFolderW(&mut info);
        if pidl.is_null() {
            return None;
        }
        let mut path = [0u16; MAX_PATH];
        let found = SHGetPathFromIDListW(pidl, path.as_mut_ptr());
        CoTaskMemFree(pidl);
        if found == 0 {
            return None;
        }
        let len = path.iter().position(|&c| c == 0).unwrap_or(MAX_PATH);
        Some(PathBuf::from(OsString::from_wide(&path[..len])))
    }
}
