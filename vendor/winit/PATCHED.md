# winit 0.30.13, patched for NewAstro

Upstream winit 0.30.13 from crates.io (Apache-2.0), used through
`[patch.crates-io]` in the workspace `Cargo.toml`. One change, in
`src/platform_impl/android/mod.rs`: on Android, key events' meta state is
reported as `WindowEvent::ModifiersChanged`, so that Ctrl / Shift / Alt
shortcuts from a physical keyboard reach egui. Other platforms are unchanged.
