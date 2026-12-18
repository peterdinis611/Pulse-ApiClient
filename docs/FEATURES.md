# Pulse feature guide

In-app: open **Docs** from the left rail. Generated from `src/lib/feature-docs.ts`. Fumadocs site: `bun run docs:dev`.

Same chapters as the public field manual — Workspace, Scripting, Data, Appearance, Productivity.

## Workspace

### Overview

Home screen for saved requests and recent history — open, copy, or start something new.

- Stats at the top: collections, saved requests, open tabs, history count
- One row per request — click the row to open it in a tab
- Row menu: Open, Copy URL (no dead “more” button)
- Fuzzy search (`Cmd/Ctrl + F`) plus filters for method, collection, and source
- Empty state with New request when the workspace is blank

**How to**

1. Open Overview from the left rail (or `Cmd/Ctrl + Shift + O` for a dedicated window).
2. Type in the search field — matches name, method, and URL.
3. Use the filter menu to narrow by HTTP method or collection.

### HTTP requests

Build and send requests from the Requests workspace.

- Methods: GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS, QUERY
- Tabs: Params, Headers, Body, Auth, Pre-request, Tests, Code
- Body kinds: none, JSON, raw, form-urlencoded, multipart (text or file), GraphQL
- Headers tab includes CORS/browser presets (Origin, Referer, AC-Request-*)
- Desktop engine is not limited by browser CORS — set any header you need
- Send with `Cmd/Ctrl + Enter` (or the Send button); Cancel while in flight
- Name the request, pick a collection and folder, then Save
- Examples tab — save any number of response snapshots; Git writes them as `examples` on `*.pulse.yaml`
- Save example stores the last response on the request (Examples tab) — a snapshot of how a 200 should look
- Import from cURL via the ⋯ menu on the request bar
- Protocol picker: HTTP, WebSocket, SSE (server-sent events), or gRPC (experimental stub)
- GraphQL body includes a schema explorer (Introspect the current URL)
- Tabs for parallel requests; duplicate from the explorer
- QUERY is experimental — some proxies and frameworks still reject it

**How to**

1. Focus the URL with `Cmd/Ctrl + L`. Use `{{baseUrl}}/users` with environment variables.
2. Open Params for query and path values, Headers for metadata, Body for the payload.
3. Send, then inspect the response panel. Save to keep the request in a collection.

> Use {{variable}} anywhere in URL, headers, auth, or body — values come from merged variable layers (see Environments).

### Path parameters

Tokens in the URL path become a Path table — like Postman’s Path tab.

- Write `:id` or `{id}` in the path, e.g. `https://api.example.com/users/:id/orders/{orderId}`
- Params → Path lists each name automatically; keys are read-only
- Enabled values replace the tokens on Send (and in the resolved URL preview)
- Query params stay on Params → Query — they are not mixed with path tokens
- `https:` and ports like `:3000` are not treated as params
- OpenAPI `{petId}` paths import as path params; Postman `url.variable` round-trips

**How to**

1. Type the token in the URL bar, then open Params → Path and fill the value.
2. Leave a value empty to keep the token in the request (useful while drafting).
3. Path values can themselves contain `{{variables}}`.

> Prefer `:id` in the path and keep filters (`?status=active`) on the Query table.

### Authentication

Configure auth on the Auth tab of a request, or inherit it from a parent.

- Inherit from collection or folder (default on new requests)
- No Auth — send nothing extra
- Bearer token
- Basic username / password
- API key (header or query)
- OAuth 2.0 — client credentials
- OAuth 2.0 — authorization code with PKCE
- OAuth 2.0 — refresh token flow

**How to**

1. On a request, open Auth and pick a type. Inherit shows which parent supplies the credentials.
2. OAuth 2.0 stays on the request (not on collection/folder settings) — exchange the token there.
3. To override a collection Bearer for one call, switch that request off Inherit and set its own auth.

> Set Bearer once on the collection (explorer → ⋯ → Edit settings). Requests left on Inherit pick it up.

### Collection & folder inheritance

Auth, variables, pre-request, and tests on a parent apply to every child that Inherits.

- Collection settings: auth, variables, pre-request, tests
- Folder settings: same fields, plus Inherit from the parent collection/folder
- Auth resolution: nearest folder with a concrete type, else the collection, else none
- Pre-request runs collection → folders (outer to inner) → request
- Tests run request → folders (inner to outer) → collection
- Folder variables layer after collection variables and before the environment
- New requests default to Inherit so you do not copy Bearer onto every call

**How to**

