fn main() {
    // Match REFramework 0a07faae's Lua VM. Only the C API is used.
    lua_src::Build::new()
        .build(lua_src::Lua54)
        .print_cargo_metadata();
}
