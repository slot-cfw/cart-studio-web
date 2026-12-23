#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;

use image_webp::{ColorType, WebPEncoder};
use slot_cart_studio::{face, pico};
use tempfile::TempDir;

fn put(root: &Path, name: &str, data: &[u8]) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

fn label() -> Vec<u8> {
    let px: Vec<u8> = (0..120u32 * 90)
        .flat_map(|i| [(i % 120) as u8 * 2, (i / 120) as u8 * 2, 0x60])
        .collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 120, 90);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
    out
}

fn webp(w: u32, h: u32, colour: [u8; 4]) -> Vec<u8> {
    let mut px = colour.repeat((w * h) as usize);
    px[..4].copy_from_slice(&[0; 4]);
    let mut out = Vec::new();
    WebPEncoder::new(&mut out)
        .encode(&px, w, h, ColorType::Rgba8)
        .unwrap();
    out
}

fn gb_rom(cgb: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[0x143] = cgb;
    rom[0x14a] = 1;
    rom
}

fn gba_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[0xac..0xb0].copy_from_slice(b"BPEE");
    rom
}

fn ds_rom(title: &str, banner_at: u32) -> Vec<u8> {
    let mut rom = vec![0u8; 0x1000];
    rom[..5].copy_from_slice(b"PROBE");
    rom[0x68..0x6c].copy_from_slice(&banner_at.to_le_bytes());
    if banner_at == 0 {
        return rom;
    }
    let banner = &mut rom[banner_at as usize..];
    for (i, b) in banner[0x20..0x220].iter_mut().enumerate() {
        *b = (i * 7 % 256) as u8;
    }
    for (i, b) in banner[0x220..0x240].iter_mut().enumerate() {
        *b = (i * 29 % 256) as u8;
    }
    for (i, unit) in title.encode_utf16().enumerate() {
        banner[0x340 + i * 2..][..2].copy_from_slice(&unit.to_le_bytes());
    }
    rom
}

fn head(platform: &str, rom: &[u8]) -> Vec<u8> {
    if platform != "NDS" {
        return rom[..0x150].to_vec();
    }
    let at = u32::from_le_bytes(rom[0x68..0x6c].try_into().unwrap()) as usize;
    let mut out = rom[..0x200].to_vec();
    if at != 0 {
        out.extend(&rom[at..at + 0x840]);
    }
    out
}

struct Game {
    platform: &'static str,
    stem: &'static str,
    ext: &'static str,
    rom: Vec<u8>,
    shell: &'static str,
}

fn games() -> Vec<Game> {
    let game = |platform, stem, ext, rom, shell| Game {
        platform,
        stem,
        ext,
        rom,
        shell,
    };
    vec![
        game(
            "NDS",
            "Kart (USA)",
            "nds",
            ds_rom("Kart DS\nMaker", 0x400),
            "",
        ),
        game("NDS", "Plain", "nds", ds_rom("", 0), ""),
        game("GBA", "Emerald", "gba", gba_rom(), ""),
        game("GBA", "Clear", "gba", vec![0; 0x200], "auto 2b3a88 clear"),
        game("GBC", "Crystal", "gbc", gb_rom(0xc0), ""),
        game("GBC", "Gold", "gbc", gb_rom(0x80), ""),
        game("GB", "Red (USA)", "gb", gb_rom(0), ""),
        game("GB", "Red (Europe)", "gb", gb_rom(0), ""),
    ]
}

fn card(label: Option<&[u8]>) -> TempDir {
    let card = tempfile::tempdir().unwrap();
    let mut shells = String::new();
    for g in games() {
        put(
            card.path(),
            &format!("Games/{}/{}.{}", g.platform, g.stem, g.ext),
            &g.rom,
        );
        if let Some(label) = label {
            put(
                card.path(),
                &format!("Labels/{}/{}.png", g.platform, g.stem),
                label,
            );
        }
        if !g.shell.is_empty() {
            shells += &format!("{} = {}\n", g.stem, g.shell);
        }
    }
    put(card.path(), "Labels/cart_shell.txt", shells.as_bytes());
    card
}

