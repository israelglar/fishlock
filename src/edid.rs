/// Stable monitor identity from a raw EDID blob: "MFG-PRODUCT-SERIAL",
/// e.g. "DEL-2700-00000001". Connector names are not stable (DisplayLink).
pub fn edid_key(edid: &[u8]) -> Option<String> {
    const MAGIC: [u8; 8] = [0, 255, 255, 255, 255, 255, 255, 0];
    if edid.len() < 16 || edid[0..8] != MAGIC {
        return None;
    }
    let m = u16::from_be_bytes([edid[8], edid[9]]);
    let ch = |v: u16| (b'A' - 1 + (v & 0x1f) as u8) as char;
    let mfg: String = [ch(m >> 10), ch(m >> 5), ch(m)].iter().collect();
    let product = u16::from_le_bytes([edid[10], edid[11]]);
    let serial = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);
    Some(format!("{mfg}-{product:04X}-{serial:08X}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(mfg: [u8; 2], product: u16, serial: u32) -> Vec<u8> {
        let mut e = vec![0, 255, 255, 255, 255, 255, 255, 0];
        e.extend_from_slice(&mfg);
        e.extend_from_slice(&product.to_le_bytes());
        e.extend_from_slice(&serial.to_le_bytes());
        e.resize(128, 0);
        e
    }

    #[test]
    fn decodes_manufacturer_product_serial() {
        // "DEL" = D(4)<<10 | E(5)<<5 | L(12) = 0x10AC
        assert_eq!(edid_key(&header([0x10, 0xAC], 0x2700, 1)).as_deref(), Some("DEL-2700-00000001"));
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(edid_key(&[1, 2, 3]), None);
        assert_eq!(edid_key(&[0u8; 128]), None);
    }
}
