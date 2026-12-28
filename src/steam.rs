//! Narrow adapter for the current, local SF6 game title.
//! Every interface and its private pipe stay on one worker thread.
use crate::config::LIMIT;
mod interfaces;
use interfaces::{Client, Engine, Friends, Shared};
use std::{
    ffi::{CStr, c_char, c_void},
    mem,
    ptr::{self, NonNull},
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::{
            LibraryLoader::{GetModuleHandleExW, GetProcAddress},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
    },
    core::{PCWSTR, w},
};

const APP: u32 = 1_364_780;
const NOT_PLAYING: &str = "Waiting for Steam to show Street Fighter 6";
pub const UNSUPPORTED: &str = "Steam interface unavailable or incompatible. Title updates stopped.";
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
        Ok(Self(handle))
    }

    fn interface(&self, name: &CStr) -> Result<Obj> {
        type Factory = unsafe extern "C" fn(*const c_char, *mut i32) -> *mut c_void;
        let address = unsafe { GetProcAddress(self.0, c"CreateInterface".as_ptr().cast()) }
            .ok_or(UNSUPPORTED)?;
        self.code(address as *const c_void)?;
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

struct Pipe {
    module: Module,
    client: Client,
    pipe: i32,
    user: i32,
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.user > 0 {
                (self.client.release)(self.client.obj, self.pipe, self.user);
            }
            (self.client.close)(self.client.obj, self.pipe);
        }
    }
}

pub struct Session {
    _pipe: Pipe,
    friends: Friends,
    shared: Shared,
    channel: u32,
    owner: u64,
}

impl Session {
    pub fn open() -> Result<Self> {
        Self::connect(active_player().ok_or(NOT_PLAYING)?)
    }

    fn connect(owner: u64) -> Result<Self> {
        let module = Module::current()?;
        let client = module.interface(c"SteamClient020")?;
        let engine = module.interface(c"CLIENTENGINE_INTERFACE_VERSION005")?;
        unsafe {
            let client = Client::bind(&module, client)?;
            let engine = Engine::bind(&module, engine)?;
            let pipe = (client.create)(client.obj);
            if pipe <= 0 {
                return Err("Steam pipe unavailable");
            }
            let mut link = Pipe {
                module,
                client,
                pipe,
                user: 0,
            };
            let user = (link.client.connect)(link.client.obj, pipe);
            if user <= 0 {
                return Err("Steam user unavailable");
            }
            link.user = user;
            let friends =
                NonNull::new((engine.friends)(engine.obj, user, pipe)).ok_or(UNSUPPORTED)?;
            let friends = Friends::bind(&link.module, friends)?;
            let shared =
                NonNull::new((engine.shared)(engine.obj, user, pipe)).ok_or(UNSUPPORTED)?;
            let shared = Shared::bind(&link.module, shared)?;
            let channel = (shared.open)(shared.obj);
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
            let ok = (self.friends.game)(self.friends.obj, self.owner, info.as_mut_ptr());
            if !ok || info[0] != u64::from(APP) {
                return Err(NOT_PLAYING);
            }
            let value = (self.friends.title)(self.friends.obj, self.owner);
            interfaces::title(value)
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
            (self.shared.send)(
                self.shared.obj,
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
            (self.shared.close)(self.shared.obj, self.channel);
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

    // Opt-in local smoke test. The production plugin only uses an already
    // loaded module. Do not publish a title or launch a game for this test.
    #[test]
    #[ignore = "requires a running Steam client and SF6_TEST_STEAMCLIENT"]
    fn live_interfaces_read_only() {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        let path = std::path::PathBuf::from(std::env::var_os("SF6_TEST_STEAMCLIENT").unwrap());
        assert!(path.is_absolute() && path.file_name().unwrap() == "steamclient64.dll");
        // Normalize slash-separated absolute paths for dependent DLL lookup.
        let path = path.canonicalize().unwrap();
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let handle = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        assert!(!handle.is_null(), "{}", std::io::Error::last_os_error());
        let _module = Module(handle);
        let account = dword(
            w!("Software\\Valve\\Steam\\ActiveProcess"),
            w!("ActiveUser"),
        )
        .unwrap();
        assert_ne!(account, 0);
        let session = Session::connect(0x0110_0001_0000_0000 | u64::from(account)).unwrap();
        if active_player().is_some() {
            session.original_or_current().unwrap();
        } else {
            assert_eq!(session.original_or_current(), Err(NOT_PLAYING));
        }
    }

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
