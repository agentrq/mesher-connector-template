//! A connector that ships [Agent Skills](https://agentskills.io/specification)
//! with its tools. Each folder under `skills/` holds a `SKILL.md` (YAML
//! frontmatter with `name` and `description`, then Markdown) and the files it
//! points to. `skills!` embeds and checks them at build time. The connector
//! names them `skill://<skill>/...`; the host serves them to MCP clients
//! under its name, `skill://example-skills/<skill>/...`, and
//! `mesher skills export example-skills` copies them to a local agent.
//!
//! The manifest says `"skills": true`, or the host never asks. Adding a file
//! needs a rebuild (`touch src/lib.rs`).

use mesher_sdk::skills::Skills;
use mesher_sdk::{Connector, ConnectorError, ToolRequest, ToolResponse};
use serde::Deserialize;

mesher_sdk::manifest!("manifest.json");
mesher_sdk::skills!("skills");

/// The connector.
#[derive(Debug)]
pub struct Greeter;

#[derive(Debug, Deserialize)]
struct Named {
    name: String,
}

impl Connector for Greeter {
    fn call_tool(request: ToolRequest) -> Result<ToolResponse, ConnectorError> {
        match request.tool.as_str() {
            "greet" => {
                let input: Named = request.json()?;
                Ok(ToolResponse::text(format!("Hello, {}!", input.name)))
            }
            other => Err(ConnectorError::NotFound(format!("no tool {other}"))),
        }
    }

    fn skills() -> &'static Skills {
        &SKILLS
    }
}

mesher_sdk::export_connector!(Greeter);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets() {
        let request = ToolRequest {
            tool: "greet".into(),
            body: r#"{"name":"Ada"}"#.into(),
            ..ToolRequest::default()
        };
        assert_eq!(
            Greeter::call_tool(request).unwrap(),
            ToolResponse::text("Hello, Ada!")
        );
        let unknown = ToolRequest {
            tool: "nope".into(),
            ..ToolRequest::default()
        };
        assert!(matches!(
            Greeter::call_tool(unknown),
            Err(ConnectorError::NotFound(_))
        ));
    }

    #[test]
    fn serves_its_skill_and_the_files_it_points_to() {
        let listed = Greeter::skills().list();
        assert!(listed.contains("greeting-style"), "{listed}");
        let skill = Greeter::skills()
            .read("skill://greeting-style/SKILL.md")
            .expect("SKILL.md is served");
        assert!(skill.contains("Greeting style"), "{skill}");
        assert!(
            Greeter::skills()
                .read("skill://greeting-style/references/occasions.md")
                .is_some()
        );
        assert!(MANIFEST.contains(r#""skills": true"#));
    }
}
