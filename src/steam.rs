//! Narrow adapter for the current, local SF6 game title.
//! Every interface and its private pipe stay on one worker thread.
use crate::config::LIMIT;
use sha2::{Digest, Sha256};
use std::{
    ffi::{CStr, OsString, c_char, c_void},
    fs, mem,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{self, NonNull},
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::{
            LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW, GetProcAddress},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
    },
    core::{PCWSTR, w},
};

const APP: u32 = 1_364_780;
// Steam client 11.36.18.21. Reverify all private interfaces before adding a build.
const SUPPORTED: [u8; 32] = [
    0x86, 0x73, 0x32, 0x71, 0x33, 0x7f, 0x4d, 0xa1, 0x21, 0xbe, 0x79, 0xdb, 0xf1, 0x11, 0x23, 0x73,
    0xff, 0xe1, 0xdc, 0x96, 0x48, 0x4e, 0x4f, 0x5d, 0x88, 0x82, 0xf4, 0xbd, 0xaf, 0xe0, 0xa8, 0xb1,
];
const NOT_PLAYING: &str = "Waiting for Steam to show Street Fighter 6";
pub const UNSUPPORTED: &str = "Unsupported Steam build. Title unchanged.";
type Obj = NonNull<c_void>;
type Result<T> = std::result::Result<T, &'static str>;

fn dword(path: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            name,
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            ptr::from_mut(&mut v).cast(),
            &mut size,
        )
    };
    (status == 0 && size == 4).then_some(v)
}

fn active_player() -> Option<u64> {
    if dword(w!("Software\\Valve\\Steam"), w!("RunningAppID"))? != APP {
        return None;
    }
    let account = dword(
        w!("Software\\Valve\\Steam\\ActiveProcess"),
        w!("ActiveUser"),
    )?;
    (account != 0).then_some(0x0110_0001_0000_0000 | u64::from(account))
}

struct Module(HMODULE);
impl Module {
    fn current() -> Result<Self> {
        // Take a reference only to the module that the game has already loaded.
        let mut handle = ptr::null_mut();
        if unsafe { GetModuleHandleExW(0, w!("steamclient64.dll"), &mut handle) } == 0 {
            return Err("Waiting for the in-game Steam client");
        }
        let module = Self(handle);
        let mut wide = vec![0u16; 32768];
        let len =
            unsafe { GetModuleFileNameW(handle, wide.as_mut_ptr(), wide.len() as u32) } as usize;
        if len == 0 || len >= wide.len() {
            return Err(UNSUPPORTED);
        }
        let path = PathBuf::from(OsString::from_wide(&wide[..len]));
        let bytes = fs::read(path).map_err(|_| "Could not verify Steam build")?;
        if Sha256::digest(&bytes).as_slice() != SUPPORTED {
            return Err(UNSUPPORTED);
        }
        Ok(module)
    }

    fn interface(&self, name: &CStr) -> Result<Obj> {
        type Factory = unsafe extern "C" fn(*const c_char, *mut i32) -> *mut c_void;
        let address = unsafe { GetProcAddress(self.0, c"CreateInterface".as_ptr().cast()) }
            .ok_or(UNSUPPORTED)?;
        let factory: Factory = unsafe { mem::transmute(address) };
        let mut error = -1;
        let object = unsafe { factory(name.as_ptr(), &mut error) };
        if error != 0 {
            return Err(UNSUPPORTED);
        }
        NonNull::new(object).ok_or(UNSUPPORTED)
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

// Each slot below has the x64 C++ ABI, with the owning object as the first argument.
// All calls are restricted to the exact checked image and versioned interfaces.
macro_rules! method {
    ($obj:expr, $slot:literal, ($($arg:ty),*) -> $out:ty) => {{
        type FnPtr = unsafe extern "system" fn(Obj, $($arg),*) -> $out;
        let vtable = *$obj.as_ptr().cast::<*const FnPtr>();
        *vtable.add($slot)
    }};
}

struct Pipe {
    _module: Module,
    client: Obj,
    pipe: i32,
    user: i32,
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.user > 0 {
                method!(self.client, 4, (i32,i32) -> ())(self.client, self.pipe, self.user);
            }
            method!(self.client, 1, (i32) -> bool)(self.client, self.pipe);
        }
    }
}

pub struct Session {
    _pipe: Pipe,
    friends: Obj,
    shared: Obj,
    channel: u32,
    owner: u64,
}

