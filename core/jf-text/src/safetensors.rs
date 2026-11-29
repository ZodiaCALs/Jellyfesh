//! The safetensors container: an 8-byte little-endian header length, a JSON
//! header that names each tensor's dtype, shape and byte range, then the
//! tensors' bytes, little-endian.
//!
//! The published model weights come in it, and our model file uses it too
//! (with 8-bit, 4-bit and half-precision tensors and our metadata). The
//! reader checks every range before it reads; the writer is deterministic:
//! metadata and tensors in name order, no gaps, the header padded with spaces
//! to a multiple of 8 bytes.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::TextError;
use crate::half::{bf16_to_f32, f16_to_f32};

/// Headers larger than this are refused.
pub const MAX_HEADER: u64 = 16 * 1024 * 1024;

/// A tensor's element type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dtype {
    F32,
    F16,
    BF16,
    I8,
    U8,
    I32,
}

impl Dtype {
    /// Bytes per element.
    pub fn size(self) -> usize {
        match self {
            Dtype::F32 | Dtype::I32 => 4,
            Dtype::F16 | Dtype::BF16 => 2,
            Dtype::I8 | Dtype::U8 => 1,
        }
    }

    /// The name in the header.
    pub fn name(self) -> &'static str {
        match self {
            Dtype::F32 => "F32",
            Dtype::F16 => "F16",
            Dtype::BF16 => "BF16",
            Dtype::I8 => "I8",
            Dtype::U8 => "U8",
            Dtype::I32 => "I32",
        }
    }

    fn parse(name: &str) -> Option<Dtype> {
        [
            Dtype::F32,
            Dtype::F16,
            Dtype::BF16,
            Dtype::I8,
            Dtype::U8,
            Dtype::I32,
        ]
        .into_iter()
        .find(|d| d.name() == name)
    }
}

/// Where a tensor is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TensorInfo {
    pub dtype: Dtype,
    pub shape: Vec<usize>,
    /// Its first byte in the file.
    pub start: u64,
    /// One past its last byte in the file.
    pub end: u64,
}

impl TensorInfo {
    /// Its number of elements.
    pub fn elements(&self) -> usize {
        self.shape.iter().product()
    }
}

/// A file's header: its tensors and its metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Header {
    pub tensors: BTreeMap<String, TensorInfo>,
    pub metadata: BTreeMap<String, String>,
}

impl Header {
    /// The tensor `name`, or an error that names it.
    pub fn tensor(&self, name: &str) -> Result<&TensorInfo, TextError> {
        self.tensors
            .get(name)
            .ok_or_else(|| TextError::format(format!("the tensor {name} is missing")))
    }
}

/// Reads and checks the header of the file `file` (of `len` bytes).
pub fn read_header(file: &mut File) -> Result<Header, TextError> {
    let len = file
        .metadata()
        .map_err(|e| TextError::io("reading the file's size", &e))?
        .len();
    if len < 8 {
        return Err(TextError::format("the file is too short to be safetensors"));
    }
    let mut prefix = [0u8; 8];
    file.seek(SeekFrom::Start(0))
        .and_then(|_| file.read_exact(&mut prefix))
        .map_err(|e| TextError::io("reading the header", &e))?;
    let header_len = u64::from_le_bytes(prefix);
    if header_len > MAX_HEADER || header_len > len - 8 {
        return Err(TextError::format(format!(
            "the header claims {header_len} bytes, more than the file or the limit allows"
        )));
    }
    let mut json = vec![0u8; header_len as usize];
    file.read_exact(&mut json)
        .map_err(|e| TextError::io("reading the header", &e))?;
    parse_header(&json, 8 + header_len, len)
}

fn parse_header(json: &[u8], data_start: u64, file_len: u64) -> Result<Header, TextError> {
    let value: serde_json::Value = serde_json::from_slice(json)
        .map_err(|e| TextError::format(format!("the header is not JSON: {e}")))?;
    let serde_json::Value::Object(entries) = value else {
        return Err(TextError::format("the header is not a JSON object"));
    };
    let data_len = file_len - data_start;
    let mut header = Header::default();
    for (name, entry) in entries {
        if name == "__metadata__" {
            let serde_json::Value::Object(meta) = entry else {
                return Err(TextError::format("__metadata__ is not an object"));
            };
            for (key, value) in meta {
                let serde_json::Value::String(text) = value else {
                    return Err(TextError::format(format!("metadata {key} is not a string")));
                };
                header.metadata.insert(key, text);
            }
            continue;
        }
        let bad = |what: &str| TextError::format(format!("tensor {name}: {what}"));
        let dtype = entry
            .get("dtype")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| bad("no dtype"))?;
        let dtype = Dtype::parse(dtype).ok_or_else(|| bad(&format!("unsupported dtype {dtype}")))?;
        let shape = entry
            .get("shape")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| bad("no shape"))?
            .iter()
            .map(|d| d.as_u64().and_then(|d| usize::try_from(d).ok()))
            .collect::<Option<Vec<usize>>>()
            .ok_or_else(|| bad("a dimension is not a whole number"))?;
        let offsets = entry
            .get("data_offsets")
            .and_then(serde_json::Value::as_array)
            .filter(|o| o.len() == 2)
            .and_then(|o| Some((o[0].as_u64()?, o[1].as_u64()?)))
            .ok_or_else(|| bad("no data offsets"))?;
        let (begin, end) = offsets;
        if begin > end || end > data_len {
            return Err(bad("its data lies outside the file"));
        }
        let bytes = shape
            .iter()
            .try_fold(dtype.size(), |n, &d| n.checked_mul(d))
            .ok_or_else(|| bad("its shape is too large"))?;
        if bytes as u64 != end - begin {
            return Err(bad("its byte range does not match its shape"));
        }
        header.tensors.insert(
            name.clone(),
            TensorInfo {
                dtype,
                shape,
                start: data_start + begin,
                end: data_start + end,
            },
        );
    }
    let mut ranges: Vec<(u64, u64)> = header.tensors.values().map(|t| (t.start, t.end)).collect();
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(TextError::format("two tensors share bytes"));
    }
    Ok(header)
}

