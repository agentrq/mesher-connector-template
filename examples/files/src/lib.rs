//! A connector with a directory of its own on the host
//! (`permissions.fs`): it keeps notes as files. The host gives it `/data`
//! and nothing else, so plain `std::fs` works on paths under `/data`.
//!
//! The host turns files on per server (`MESHER_FS_ACCESS`), and each install
//! is acknowledged by the user (`mesher install <file> --allow-fs`).

use std::path::{Path, PathBuf};

use mesher_sdk::{Connector, ConnectorError, ToolRequest, ToolResponse};
use serde::Deserialize;

mesher_sdk::manifest!("manifest.json");

/// Where the host mounts the connector's directory.
const DATA: &str = "/data";

/// The connector.
#[derive(Debug)]
pub struct Notes;

#[derive(Debug, Deserialize)]
struct SaveInput {
    name: String,
    text: String,
}

#[derive(Debug, Deserialize)]
struct NameInput {
    name: String,
}

/// The note's path under `root`, if `name` is a plain file name: no
/// separators and no leading dot, so `..` and hidden files are refused.
/// (The host keeps every path inside `/data` anyway; this keeps names tidy.)
fn note_path(root: &Path, name: &str) -> Result<PathBuf, ConnectorError> {
    let valid = !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if valid {
        Ok(root.join(name))
    } else {
        Err(ConnectorError::InvalidInput(format!(
            "invalid note name {name:?}: use letters, digits, '.', '-' and '_'"
        )))
    }
}

/// Runs one tool against the notes in `root`: `/data` on the host, a
/// temporary directory in tests.
fn call(root: &Path, request: &ToolRequest) -> Result<ToolResponse, ConnectorError> {
    match request.tool.as_str() {
        "save" => {
            let input: SaveInput = request.json()?;
            let path = note_path(root, &input.name)?;
            Ok(match std::fs::write(&path, &input.text) {
                Ok(()) => ToolResponse::text(format!("saved {}", input.name)),
                Err(err) => ToolResponse::error(format!("{}: {err}", input.name)),
            })
        }
        "read" => {
            let input: NameInput = request.json()?;
            let path = note_path(root, &input.name)?;
            Ok(std::fs::read_to_string(&path).map_or_else(
                |err| ToolResponse::error(format!("{}: {err}", input.name)),
                ToolResponse::text,
            ))
        }
        "list" => {
            let mut names = Vec::new();
            let entries = std::fs::read_dir(root)
                .map_err(|err| ConnectorError::Internal(format!("{DATA}: {err}")))?;
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_file()) {
                    names.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
            names.sort_unstable();
            Ok(ToolResponse::text(names.join("\n")))
        }
        other => Err(ConnectorError::NotFound(format!("no tool {other}"))),
    }
}

impl Connector for Notes {
    fn call_tool(request: ToolRequest) -> Result<ToolResponse, ConnectorError> {
        call(Path::new(DATA), &request)
    }
}

mesher_sdk::export_connector!(Notes);

#[cfg(test)]
mod tests {
    use super::*;

    fn request(tool: &str, body: &str) -> ToolRequest {
        ToolRequest {
            tool: tool.into(),
            body: body.into(),
            ..ToolRequest::default()
        }
    }

    /// A fresh directory standing in for `/data`.
    fn root(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("example-files-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_reads_and_lists_notes() {
        let dir = root("roundtrip");
        let saved = call(&dir, &request("save", r#"{"name":"b.txt","text":"milk"}"#)).unwrap();
        assert_eq!(saved, ToolResponse::text("saved b.txt"));
        call(&dir, &request("save", r#"{"name":"a.txt","text":"eggs"}"#)).unwrap();
        std::fs::create_dir(dir.join("folder")).unwrap();
        let read = call(&dir, &request("read", r#"{"name":"b.txt"}"#)).unwrap();
        assert_eq!(read, ToolResponse::text("milk"));
        let listed = call(&dir, &request("list", "{}")).unwrap();
        assert_eq!(listed, ToolResponse::text("a.txt\nb.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_bad_names_and_reports_missing_notes() {
        let dir = root("errors");
        for name in ["", "../x", ".hidden", "a/b", &"x".repeat(101)] {
            let body = serde_json::json!({ "name": name, "text": "" }).to_string();
            let refused = call(&dir, &request("save", &body));
            assert!(
                matches!(refused, Err(ConnectorError::InvalidInput(_))),
                "{name}: {refused:?}"
            );
        }
        let missing = call(&dir, &request("read", r#"{"name":"nope"}"#)).unwrap();
        assert!(missing.is_error, "{missing:?}");
        let unwritable = call(
            &dir.join("gone"),
            &request("save", r#"{"name":"a","text":""}"#),
        )
        .unwrap();
        assert!(unwritable.is_error, "{unwritable:?}");
        assert!(matches!(
            call(&dir.join("gone"), &request("list", "{}")),
            Err(ConnectorError::Internal(_))
        ));
        assert!(matches!(
            call(&dir, &request("nope", "{}")),
            Err(ConnectorError::NotFound(_))
        ));
        assert!(matches!(
            call(&dir, &request("read", "{}")),
            Err(ConnectorError::InvalidInput(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn manifest_asks_for_files() {
        assert!(MANIFEST.contains(r#""fs": { "access": "readwrite" }"#));
    }
}
