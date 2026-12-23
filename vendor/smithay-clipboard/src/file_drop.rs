//! Files dropped on the application's windows (NewAstro patch).
//!
//! A compositor such as GNOME's sends a drag only to the newest
//! `wl_data_device` a client made for the seat, and that is this crate's,
//! made after the windowing library's. So the drop is read here: the offer is
//! accepted as a copy when it carries a `text/uri-list`, and on drop the list
//! is read on another thread and its paths handed to the handler set with
//! [`crate::set_file_drop_handler`].

use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;

use sctk::data_device_manager::data_device::DataDeviceData;
use sctk::data_device_manager::data_offer::DragOffer;
use sctk::reexports::client::protocol::wl_data_device::WlDataDevice;
use sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
use sctk::reexports::client::{Connection, Proxy};

type Handler = Box<dyn Fn(Vec<PathBuf>) + Send + Sync>;

static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

pub fn set_handler(handler: Handler) {
    *HANDLER.lock().unwrap() = Some(handler);
}

const URI_LIST: &str = "text/uri-list";

fn wanted() -> bool {
    HANDLER.lock().unwrap().is_some()
}

fn offer(data_device: &WlDataDevice) -> Option<DragOffer> {
    data_device.data::<DataDeviceData>().and_then(|data| data.drag_offer())
}

fn has_files(offer: &DragOffer) -> bool {
    offer.with_mime_types(|mimes| mimes.iter().any(|m| m == URI_LIST))
}

/// Accept the offer as a copy if it carries files (and someone wants them), refuse it otherwise.
pub fn accept(offer: &DragOffer) {
    if wanted() && has_files(offer) {
        offer.accept_mime_type(offer.serial, Some(URI_LIST.to_string()));
        offer.set_actions(DndAction::Copy, DndAction::Copy);
    } else {
        offer.accept_mime_type(offer.serial, None);
        offer.set_actions(DndAction::None, DndAction::None);
    }
}

pub fn enter(data_device: &WlDataDevice) {
    if let Some(offer) = offer(data_device) {
        accept(&offer);
    }
}

pub fn drop_performed(conn: &Connection, data_device: &WlDataDevice) {
    let Some(offer) = offer(data_device) else { return };
    if !wanted() || !has_files(&offer) {
        offer.destroy();
        return;
    }
    let Ok(mut pipe) = offer.receive(URI_LIST.to_string()) else {
        offer.destroy();
        return;
    };
    // The request has to reach the source before it writes the list.
    let _ = conn.flush();
    std::thread::spawn(move || {
        let mut list = String::new();
        let read = pipe.read_to_string(&mut list);
        offer.finish();
        offer.destroy();
        let paths = if read.is_ok() { parse_paths(&list) } else { Vec::new() };
        if paths.is_empty() {
            return;
        }
        if let Some(handler) = HANDLER.lock().unwrap().as_ref() {
            handler(paths);
        }
    });
}

/// The local paths in a `text/uri-list`: `file:` URIs percent-decoded,
/// comments and other schemes skipped.
fn parse_paths(list: &str) -> Vec<PathBuf> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let rest = line.strip_prefix("file://")?;
            // Skip the host ("localhost" or empty).
            let path = &rest[rest.find('/')?..];
            Some(PathBuf::from(percent_decode(path)))
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(b) = u8::from_str_radix(hex, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_list() {
        let list = "# comment\r\nfile:///home/a/My%20Chart.jhd\r\nfile://localhost/tmp/b.xml\r\n\
                    https://example.com/x\r\n";
        assert_eq!(
            parse_paths(list),
            vec![PathBuf::from("/home/a/My Chart.jhd"), PathBuf::from("/tmp/b.xml")]
        );
        assert_eq!(percent_decode("a%C3%A9%2"), "aé%2");
    }
}