fn tags(of: &Game) -> Vec<String> {
    let all = games();
    let names: Vec<String> = all
        .iter()
        .map(|g| format!("{}/{}", g.platform, g.stem))
        .collect();
    let at = names
        .iter()
        .position(|n| *n == format!("{}/{}", of.platform, of.stem))
        .unwrap();
    face::twin_tags(&names)[at].clone()
}

fn assert_same_as_the_label_tool(png: Option<&[u8]>) {
    let card = card(png);
    labels::convert(card.path(), true, None).unwrap();
    for g in games() {
        let name = format!("_slot/labels/{}/{}.slf", g.platform, g.stem);
        let want = std::fs::read(card.path().join(name)).unwrap();
        let got = pico::cart(
            png.unwrap_or_default(),
            face::platform_of(g.platform),
            &head(g.platform, &g.rom),
            g.shell,
            g.stem,
            &tags(&g),
        );
        assert!(want == got, "{}/{} differs", g.platform, g.stem);
    }
}

#[test]
fn labelled_carts_match_the_label_tool() {
    assert_same_as_the_label_tool(Some(&label()));
}

#[test]
fn unlabelled_carts_match_the_label_tool() {
    assert_same_as_the_label_tool(None);
}

#[test]
fn twins_are_told_apart_by_the_tags_they_do_not_share() {
    let names = ["GB/Red (USA)", "GB/Red (Europe)", "GBC/Red (USA)"].map(String::from);
    let want: [&[&str]; 3] = [&["USA"], &["Europe"], &[]];
    assert_eq!(face::twin_tags(&names), want);
}

#[test]
fn box_art_matches_the_label_tool() {
    let card = card(None);
    let (boxed, logo) = (
        webp(90, 80, [200, 40, 30, 255]),
        webp(60, 20, [20, 90, 200, 255]),
    );
    let crc = crc32fast::hash(&games()[0].rom);
    let index =
        format!(r#"{{"{crc:08X}":{{"box-3D":"NDS/box-3D/a.png","wheel":"NDS/wheel/a.png"}}}}"#);
    let fetch = |path: &str| match path {
        "index.json" => Ok(index.clone().into_bytes()),
        "NDS/box-3D/a.webp" => Ok(boxed.clone()),
        "NDS/wheel/a.webp" => Ok(logo.clone()),
        _ => Err(labels::FetchError::Missing),
    };
    labels::convert(card.path(), true, Some(&fetch)).unwrap();
    let want = std::fs::read(card.path().join("_slot/art/NDS/Kart (USA).sla")).unwrap();
    assert!(Some(want) == pico::art(&boxed, &logo));
    assert!(pico::art(&[], &[]).is_none());
    assert!(pico::art(&boxed, &[]).is_some());

    let text = std::fs::read_to_string(card.path().join("_slot/labels/index.txt")).unwrap();
    let mark = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}\t")))
            .unwrap()
            .to_string()
    };
    assert_eq!(
        mark("art:NDS/Kart (USA)"),
        pico::art_mark("NDS/box-3D/a.png", "NDS/wheel/a.png")
    );
    let rom = card.path().join("Games/GBA/Clear.gba");
    let info = std::fs::metadata(rom).unwrap();
    let nanos = info
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    assert_eq!(
        mark("GBA/Clear"),
        pico::face_mark(
            &pico::stamp(info.len(), nanos),
            "",
            "auto 2b3a88 clear",
            &[]
        )
    );
}

#[test]
fn a_ds_card_is_drawn_as_slot_draws_it() {
    let png = label();
    for png in [Some(&png[..]), None] {
        let card = card(png);
        for cart in slot_store::scan_platform(card.path(), slot_store::Platform::Nds).unwrap() {
            let rom = std::fs::read(&cart.rom).unwrap();
            let want = slot_ui::cart_face(&cart).rgba;
            let got = face::from_png(
                png.unwrap_or_default(),
                face::platform_of("NDS"),
                "",
                &head("NDS", &rom),
                "",
                &cart.stem,
                &cart.tags,
            );
            assert!(want == got, "{}", cart.stem);
        }
    }
}