1. Explorer → collection ⋯ → Edit settings. Choose Bearer (or Basic / API key) and Save.
2. On a folder row, click the settings icon to set folder-only auth or extra scripts.
3. Keep request Auth on Inherit. The Auth tab shows which parent is used.

> A folder set to No Auth stops looking further up — children inherit “none”, not the collection token.

### Code snippets

Copy the current request as client code for an app, a terminal, or a ticket.

- Languages: cURL, JavaScript fetch, Axios, HTTPie, Python requests, Go net/http, Java OkHttp, Rust reqwest, Swift URLSession
- Snippets use the resolved URL (variables + path params) and inherited auth
- Code tab on the request — pick a language and Copy
- Request bar ⋯ → Copy as — same languages without leaving the URL bar
- Import from cURL is still on that ⋯ menu (file with a curl command)

**How to**

1. Send or just fill the request, then open the Code tab.
2. Select fetch / Axios / Python / OkHttp / … and Copy. Paste into the app.
3. Or use ⋯ → Copy as when you only need a one-shot snippet.

### Response panel

Inspect status, timing, size, headers, and body after Send.

- JSON pretty-print for application/json bodies
- Preview for images, PDF, Excel (.xlsx), and CSV
- Download response body to disk
- Diff the current body against a saved example (red = example, green = current)
- JSON Schema on the Tests tab — Send asserts 2xx and validates the body
- Headers and timing metadata beside the body
- Empty, loading, and error states are distinct — you always know if a send is in flight

### WebSocket & SSE

Stream protocols on the request bar: WebSocket frames or text/event-stream.

- Protocol picker: HTTP, WS, SSE, or gRPC (experimental) — or paste a `ws://` / `wss://` URL for WebSocket
- gRPC (experimental): `grpc://host:port/pkg.Service/Method` target fields, TLS hint, status/trailer helpers, and length-prefixed framing — protobuf reflection and live calls are coming later
- SSE uses `http://` / `https://` with `Accept: text/event-stream` (AI streams, logs, ticks)
- Connect / Disconnect replace Send while the stream is active
- Headers, query, path params, and inherited auth apply on connect
- WebSocket: send text or binary frames; ping/pong visible in the message list; inspect handshake headers
- GraphQL subscriptions: GraphQL body on `ws://` offers `graphql-transport-ws` + `graphql-ws`, sends `connection_init` (with auth), tracks `connection_ack`, Subscribe / Complete
- Schema explorer: introspection over HTTP; subscription fields switch the tab to WebSocket
- SSE is incoming-only — events land in the same message list, no send/ping
- SSE parses `event`, `id`, `retry`, and multi-line `data` (LF or CRLF); filter by event name in the panel
- SSE supports GET or POST (body/headers for chat-style streams); reconnect sends `Last-Event-ID`

**How to**

1. Switch protocol to SSE, pick GET or POST, set the events URL, Connect. Named events, ids, and retry hints show as badges.
2. Disconnect and Connect again to resume — Pulse sends the last `id` as `Last-Event-ID`.
3. For WebSocket, use `wss://…` or pick WS, Connect, send text/binary, use Ping — pong frames show in the list.
4. For GraphQL subscriptions: set body to GraphQL, Connect, wait for connection_ack, Subscribe, then Complete when done.

## Scripting

### Pre-request scripts

Run JavaScript before Send to set variables for chaining.

- pulse.environment.set("key", value) — write into the active environment
- pulse.variables.set("key", value) — same as environment.set
- Scripts run on single Send and during collection runs when present
- Parent scripts (collection, then folders) run before the request script
- Mutations write to the real environment, not the merged “globals + collection” view
- Use Templates / snippets on the Pre-request tab to get started

**How to**

1. Open Pre-request on the request (or Edit settings on a collection/folder).
2. Call pulse.environment.set("token", "…") after a login request.
3. Use {{token}} on later requests in the same environment.

> Set a token in request A, then use {{token}} in request B of the same collection run.

### Tests

Assert on the last response with pulse.test scripts.

- pulse.test("name", function () { ... })
- pulse.response.to.have.status(200) · to.be.ok · clientError · serverError
- pulse.response.to.have.header("Content-Type")
- pulse.expect(value).to.eql / include / be.above / match / have.property
- pulse.response.json() · text() · responseTime
- pm.test / pm.expect syntax is auto-normalized to pulse.*
- After Send, tests on the request run, then folder tests (inner → outer), then collection tests
- Collection runner reports passed/failed per request
- Snippets on the Tests tab cover status, headers, body, JSON, GraphQL, and timing

### Console

Bottom console for logs and quick pulse evaluations.

