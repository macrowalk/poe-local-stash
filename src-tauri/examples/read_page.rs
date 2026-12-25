//! Prints what the reader makes of full-window PNG screenshots:
//! `cargo run --example read_page -- frame.png ...`

use poe_local_stash_lib::reader::{read, Frame};

fn main() {
    for path in std::env::args().skip(1) {
        println!("{path}");
        let file = std::fs::File::open(&path).expect("the file opens");
        let mut png = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .expect("a PNG");
        let mut rgb = vec![0; png.output_buffer_size().expect("a sane size")];
        let info = png.next_frame(&mut rgb).expect("a whole PNG");
        match (info.color_type, info.bit_depth) {
            (png::ColorType::Rgb, png::BitDepth::Eight) => {}
            (png::ColorType::Rgba, png::BitDepth::Eight) => {
                rgb = rgb
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|&[r, g, b, _]| [r, g, b])
                    .collect();
            }
            other => {
                println!("  not an 8-bit RGB or RGBA picture: {other:?}");
                continue;
            }
        }
        let frame = Frame {
            width: info.width as usize,
            height: info.height as usize,
            rgb: &rgb,
        };
        match read(&frame) {
            Ok(reads) => {
                println!("  {}", reads.page);
                for h in &reads.free {
                    println!("  free slot: {:?} {:?}", h.found, h.count);
                }
                for r in reads.fixed {
                    println!("  {:32} {:?}", r.name, r.count);
                }
            }
            Err(why) => println!("  refused: {why}"),
        }
    }
}
