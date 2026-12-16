//! An opt-in image budget for one remote ask. Only the next provider request owns pixels.
//! No Debug or Serialize on attachments, and no decoder or server text in failures.

use super::ToolCall;
use crate::ask::{AskError, ErrorKind};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use rmcp::model::ImageContent;
use std::io::Cursor;
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, options::DecoderOptions},
};

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_EDGE: usize = 4096;
const MAX_PIXELS: usize = 8_388_608;
pub(super) const MAX_PER_RESULT: usize = 4;
const MAX_PER_ROUND: usize = 8;
const MAX_ROUND_BYTES: usize = 8 * 1024 * 1024;

/// Also guard against an endpoint echoing a data URI or a raw PNG/JPEG in a textual
/// field. Use the fixed file signatures so this check needs no retained frame.
pub(super) fn contains_image(text: &str) -> bool {
    // Match folded base64 too, without copying an entire untrusted result. A
    // short mention of a signature alone isn't an encoded image.
    let bytes = text.as_bytes();
    for (start, first) in bytes.iter().enumerate() {
        let (prefix, extra): (&[u8], usize) = match first {
            b'd' | b'D' => {
                if bytes[start..]
                    .get(..11)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"data:image/"))
                {
                    return true;
                }
                continue;
            }
            b'i' => (b"iVBORw0KGgo", 8),
            b'/' => (b"/9j/", 24),
            _ => continue,
        };
        let mut rest = bytes[start..]
            .iter()
            .copied()
            .filter(|b| !b.is_ascii_whitespace());
        if prefix.iter().all(|b| rest.next() == Some(*b))
            && (0..extra).all(|_| {
                rest.next()
                    .is_some_and(|b| b.is_ascii_alphanumeric() || b"+/".contains(&b))
            })
        {
            return true;
        }
    }
    false
}

pub(super) fn json_contains_image(value: &serde_json::Value) -> bool {
    use serde_json::Value;
    match value {
        Value::String(s) => contains_image(s),
        Value::Array(values) => values.iter().any(json_contains_image),
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| contains_image(k) || json_contains_image(v)),
        _ => false,
    }
}

pub(super) struct Attachment {
    pub label: String,
    pub mime: String,
    pub data: String,
}

pub(crate) struct Vision {
    remaining: usize,
    round_bytes: usize,
    images: Vec<Attachment>,
}

impl Vision {
    pub(crate) fn new(remaining: usize) -> Self {
        Self {
            remaining,
            round_bytes: 0,
            images: Vec::new(),
        }
    }

    pub(crate) async fn add(
        &mut self,
        call: &ToolCall,
        images: Vec<ImageContent>,
    ) -> Result<(), AskError> {
        if images.len() > MAX_PER_RESULT || self.images.len() + images.len() > MAX_PER_ROUND {
            return Err(invalid("too many MCP images in a result or round"));
        }
        for (index, image) in images.into_iter().enumerate() {
            let available = self.remaining.min(MAX_ROUND_BYTES - self.round_bytes);
            let (image, size) = tokio::task::spawn_blocking(move || {
                validate(&image, available).map(|size| (image, size))
            })
            .await
            .map_err(|_| invalid("MCP image decoder failed"))??;
            self.remaining -= size;
            self.round_bytes += size;
            let source = serde_json::json!({"tool": call.name, "call_id": call.call_id});
            self.images.push(Attachment {
                label: format!("Untrusted MCP output {source}, image {}:", index + 1),
                mime: image.mime_type,
                data: image.data,
            });
        }
        Ok(())
    }

    pub(super) fn take_round(&mut self) -> Vec<Attachment> {
        self.round_bytes = 0;
        std::mem::take(&mut self.images)
    }
}

fn invalid(message: &'static str) -> AskError {
    AskError::new(ErrorKind::Answer, message)
}

fn dimensions(width: usize, height: usize) -> Result<(), AskError> {
    if width == 0
        || height == 0
        || width > MAX_EDGE
        || height > MAX_EDGE
        || width * height > MAX_PIXELS
    {
        return Err(invalid(
            "MCP image exceeds pixel limits or has invalid dimensions",
        ));
    }
    Ok(())
}

