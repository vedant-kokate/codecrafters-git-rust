//! `clone`: fetch a packfile over smart HTTP, unpack it, resolve deltas and check out HEAD.

use crate::commands::init;
use crate::http::{get, post};
use crate::object::{hash_and_compress, read_object, store_object, type_name};
use crate::pack::{resolve_delta, unpack_object};
use std::collections::HashMap;
use std::env;
use std::fs;

pub fn get_pack(url: &str, hash: &str) -> Result<Vec<u8>, std::io::Error> {
    let body = format!(
        "0032want {}\n00000009done\n0000",
        hash
    );

    let response = post(
        &format!("{}.git/git-upload-pack", url),
        body.as_bytes(),
    )?;

    let pack_start = response
        .windows(4)
        .position(|w| w == b"PACK")
        .unwrap();

    Ok(response[pack_start..].to_vec())
}

pub fn get_hash_for_clone(url: &str) -> Result<String, std::io::Error> {
    let get_url = format!("{}.git/info/refs?service=git-upload-pack", url);
    let body = get(&get_url)?;
    let text = String::from_utf8(body).map_err(std::io::Error::other)?;

    for line in text.lines() {
        if line.starts_with("003f") {
            return Ok(line[4..44].to_string());
        }
    }

    Err(std::io::Error::new(
        std::io::ErrorKind::Other,
        "No hash found",
    ))
}

pub fn parse_tree_entries(content: &[u8]) -> Vec<(String, String, [u8; 20])> {
    let mut entries = Vec::new();
    let mut i = 0;
    while i < content.len() {
        let space = content[i..].iter().position(|&b| b == b' ').unwrap() + i;
        let mode = String::from_utf8_lossy(&content[i..space]).to_string();

        let null = content[space..].iter().position(|&b| b == 0).unwrap() + space;
        let name = String::from_utf8_lossy(&content[space + 1..null]).to_string();

        let mut sha = [0u8; 20];
        sha.copy_from_slice(&content[null + 1..null + 21]);

        entries.push((mode, name, sha));
        i = null + 21;
    }
    entries
}

pub fn checkout_tree(tree_hash: &str, dir: &std::path::Path) -> Result<(), std::io::Error> {
    let (_, content) = read_object(tree_hash)?;

    for (mode, name, sha) in parse_tree_entries(&content) {
        let sha_hex = sha.iter().map(|b| format!("{:02x}", b)).collect::<String>();
        let path = dir.join(&name);

        if mode == "40000" {
            fs::create_dir_all(&path)?;
            checkout_tree(&sha_hex, &path)?;
        } else {
            let (_, blob_content) = read_object(&sha_hex)?;
            fs::write(&path, blob_content)?;

            #[cfg(unix)]
            if mode == "100755" {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    Ok(())
}

pub fn checkout_commit(commit_hash: &str, dir: &std::path::Path) -> Result<(), std::io::Error> {
    let (_, content) = read_object(commit_hash)?;
    let content_str = String::from_utf8_lossy(&content);
    let tree_line = content_str.lines().next().unwrap(); // "tree <hash>"
    let tree_hash = tree_line.split(' ').nth(1).unwrap();
    println!("Checking out tree: {}", tree_hash);
    checkout_tree(tree_hash, dir)
}

pub fn clone(args: Vec<String>) -> Result<(), std::io::Error> {
    let url = &args[2];
    let repo_name = &args[3];

    fs::create_dir(repo_name)?;
    env::set_current_dir(repo_name)?;
    init();

    let hash = get_hash_for_clone(url)?;
    let pack = get_pack(url, &hash)?;

    let object_count = u32::from_be_bytes(pack[8..12].try_into().unwrap());
    let mut pos = 12;

    // hash -> (type_num, content)
    let mut objects: HashMap<String, (u8, Vec<u8>)> = HashMap::new();
    let mut deltas = Vec::new();

    for _ in 0..object_count {
        let (object_type, size, object_data, base_hash) = unpack_object(&pack, &mut pos)?;

        if let Some(base_hash) = base_hash {
            deltas.push((base_hash, object_data));
        } else {
            store_object(object_type, size, &object_data)?;
            let (hash, _) = hash_and_compress(&{
                let mut o = format!("{} {}\0", type_name(object_type), size).into_bytes();
                o.extend_from_slice(&object_data);
                o
            })?;
            objects.insert(hash, (object_type, object_data));
        }
    }

    let mut pending = deltas;
    while !pending.is_empty() {
        let mut still_pending = Vec::new();
        let mut progressed = false;

        for (base_hash, delta_data) in pending {
            if let Some((obj_type, base_content)) = objects.get(&base_hash) {
                let resolved = resolve_delta(base_content, &delta_data)?;
                store_object(*obj_type, resolved.len(), &resolved)?;

                let mut o = format!("{} {}\0", type_name(*obj_type), resolved.len()).into_bytes();
                o.extend_from_slice(&resolved);
                let (resolved_hash, _) = hash_and_compress(&o)?;

                objects.insert(resolved_hash, (*obj_type, resolved));
                progressed = true;
            } else {
                still_pending.push((base_hash, delta_data));
            }
        }

        if !progressed {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "couldn't resolve all deltas — missing base object",
            ));
        }
        pending = still_pending;
    }
    checkout_commit(&hash, &env::current_dir()?)?;
    Ok(())
}
