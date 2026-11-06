use crate::edid::edid_key;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};

/// One RandR monitor as seen in the X root window.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub w_px: i32,
    pub h_px: i32,
    pub w_mm: f64,
    pub h_mm: f64,
    pub edid: Option<String>,
}

/// Active RandR monitors with EDID keys, sorted by (x, y). Read-only.
pub fn query(conn: &impl Connection, root: Window) -> anyhow::Result<Vec<MonitorInfo>> {
    let edid_atom = conn.intern_atom(false, b"EDID")?.reply()?.atom;
    let reply = conn.randr_get_monitors(root, true)?.reply()?;
    let mut out = Vec::new();
    for m in reply.monitors {
        let mut edid = None;
        if let Some(&output) = m.outputs.first() {
            // A failing property request (BadOutput during hotplug) just means "no EDID".
            let prop = conn
                .randr_get_output_property(output, edid_atom, AtomEnum::ANY, 0, 128, false, false)
                .ok()
                .and_then(|c| c.reply().ok());
            edid = prop.and_then(|p| edid_key(&p.data));
        }
        out.push(MonitorInfo {
            x: m.x as i32,
            y: m.y as i32,
            w_px: m.width as i32,
            h_px: m.height as i32,
            w_mm: m.width_in_millimeters as f64,
            h_mm: m.height_in_millimeters as f64,
            edid,
        });
    }
    out.sort_by_key(|m| (m.x, m.y));
    Ok(out)
}
