use embed_resource::ParamsMacrosAndIncludeDirs;
use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};
use std::error::Error;
use std::fs::{File, read_to_string};
use std::path::{Path, PathBuf};
use std::{env, result};

type Result<T> = result::Result<T, Box<dyn Error>>;

const PROGRAM: &str = "AdzerSound";
const ASSETS: &str = "assets";
const SIZES: [u32; 8] = [16, 20, 24, 28, 32, 40, 48, 256];
const ICONS: [(&str, &str); 2] = [("live.ico", "#2ecc71"), ("still.ico", "#969696")];

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed={ASSETS}");
    if env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    let (assets, built) = (Path::new(ASSETS), PathBuf::from(env::var("OUT_DIR")?));
    let drawing = read_to_string(assets.join("speaker.svg"))?;
    for (name, colour) in ICONS {
        icon(&drawing, colour)?.write(File::create(built.join(name))?)?;
    }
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

fn icon(drawing: &str, colour: &str) -> Result<IconDir> {
    let options = Options {
        style_sheet: Some(format!("svg {{ color: {colour} }}")),
        ..Options::default()
    };
    let tree = Tree::from_str(drawing, &options, &Resolvers::default())?;
    let mut icon = IconDir::new(ResourceType::Icon);
    for size in SIZES {
        let mut pixels = Pixmap::new(size, size).ok_or("icon size")?;
        let scale = size as f32 / tree.size().width();
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        let image = IconImage::from_rgba_data(size, size, pixels.take_demultiplied());
        icon.add_entry(IconDirEntry::encode(&image)?);
    }
    Ok(icon)
}
