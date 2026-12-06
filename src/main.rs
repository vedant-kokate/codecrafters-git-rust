mod clone;
mod commands;
mod http;
mod object;
mod pack;

use commands::{cat_file, commit_tree, hash_object, init, ls_tree, write_tree};
use clone::clone;
use std::env;

fn parse_command() -> Result<(), std::io::Error> {
    let args: Vec<String> = env::args().collect();

    match args[1].as_str() {
        "init" => init(),
        "cat-file" => cat_file(args)?,
        "hash-object" => hash_object(args)?,
        "ls-tree" => ls_tree(args)?,
        "write-tree" => write_tree(args)?,
        "commit-tree" => commit_tree(args)?,
        "clone" => clone(args)?,
        _ => println!("unknown command: {}", args[1]),
    }
    Ok(())
}

fn main() -> Result<(), std::io::Error> {
    eprintln!("Logs from your program will appear here!");

    parse_command()?;
    Ok(())
}
