# Lua and JavaScript

Rusted plugins can be written in **Rust, Lua or JavaScript**. Lua and JS run through two
optional plugins, `lua.wasm` and `js.wasm`, so a server that doesn't use them pays nothing.

Rust is the fastest and the main way to write plugins. Scripts are great for the everyday stuff:
homes, warps, kits, chat filters, welcome messages. Anything that runs every tick or on every
movement is better in Rust.

The full guide (setup, every function, and the differences between Lua and JS) is on the
[runtime plugins page](runtime.md#lua-and-javascript).
