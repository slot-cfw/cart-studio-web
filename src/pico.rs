#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../slot-pico/tools/labels/src/face.rs"]
mod face;
#[rustfmt::skip]
#[path = "../../slot-pico/tools/labels/src/marks.rs"]
mod marks;
#[rustfmt::skip]
#[path = "../../slot-pico/tools/labels/src/poster.rs"]
mod poster;

use slot_store::Platform;

pub use marks::{art as art_mark, face as face_mark, stamp};

pub fn cart(
    png: &[u8],
    platform: Platform,
    head: &[u8],
    shell: &str,
    stem: &str,
    tags: &[String],
) -> Vec<u8> {
    let code = match platform.hardware() {
        Platform::Gba => crate::rom::header_code(head),
        _ => String::new(),
    };
    crate::art::with_png(png, |key| {
        let label = (!png.is_empty()).then_some(key);
        crate::face::with_cart(
            platform,
            &code,
            head,
            shell,
            stem,
            tags,
            label,
            face::encode,
        )
    })
}

pub fn art(boxed: &[u8], logo: &[u8]) -> Option<Vec<u8>> {
    let some = |bytes| Some(bytes).filter(|b: &&[u8]| !b.is_empty());
    poster::build(some(boxed), some(logo))
}
