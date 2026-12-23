//! A cart face for a label held in memory, drawn by slot's own `cart_face`.

use std::collections::HashMap;
use std::path::Path;

use slot_store::Platform;

use crate::{art, cart};

/// The platform a card folder names. It picks the GBA cart or a Game Boy pak; which pak, and
/// its plastic, is the header's to say. Anything unrecognised is GBA, which is the folder the page falls back to
/// as well.
pub fn platform_of(dir: &str) -> Platform {
    match dir {
        "GB" => Platform::Gb,
        "GBC" => Platform::Gbc,
        "GBAV" => Platform::Gbav,
        "NDS" => Platform::Nds,
        _ => Platform::Gba,
    }
}

/// Slot's `cart_face` reads a cart's label through `art::cover` and its pak's header through
/// `gb`. Both answer from a stash here, so the cart names the stash keys where file paths
/// would go. The title is left empty because slot's generated label is titled from the stem, not
/// the header. `shell` is the choice empty for Automatic.
fn draw(
    platform: Platform,
    code: &str,
    head: &[u8],
    shell: &str,
    stem: &str,
    tags: &[String],
    key: &Path,
) -> Vec<u8> {
    with_cart(platform, code, head, shell, stem, tags, Some(key), |cart| {
        let face = cart::cart_face(cart).rgba;
        if !cart::shows_interior(cart) {
            return face;
        }
        let mut out = cart::cart_interior(cart).rgba;
        over(&mut out, &cart::cart_backing(cart::gb_shell_of(cart)).rgba);
        over(&mut out, &face);
        out
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn with_cart<R>(
    platform: Platform,
    code: &str,
    head: &[u8],
    shell: &str,
    stem: &str,
    tags: &[String],
    label: Option<&Path>,
    f: impl FnOnce(&slot_store::Cart) -> R,
) -> R {
    slot_store::gb::with_header(head, |rom| {
        f(&slot_store::Cart {
            platform,
            stem: stem.to_string(),
            rom: rom.to_path_buf(),
            label: label.map(Path::to_path_buf),
            title: String::new(),
            code: code.to_string(),
            shell: slot_store::ShellChoice::parse(shell),
            tags: tags.to_vec(),
        })
    })
}

pub fn twin_tags(names: &[String]) -> Vec<Vec<String>> {
    let parts: Vec<(&str, &str)> = names
        .iter()
        .map(|n| n.split_once('/').unwrap_or(("", n)))
        .collect();
    let mut twins: HashMap<(&str, String), Vec<usize>> = HashMap::new();
    for (i, (platform, stem)) in parts.iter().enumerate() {
        let title = cart::clean_label(stem).to_lowercase();
        twins.entry((platform, title)).or_default().push(i);
    }
    let mut out = vec![Vec::new(); names.len()];
    for group in twins.values().filter(|g| g.len() > 1) {
        let all: Vec<Vec<String>> = group
            .iter()
            .map(|&i| cart::label_tags(parts[i].1))
            .collect();
        for (&i, tags) in group.iter().zip(&all) {
            out[i] = tags
                .iter()
                .filter(|t| !all.iter().all(|other| other.contains(t)))
                .cloned()
                .collect();
        }
    }
    out
}

fn over(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let sa = u32::from(s[3]);
        let da = u32::from(d[3]) * (255 - sa) / 255;
        let a = sa + da;
        if a == 0 {
            continue;
        }
        for c in 0..3 {
            d[c] = ((u32::from(s[c]) * sa + u32::from(d[c]) * da + a / 2) / a) as u8;
        }
        d[3] = a as u8;
    }
}

/// PNG bytes as a card holds them. Bytes that don't decode fall back to slot's generated label,
/// as they do on the device.
pub fn from_png(
    png: &[u8],
    platform: Platform,
    code: &str,
    head: &[u8],
    shell: &str,
    stem: &str,
    tags: &[String],
) -> Vec<u8> {
    art::with_png(png, |key| {
        draw(platform, code, head, shell, stem, tags, key)
    })
}

/// Straight RGBA, `w` by `h`: a label composed in memory, shown without a PNG round trip.
#[allow(clippy::too_many_arguments)]
pub fn from_rgba(
    rgba: &[u8],
    w: u32,
    h: u32,
    platform: Platform,
    code: &str,
    head: &[u8],
    shell: &str,
    stem: &str,
) -> Vec<u8> {
    art::with_rgba(rgba, w, h, |key| {
        draw(platform, code, head, shell, stem, &[], key)
    })
}

pub fn of_label(
    label: &crate::label::Label,
    platform: Platform,
    code: &str,
    head: &[u8],
    shell: &str,
    stem: &str,
) -> Vec<u8> {
    let (w, h) = label.size();
    from_rgba(label.rgba(), w, h, platform, code, head, shell, stem)
}