- Toggle from the status bar (chip or terminal icon)
- Close with the X on the console header, Escape (when focused), or Cmd/Ctrl + J
- help — list commands
- status · text() · json() · headers · time · size
- Run pulse.test / pulse.expect against the last response

## Data

### Collections

Organize saved requests and run them as a set.

- Save, duplicate, delete, drag-and-drop requests and folders
- Nested folders; empty folders can be deleted
- Run collection — sequential when pre-request scripts or a data file exist, otherwise can batch
- Bench collection (desktop) — repeat runs and show p50/p95/mean; progress in the explorer status strip
- Live progress in the explorer: request name, status, elapsed ms, and a bar (same events MCP already emits)
- Run folder — Play on a folder sends that folder and its nested requests only
- Data file — CSV or JSON, one row = one full iteration of the collection or folder
- Runner uses the same inheritance and variable layers as a single Send
- Import Pulse JSON, Postman v2.1, Bruno, Insomnia, OpenAPI
- OpenAPI explorer in the explorer transfer menu — fetch a spec, click an operation, open it as a request (save writes YAML when Git is attached)
- Export one collection as Pulse, Postman, Bruno, Insomnia, or OpenAPI 3.0 (⋯ menu), or the whole workspace
- OpenAPI import attaches JSON Schema from 200/201 when present; Send asserts 2xx vs that schema
- Collections folder — Settings → Data: attach a Git directory; YAML tree is the workspace (one `*.pulse.yaml` per request)
- Migrate leftover `*.pulse.json` dumps into the YAML tree from Settings → Data
- Postman import/export keeps collection and folder auth, variables, and scripts
- OpenAPI `{id}` paths become path params; operations land as requests

**How to**

1. Save from the request bar (collection + optional folder).
2. Play on a collection runs every request; Play on a folder runs that folder. View results for status and tests.
3. Spreadsheet icon (or Run with CSV / JSON) picks a data file: each row becomes `{{column}}` for one iteration.
4. Explorer transfer menu imports a file; collection ⋯ exports Pulse, Postman, Bruno, Insomnia, or OpenAPI JSON.
5. Settings → Data → Attach folder opens a Git workspace (`pulse.yaml`, `collections/`, `environments/`). SQLite keeps history, cache, and session only.

### Variables & environments

Layered values: globals → collection → folder → environment. Later layers win on the same name.

- Globals — lowest precedence, shared across collections (Environments view, first chip)
- Collection and folder variables — set in Edit settings
- Environment variables — Local / staging / production; switch from the explorer or status bar
- Active environment wins when the same key exists in an earlier layer
- Secret — mask the current value in the UI (bullets)
- Initial vs current — snapshot plus Reset current from initial
- {{name}} substitution in URL, path, query, headers, auth, and body
- {{secret.name}} reads gitignored `.env` (and the OS keychain overlay) — values are never written into YAML
- Autocomplete and the `{ }` picker list the merged enabled variables
- pulse.environment.set updates the real environment (current value), not globals
- Click a JSON key in the response body to upsert that value as {{key}} on the active environment
- Export: all environments as Pulse JSON, or the selected one as Postman environment / `.env`
- Import: Pulse JSON, Postman environment, or a `.env` file

**How to**

1. Open Environments in the rail. Edit Globals, or select an environment chip.
2. Mark tokens and passwords as secret. Fill Initial once, then change Current per session.
3. Put `baseUrl` on the environment and `{{baseUrl}}/users/:id` on the request.
4. After Send, click `token` in the JSON tree — Pulse writes it to the environment and copies `{{token}}`.
5. Toolbar Export → Postman / .env for the selected environment; Import accepts `.env` too.

> Do not type secrets into collection YAML you plan to commit — use `{{secret.*}}`, `.env`, or the keychain.

### Git workspace

When a folder is attached, YAML files are the source of truth. SQLite is history, cache, session, and local secrets overlay.

- Layout: `pulse.yaml`, `collections/<name>/collection.yaml`, one `*.pulse.yaml` per request, `environments/*.yaml`
- Attach folder from Settings → Data — Pulse inits `.gitignore` and `.env.example`
- Notify watch reloads a request from disk; a dirty tab shows a line-diff instead of silent overwrite
- Secrets stay in gitignored `.env` / OS keychain as `{{secret.*}}` — never in request YAML or history JSON
- JSON remains import/export (Postman, Pulse dump), not the native Git format
- Detached mode (no folder) still uses the SQLite workspace for history, cache, and session

**How to**

1. Settings → Data → Attach folder. Pick the Git repo that should hold collections.
2. Save a request — Pulse writes `collections/…/name.pulse.yaml`. Commit that file.
3. Put tokens in `.env` as `API_TOKEN=…` and reference `{{secret.API_TOKEN}}` on the Auth tab.

