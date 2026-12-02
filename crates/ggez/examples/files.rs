//! This examples shows the basics of how ggez's file handling
//! works.
//!
//! It doesn't use an event loop, it just runs once and exits,
//! printing a bunch of stuff to the console. A `Context` needs a window
//! (and with winit 0.31 a running event loop), so this example creates a
//! `Filesystem` directly, the same way `ContextBuilder` does.

use ggez::{conf, filesystem, filesystem::Filesystem, GameResult};
use std::env;
use std::io::{Read, Write};
use std::path;
use std::str;

pub fn main() -> GameResult {
    let fs = Filesystem::new("ggez_files_example", "ggez", "resources", "resources.zip")?;

    // We add the CARGO_MANIFEST_DIR/resources to the filesystems paths so
    // we we look in the cargo project for files. In a game,
    // `ContextBuilder::add_resource_path` does this, and the `Context`
    // then also looks for a conf.toml or icon file in this directory.
    if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        let mut path = path::PathBuf::from(manifest_dir);
        path.push("resources");
        println!("Adding path {path:?}");
        fs.mount_first(&path, true);
    }

    println!("Full filesystem info: {fs:#?}");

    println!("Resource stats:");
    fs.print_all();

    let dir_contents: Vec<_> = fs.read_dir("/")?;
    println!("Directory has {} things in it:", dir_contents.len());
    for itm in dir_contents {
        println!("   {itm:?}");
    }

    println!();
    println!("Let's write to a file, it should end up in the user config dir");

    let test_file = path::Path::new("/testfile.txt");
    let bytes = b"test";
    {
        let mut file = fs.create(test_file)?;
        file.write_all(bytes)?;
    }
    println!("Wrote to test file");
    {
        let options = filesystem::OpenOptions::new().append(true);
        let mut file = fs.open_options(test_file, options)?;
        file.write_all(bytes)?;
    }
    println!("Appended to test file");
    {
        let mut buffer = Vec::new();
        let mut file = fs.open(test_file)?;
        file.read_to_end(&mut buffer)?;
        println!(
            "Read from test file: {:?}",
            str::from_utf8(&buffer).unwrap()
        );
    }

    println!();
    println!("Let's read the default conf file");
    if let Ok(_conf) = fs.read_config() {
        println!("Found existing conf file, its contents are:");
        let mut file = fs.open("/conf.toml")?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;
        println!("{}", str::from_utf8(&buffer).unwrap());

        println!("Now deleting it, re-run the example to recreate it.");
        fs.delete("/conf.toml")?;
    } else {
        println!("No existing conf file found, saving one out");
        let c = conf::Conf::new();
        fs.write_config(&c)?;
        println!("Should now be a 'conf.toml' file under user config dir");
    }

    println!();
    println!("Now let's try to read a file that does not exist");
    {
        if let Err(e) = fs.open("/jfkdlasfjdsa") {
            // The error message contains a big hairy list of each
            // directory tried and what error it got from it.
            println!("Got the error: {e:#?}");
        } else {
            println!("Wait, it does exist?  Weird.");
        }
    }
    Ok(())
}
