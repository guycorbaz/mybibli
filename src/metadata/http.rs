//! Story 23-14 — what every request to an outside source shares: an error
//! text that never holds the request's address, and a body read under a cap.
//!
//! The address of a keyed source carries its API key in the query, and
//! `reqwest::Error` prints the address: an error reaches a log line or a
//! [`MetadataError`] only through [`error_text`].

use super::provider::MetadataError;

/// Ceiling on one answer of a metadata source, once decompressed.
pub const MAX_ANSWER_BYTES: usize = 5 * 1024 * 1024;

/// The text of a `reqwest` error without the address it was for.
pub fn error_text(e: reqwest::Error) -> String {
    e.without_url().to_string()
}

/// A request that got no answer.
pub fn request_failed(e: reqwest::Error) -> MetadataError {
    MetadataError::Network(error_text(e))
}

/// Why [`read_capped`] gave no bytes.
#[derive(Debug, PartialEq, Eq)]
pub enum BodyError {
    /// More than this many bytes, announced or received.
    TooLarge(usize),
    Interrupted(String),
}

impl std::fmt::Display for BodyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BodyError::TooLarge(cap) => write!(f, "answer larger than {cap} bytes"),
            BodyError::Interrupted(msg) => write!(f, "{msg}"),
        }
    }
}

/// The body of `response`, at most `cap` bytes. The announced size is
/// checked first (cheapest refusal), then the bytes as they arrive (#479):
/// `Content-Length` is the server's claim, it can be absent or wrong.
pub async fn read_capped(response: &mut reqwest::Response, cap: usize) -> Result<Vec<u8>, BodyError> {
    if response.content_length().is_some_and(|len| len > cap as u64) {
        return Err(BodyError::TooLarge(cap));
    }
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| BodyError::Interrupted(error_text(e)))?
    {
        if bytes.len() + chunk.len() > cap {
            return Err(BodyError::TooLarge(cap));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// The JSON body of a source's answer, under [`MAX_ANSWER_BYTES`].
pub async fn read_json(mut response: reqwest::Response) -> Result<serde_json::Value, MetadataError> {
    let bytes = read_capped(&mut response, MAX_ANSWER_BYTES)
        .await
        .map_err(|e| MetadataError::Parse(e.to_string()))?;
    serde_json::from_slice(&bytes).map_err(|e| MetadataError::Parse(e.to_string()))
}

/// The text body of a source's answer, under [`MAX_ANSWER_BYTES`], decoded
/// from the charset it declares as `reqwest` does (UTF-8 by default).
pub async fn read_text(mut response: reqwest::Response) -> Result<String, MetadataError> {
    let bytes = read_capped(&mut response, MAX_ANSWER_BYTES)
        .await
        .map_err(|e| MetadataError::Parse(e.to_string()))?;
    let mut whole = axum::http::Response::new(bytes);
    *whole.headers_mut() = response.headers().clone();
    reqwest::Response::from(whole)
        .text()
        .await
        .map_err(|e| MetadataError::Parse(error_text(e)))
}

#[cfg(test)]
pub(crate) mod test_server {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A local server giving every request the same raw answer: `head`
    /// (status line and headers, no blank line) then `body` `repeat` times.
    /// Returns its base address.
    pub(crate) async fn serve(head: &'static str, body: &'static [u8], repeat: usize) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut request = [0u8; 4096];
                    let _ = socket.read(&mut request).await;
                    let _ = socket.write_all(format!("{head}\r\nConnection: close\r\n\r\n").as_bytes()).await;
                    for _ in 0..repeat {
                        if socket.write_all(body).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        address
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_server::serve;

    const CHUNK: &[u8] = &[b' '; 64 * 1024];

    async fn get(base: &str) -> reqwest::Response {
        reqwest::Client::new().get(base).send().await.unwrap()
    }

    #[tokio::test]
    async fn an_error_text_holds_neither_the_address_nor_the_key() {
        let e = reqwest::Client::new()
            .get("http://127.0.0.1:1/search?key=SECRETKEY")
            .send()
            .await
            .unwrap_err();
        assert!(e.to_string().contains("SECRETKEY"), "the raw text does hold it: {e}");
        let text = error_text(e);
        assert!(!text.contains("SECRETKEY") && !text.contains("127.0.0.1"), "{text}");
        assert!(!text.is_empty());
    }

    /// No announced size: only the count of what arrives can stop it.
    #[tokio::test]
    async fn an_endless_answer_without_an_announced_size_is_cut() {
        let base = serve("HTTP/1.1 200 OK", CHUNK, 512).await;
        assert!(matches!(read_json(get(&base).await).await, Err(MetadataError::Parse(m)) if m.contains("larger")));
        assert!(matches!(read_text(get(&base).await).await, Err(MetadataError::Parse(m)) if m.contains("larger")));
    }

    #[tokio::test]
    async fn an_announced_size_over_the_cap_is_refused_before_reading() {
        let base = serve("HTTP/1.1 200 OK\r\nContent-Length: 99999999", b"", 0).await;
        assert_eq!(
            read_capped(&mut get(&base).await, MAX_ANSWER_BYTES).await,
            Err(BodyError::TooLarge(MAX_ANSWER_BYTES))
        );
    }

    #[tokio::test]
    async fn the_cap_itself_is_accepted_and_one_byte_more_is_not() {
        let base = serve("HTTP/1.1 200 OK", b"12345", 2).await;
        assert_eq!(read_capped(&mut get(&base).await, 10).await.unwrap().len(), 10);
        assert_eq!(read_capped(&mut get(&base).await, 9).await, Err(BodyError::TooLarge(9)));
    }

    #[tokio::test]
    async fn ordinary_answers_are_read_as_before() {
        let base = serve("HTTP/1.1 200 OK\r\nContent-Type: application/json", br#"{"a":"\u00e9"}"#, 1).await;
        assert_eq!(read_json(get(&base).await).await.unwrap()["a"], "é");
        let base = serve("HTTP/1.1 200 OK", b"<html>", 1).await;
        assert!(matches!(read_json(get(&base).await).await, Err(MetadataError::Parse(_))));
        // The declared charset is honoured, UTF-8 otherwise.
        let base = serve("HTTP/1.1 200 OK\r\nContent-Type: text/xml; charset=iso-8859-1", b"\xe9t\xe9", 1).await;
        assert_eq!(read_text(get(&base).await).await.unwrap(), "été");
        let base = serve("HTTP/1.1 200 OK", "été".as_bytes(), 1).await;
        assert_eq!(read_text(get(&base).await).await.unwrap(), "été");
    }

    /// No source reads an answer without the cap, nor turns a request error
    /// into text with its address.
    #[test]
    fn every_source_goes_through_this_module() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/metadata");
        let mut read = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let source = std::fs::read_to_string(&path).unwrap();
            let production = source.split("#[cfg(test)]").next().unwrap();
            if path.ends_with("http.rs") || !production.contains(".send()") {
                continue;
            }
            read += 1;
            for refused in [".json()", ".json::<", ".text()", ".bytes()", "Network(e.to_string())"] {
                // `raw.bytes()` over a string is not a body read.
                let found = production.match_indices(refused).any(|(i, _)| {
                    refused != ".bytes()" || production[i..].trim_start_matches(".bytes()").trim_start().starts_with(".await")
                });
                assert!(!found, "{}: {refused}", path.display());
            }
        }
        assert!(read >= 9, "only {read} sources read");
    }
}