> Migrate old `*.pulse.json` dumps with Migrate on the same Settings row.

### Local mock server

Lock 127.0.0.1:4010 and replay every saved response example. Only headers from the example go on the wire.

- Settings → Data → Start mock binds 127.0.0.1:4010 and fails if that port is already taken
- Optional base delay (ms) on Start; per-request `?delay=80` overrides (max 60s)
- One route per saved example (not only the first) — same method and path, different bodies and statuses
- `?example=name` picks a snapshot by Examples-tab name; `?status=404` picks by status
- Without a query, Pulse serves the first 2xx example, then the first example
- Response headers are only those stored on the example — no Server, Date, Connection, Content-Length, or X-Pulse-*
- Content-Type is sent only when the example has one
- Git YAML stores `examples` plus a legacy `example` string (first 2xx body) for contract checks

**How to**

1. Save 200 and 404 snapshots on a request (Examples tab), then Settings → Data → Start mock.
2. Call `http://127.0.0.1:4010/pets` for the 2xx body, or `…/pets?example=missing` / `…/pets?status=404` / `…/pets?delay=120`.
3. Stop from the same Settings row before starting again on :4010.

> The mock never invents headers. The desktop HTTP client also sends no default User-Agent unless you set one.

### History

Past sends stored in SQLite with search.

- Paginated history in the explorer (grouped by day, stacked consecutive runs)
- Also listed on Overview
- Fuzzy search across method, URL, and name
- Reload a past request into a tab; preview without opening
- Clear history from the explorer or Settings → Data
- Export loaded history or all stored entries as HAR 1.2 from the explorer (request + status/timing; body not stored)
- Source badge: desktop, agent (MCP), or cli

### Cookie jar

Inspect and edit cookies used by the HTTP engine.

- Settings → Cookie jar — list, add, edit, delete
- Clear entire jar
- Settings → HTTP engine — send/store cookie toggles
- Cookies live with the desktop HTTP engine for the app session

### HTTP engine & CORS probing

Native reqwest client — CORS does not apply; configure TLS, proxy, redirects, and default Origin/Referer.

- Settings → HTTP engine — concurrency, timeouts, cache (memory + disk)
- Response cache: memory (moka) + SQLite disk; honors max-age / s-maxage / Expires; skips no-store and bodies over 2 MB
- Stale entries with ETag / Last-Modified revalidate via conditional GET (304 keeps the cached body)
- Transparent gzip / brotli / deflate; HTTP/2 keep-alive + TCP nodelay; larger idle connection pool
- Native cURL import/export (`parse_curl` / `format_curl`) — `--json`, `-F`, `-G`, `-I`, `-u`, cookies, User-Agent
- TLS verify on/off (self-signed / local HTTPS)
- mTLS — client certificate, key, and CA PEM via file picker (like custom CSS)
- HTTP(S) or SOCKS proxy URL
- Follow redirects + max redirects
- User-Agent, Origin, Referer only when you set them — empty means Pulse sends none (no reqwest defaults)
- Send / store cookies toggles
- Engine stats: active, completed, failed, cache hits
- Timing waterfall: DNS, TLS (TCP + handshake + wait), TTFB, transfer, total

**How to**

1. Send a request, then open Response → Timing. Status 200 plus a single millisecond number is not the whole story — the bars split lookup, handshake, first byte, and body.

> Pulse is not a browser: there is no CORS preflight. Use Origin/Referer headers (or Settings defaults) to reproduce what a browser would send.

## Appearance

### Themes, language & custom CSS

Appearance lives under Settings → Appearance.

- Built-in themes via the theme picker
- First-run setup asks for language, theme, start view, and explorer visibility — replay from Settings → Appearance
- UI language: Match system, English, or Slovenčina
- Custom language pack: upload or paste a JSON object of key → string overrides
- Missing language keys fall back to the built-in locale, then English
- Example file: examples/pulse-language.en.json
- Custom CSS editor with snippets, CSS variables, and component hooks
- Live preview while editing
- Starter template, full example file, Apply, Export, Browse, Reload, Clear
- Example file: examples/pulse-theme-override.example.css

**How to**

1. On first launch, pick a language and theme, then how the desk opens. Finish writes the same values Settings already uses.
2. Open Settings → Appearance. Pick Match system, English, or Slovenčina. Replay First-run setup from that row.
3. Optional: Browse or paste a JSON language pack (see examples/pulse-language.en.json). Missing keys fall back to the language you picked.

## Productivity

