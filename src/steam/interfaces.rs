//! Bind the required slots once per session, including cleanup functions.
//! Memory permissions cannot guarantee that a private ABI is unchanged.
use super::{Module, Obj, Result, UNSUPPORTED};
use std::ffi::{c_char, c_void};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualQuery,
};

type Address = *const c_void;

fn region(addr: Address) -> Result<MEMORY_BASIC_INFORMATION> {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    if addr.is_null()
        || unsafe { VirtualQuery(addr, &mut info, size_of_val(&info)) } != size_of_val(&info)
        || info.State != MEM_COMMIT
        || info.Protect & PAGE_GUARD != 0
    {
        return Err(UNSUPPORTED);
    }
    Ok(info)
}

fn readable(addr: Address) -> Result<usize> {
    let info = region(addr)?;
    if !matches!(
        info.Protect & 0xff,
        PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY
    ) {
        return Err(UNSUPPORTED);
    }
    info.RegionSize
        .checked_sub(addr.addr().wrapping_sub(info.BaseAddress.addr()))
        .filter(|&len| len > 0)
        .ok_or(UNSUPPORTED)
}

impl Module {
    pub(super) fn code(&self, target: Address) -> Result<Address> {
        let info = region(target)?;
        if info.Type == MEM_IMAGE
            && info.AllocationBase == self.0
            && matches!(
                info.Protect & 0xff,
                PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
            )
        {
            Ok(target)
        } else {
            Err(UNSUPPORTED)
        }
    }

    // The caller holds a live interface and a reference to its module.
    unsafe fn slot(&self, obj: Obj, slot: usize) -> Result<Address> {
        let ptr = obj.as_ptr().cast::<*const Address>();
        if !ptr.is_aligned() || readable(ptr.cast())? < size_of::<Address>() {
            return Err(UNSUPPORTED);
        }
        let table = unsafe { ptr.read() };
        let info = region(table.cast())?;
        if !table.is_aligned()
            || info.Type != MEM_IMAGE
            || info.AllocationBase != self.0
            || slot >= readable(table.cast())? / size_of::<Address>()
        {
            return Err(UNSUPPORTED);
        }
        self.code(unsafe { table.add(slot).read() })
    }
}

// Bound the scan even if an incompatible interface returns invalid data.
// Never truncate a foreign title and mistake it for one we own.
pub(super) unsafe fn title(value: *const c_char) -> Result<String> {
    if value.is_null() {
        return Err("Steam title unavailable");
    }
    let mut bytes = Vec::new();
    while bytes.len() < 1024 {
        let start = value.cast::<u8>().wrapping_add(bytes.len());
        let count = readable(start.cast())?.min(1024 - bytes.len());
        for i in 0..count {
            let byte = unsafe { start.add(i).read() };
            if byte == 0 {
                return String::from_utf8(bytes).map_err(|_| "Steam title unreadable");
            }
            bytes.push(byte);
        }
    }
    Err(UNSUPPORTED)
}

macro_rules! interface {
    ($name:ident { $($field:ident : $slot:literal ($($ty:ty),*) -> $ret:ty),+ $(,)? }) => {
        pub(super) struct $name {
            pub(super) obj: Obj,
            $(pub(super) $field: unsafe extern "system" fn(Obj, $($ty),*) -> $ret,)+
        }
        impl $name {
            pub(super) unsafe fn bind(module: &Module, obj: Obj) -> Result<Self> {
                Ok(Self {
                    obj,
                    $($field: unsafe {
                        std::mem::transmute::<Address, unsafe extern "system" fn(Obj, $($ty),*) -> $ret>(
                            module.slot(obj, $slot)?
                        )
                    },)+
                })
            }
        }
    };
}

interface!(Client {
    create: 0() -> i32,
    close: 1(i32) -> bool,
    connect: 2(i32) -> i32,
    release: 4(i32, i32) -> (),
});
interface!(Engine {
    friends: 13(i32, i32) -> *mut c_void,
    shared: 69(i32, i32) -> *mut c_void,
});
interface!(Friends {
    game: 23(u64, *mut u64) -> bool,
    title: 24(u64) -> *const c_char,
});
interface!(Shared {
    open: 0() -> u32,
    close: 1(u32) -> (),
    send: 2(u32, *const u8, u32) -> bool,
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_missing_and_non_executable_addresses() {
        let invalid = std::ptr::null();
        assert!(matches!(readable(invalid), Err(UNSUPPORTED)));
        let local = 42u64;
        let data = std::ptr::from_ref(&local).cast();
        let module = std::mem::ManuallyDrop::new(Module(region(data).unwrap().AllocationBase));
        assert_eq!(module.code(data), Err(UNSUPPORTED));
        let mut table: Address = invalid;
        let object = std::ptr::NonNull::from(&mut table).cast();
        assert_eq!(unsafe { module.slot(object, 0) }, Err(UNSUPPORTED));
    }

    #[test]
    fn readback_requires_terminated_utf8() {
        let bytes = [b'x'; 1024];
        unsafe {
            assert_eq!(title(c"训练".as_ptr()).unwrap(), "训练");
            assert_eq!(title(c"".as_ptr()).unwrap(), "");
            assert!(title(c"\xff".as_ptr()).is_err());
            assert_eq!(title(bytes.as_ptr().cast()), Err(UNSUPPORTED));
        }
    }
}
