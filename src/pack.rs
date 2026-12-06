//! Packfile parsing: object headers, zlib streams and delta instructions.

use flate2::read::ZlibDecoder;
use std::io::Read;

pub fn read_size_encoding(data: &[u8], pos: &mut usize) -> usize {
    let mut size = 0usize;
    let mut shift = 0;
    loop {
        let byte = data[*pos];
        *pos += 1;
        size |= ((byte & 0x7f) as usize) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            break;
        }
    }
    size
}

pub fn resolve_delta(base_data: &[u8], delta_data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut pos = 0;
    let _base_size = read_size_encoding(delta_data, &mut pos);
    let result_size = read_size_encoding(delta_data, &mut pos);

    let mut result = Vec::with_capacity(result_size);

    while pos < delta_data.len() {
        let instruction = delta_data[pos];
        pos += 1;

        if instruction & 0x80 != 0 {
            // copy instruction
            let mut offset: usize = 0;
            let mut size: usize = 0;

            if instruction & 0x01 != 0 { offset |= (delta_data[pos] as usize) << 0;  pos += 1; }
            if instruction & 0x02 != 0 { offset |= (delta_data[pos] as usize) << 8;  pos += 1; }
            if instruction & 0x04 != 0 { offset |= (delta_data[pos] as usize) << 16; pos += 1; }
            if instruction & 0x08 != 0 { offset |= (delta_data[pos] as usize) << 24; pos += 1; }

            if instruction & 0x10 != 0 { size |= (delta_data[pos] as usize) << 0;  pos += 1; }
            if instruction & 0x20 != 0 { size |= (delta_data[pos] as usize) << 8;  pos += 1; }
            if instruction & 0x40 != 0 { size |= (delta_data[pos] as usize) << 16; pos += 1; }

            if size == 0 {
                size = 0x10000;
            }

            result.extend_from_slice(&base_data[offset..offset + size]);
        } else if instruction != 0 {
            // insert instruction: literal bytes follow in the delta stream
            let len = instruction as usize;
            result.extend_from_slice(&delta_data[pos..pos + len]);
            pos += len;
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid delta instruction (0x00)",
            ));
        }
    }

    Ok(result)
}

pub fn parse_header(pack: &[u8], pos: &mut usize) -> (u8, usize) {
    let mut byte = pack[*pos];
    *pos += 1;

    let object_type = (byte >> 4) & 7;
    let mut size = (byte & 15) as usize;
    let mut shift = 4;

    while byte & 0x80 != 0 {
        byte = pack[*pos];
        *pos += 1;
        size |= ((byte & 0x7f) as usize) << shift;
        shift += 7;
    }

    (object_type, size)
}

pub fn unpack_object(pack: &[u8], pos: &mut usize,) -> Result<(u8, usize, Vec<u8>, Option<String>), std::io::Error> {
    let (object_type, size) = parse_header(pack, pos);
    let mut base_hash = None;
    if object_type == 7 {
        let hash = &pack[*pos..*pos + 20];
        *pos += 20;

        base_hash = Some(hash.iter().map(|b| format!("{:02x}", b)).collect());
    }

    let mut decoder = ZlibDecoder::new(&pack[*pos..]);
    let mut object_data = Vec::new();

    decoder.read_to_end(&mut object_data)?;

    *pos += decoder.total_in() as usize;

    Ok((object_type, size, object_data, base_hash))
}
