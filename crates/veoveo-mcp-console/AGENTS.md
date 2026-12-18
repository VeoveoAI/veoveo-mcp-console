# Console — Agent Manual

Delta over the repository root `AGENTS.md`. [`DESIGN.md`](DESIGN.md) is the design and
operational contract.

## Purpose

The Hub MCP server: the Hub's activities for agents, as the calling user. The Hub
holds the authority and decides every call.

## Invariants

- Identity: slug `console` in `veoveo_mcp_console::SLUG`, MCP `/console/mcp`, port
  8805. Every other spelling of the slug derives from that constant.
- `console.use` admits the tools and Factory App. `console.logs.read` admits the Logs
  App and app origin for administrators with the applicable risks.
- `console.audit.read` admits the Audit App and its App-only read tools. The Hub
  separately authorizes the caller and partition on the audit API.
- Actors, Tasks, Usage and Overview each have a distinct App and a matching
  `console.{page}.read` permission. Keep each linked tool bound to its App.
  The Hub owns scope, current grants and evidence of participation. A link
  or reported agent name never supplies authority.
- Owns the schema `console`, which the Hub creates, and keeps no tables; the database
  connection holds the process instance only.
- Every tool calls the Hub's own routes for its caller through `mcp::hub::Hub` with
  `ctx.client()?.hub_bearer()`, at the caller's profile; the route builder declares
  `calls_hub`. A Hub refusal is the tool's error. Do not decide what the Hub decides.
- `computer`'s description follows the Hub's public `GET /computer/version`, which
  console reads without credentials about every 30 seconds; it names only the current
  version, never a caller's state.
- `factory` and its App, `ui://console/factory`, show what the Hub answers and decide
  nothing. The App's look and bridge come from `veoveo-hub-ui`; a name reaches the page
  only as escaped text.
- `logs` reads `status` first as its access check, then queries the log store by the
  sandbox ID that status names, without credentials. Keep it one query by the
  `openshell.ai/boundary-pair` label.
- The Logs app origin serves the native VictoriaLogs UI and a fixed list of
  read-only endpoints at the configured store. It never forwards browser or Hub
  credentials. The private service mount cannot serve them.
- Ready `Routes` bind typed tool requests to their output and permission. Discovery,
  registration, annotations and dispatch derive from those routes.

## Build And Test

- `cargo test -p veoveo-mcp-console`; the tests need no database. `tests/mcp.rs`
  calls the tools through the SDK's mesh against fake Hub routes and a fake log store.
- `cargo test -p veoveo-mcp-console --no-default-features --features contract` checks
  the contract alone.
- `docker build --target check .` is a recommended option for component checks.