/// A tensor's bytes.
pub fn read_bytes(file: &mut File, info: &TensorInfo) -> Result<Vec<u8>, TextError> {
    let mut bytes = vec![0u8; (info.end - info.start) as usize];
    file.seek(SeekFrom::Start(info.start))
        .and_then(|_| file.read_exact(&mut bytes))
        .map_err(|e| TextError::io("reading a tensor", &e))?;
    Ok(bytes)
}

/// A floating-point tensor (F32, F16 or BF16) as `f32`.
pub fn read_f32(file: &mut File, info: &TensorInfo) -> Result<Vec<f32>, TextError> {
    let bytes = read_bytes(file, info)?;
    Ok(match info.dtype {
        Dtype::F32 => bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
        Dtype::F16 => bytes
            .chunks_exact(2)
            .map(|b| f16_to_f32(u16::from_le_bytes([b[0], b[1]])))
            .collect(),
        Dtype::BF16 => bytes
            .chunks_exact(2)
            .map(|b| bf16_to_f32(u16::from_le_bytes([b[0], b[1]])))
            .collect(),
        other => {
            return Err(TextError::format(format!(
                "expected a floating-point tensor, found {}",
                other.name()
            )));
        }
    })
}

/// Builds a safetensors file.
#[derive(Debug, Default)]
pub struct Writer {
    tensors: BTreeMap<String, (Dtype, Vec<usize>, Vec<u8>)>,
    metadata: BTreeMap<String, String>,
}

impl Writer {
    pub fn new() -> Writer {
        Writer::default()
    }

    /// Sets a metadata value.
    pub fn metadata(&mut self, key: &str, value: impl Into<String>) {
        self.metadata.insert(key.to_owned(), value.into());
    }

    /// Adds a tensor from its little-endian bytes.
    pub fn add(
        &mut self,
        name: &str,
        dtype: Dtype,
        shape: &[usize],
        bytes: Vec<u8>,
    ) -> Result<(), TextError> {
        let expected = shape.iter().product::<usize>() * dtype.size();
        if bytes.len() != expected || name == "__metadata__" {
            return Err(TextError::format(format!(
                "tensor {name}: {} bytes for shape {shape:?}",
                bytes.len()
            )));
        }
        self.tensors
            .insert(name.to_owned(), (dtype, shape.to_vec(), bytes));
        Ok(())
    }

    pub fn add_f32(&mut self, name: &str, shape: &[usize], values: &[f32]) -> Result<(), TextError> {
        let bytes = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.add(name, Dtype::F32, shape, bytes)
    }

    pub fn add_f16(&mut self, name: &str, shape: &[usize], bits: &[u16]) -> Result<(), TextError> {
        let bytes = bits.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.add(name, Dtype::F16, shape, bytes)
    }

    pub fn add_i8(&mut self, name: &str, shape: &[usize], values: &[i8]) -> Result<(), TextError> {
        let bytes = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.add(name, Dtype::I8, shape, bytes)
    }

    pub fn add_i32(&mut self, name: &str, shape: &[usize], values: &[i32]) -> Result<(), TextError> {
        let bytes = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.add(name, Dtype::I32, shape, bytes)
    }