fn validate(image: &ImageContent, remaining: usize) -> Result<usize, AskError> {
    let bad = || invalid("invalid or corrupt MCP image");
    if !matches!(image.mime_type.as_str(), "image/png" | "image/jpeg") {
        return Err(invalid("unsupported MCP image type (expected PNG or JPEG)"));
    }
    if image.data.len() > MAX_BYTES.div_ceil(3) * 4 {
        return Err(invalid("MCP image exceeds 4 MiB"));
    }
    let bytes = STANDARD
        .decode(&image.data)
        .map_err(|_| invalid("invalid MCP image base64"))?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid("MCP image exceeds 4 MiB"));
    }
    if bytes.len() > remaining {
        return Err(invalid(
            "MCP image byte budget exceeded for this round or run",
        ));
    }
    // Read the complete stream, including its end marker. Checking only the header would
    // let truncated screenshots through. Never allocate a full PNG raster.
    if image.mime_type == "image/png" {
        let mut options = png::DecodeOptions::default();
        options.set_ignore_checksums(false);
        options.set_skip_ancillary_crc_failures(false);
        options.set_ignore_text_chunk(true);
        options.set_ignore_iccp_chunk(true);
        let mut input = Cursor::new(&bytes);
        let mut decoder = png::Decoder::new_with_options(&mut input, options);
        decoder.set_limits(png::Limits {
            bytes: 8 * 1024 * 1024,
        });
        let info = decoder.read_header_info().map_err(|_| bad())?;
        dimensions(info.width as usize, info.height as usize)?;
        let mut reader = decoder.read_info().map_err(|_| bad())?;
        if reader.info().animation_control.is_some() {
            return Err(invalid("animated MCP images are unsupported"));
        }
        while reader.next_row().map_err(|_| bad())?.is_some() {}
        reader.finish().map_err(|_| bad())?;
        drop(reader);
        if input.position() != bytes.len() as u64 {
            return Err(bad());
        }
    } else {
        if !bytes.ends_with(&[0xff, 0xd9]) {
            return Err(bad());
        }
        let options = DecoderOptions::default()
            .set_strict_mode(true)
            .set_max_width(MAX_EDGE)
            .set_max_height(MAX_EDGE)
            .jpeg_set_max_scans(32);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(&bytes), options);
        decoder.decode_headers().map_err(|_| bad())?;
        let (width, height) = decoder.dimensions().ok_or_else(bad)?;
        dimensions(width, height)?;
        decoder.decode().map_err(|_| bad())?;
        if decoder.inner_reader().position().map_err(|_| bad())? != bytes.len() as u64 {
            return Err(bad());
        }
    }
    Ok(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn png() -> Vec<u8> {
        let mut bytes = vec![];
        let mut writer = png::Encoder::new(&mut bytes, 2, 1).write_header().unwrap();
        writer.write_image_data(&[0, 1]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    #[test]
    fn rejects_bad_encodings_mismatched_mime_and_broken_rasters() {
        assert!(!contains_image("ordinary path /9j/folder"));
        assert!(!contains_image("PNG files often start with iVBORw0KGgo."));
        assert!(contains_image("iVBO\r\nRw0KGgoAAAANSUhEUg"));
        assert!(contains_image("/9\nj/4AAQSkZJRgABAQAAAQABAAD/"));
        assert!(contains_image("Data:Image/webp;Base64,opaque"));
        let mut bytes = png();
        let data = STANDARD.encode(&bytes);
        let mut bad = vec![
            ImageContent::new("!invalid", "image/png"),
            ImageContent::new("https://example.org/image", "image/jpeg"),
            ImageContent::new(&data, "image/svg+xml"),
            ImageContent::new(&data, "image/jpeg"),
            ImageContent::new(STANDARD.encode(&bytes[..bytes.len() - 12]), "image/png"),
            ImageContent::new(STANDARD.encode(bytes.repeat(2)), "image/png"),
            ImageContent::new(
                STANDARD.encode([bytes.as_slice(), b"trailing"].concat()),
                "image/png",
            ),
            ImageContent::new(STANDARD.encode([255, 216, 255, 217]), "image/jpeg"),
            ImageContent::new("A".repeat(MAX_BYTES.div_ceil(3) * 4 + 4), "image/png"),
        ];
        bytes[42] ^= 1;
        bad.push(ImageContent::new(STANDARD.encode(bytes), "image/png"));
        for image in bad {
            let error = validate(&image, MAX_ROUND_BYTES).unwrap_err();
            assert!(!error.message.contains(&image.data));
        }
    }

    #[test]
    fn excessive_rasters_rejected_before_decompression() {
        for (width, height) in [(4097, 1), (4096, 4096), (1, 4097)] {
            let mut bytes = Vec::new();
            // The header suffices to reject these, even without any compressed data.
            drop(
                png::Encoder::new(&mut bytes, width, height)
                    .write_header()
                    .unwrap(),
            );
            let image = ImageContent::new(STANDARD.encode(bytes), "image/png");
            assert!(
                validate(&image, MAX_ROUND_BYTES)
                    .unwrap_err()
                    .message
                    .contains("pixel")
            );
        }
    }

    #[tokio::test]
    async fn limits_apply_across_parallel_calls_and_bytes_are_not_refunded_on_eviction() {
        let call = ToolCall {
            name: "test".into(),
            call_id: "id".into(),
            arguments: json!({}),
        };
        let bytes = png();
        let image = ImageContent::new(STANDARD.encode(&bytes), "image/png");
        let mut budget = Vision::new(bytes.len() * 8);
        assert!(budget.add(&call, vec![image.clone(); 5]).await.is_err());
        for _ in 0..2 {
            budget.add(&call, vec![image.clone(); 4]).await.unwrap();
        }
        assert!(
            budget
                .add(&call, vec![image.clone()])
                .await
                .unwrap_err()
                .message
                .contains("too many")
        );
        assert_eq!(budget.take_round().len(), 8);
        assert!(
            budget
                .add(&call, vec![image])
                .await
                .unwrap_err()
                .message
                .contains("budget")
        );
    }
}
