use embed_resource::ParamsMacrosAndIncludeDirs;
use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use palette::{COLOURS, STILL};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};
use std::error::Error;
use std::fs::{File, write};
use std::path::{Path, PathBuf};
use std::{env, result};

#[path = "src/palette.rs"]
mod palette;

type Result<T> = result::Result<T, Box<dyn Error>>;

const PROGRAM: &str = "AdzerSound";
const ASSETS: &str = "assets";
const PALETTE: &str = "src/palette.rs";
const SIZES: [u32; 8] = [16, 20, 24, 28, 32, 40, 48, 256];
const BARS: [u32; 3] = [38, 75, 55];
const SIDE: [u32; 2] = [328, 628];
const PANEL: &str = "#1c1c1c";

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed={ASSETS}");
    println!("cargo:rerun-if-changed={PALETTE}");
    if env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    let (assets, built) = (Path::new(ASSETS), PathBuf::from(env::var("OUT_DIR")?));
    let colours = COLOURS.iter().flat_map(|(_, shades)| shades);
    let mut icons = String::new();
    for (number, colour) in (1..).zip(colours.chain([&STILL])) {
        let name = format!("{number}.ico");
        icon(colour)?.write(File::create(built.join(&name))?)?;
        icons += &format!("{number} ICON \"{name}\"\n");
    }
    write(built.join("icons.rc"), icons)?;
    write(built.join("side.bmp"), side()?)?;
    let release = env::var("CARGO_PKG_VERSION")?;
    let macros = [
        format!("VERSION={},0", release.replace('.', ",")),
        format!("RELEASE={release}"),
    ];
    embed_resource::compile_for(
        assets.join("program.rc"),
        [PROGRAM],
        ParamsMacrosAndIncludeDirs(macros, [assets, &built]),
    )
    .manifest_required()?;
    Ok(())
}

fn icon(colour: &str) -> Result<IconDir> {
    let mut icon = IconDir::new(ResourceType::Icon);
    for size in SIZES {
        let pixels = paint(&wave(size, colour), size, size)?;
        let image = IconImage::from_rgba_data(size, size, pixels.take_demultiplied());
        icon.add_entry(IconDirEntry::encode(&image)?);
    }
    Ok(icon)
}

fn side() -> Result<Vec<u8>> {
    let [width, height] = SIDE;
    let (_, [colour, _]) = COLOURS[0];
    let size = width / 2;
    let drawing = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><rect width="{width}" height="{height}" fill="{PANEL}"/><g transform="translate({} {})">{}</g></svg>"#,
        (width - size) / 2,
        (height - size) / 2,
        wave(size, colour),
    );
    let pixels = paint(&drawing, width, height)?;
    let start = 54;
    let length = 3 * width * height;
    let mut bitmap = b"BM".to_vec();
    for field in [start + length, 0, start, 40, width, height, 1 | 24 << 16] {
        bitmap.extend(field.to_le_bytes());
    }
    bitmap.resize(start as usize, 0);
    for row in pixels.data().chunks(4 * width as usize).rev() {
        for pixel in row.chunks(4) {
            bitmap.extend([pixel[2], pixel[1], pixel[0]]);
        }
    }
    Ok(bitmap)
}

fn paint(drawing: &str, width: u32, height: u32) -> Result<Pixmap> {
    let tree = Tree::from_str(drawing, &Options::default(), &Resolvers::default())?;
    let mut pixels = Pixmap::new(width, height).ok_or("empty picture")?;
    resvg::render(&tree, Transform::identity(), &mut pixels.as_mut());
    Ok(pixels)
}

fn wave(size: u32, colour: &str) -> String {
    let line = (size + 8) / 12;
    let inner = size - 2 * line;
    let bar = size / 12 * 2;
    let gap = (inner - 3 * bar) / 4;
    let left = (size - 3 * bar - 2 * gap) / 2;
    let bars: String = (0..)
        .zip(BARS)
        .map(|(number, share)| {
            let tall = (inner * share + 100) / 200 * 2;
            format!(
                r#"<rect x="{}" y="{}" width="{bar}" height="{tall}" rx="{}"/>"#,
                left + number * (bar + gap),
                (size - tall) / 2,
                bar as f32 / 3.0,
            )
        })
        .collect();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" fill="{colour}"><rect x="{edge}" y="{edge}" width="{frame}" height="{frame}" rx="{}" fill="none" stroke="{colour}" stroke-width="{line}"/>{bars}</svg>"#,
        size as f32 / 5.0,
        edge = line as f32 / 2.0,
        frame = size - line,
    )
}
