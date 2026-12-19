# OpenTypeless backport for Tauri Runtime Wry 2.12.5

This is the crates.io `tauri-runtime-wry` 2.12.5 source plus the
`src/lib.rs` changes from [Tauri PR #15411](https://github.com/tauri-apps/tauri/pull/15411)
(upstream merge `84af754a644920c333c365184d9aa31d688fd055`). The patch was
applied with zero fuzz. Other crate source files and its dependency versions
are unchanged.

Ordinary WebView IPC and background tasks can clone the runtime dispatcher on
worker threads. The upstream change keeps the strong Tao event-loop target
on its owning thread and gives dispatchers a thread-safe weak handle. This
prevents the old cross-thread clone/drop of Tao's reference-counted state.

Remove this Cargo patch when migrating to Tauri Runtime Wry 2.13.0 or later,
where the fix is included.
