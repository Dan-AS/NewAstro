# smithay-clipboard 0.7.3, patched for NewAstro

Upstream smithay-clipboard 0.7.3 from crates.io (MIT), used through
`[patch.crates-io]` in the workspace `Cargo.toml` (egui-winit's Wayland
clipboard). One addition: files dropped on the app's windows, which winit 0.30
does not report on Wayland (https://github.com/emilk/egui/issues/8805).

GNOME sends a drag only to the newest `wl_data_device` of a client, which is
this crate's (made after winit's window), so the drop is handled here, in
`src/file_drop.rs`: a `text/uri-list` offer is accepted as a copy, and on drop
the list is read on another thread and its paths passed to the handler set
with `smithay_clipboard::set_file_drop_handler` (called by the app; without
it, drops are refused as before).
