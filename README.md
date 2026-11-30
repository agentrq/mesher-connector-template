# mesher connector template

A starting point for a [mesher](https://mesher.sh) connector: a WebAssembly
component, written in Rust with
[`mesher-sdk`](https://github.com/agentrq/mesher-sdks), that mesher serves
as an MCP server and a CLI. Once it is pushed and tagged, anyone can install
it from mesher's **Discover** tab.

The repository root holds one connector, `my-connector`: one tool, one
resource and one prompt, with no network. `examples/` has one example for
each kind of connector mesher supports. They build and test in CI, but are
never released or listed in the catalog.

## Quick start

1. **Use this template** (the green button on GitHub), or:

   ```sh
   gh repo create my-org/my-crm --public --template agentrq/mesher-connector-template --clone
   cd my-crm
   ```

2. **Name it.** The connector id is a lowercase letter, then up to 62
   lowercase letters, digits or `-`:

   ```sh
   name=my-crm
   sed -i "s/my-connector/$name/g" Cargo.toml manifest.json src/lib.rs
   cargo generate-lockfile
   ```

   Then set `title`, `description`, `instructions` and `icons` in
   `manifest.json`. The public catalog lists only connectors that have
   `instructions`.

3. **Write it.** Declare each tool in `manifest.json` and implement it in
   `src/lib.rs`. To start from an example that fits better, copy its
   `manifest.json` and `src/lib.rs` over the root ones. Every field is
   described in the
   [manifest reference](https://github.com/agentrq/mesher/blob/main/docs/manifest.md),
   and the
   [authoring guide](https://github.com/agentrq/mesher/blob/main/docs/authoring.md)
   walks through a whole connector.

4. **Check it.** You need Rust 1.100 or newer. rustup installs the pinned
   toolchain and the `wasm32-wasip2` target from `rust-toolchain.toml`.

   ```sh
   scripts/ci.sh                      # fmt, clippy, tests, wasm build, for every crate
   mesher install target/wasm32-wasip2/release/my_crm.wasm
   mesher my-crm tools                # its tools
   mesher my-crm tools greet -b '{"name":"Ada"}'
   ```

   CI runs the same script on every push and pull request.

5. **Publish it.** Add the catalog topic once, since "Use this template"
   doesn't copy topics:

   ```sh
   gh repo edit --add-topic meshersh-connector
   ```

   Then bump `version` in `manifest.json` and tag it:

   ```sh
   git tag v0.1.0 && git push origin v0.1.0
   ```

   `.github/workflows/release.yml` tests and builds the connector, checks
   that the tag matches the manifest version, and creates a release with
   `<name>.wasm`. Installs take that asset from the latest release. Public
   repositories show on Discover › **Public** the next day (search results
   are cached until 01:00 UTC). Private ones show on Discover › **Private**
   for people whose GitHub account can see them.

You can drop `examples/` once you don't need it: `scripts/ci.sh` checks
whatever is there.

## Examples

| Example | Kind | What it shows |
|---------|------|---------------|
| [root](manifest.json) | No network | Tools, a resource and a prompt; `instructions` and an icon for the catalog |
| [api-key](examples/api-key) | REST API with a key | `auth` with a `header` scheme; the host adds the key to every request to the allowlisted origin |
| [oauth2](examples/oauth2) | REST API with OAuth 2.0 | Sign-in with the authorization code grant (shaped like Gmail); the host stores and refreshes tokens |
| [workflow](examples/workflow) | Workflow | Steps that call other connectors' tools (the host makes the calls), with a retry and a fallback; no network of its own |
| [files](examples/files) | Files on the host | `permissions.fs`: a directory of its own, mounted as `/data`, used through `std::fs` |
| [machine-tools](examples/machine-tools) | Machine tools | `permissions.commands`: `ffmpeg` as a command line and the `obscura` browser as an MCP server, through `mesher_sdk::machine` |
| [skills](examples/skills) | Agent Skills | `"skills": true` and `mesher_sdk::skills!`: a `SKILL.md` and its references served with the tools |
| [remote](examples/remote) | Remote MCP server | `remote-connector.json` that lists an existing MCP server (`https://mcp.agentrq.com/mcp`) with no code |
| [multi](examples/multi) | Several connectors in one repository | `mesher-manifest.json`, an index with a bundle |

Files and machine tools are off on a mesher server until its operator turns
them on (`MESHER_FS_ACCESS`, `MESHER_COMMANDS_ACCESS`), and each install
asks the user (`--allow-fs`, `--allow-commands`).

### A remote MCP server

To list a server that already exists, nothing is built. In a repository of
its own, put [`examples/remote/remote-connector.json`](examples/remote/remote-connector.json)
at the root with your server's `url` (and optionally `name`, `title`,
`description`), then add the `meshersh-remote-connector` topic. It shows on
Discover › **Remote MCP**. Anyone can also skip the catalog:
`mesher install https://mcp.agentrq.com/mcp`.

### Several connectors in one repository

Move each connector to a folder of its own (such as `connectors/<name>/`)
and put a `mesher-manifest.json` like
[`examples/multi/mesher-manifest.json`](examples/multi/mesher-manifest.json)
at the root. It lists each connector's `manifest.json` by its
repository-relative path, and optionally `bundles` that install several
connectors together. Each release then needs one `<name>.wasm` per
connector. For a real repository with many connectors (Gmail, Drive,
GitHub, Notion and more), see
[agentrq/agentrq-os-connectors](https://github.com/agentrq/agentrq-os-connectors).

## With Claude Code

The [mesher plugin](https://github.com/agentrq/mesher/tree/main/plugins/claude)
has skills that build, check and publish connectors:

```sh
/plugin marketplace add agentrq/mesher
/plugin install agentrq-mesher@agentrq
```

## Licence

[Apache-2.0](LICENSE). The code you write from this template is yours to
license as you like.
