use crate::NdsBanner;

const ICON: usize = 32;
const HEADER: usize = 0x200;

pub fn parse(head: &[u8]) -> Option<NdsBanner> {
    let header = head.get(..0x6c)?;
    let internal = String::from_utf8_lossy(&header[..12])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    let banner = head.get(HEADER..).unwrap_or_default();
    let (Some(tiles), Some(palette), Some(title)) = (
        banner.get(0x20..0x220),
        banner.get(0x220..0x240),
        banner.get(0x340..0x440),
    ) else {
        return Some(NdsBanner {
            title: internal,
            icon_rgba: vec![0; ICON * ICON * 4],
        });
    };
    Some(NdsBanner {
        title: Some(first_line(title))
            .filter(|t| !t.is_empty())
            .unwrap_or(internal),
        icon_rgba: icon(tiles, palette),
    })
}

fn first_line(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let text = String::from_utf16_lossy(&units);
    let line = text.split(['\n', '\0']).next().unwrap_or_default();
    line.trim().to_string()
}

fn icon(tiles: &[u8], palette: &[u8]) -> Vec<u8> {
    let mut rgba = vec![0; ICON * ICON * 4];
    for (n, pair) in tiles.iter().enumerate() {
        let (tile, within) = (n / 32, n % 32);
        let y = tile / 4 * 8 + within / 4;
        let x = tile % 4 * 8 + within % 4 * 2;
        for (dx, index) in [pair & 0x0f, pair >> 4].into_iter().enumerate() {
            if index == 0 {
                continue;
            }
            let at = usize::from(index) * 2;
            let c = u16::from_le_bytes([palette[at], palette[at + 1]]);
            let wide = |v: u16| (u32::from(v & 0x1f) * 255 / 31) as u8;
            let o = (y * ICON + x + dx) * 4;
            rgba[o..o + 4].copy_from_slice(&[wide(c), wide(c >> 5), wide(c >> 10), 255]);
        }
    }
    rgba
}
