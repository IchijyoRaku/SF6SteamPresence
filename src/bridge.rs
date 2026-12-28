//! Prefixes of the REFramework 1.15 C API and the Lua 5.4.3 C API.
use crate::{config, game, profile, sdk, worker};
use std::ffi::{c_char, c_int, c_void};
use std::ptr;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleHandleExW,
};

type Lua = *mut c_void;
type Callback = unsafe extern "C" fn(Lua) -> c_int;
type Register = unsafe extern "C" fn(unsafe extern "C" fn(Lua)) -> bool;

#[repr(C)]
pub struct Version {
    major: c_int,
    minor: c_int,
    patch: c_int,
    game: *const c_char,
}

#[repr(C)]
struct Functions {
    created: Register,
    destroyed: Register,
    present: usize,
    pre_application_entry: usize,
    post_application_entry: unsafe extern "C" fn(*const c_char, unsafe extern "C" fn()) -> bool,
    lua_lock_to_delete_state: [usize; 10],
    on_imgui_frame: crate::overlay::Register,
}

#[repr(C)]
pub struct Parameters {
    module: *mut c_void,
    version: *const Version,
    functions: *const Functions,
    renderer: *const c_void,
    sdk: *const sdk::SdkData,
}

unsafe extern "C" {
    fn lua_tolstring(l: Lua, idx: c_int, size: *mut usize) -> *const c_char;
    fn lua_pushinteger(l: Lua, value: i64);
    fn lua_pushcclosure(l: Lua, cb: Callback, count: c_int);
    fn lua_setglobal(l: Lua, name: *const c_char);
    fn lua_pushlstring(l: Lua, bytes: *const c_char, len: usize) -> *const c_char;
}

// The Lua-facing API only edits configuration and displays read-only
// diagnostics. No script can submit an artificial game state to the worker.
unsafe fn argument(l: Lua) -> Option<String> {
    let mut length = 0;
    let data = unsafe { lua_tolstring(l, 1, &mut length) };
    if data.is_null() || length > 128 * 1024 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), length) };
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

unsafe fn push(l: Lua, text: &str) -> c_int {
    unsafe {
        lua_pushlstring(l, text.as_ptr().cast(), text.len());
    }
    1
}

unsafe extern "C" fn save(l: Lua) -> c_int {
    let error = unsafe { argument(l) }
        .ok_or_else(|| "JSON 编码错误".to_string())
        .and_then(|s| profile::save(&s))
        .err()
        .unwrap_or_default();
    unsafe { push(l, &error) }
}

unsafe extern "C" fn preview(l: Lua) -> c_int {
    let text = unsafe { argument(l) }
        .map(|s| worker::preview(&s))
        .unwrap_or_else(|| "JSON 编码错误".into());
    unsafe { push(l, &text) }
}

unsafe extern "C" fn settings(l: Lua) -> c_int {
    unsafe { push(l, &profile::settings()) }
}
unsafe extern "C" fn defaults(l: Lua) -> c_int {
    unsafe { push(l, config::DEFAULTS) }
}
unsafe extern "C" fn status(l: Lua) -> c_int {
    unsafe { push(l, &worker::status()) }
}
unsafe extern "C" fn revision(l: Lua) -> c_int {
    unsafe {
        lua_pushinteger(l, profile::revision());
    }
    1
}

unsafe extern "C" fn created(l: Lua) {
    if l.is_null() {
        return;
    }
    for (name, callback) in [
        (c"sf6_presence_settings", settings as Callback),
        (c"sf6_presence_defaults", defaults),
        (c"sf6_presence_save", save),
        (c"sf6_presence_preview", preview),
        (c"sf6_presence_revision", revision),
        (c"sf6_presence_status", status),
    ] {
        unsafe {
            lua_pushcclosure(l, callback, 0);
            lua_setglobal(l, name.as_ptr());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reframework_plugin_required_version(version: *mut Version) {
    if !version.is_null() {
        unsafe {
            version.write(Version {
                major: 1,
                minor: 15,
                patch: 0,
                game: c"SF6".as_ptr(),
            });
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reframework_plugin_initialize(param: *const Parameters) -> bool {
    let Some(args) = (unsafe { param.as_ref() }) else {
        return false;
    };
    let Some(functions) = (unsafe { args.functions.as_ref() }) else {
        return false;
    };
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if !exe
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("StreetFighter6.exe"))
    {
        return false;
    }
    let Some(root) = exe.parent() else {
        return false;
    };
    // Callback pointers and the worker are process-lifetime, like REFramework.
    // Do not start threads, wait for Steam or call Lua under the DllMain loader lock.
    let mut handle = ptr::null_mut();
    let pinned = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            created as *const () as *const u16,
            &mut handle,
        )
    };
    if pinned == 0 {
        return false;
    }
    if unsafe { sdk::install(args.sdk) }.is_none() {
        return false;
    }
    profile::init(root.join("reframework/data/SF6SteamPresence.json"));
    if !unsafe {
        (functions.post_application_entry)(c"UpdateBehavior".as_ptr(), game::after_update)
    } {
        return false;
    }
    // The VM may be recreated, unavailable or paused. The native sampler
    // and its timeout are independent of both the UI and the Lua lifecycle.
    unsafe {
        (functions.created)(created);
    }
    if !unsafe { crate::overlay::register(args.module, functions.on_imgui_frame) } {
        worker::no_overlay();
    }
    worker::start();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    unsafe extern "C" {
        fn luaL_newstate() -> Lua;
        fn luaL_openlibs(l: Lua);
        fn luaL_loadstring(l: Lua, text: *const c_char) -> c_int;
        fn lua_pcallk(
            l: Lua,
            args: c_int,
            results: c_int,
            err: c_int,
            ctx: isize,
            k: *const c_void,
        ) -> c_int;
        fn lua_close(l: Lua);
    }

    #[test]
    fn native_imgui_callback_matches_reframework_115() {
        assert_eq!(std::mem::offset_of!(Functions, on_imgui_frame), 15 * 8);
        assert_eq!(
            std::mem::offset_of!(Functions, post_application_entry),
            4 * 8
        );
    }

    #[test]
    fn configuration_only_lua_bridge_and_ui() {
        unsafe {
            let l = luaL_newstate();
            assert!(!l.is_null());
            luaL_openlibs(l);
            created(l);
            let plugin = include_str!("../reframework/autorun/SF6SteamPresence.lua");
            lua_pushlstring(l, plugin.as_ptr().cast(), plugin.len());
            lua_setglobal(l, c"PLUGIN_SOURCE".as_ptr());
            let source = concat!(
                "assert(type(sf6_presence_status()) == 'string')\n",
                "assert(sf6_presence_update == nil and type(sf6_presence_revision()) == 'number')\n",
                "assert(sf6_presence_defaults() == sf6_presence_settings())\n",
                "assert(sf6_presence_preview('{}') == '示例  街霸6 - 训练 | 维嘉')\n",
                include_str!("../tests/modes.lua"),
                "\0"
            );
            let mut result = luaL_loadstring(l, source.as_ptr().cast());
            if result == 0 {
                result = lua_pcallk(l, 0, 0, 0, 0, ptr::null());
            }
            let error = if result != 0 {
                CStr::from_ptr(lua_tolstring(l, -1, ptr::null_mut()))
                    .to_string_lossy()
                    .into_owned()
            } else {
                String::new()
            };
            lua_close(l);
            assert_eq!(result, 0, "{error}");
        }
    }
}
