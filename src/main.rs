mod assets;
mod car_sprite;
mod color;
mod display_font;
mod dump_car;
mod dump_g24_header;
mod font_dump;
mod font_renderer;
mod fxt2txt;
mod g24_dumper;
mod geometry;
mod help;
mod line;
#[cfg(target_os = "macos")]
mod macos_allocator;
mod map_info;
mod messages;
mod quad_buffers;
mod shader_pipeline;
mod sound_dump;
mod sprite_cache;
mod spriteplayer;
mod texture;
mod textured_quad;
mod viewer;
mod window;

use std::path::PathBuf;

use clap::{arg, Command};
use env_logger::Env;
use main_error::MainResult;

#[cfg(target_os = "macos")]
#[global_allocator]
static ALLOCATOR: macos_allocator::Allocator = macos_allocator::Allocator;

#[macro_use]
extern crate log;

fn cli() -> Command {
    Command::new("race-n-chase")
        .subcommand_required(true)
        .subcommand(
            Command::new("dump-car")
                .about("Dump car info")
                .arg(arg!(<FILE> "Style file"))
                .arg_required_else_help(true),
        )
        .subcommand(
            Command::new("dump-g24-header")
                .about("Dump g24 header info")
                .arg(arg!(<FILE> "g24 file"))
                .arg_required_else_help(true),
        )
        .subcommand(
            Command::new("g24-dumper")
                .about("Export a G24 sprite to a BMP file")
                .arg(arg!(<FILE> "G24 asset name"))
                .arg(arg!(<INDEX> "Sprite index").value_parser(clap::value_parser!(usize)))
                .arg(arg!(<OUT> "Output BMP file").value_parser(clap::value_parser!(PathBuf)))
                .arg_required_else_help(true),
        )
        .subcommand(
            Command::new("fxt2txt")
                .about("Decode FXT file")
                .arg(arg!(<FILE> "FXT file to decode"))
                .arg(arg!([KEY] "Key to search"))
                .arg_required_else_help(true),
        )
        .subcommand(
            Command::new("font-dump")
                .about("Dump font info")
                .arg(arg!(<FILE> "Font file"))
                .arg_required_else_help(true),
        )
        .subcommand(
            Command::new("sound-dump")
                .about("List the sounds of a file, or export them to WAV files")
                .arg(arg!(<NAME> "Sound files without the extension, such as AUDIO/LEVEL001"))
                .arg(
                    arg!([DIR] "Directory to export to").value_parser(clap::value_parser!(PathBuf)),
                )
                .arg_required_else_help(true),
        )
        .subcommand(
            Command::new("map-info")
                .about("Print what a map contains, or the blocks at a position")
                .arg(arg!(<FILE> "Map file"))
                .arg(
                    arg!([X] "Column to print, counted from the west")
                        .value_parser(clap::value_parser!(u8))
                        .requires("Y"),
                )
                .arg(
                    arg!([Y] "Column to print, counted from the north")
                        .value_parser(clap::value_parser!(u8)),
                )
                .arg_required_else_help(true),
        )
        .subcommand(Command::new("display-font").about("Display a sample of the GTA bitmap font"))
        .subcommand(
            Command::new("spriteplayer")
                .about("Display sprites from a GTA style file")
                .arg(arg!([STYLE_FILENAME] "G24 or GRY asset name").default_value("STYLE001.G24"))
                .after_help(spriteplayer::keys_help()),
        )
        .subcommand(
            Command::new("viewer")
                .about("Display a city")
                .arg(
                    arg!(--city <NAME> "City to show")
                        .value_parser(viewer::CITIES)
                        .default_value(viewer::CITIES[0]),
                )
                .after_help(viewer::keys_help()),
        )
}

fn main() -> MainResult {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();
    let matches = cli().get_matches();

    match matches.subcommand() {
        Some(("dump-car", sub_matches)) => {
            let path = sub_matches.get_one::<String>("FILE").expect("required");
            dump_car::run(path)
        }
        Some(("dump-g24-header", sub_matches)) => {
            let path = sub_matches.get_one::<String>("FILE").expect("required");
            dump_g24_header::run(path)
        }
        Some(("g24-dumper", sub_matches)) => {
            let file = sub_matches.get_one::<String>("FILE").expect("required");
            let index = sub_matches.get_one::<usize>("INDEX").expect("required");
            let output = sub_matches.get_one::<PathBuf>("OUT").expect("required");
            g24_dumper::run(file, *index, output)
        }
        Some(("fxt2txt", sub_matches)) => {
            let path = sub_matches.get_one::<String>("FILE").expect("required");
            let key = sub_matches.get_one::<String>("KEY");
            fxt2txt::run(path, key.map(String::as_str))
        }
        Some(("font-dump", sub_matches)) => {
            let path = sub_matches.get_one::<String>("FILE").expect("required");
            font_dump::run(path)
        }
        Some(("sound-dump", sub_matches)) => {
            let name = sub_matches.get_one::<String>("NAME").expect("required");
            let directory = sub_matches.get_one::<PathBuf>("DIR");
            sound_dump::run(name, directory.map(PathBuf::as_path))
        }
        Some(("map-info", sub_matches)) => {
            let path = sub_matches.get_one::<String>("FILE").expect("required");
            let x = sub_matches.get_one::<u8>("X").copied();
            let y = sub_matches.get_one::<u8>("Y").copied();
            map_info::run(path, x.zip(y))
        }
        Some(("display-font", _)) => display_font::run(),
        Some(("spriteplayer", sub_matches)) => {
            let style = sub_matches
                .get_one::<String>("STYLE_FILENAME")
                .expect("default style");
            spriteplayer::run(style)
        }
        Some(("viewer", sub_matches)) => {
            let city = sub_matches.get_one::<String>("city").expect("default city");
            viewer::run(city)
        }
        _ => unreachable!(),
    }
}