impl Session {
    pub fn open() -> Result<Self> {
        let owner = active_player().ok_or(NOT_PLAYING)?;
        let module = Module::current()?;
        let client = module.interface(c"SteamClient020")?;
        let engine = module.interface(c"CLIENTENGINE_INTERFACE_VERSION005")?;
        unsafe {
            let pipe = method!(client, 0, () -> i32)(client);
            if pipe <= 0 {
                return Err("Steam pipe unavailable");
            }
            let mut link = Pipe {
                _module: module,
                client,
                pipe,
                user: 0,
            };
            let user = method!(client, 2, (i32) -> i32)(client, pipe);
            if user <= 0 {
                return Err("Steam user unavailable");
            }
            link.user = user;
            let friends = NonNull::new(method!(engine, 13, (i32,i32) -> *mut c_void)(
                engine, user, pipe,
            ))
            .ok_or(UNSUPPORTED)?;
            let shared = NonNull::new(method!(engine, 69, (i32,i32) -> *mut c_void)(
                engine, user, pipe,
            ))
            .ok_or(UNSUPPORTED)?;
            let channel = method!(shared, 0, () -> u32)(shared);
            if channel == 0 || channel == u32::MAX {
                return Err("Steam connection unavailable");
            }
            Ok(Self {
                _pipe: link,
                friends,
                shared,
                channel,
                owner,
            })
        }
    }

    pub fn original_or_current(&self) -> Result<String> {
        if active_player() != Some(self.owner) {
            return Err(NOT_PLAYING);
        }
        // FriendGameInfo_t starts with the full 64-bit game ID. Leave room for
        // the other fields and require the exact game, not just the low bits.
        let mut info = [0u64; 16];
        unsafe {
            let ok = method!(self.friends, 23, (u64,*mut u64) -> bool)(
                self.friends,
                self.owner,
                info.as_mut_ptr(),
            );
            if !ok || info[0] != u64::from(APP) {
                return Err(NOT_PLAYING);
            }
            let value = method!(self.friends, 24, (u64) -> *const c_char)(self.friends, self.owner);
            if value.is_null() {
                return Err("Steam title unavailable");
            }
            CStr::from_ptr(value)
                .to_str()
                .map(str::to_owned)
                .map_err(|_| "Steam title unreadable")
        }
    }

    pub fn set_if_unchanged(&self, expected: &str, title: &str) -> Result<()> {
        if title.is_empty() || title.len() > LIMIT || title.contains(char::is_control) {
            return Err("Invalid title");
        }
        if self.original_or_current()? != expected {
            return Err("Steam title changed");
        }
        let message = game_title(title, std::process::id());
        let sent = unsafe {
            method!(self.shared, 2, (u32,*const u8,u32) -> bool)(
                self.shared,
                self.channel,
                message.as_ptr(),
                message.len() as u32,
            )
        };
        sent.then_some(()).ok_or("Steam did not accept the title")
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            method!(self.shared, 1, (u32) -> ())(self.shared, self.channel);
        }
    }
}

// CMsgClientGamesPlayed.GamePlayed { game_id, game_extra_info, process_id }.
// Both lengths fit a single varint byte even for a 63-byte title and max PID.
fn game_title(title: &str, mut pid: u32) -> Vec<u8> {
    let mut msg = Vec::with_capacity(96);
    msg.extend_from_slice(&(0x8000_0000u32 | 5410).to_le_bytes());
    msg.extend_from_slice(&[0, 0, 0, 0, 0x0a, 0, 0x11]);
    msg.extend_from_slice(&u64::from(APP).to_le_bytes());
    msg.extend_from_slice(&[0x3a, title.len() as u8]);
    msg.extend_from_slice(title.as_bytes());
    msg.push(0x48);
    while pid >= 128 {
        msg.push(pid as u8 | 0x80);
        pid >>= 7;
    }
    msg.push(pid as u8);
    msg[9] = (msg.len() - 10) as u8;
    msg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_real_app_id_and_utf8_byte_lengths() {
        let msg = game_title("训练", 300);
        assert_eq!(&msg[..9], &[0x22, 0x15, 0, 0x80, 0, 0, 0, 0, 10]);
        assert_eq!(msg[9] as usize, msg.len() - 10);
        assert_eq!(&msg[11..19], &1364780u64.to_le_bytes());
        assert_eq!(&msg[19..21], &[0x3a, 6]);
        assert_eq!(&msg[21..27], "训练".as_bytes());
        assert_eq!(&msg[27..], &[0x48, 0xac, 2]);
        assert!(game_title(&"x".repeat(LIMIT), u32::MAX)[9] < 128);
    }
}
