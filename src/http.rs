//! Blocking HTTP helpers for Git's smart HTTP protocol.

pub fn get(url: &str) -> Result<Vec<u8>, std::io::Error> {
    let response = reqwest::blocking::Client::new()
        .get(url)
        .send()
        .map_err(std::io::Error::other)?;

    response
        .bytes()
        .map(|b| b.to_vec())
        .map_err(std::io::Error::other)
}

pub fn post(url: &str, body: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let response = reqwest::blocking::Client::new()
        .post(url)
        .header("Content-Type", "application/x-git-upload-pack-request")
        .body(body.to_vec())
        .send()
        .map_err(std::io::Error::other)?;

    response
        .bytes()
        .map(|b| b.to_vec())
        .map_err(std::io::Error::other)
}
