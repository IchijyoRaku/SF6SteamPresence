//! Small read-only subset of REFramework's 1.15.0 plugin SDK (API.h).
//! The SDK function tables are process-lived. Managed objects and VM handles
//! are borrowed only during the engine's post-UpdateBehavior callback.
use std::ffi::{CStr, c_char, c_void};
use std::ptr::{self, NonNull};
use std::sync::OnceLock;

type Ptr = *mut c_void;
type Lookup = unsafe extern "C" fn(Ptr, *const c_char) -> Ptr;
type Getter = unsafe extern "C" fn(Ptr) -> Ptr;
type Test = unsafe extern "C" fn(Ptr) -> bool;
type Invoke = unsafe extern "C" fn(Ptr, Ptr, *mut Ptr, u32, Ptr, u32) -> i32;

#[repr(C)]
pub struct SdkData {
    functions: *const Functions,
    tdb: *const Tdb,
    types: *const Types,
    methods: *const Methods,
    fields: *const Fields,
    property: *const c_void,
    managed: *const Managed,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Functions {
    tdb: unsafe extern "C" fn() -> Ptr,
    resources: usize,
    context: unsafe extern "C" fn() -> Ptr,
    type_of: usize,
    singleton: unsafe extern "C" fn(*const c_char) -> Ptr,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Tdb {
    unused: [usize; 9],
    find_type: Lookup,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Types {
    unused: [usize; 12],
    derived: unsafe extern "C" fn(Ptr, Ptr) -> bool,
    derived_by_name: usize,
    value_type: Test,
    unused2: [usize; 5],
    method: Lookup,
    field: Lookup,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Methods {
    invoke: Invoke,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Fields {
    names: [usize; 2],
    ty: Getter,
    offsets: [usize; 3],
    is_static: Test,
    unused: [usize; 2],
    data: unsafe extern "C" fn(Ptr, Ptr, bool) -> Ptr,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Managed {
    unused: [usize; 2],
    ty: Getter,
    valid: Test,
}

pub struct Api {
    functions: Functions,
    tdb: Tdb,
    types: Types,
    fields: Fields,
    managed: Managed,
    methods: Methods,
}
static API: OnceLock<Api> = OnceLock::new();

#[cfg(test)]
#[path = "sdk/tests.rs"]
mod fixtures;

/// SAFETY: pointer supplied by the 1.15 plugin initializer. We copy the
/// pointers to code only, never any managed objects, into the shared value.
pub unsafe fn install(sdk: *const SdkData) -> Option<()> {
    let api = unsafe {
        let sdk = sdk.as_ref()?;
        Api {
            functions: *sdk.functions.as_ref()?,
            tdb: *sdk.tdb.as_ref()?,
            types: *sdk.types.as_ref()?,
            fields: *sdk.fields.as_ref()?,
            managed: *sdk.managed.as_ref()?,
            methods: *sdk.methods.as_ref()?,
        }
    };
    API.set(api).ok()
}

#[derive(Copy, Clone)]
pub struct Object(NonNull<c_void>);
pub struct Frame<'a> {
    api: &'a Api,
    db: NonNull<c_void>,
}
impl Api {
    /// Called on the engine thread only. Never cache the returned frame.
    pub unsafe fn frame() -> Option<Frame<'static>> {
        let api = API.get()?;
        if unsafe { (api.functions.context)() }.is_null() {
            return None;
        }
        let db = NonNull::new(unsafe { (api.functions.tdb)() })?;
        Some(Frame { api, db })
    }
}

impl Frame<'_> {
    fn ty(&self, name: &CStr) -> Option<Ptr> {
        let ptr = unsafe { (self.api.tdb.find_type)(self.db.as_ptr(), name.as_ptr()) };
        (!ptr.is_null()).then_some(ptr)
    }

    fn checked(&self, p: Ptr) -> Option<Object> {
        let object = NonNull::new(p)?;
        unsafe { (self.api.managed.valid)(p) }.then_some(Object(object))
    }

    fn object_type(&self, obj: Object) -> Option<Ptr> {
        let ty = unsafe { (self.api.managed.ty)(obj.0.as_ptr()) };
        (!ty.is_null()).then_some(ty)
    }

    pub fn singleton(&self, name: &CStr) -> Option<Object> {
        self.checked(unsafe { (self.api.functions.singleton)(name.as_ptr()) })
    }

    pub fn is(&self, obj: Object, name: &CStr) -> bool {
        self.ty(name)
            .zip(self.object_type(obj))
            .is_some_and(|(expected, actual)| {
                actual == expected || unsafe { (self.api.types.derived)(actual, expected) }
            })
    }

    // get_data_raw returns the field's storage. All owners on this path
    // are class objects (or boxed UInt32), never unboxed struct values.
    fn storage(&self, ty: Ptr, obj: Ptr, name: &CStr) -> Option<(NonNull<c_void>, Ptr)> {
        unsafe {
            let field = (self.api.types.field)(ty, name.as_ptr());
            if field.is_null() || (self.api.fields.is_static)(field) != obj.is_null() {
                return None;
            }
            let field_type = (self.api.fields.ty)(field);
            if field_type.is_null() {
                return None;
            }
            let data = NonNull::new((self.api.fields.data)(field, obj, false))?;
            Some((data, field_type))
        }
    }

    fn reference(&self, ty: Ptr, obj: Ptr, name: &CStr) -> Option<Object> {
        let (data, field_type) = self.storage(ty, obj, name)?;
        if unsafe { (self.api.types.value_type)(field_type) } {
            return None;
        }
        self.checked(unsafe { data.cast::<Ptr>().as_ptr().read_unaligned() })
    }

    pub fn field(&self, obj: Object, name: &CStr) -> Option<Object> {
        self.reference(self.object_type(obj)?, obj.0.as_ptr(), name)
    }

    pub fn static_field(&self, owner: &CStr, name: &CStr) -> Option<Object> {
        self.reference(self.ty(owner)?, ptr::null_mut(), name)
    }

    // Accept only exact types from the SF6 TDB. In particular EGameMode is
    // a byte, whereas FlowMap.eID and UInt32.mValue occupy four bytes.
    pub fn number(&self, obj: Object, name: &CStr, kind: &CStr) -> Option<i64> {
        let (data, ty) = self.storage(self.object_type(obj)?, obj.0.as_ptr(), name)?;
        if ty != self.ty(kind)? {
            return None;
        }
        unsafe {
            if kind == c"app.EGameMode" || kind == c"System.Boolean" {
                Some(i64::from(data.cast::<u8>().as_ptr().read()))
            } else if [
                c"app.constant.FlowMap.eID",
                c"System.Int32",
                c"app.constant.scn.Index",
                c"app.network.api.Enum.MatchingType",
                c"app.MatchingManager.MatchingFlowPhase",
                c"app.MatchingManager.MatchingRequestType",
                c"app.battle.FighterDesc.eCtrlType",
            ]
            .contains(&kind)
            {
                Some(i64::from(data.cast::<i32>().as_ptr().read_unaligned()))
            } else if kind == c"System.UInt16" {
                Some(i64::from(data.cast::<u16>().as_ptr().read_unaligned()))
            } else if kind == c"System.UInt32" {
                Some(i64::from(data.cast::<u32>().as_ptr().read_unaligned()))
            } else {
                None
            }
        }
    }

    // Invoke the framework's own System.Array accessors, avoiding a
    // hardcoded array layout. The C ABI takes byte sizes, not item counts.
    fn invoke_index(&self, obj: Object, method: Ptr, index: u32) -> Option<Ptr> {
        let mut slot = index as usize as Ptr;
        // REFramework InvokeRet contains 128 data bytes followed by a bool.
        let mut out = [0usize; 17];
        let result = unsafe {
            (self.api.methods.invoke)(
                method,
                obj.0.as_ptr(),
                &mut slot,
                size_of::<Ptr>() as u32,
                out.as_mut_ptr().cast(),
                size_of_val(&out) as u32,
            )
        };
        (result == 0 && out[16] == 0).then_some(out[0] as Ptr)
    }

    pub fn list_item(&self, list: Object, index: usize) -> Option<Object> {
        let size = usize::try_from(self.number(list, c"_size", c"System.Int32")?).ok()?;
        if index >= size {
            return None;
        }
        self.array(self.field(list, c"_items")?)?.get(index)
    }

    // getPlayerFighterDesc takes a controller padId, not the left/right
    // team index. It can return nil for a CPU or a remote player.
    pub fn fighter(&self, desc: Object, team: usize) -> Option<Object> {
        let team = self.list_item(self.field(desc, c"Teams")?, team)?;
        let members = self.field(team, c"Fighters")?;
        let index = match self.number(members, c"_size", c"System.Int32")? {
            1 => 0,
            2.. => {
                let front = self.list_item(self.field(team, c"FrontMembers")?, 0)?;
                usize::try_from(self.number(front, c"mValue", c"System.Int32")?).ok()?
            }
            _ => return None,
        };
        let fighter = self.list_item(members, index)?;
        self.is(fighter, c"app.battle.FighterDesc")
            .then_some(fighter)
    }

    pub fn boolean(&self, obj: Object, name: &CStr) -> bool {
        self.number(obj, name, c"System.Boolean") == Some(1)
    }
    pub fn array(&self, obj: Object) -> Option<Array<'_, '_>> {
        let base = self.ty(c"System.Array")?;
        if !self.is(obj, c"System.Array") {
            return None;
        }
        let find =
            |name: &CStr| NonNull::new(unsafe { (self.api.types.method)(base, name.as_ptr()) });
        let length = find(c"GetLength(System.Int32)").or_else(|| find(c"GetLength"))?;
        let get = find(c"GetValue(System.Int32)")?;
        let len = self.invoke_index(obj, length.as_ptr(), 0)? as usize;
        if len > 4096 {
            return None;
        }
        Some(Array {
            frame: self,
            obj,
            get,
            len,
        })
    }
}

pub struct Array<'a, 'b> {
    frame: &'a Frame<'b>,
    obj: Object,
    get: NonNull<c_void>,
    pub len: usize,
}
impl Array<'_, '_> {
    pub fn get(&self, index: usize) -> Option<Object> {
        if index >= self.len {
            return None;
        }
        self.frame.checked(
            self.frame
                .invoke_index(self.obj, self.get.as_ptr(), index as u32)?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reframework_115_layout() {
        use std::mem::offset_of;
        assert_eq!(offset_of!(SdkData, managed), 6 * 8);
        assert_eq!(offset_of!(Types, method), 20 * 8);
        assert_eq!(offset_of!(Types, field), 21 * 8);
        assert_eq!(offset_of!(Fields, data), 9 * 8);
        assert_eq!(offset_of!(Tdb, find_type), 9 * 8);
        assert_eq!(offset_of!(Functions, singleton), 4 * 8);
        assert_eq!(offset_of!(Managed, ty), 2 * 8);
    }
}
