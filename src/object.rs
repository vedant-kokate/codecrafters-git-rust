//! Loose objects in .git/objects: hashing, compressing, reading and storing.

use flate2::read::ZlibDecoder;
use sha1::Digest;
use std::fs;
use std::io::{Read, Write};

pub fn get_file_content_from_hash(hash: &str) -> Result<Vec<u8>, std::io::Error> {
    let dir = &hash[0..2];
    let file = &hash[2..];
    let path = format!(".git/objects/{}/{}", dir, file);
    let content = fs::read(path)?;
    let mut decoder = ZlibDecoder::new(&content[..]);
    let mut decoded_content = Vec::new();
    decoder.read_to_end(&mut decoded_content)?;
    let mut header_end_index = 0;
    for (i, byte) in decoded_content.iter().enumerate() {
        if *byte == 0 {
            header_end_index = i;
            break;
        }
    }
    let content = &decoded_content[header_end_index + 1..];
    Ok(content.to_vec())
}

pub fn hash_and_compress(object: &[u8]) -> Result<(String, Vec<u8>), std::io::Error> {
    let mut hasher = sha1::Sha1::new();
    hasher.update(object);
    let hash = format!("{:x}", hasher.finalize());

    let mut encoder =
        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());

    encoder.write_all(object)?;
    let compressed = encoder.finish()?;

    Ok((hash, compressed))
}

pub fn get_hash_and_compressed_object(file_path: &str) -> Result<(String, Vec<u8>), std::io::Error> {
    let content = fs::read(file_path)?;

    let header = format!("blob {}\0", content.len());
    let mut object = header.into_bytes();
    object.extend_from_slice(&content);

    hash_and_compress(&object)
}

pub fn store_object(object_type: u8,size: usize,object_data: &[u8],) -> Result<(), std::io::Error> {
    let object_type = match object_type {
        1 => "commit",
        2 => "tree",
        3 => "blob",
        4 => "tag",
        _ => panic!("unknown type"),
    };

    let header = format!("{} {}\0", object_type, size);

    let mut object = header.into_bytes();
    object.extend_from_slice(object_data);

    let (hash, compressed) = hash_and_compress(&object)?;

    fs::create_dir_all(format!(".git/objects/{}", &hash[..2]))?;

    fs::write(
        format!(".git/objects/{}/{}", &hash[..2], &hash[2..]),
        compressed,
    )?;

    Ok(())
}

pub fn read_object(hash: &str) -> Result<(String, Vec<u8>), std::io::Error> {
    let path = format!(".git/objects/{}/{}", &hash[0..2], &hash[2..]);
    let content = fs::read(path)?;
    let mut decoder = ZlibDecoder::new(&content[..]);
    let mut decoded = Vec::new();
    decoder.read_to_end(&mut decoded)?;

    let header_end = decoded.iter().position(|&b| b == 0).unwrap();
    let header = String::from_utf8_lossy(&decoded[..header_end]).to_string();
    let obj_type = header.split(' ').next().unwrap().to_string();

    Ok((obj_type, decoded[header_end + 1..].to_vec()))
}

pub fn type_name(t: u8) -> &'static str {
    match t {
        1 => "commit",
        2 => "tree",
        3 => "blob",
        4 => "tag",
        _ => panic!("unknown type"),
    }
}