    /// The whole file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut json = String::from("{");
        if !self.metadata.is_empty() {
            json.push_str("\"__metadata__\":{");
            let entries: Vec<String> = self
                .metadata
                .iter()
                .map(|(k, v)| format!("{}:{}", quote(k), quote(v)))
                .collect();
            json.push_str(&entries.join(","));
            json.push('}');
        }
        let mut offset = 0usize;
        for (name, (dtype, shape, bytes)) in &self.tensors {
            if json.len() > 1 {
                json.push(',');
            }
            let dims: Vec<String> = shape.iter().map(usize::to_string).collect();
            json.push_str(&format!(
                "{}:{{\"dtype\":\"{}\",\"shape\":[{}],\"data_offsets\":[{},{}]}}",
                quote(name),
                dtype.name(),
                dims.join(","),
                offset,
                offset + bytes.len()
            ));
            offset += bytes.len();
        }
        json.push('}');
        while json.len() % 8 != 0 {
            json.push(' ');
        }
        let mut out = Vec::with_capacity(8 + json.len() + offset);
        out.extend_from_slice(&(json.len() as u64).to_le_bytes());
        out.extend_from_slice(json.as_bytes());
        for (_, _, bytes) in self.tensors.values() {
            out.extend_from_slice(bytes);
        }
        out
    }

    /// Writes the file to `path` (through a temporary file next to it).
    pub fn write(&self, path: &Path) -> Result<(), TextError> {
        let tmp = path.with_extension("partial");
        let result = File::create(&tmp)
            .and_then(|mut f| f.write_all(&self.to_bytes()).and_then(|()| f.sync_all()))
            .and_then(|()| std::fs::rename(&tmp, path));
        result.map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            TextError::io(format!("writing {}", path.display()), &e)
        })
    }
}

fn quote(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_with(bytes: &[u8]) -> (tempfile::TempDir, File) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.safetensors");
        std::fs::write(&path, bytes).unwrap();
        let file = File::open(&path).unwrap();
        (dir, file)
    }

    fn raw(header: &str, data: &[u8]) -> Vec<u8> {
        let mut out = (header.len() as u64).to_le_bytes().to_vec();
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn round_trip() {
        let mut w = Writer::new();
        w.metadata("format", "test \"1\"");
        w.add_f32("b", &[2, 2], &[1.0, -2.0, 3.5, 0.0]).unwrap();
        w.add_i8("a", &[3], &[-1, 0, 127]).unwrap();
        w.add_f16("c", &[1], &[0x3c00]).unwrap();
        let bytes = w.to_bytes();
        assert_eq!((8 + u64::from_le_bytes(bytes[..8].try_into().unwrap())) % 8, 0);
        assert_eq!(bytes, w.to_bytes(), "deterministic");
        let (_dir, mut file) = file_with(&bytes);
        let header = read_header(&mut file).unwrap();
        assert_eq!(header.metadata["format"], "test \"1\"");
        assert_eq!(header.tensors.keys().collect::<Vec<_>>(), ["a", "b", "c"]);
        let b = header.tensor("b").unwrap().clone();
        assert_eq!(
            (b.dtype, b.shape.clone(), b.elements()),
            (Dtype::F32, vec![2, 2], 4)
        );
        assert_eq!(read_f32(&mut file, &b).unwrap(), [1.0, -2.0, 3.5, 0.0]);
        let a = header.tensor("a").unwrap().clone();
        assert_eq!(read_bytes(&mut file, &a).unwrap(), [255, 0, 127]);
        assert_eq!(read_f32(&mut file, header.tensor("c").unwrap()).unwrap(), [1.0]);
        assert!(read_f32(&mut file, &a).is_err(), "8-bit integers are not floats");
        assert!(header.tensor("d").is_err());
    }

    #[test]
    fn refuses_broken_headers() {
        let cases: Vec<(Vec<u8>, &str)> = vec![
            (vec![1, 2, 3], "too short"),
            (u64::MAX.to_le_bytes().to_vec(), "claims"),
            (raw("[1,2]", &[]), "not a JSON object"),
            (raw("{not json", &[]), "not JSON"),
            (
                raw(r#"{"t":{"dtype":"Q4","shape":[1],"data_offsets":[0,1]}}"#, &[0]),
                "unsupported dtype",
            ),
            (
                raw(
                    r#"{"t":{"dtype":"F32","shape":[2],"data_offsets":[0,8]}}"#,
                    &[0; 4],
                ),
                "outside the file",
            ),
            (
                raw(
                    r#"{"t":{"dtype":"F32","shape":[2],"data_offsets":[0,4]}}"#,
                    &[0; 4],
                ),
                "does not match",
            ),
            (
                raw(
                    r#"{"t":{"dtype":"F32","shape":[-1],"data_offsets":[0,4]}}"#,
                    &[0; 4],
                ),
                "whole number",
            ),
            (
                raw(
                    r#"{"a":{"dtype":"U8","shape":[4],"data_offsets":[0,4]},"b":{"dtype":"U8","shape":[2],"data_offsets":[2,4]}}"#,
                    &[0; 4],
                ),
                "share bytes",
            ),
            (raw(r#"{"__metadata__":{"k":1}}"#, &[]), "not a string"),
            (
                raw(
                    r#"{"t":{"dtype":"U8","shape":[4294967296,4294967296,4294967296],"data_offsets":[0,1]}}"#,
                    &[0],
                ),
                "too large",
            ),
        ];
        for (bytes, expected) in cases {
            let (_dir, mut file) = file_with(&bytes);
            let err = read_header(&mut file).unwrap_err().to_string();
            assert!(err.contains(expected), "{expected:?} not in {err:?}");
        }
    }

    #[test]
    fn writer_checks_sizes() {
        let mut w = Writer::new();
        assert!(w.add("t", Dtype::F32, &[2], vec![0; 7]).is_err());
        assert!(w.add("__metadata__", Dtype::U8, &[1], vec![0]).is_err());
    }
}
