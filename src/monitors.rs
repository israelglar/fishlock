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