### Search & shortcuts

Find requests quickly and stay on the keyboard.

- Fuzzy search in the explorer and Overview
- `Cmd/Ctrl + K` — command palette (jump to request, collection, setting, docs, What's new, product tour, first-run setup)
- `Cmd/Ctrl + Enter` — Send
- `Cmd/Ctrl + T` — new request tab
- `Cmd/Ctrl + W` — close tab
- `Cmd/Ctrl + L` — focus URL
- `Cmd/Ctrl + F` — search explorer or Overview
- `Cmd/Ctrl + B` — toggle explorer
- `Cmd/Ctrl + J` — toggle console
- `Cmd/Ctrl + Shift + N` — new window
- `Cmd/Ctrl + Shift + O` — overview window
- Cheat sheet also lives in Settings → Layout
- Shortcut labels show ⌘ on macOS and Ctrl+ on Windows/Linux

### What's new & product tour

Each app version opens a changelog once. Driver.js then walks the new controls.

- On first launch of a new version, Pulse shows a What's new card with that release's changes
- Walk through starts a Driver.js tour: first-run setup, Git folder, mock server, OpenAPI explorer, secrets, WebSocket/GraphQL, Docs
- Got it dismisses the card and stores the seen version locally — it will not appear again until the next version
- Replay from Settings → Appearance (setup) or Settings → Data (What's new / tour), or the command palette
- Add a changelog block in `src/lib/changelog.ts` before bumping `package.json`

**How to**

1. After an update, read the notes, then Walk through to highlight the new UI.
2. Settings → Data → What's new / Product tour to replay notes. Settings → Appearance → First-run setup to replay language and theme.

### Data & privacy

Workspace data is local to your account on this device.

- SQLite per user: history, HTTP cache, and UI session (collections live on disk when a Git folder is attached)
- Settings — export collections, reset database, clear cache
- Sign in keeps a separate auth database from workspace data
- No Pulse cloud — collections stay on disk unless you export them or sync a Git folder
- Settings → Data → Attach folder uses YAML as the canonical Git workspace; Write/Reload of `*.pulse.json` is no longer the primary flow
- File pickers (custom CSS, language pack, mTLS PEMs, runner data, collections folder) are OS-agnostic — no hardcoded `~/Library` paths

> Linux AppImage and .deb need webkit2gtk 4.1 at runtime, not only when compiling. Install `libwebkit2gtk-4.1-0` (Debian/Ubuntu) if the window fails to open.

### Privacy policy

Pulse does not operate a cloud. Your workspace stays on this device unless you send a request, share a Git repo, or export a file yourself.

- Effective 19 September 2026. This policy describes the Pulse desktop app, CLI, and MCP satellite — not the APIs you call.
- No Pulse account in the cloud. Sign-in is a local SQLite auth database (name, email, password hash) on this machine.
- Workspace data (collections, environments, history, cookies, HTTP cache, window session) is stored locally. With a Git folder attached, collections live in YAML on disk; SQLite keeps history, cache, and session.
- Pulse does not phone home: no telemetry, crash reports, analytics, or ads to Pulse servers. There is no Pulse operator that receives your collections.
- HTTP, GraphQL, WebSocket, and SSE traffic goes only to URLs you enter (or that an MCP/CLI run you started enters). Those destinations have their own policies.
- Secrets: `{{secret.*}}` values come from a gitignored `.env` and the OS keychain. They are stripped from YAML and redacted from history JSON. Do not commit `.env`.
- The cookie jar holds cookies for APIs you called — not Pulse tracking cookies.
- MCP (`pulse_send`, collection runs) writes agent history locally (`source=agent`) and requires `confirm=true` before POST/PUT/PATCH/DELETE.
- Export, Git push, and file copies are under your control. Anyone with the files can read non-secret request definitions.
- To delete local data: Settings → Data → clear history, clear cache, or reset the database; detach the Git folder; delete the app data directory and `.env` if you want a full wipe.
- Pulse is not directed at children. It does not collect personal data over the network for Pulse’s own purposes.
- We do not sell personal data. Pulse never receives it. Third parties are only the APIs, Git hosts, and MCP clients you choose.

**How to**

1. Read this page in-app (Docs → Privacy policy) or on the field-manual site at `/docs/productivity/privacy`.
2. Keep tokens out of Git: `.env` + `{{secret.NAME}}` on Auth, or the OS keychain.
3. Wipe this device copy from Settings → Data when you are done with a workspace.

> If you self-host docs or redistribute Pulse, keep this policy with the app. Changing network behavior (telemetry, accounts, sync) would require an updated policy.

### In-app Agent

Local intent router (pulse-core) plus optional cloud tools with confirm — OpenAPI, mock, diff, env, cURL export, contract, drafts.

- Offline intents: help, import cURL, explain response/tests, draft tests/pre-request, workspace status/history, run collection (confirm), GraphQL summarize, SSE parse, memory + RAG
- Also: `import openapi` / list ops, `diff response`, `start mock` (confirm), `show env`, `export curl`, `check contract`
- Optional LLM tools (when cloud tools job is on): send, run collection, remember, apply drafts, write fields, mock, import OpenAPI, switch env, set header, diff vs example — all mutating tools need Confirm
- Quick-action chips + capability toggles in Settings → Agent / LLM; chat persists in session storage until Clear
- CLI/MCP `pulse_agent` shares the same router via `run_agent_json`

**How to**

1. Open Agent in the left rail. Try `show env`, paste OpenAPI JSON after `import openapi`, or Confirm when the model proposes a write.
2. `bun run pulse:cli agent "check contract"` with `PULSE_WORKSPACE` set for the same offline path.

### Python CLI & CI

Satellite around the Rust engine — collection runs, Git workspace, mock, GraphQL, OpenAPI/HAR. Not inside the desktop app.

- `bun run pulse:cli agent "workspace status"` — local intent router (cURL/SSE/workspace/OpenAPI/env/contract/mock phrases; same engine as MCP `pulse_agent` + in-app Agent)
- `bun run pulse:cli run collection.json` — Pulse export or CollectionRunInput, optional `.env` / CSV iterations; stores last-run for `last-run` / `validate-run`
- `workspace status|list|search|envs|history|pending|read|write|delete|send|import-openapi|export-openapi` — MCP parity for a Git YAML folder (`PULSE_WORKSPACE`)
- `contract` — validate YAML examples vs responseSchema / `*.previous.json` (path or `PULSE_WORKSPACE`)
- `mock start|stop` — local mock on `127.0.0.1:4010` with optional `--delay-ms`
- `pre-request`, `graphql` (incl. `--introspect`), `send` with `--header` / `--bearer` / `--user` / `--graphql`
- `openapi --list` / `--export`, `har --export`, `env --format json|dotenv`, `version` / `doctor` / `help`
- JUnit XML and a p50/p95 timing summary for GitHub Actions; `bench` fails on p95 budget or baseline drift
- OpenAPI import fills path params, query, JSON examples, tag folders, and a 2xx status test
- `curl`, `diff`, and `snippet` (curl/fetch/httpie/python/axios/okhttp/reqwest/swift)
- HTTP still goes through Rust (`pulse_native`); Python only prepares inputs and reports

**How to**

1. First `bun run tauri dev` (or `bun run pulse:cli:install`) builds the PyO3 module into `.venv`.
2. Export a collection from Pulse, then `bun run pulse:cli run pets.json --env-file staging.env --summary --junit junit.xml`.
3. `bun run pulse:cli workspace --workspace python/examples/git-workspace status` (or set `PULSE_WORKSPACE`).
4. `bun run pulse:cli curl 'curl -X POST https://api.test -d {"a":1}'` or `snippet --url https://api.test --format python`.
5. Keep a `bench.json` from a good run and compare with `--baseline bench.json --factor 1.2`.

### MCP

Cursor (and other MCP clients) call the Pulse engine over stdio via one Python server — send, GraphQL, cURL, collections, bench, OpenAPI, Git workspace, contract, JUnit.

- Project config: `.cursor/mcp.json` launches **pulse** via Rust `pulse-mcp` (`cargo run -q -p pulse-mcp`) — OpenAPI/HAR plus YAML workspace tools
- In-app **MCP** page (left rail) walks through setup, example prompts, tools, resources, and confirm safety
- Python fallback: `bun run pulse:mcp:python` (`python/pulse_mcp.py`) while migrating scripts/CI
- Set `PULSE_WORKSPACE` to the same Git folder the desktop attached
- Resources: `pulse://examples/pets.json`, `pulse://last-run`, `pulse://openapi/{file}`, `pulse://out/{file}`, `pulse://workspace/requests|environments|history|pending`, `pulse://workspace/request/{id}`
- Tools: pulse_workspace_*, pulse_send, pulse_run_collection, pulse_bench, pulse_write_collection, pulse_pre_request, pulse_interpolate, pulse_run_tests, pulse_openapi, pulse_har, pulse_schema, pulse_diff, pulse_export_openapi, pulse_graphql, pulse_curl, pulse_agent (local intents, no LLM), pulse_snippet (curl/fetch/httpie/python/axios/okhttp/reqwest/swift), pulse_mock_start/stop, pulse_last_run, pulse_validate_run, pulse_contract, pulse_junit, pulse_history_analytics, pulse_grpc, pulse_logs, pulse_help
- Prompts: run_and_explain, openapi_to_pulse, compare_responses, graphql_introspect, curl_import, export_openapi, explain_last_run, validate_schema, send_saved_request, workspace_status, contract_check, import_openapi_workspace
- Long collection runs and bench emit MCP progress (request name, status, ms) after each step
- OpenAPI/HAR write to `python/examples/.out/` and return a POSIX path — not a huge JSON blob
- Same engine as the CLI — not inside the Tauri window
- Install once with `bun run pulse:cli:install`, then reload Cursor MCP

**How to**

1. Open MCP from the left rail for a full how-to (setup, prompts, tools, safety).
2. Run `bun run pulse:cli:install` so `.venv` has `pulse_native`.
3. Reload Cursor. In Settings → MCP, enable **pulse** if it is listed as disabled.
4. Ask the agent to send a saved YAML request (`pulse_workspace_send`), list Git workspace status, or convert OpenAPI into `*.pulse.yaml`.
5. Built-in prompts cover collection runs, OpenAPI import/export into JSON or the Git folder, GraphQL introspection, cURL import, last-run summary, schema validation, contract check, and comparing two JSON responses (`pulse_diff`).
6. OpenAPI conversion writes `python/examples/.out/…json` or YAML under `PULSE_WORKSPACE/collections/`; read `pulse://last-run` / `pulse://workspace/*` after a run. Generated files are also `pulse://out/{file}`.

### Rust crates & modules

Shared engine under crates/ — pulse-core modules, pulse-native (PyO3), pulse-mcp, and pulse-contract. Desktop src-tauri consumes the same core.

- Layout — `crates/pulse-core` (library), `crates/pulse-log` (structured logging), `crates/pulse-native` (PyO3 abi3-py310), `crates/pulse-mcp` (optional Rust stdio MCP), `pulse-contract` binary in pulse-core; desktop `src-tauri` depends on pulse-core for IPC
- Versions — keep `crates/*/Cargo.toml`, `src-tauri/Cargo.toml`, and root `package.json` in lockstep (currently 2.6.0)
- `pulse-log` — levels, pretty/JSON sinks, in-memory ring buffer; env `PULSE_LOG` / `RUST_LOG`; macros `info!` / `warn!` / …; MCP `pulse_logs` + `pulse://logs`
- `pulse-core` · `workspace_fs` — load/save Git YAML workspace, pending mutations, agent history append/read, dotenv secrets strip, migrate legacy `*.pulse.json`
- `pulse-core` · `vars` / `secrets` / `prepare` — variable substitute, secret placeholders, interpolate → `HttpRequestPayload`
- `pulse-core` · `script_engine` / `test_runner` / `collection_run` — boa_engine pre-request + tests, collection runner with progress callbacks
- `pulse-core` · `types` / `inherit` / `path_params` — shared DTOs, folder/collection auth+var inheritance, path-param expand
- `pulse-core` · `history_analytics` — latency / fail-rate / status mix / slowest+failing endpoints over history JSON (Overview + CLI/MCP)
- `pulse-core` · `http_meta` — status buckets, content-type sniffing, Retry-After / rate-limit header parse, safe-method checks
- `pulse-core` · `grpc` — URL parse/build, status names, trailer parse, length-prefixed frame encode/decode (no live RPC yet); split as `grpc/{target,frame,describe}`
- `pulse-core` · `collections_transfer` — Postman/Bruno/Insomnia import+export; split as `collections_transfer/{common,postman,bruno,insomnia}`
- `pulse-native` — PyO3 bindings split across `http`, `workspace`, `graphql`, `sse`, `agent`, `mock`, `transfer`, `contract_diff`, `http_meta`
- `pulse-core` · `curl` / `snippets` / `simple_http` — parse/format cURL, code snippets (curl/fetch/httpie/python/axios/okhttp/reqwest/swift), one-shot HTTP send
- `pulse-core` · `openapi_ops` — convert OpenAPI → Pulse dump, list operations, export spec
- `pulse-core` · `json_diff` / `json_path` / `json_schema` / `json_assertions` — unified line diff, path read, schema validate, assertion helpers for scripts
- `pulse-core` · `contract` — workspace example vs `responseSchema` / `*.previous.json` (`check_workspace`, breaking diff)
- `pulse-core` · `graphql` / `graphql_ws` — introspection summarize, validate, body build; graphql-ws frame helpers
- `pulse-core` · `sse` — parse SSE text, collect stream, event filters / retry id helpers
- `pulse-core` · `mock_server` — local mock on locked `:4010` (+ delay) from saved examples
- `pulse-core` · `git_cmd` — status / add / commit / diff-stat porcelain wrappers
- `pulse-core` · `agent` / `agent_memory` / `agent_rag` — offline intent router + execute, facts YAML, TF-IDF RAG index over history+facts
- `pulse-native` — JSON-string PyO3 surface: interpolate, prepare_request, apply_path_params, run_tests, run_pre_request, run_collection_json, send_once_json, workspace load/save/init/migrate/contract/pending/history/delete_request, git status/add/commit/diff-stat, SSE parse/filter/summarize/collect, GraphQL + graphql-ws + example queries, mock start/stop, curl parse/format, OpenAPI convert/list/export, snippet, schema/diff/pretty/unified_lines/json_path, `route_agent_json` / `run_agent_json` (document + diff bodies + http_payload), memory + RAG search/related/prune/reindex
- `pulse-mcp` — default Cursor MCP entry with Python parity: bench/HAR/import-export collections/OpenAPI file flows/junit/last_run/validate_run, progress notifications on collection runs, resources pulse://last-run + out/*, prompts (bench/HAR/contract-after-run), filter_sse/route_agent/pretty_sorted/mock port; plus workspace/git/memory/RAG/graphql/diff/agent tools
- `pulse-contract` — `cargo run -p pulse-core --bin pulse-contract -- <workspace>` (or CLI `contract`)

**How to**

1. Browse modules in `crates/pulse-core/src/lib.rs` (`pub mod …` + re-exports).
2. Build native for CLI/MCP: `bun run pulse:cli:install` (maturin → `.venv`).
3. Optional Rust MCP: `cargo run -p pulse-mcp` with `PULSE_WORKSPACE` set.
4. Unit tests: `cargo test -p pulse-core`.

> Desktop, Python CLI, and both MCP servers should call pulse-core — avoid reimplementing parse/diff/agent in TypeScript or pure Python when a native binding exists.
> New offline agent intents belong in `pulse-core::agent` first; desktop/CLI/MCP are thin adapters.

### Libraries & stack

Direct dependencies — desktop UI, Rust engine, Python satellite, and the docs site. Versions live in package.json / Cargo.toml.

- UI — React 19, React DOM, TypeScript, Vite, Tailwind CSS v4 (`@tailwindcss/vite`)
- Components — shadcn/ui on Radix (alert-dialog, avatar, checkbox, collapsible, dropdown-menu, label, scroll-area, select, separator, slot, tabs, tooltip)
- UI helpers — lucide-react, class-variance-authority, clsx, tailwind-merge, sonner toasts
- State & effects — XState 5, @xstate/react, Effect
- Desktop bridge — @tauri-apps/api, @tauri-apps/plugin-dialog, @tauri-apps/plugin-opener
- Workspace UX — @tanstack/react-hotkeys, @tanstack/react-pacer, fuse.js (fuzzy search), xlsx (Excel preview / runner data)
- Desktop crate (`src-tauri`) — Tauri 2 IPC over pulse-core + app shell: HTTP engine extras (reqwest rustls, cookies, SOCKS, SSE, timing, mTLS, cache), WebSocket, OAuth, SQLite history/cache, keychain, Git watch, themes/languages — see also **Rust crates & modules**
- Rust crates — `pulse-core` / `pulse-native` / `pulse-mcp` / `pulse-contract` (module map on the Rust crates page)
- Python package (`python/pulse`) — stdlib only: openapi, har, schema, runner, bench, junit, export, envfile, report, curl, diff, graphql, snippet, agent, workspace (PULSE_WORKSPACE YAML), MCP protocol / tools / prompts / resources
- Optional Python — PyYAML (OpenAPI YAML), schemathesis (`python/tools/schemathesis_pulse.py`), maturin to build pulse_native
- Docs site (`docs/site`) — Next.js, Fumadocs (core, MDX, UI), lucide-react, cnfast
- Tests — Vitest (UI), wiremock (Rust HTTP), Python unittest

**How to**

1. Frontend versions: `package.json`. Desktop/engine versions: `src-tauri/Cargo.toml` and `crates/*/Cargo.toml`.
2. Python modules: `python/pulse/` (no extra pip packages for the CLI itself).
3. Field-manual site packages: `docs/site/package.json`.
4. Crate module map: Docs → Productivity → Rust crates & modules.

> The Tauri window does not embed CPython. CLI and MCP talk to the same Rust engine through `pulse_native`.
