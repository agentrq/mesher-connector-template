//! A connector that runs tools of the host's machine
//! (`permissions.commands`, which needs `fs` with `readwrite`): `ffmpeg` as
//! a command line and the `obscura` headless browser as an MCP server, both
//! through `mesher_sdk::machine`. A tool works in the connector's own
//! directory, `/data`, the only place it can write.
//!
//! The host's operator offers tools by name (`MESHER_COMMANDS_ACCESS`,
//! `MESHER_COMMANDS`); installing checks they are offered and asks the user
//! (`mesher install <file> --allow-fs --allow-commands`).

use mesher_sdk::machine::{self, Output};
use mesher_sdk::{Connector, ConnectorError, ToolRequest, ToolResponse};
use serde::Deserialize;
use serde_json::json;

mesher_sdk::manifest!("manifest.json");

/// The connector.
#[derive(Debug)]
pub struct Media;

#[derive(Debug, Deserialize)]
struct ConvertInput {
    file: String,
    format: String,
}

#[derive(Debug, Deserialize)]
struct PageInput {
    url: String,
}

/// ffmpeg's arguments to convert `/data/<file>` to `/data/<stem>.<format>`,
/// with the output's name, or why the input is refused.
fn convert_args(input: &ConvertInput) -> Result<(Vec<String>, String), ConnectorError> {
    let valid = !input.file.is_empty()
        && !input.file.starts_with('.')
        && input
            .file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if !valid {
        return Err(ConnectorError::InvalidInput(format!(
            "invalid file name {:?}",
            input.file
        )));
    }
    if !["mp3", "mp4", "webm", "gif", "wav"].contains(&input.format.as_str()) {
        return Err(ConnectorError::InvalidInput(format!(
            "unknown format {:?}",
            input.format
        )));
    }
    let stem = input
        .file
        .rsplit_once('.')
        .map_or(input.file.as_str(), |(stem, _)| stem);
    let output = format!("{stem}.{}", input.format);
    let args = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        format!("/data/{}", input.file),
        format!("/data/{output}"),
    ];
    Ok((args, output))
}

/// What a finished ffmpeg run means for the caller.
fn converted(output: &str, run: Result<Output, String>) -> ToolResponse {
    match run {
        Ok(done) if done.success() => ToolResponse::text(format!("wrote /data/{output}")),
        Ok(done) => ToolResponse::error(format!(
            "ffmpeg exited with {}: {}",
            done.status,
            done.stderr_text()
        )),
        Err(message) => ToolResponse::error(message),
    }
}

/// The `tools/call` params that ask obscura to open `url`.
fn navigate_params(url: &str) -> Result<String, ConnectorError> {
    if !url.starts_with("https://") {
        return Err(ConnectorError::InvalidInput(format!(
            "not an https URL: {url}"
        )));
    }
    Ok(json!({ "name": "browser_navigate", "arguments": { "url": url } }).to_string())
}

impl Connector for Media {
    fn call_tool(request: ToolRequest) -> Result<ToolResponse, ConnectorError> {
        match request.tool.as_str() {
            "convert" => {
                let input: ConvertInput = request.json()?;
                let (args, output) = convert_args(&input)?;
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                Ok(converted(&output, machine::run("ffmpeg", &args, b"")))
            }
            "openPage" => {
                let input: PageInput = request.json()?;
                let params = navigate_params(&input.url)?;
                Ok(machine::mcp("obscura", "tools/call", &params)
                    .map_or_else(ToolResponse::error, ToolResponse::text))
            }
            other => Err(ConnectorError::NotFound(format!("no tool {other}"))),
        }
    }
}

mesher_sdk::export_connector!(Media);

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(file: &str, format: &str) -> ConvertInput {
        ConvertInput {
            file: file.into(),
            format: format.into(),
        }
    }

    #[test]
    fn builds_ffmpeg_arguments_inside_data() {
        let (args, output) = convert_args(&convert("clip.mp4", "webm")).unwrap();
        assert_eq!(output, "clip.webm");
        assert_eq!(
            args,
            [
                "-y",
                "-loglevel",
                "error",
                "-i",
                "/data/clip.mp4",
                "/data/clip.webm"
            ]
        );
        let (_, bare) = convert_args(&convert("song", "mp3")).unwrap();
        assert_eq!(bare, "song.mp3");
        for (file, format) in [
            ("../x.mp4", "mp3"),
            (".x", "mp3"),
            ("", "mp3"),
            ("a.mp4", "exe"),
        ] {
            assert!(matches!(
                convert_args(&convert(file, format)),
                Err(ConnectorError::InvalidInput(_))
            ));
        }
    }

    #[test]
    fn reports_how_ffmpeg_ended() {
        let ok = Output {
            status: 0,
            stdout: vec![],
            stderr: vec![],
        };
        assert_eq!(
            converted("a.gif", Ok(ok)),
            ToolResponse::text("wrote /data/a.gif")
        );
        let failed = Output {
            status: 1,
            stdout: vec![],
            stderr: b"bad input".to_vec(),
        };
        assert!(converted("a.gif", Ok(failed)).is_error);
        assert!(converted("a.gif", Err("not offered".into())).is_error);
    }

    #[test]
    fn asks_the_browser_for_https_pages_only() {
        let params = navigate_params("https://example.com").unwrap();
        assert!(
            params.contains(r#""url":"https://example.com""#),
            "{params}"
        );
        assert!(navigate_params("file:///etc/passwd").is_err());
    }

    #[test]
    fn off_the_host_the_tools_are_not_there() {
        // Unit tests have no host: machine calls fail, and the tool says so.
        let request = |tool: &str, body: &str| ToolRequest {
            tool: tool.into(),
            body: body.into(),
            ..ToolRequest::default()
        };
        assert!(
            Media::call_tool(request("convert", r#"{"file":"a.mp4","format":"gif"}"#))
                .unwrap()
                .is_error
        );
        assert!(
            Media::call_tool(request("openPage", r#"{"url":"https://example.com"}"#))
                .unwrap()
                .is_error
        );
        assert!(matches!(
            Media::call_tool(request("nope", "{}")),
            Err(ConnectorError::NotFound(_))
        ));
        assert!(MANIFEST.contains(r#""kind": "cli""#));
    }
}
