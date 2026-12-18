import { APP_NAME, readStorageItem, removeStorageItem, writeStorageItem } from "./app-config";

export const BUILTIN_LOCALES = ["en", "sk"] as const;
export type BuiltInLocale = (typeof BUILTIN_LOCALES)[number];

export const LOCALE_PREFERENCES = ["system", "en", "sk"] as const;
export type LocalePreference = (typeof LOCALE_PREFERENCES)[number];

export const EN_MESSAGES = {
  "rail.overview": "Overview",
  "rail.requests": "Requests",
  "rail.environments": "Environments",
  "rail.docs": "Docs",
  "rail.agent": "Agent",
  "rail.mcp": "MCP",
  "rail.settings": "Settings",

  "view.overview.title": "Overview",
  "view.overview.description": "Recent requests and saved endpoints across your workspace.",
  "view.environments.title": "Environments",
  "view.environments.description": "Variables for URLs, headers, auth, and bodies.",
  "view.docs.title": "Docs",
  "view.docs.description": "Guides for every Pulse feature — requests, auth, tests, themes, and more.",
  "view.agent.title": "Agent",
  "view.agent.description": "Local assistant for cURL import, response explain, workspace status, and collection runs.",
  "view.mcp.title": "MCP",
  "view.mcp.description": "Connect Cursor to the Pulse engine — setup, tools, prompts, and safety.",
  "view.settings.title": "Settings",
  "view.settings.description": "Appearance, data, collections, and HTTP engine.",
  "view.explorer": "Explorer",
  "view.hideExplorer": "Hide explorer",
  "view.newTab": "New request tab",
  "view.closeTab": "Close tab",

  "window.overview": "Overview",
  "window.settings": "Settings",
  "window.environments": "Environments",
  "window.docs": "Docs",
  "window.agent": "Agent",
  "window.mcp": "MCP",

  "agent.eyebrow": "Local assistant",
  "agent.placeholder": "Try: search history users, remember env=staging, recall env, list memory",
  "agent.send": "Send",
  "agent.clear": "Clear chat",
  "agent.confirm": "Confirm",
  "agent.cancel": "Cancel",
  "agent.quick.curl": "Import cURL",
  "agent.quick.explain": "Explain last response",
  "agent.quick.workspace": "Workspace status",
  "agent.quick.run": "Run active collection",
  "agent.quick.tests": "Explain test failures",
  "agent.quick.history": "Agent history",
  "agent.quick.memory": "List memory",
  "agent.quick.rag": "Reindex RAG",
  "agent.quick.draftTests": "Draft tests",
  "agent.quick.draftPreRequest": "Draft pre-request",
  "agent.quick.openapi": "Import OpenAPI",
  "agent.quick.mock": "Start mock",
  "agent.quick.diff": "Diff vs example",
  "agent.quick.env": "Show env",
  "agent.quick.curlExport": "Export cURL",
  "agent.quick.contract": "Check contract",
  "agent.empty": "Ask in plain language or use a quick action. Mutating runs need an explicit confirm.",
  "agent.working": "Working…",
  "agent.openRequest": "Open request",
  "agent.sendCitation": "Open citation and send",
  "agent.openMcp": "Cursor MCP bridge",
  "agent.md.draftTests": "Drafted tests from the last response and applied them to the active request.",
  "agent.md.draftPreRequest": "Drafted a pre-request script from the last response and applied it to the active request.",
  "agent.md.llmLocalFooter": "Local summary",
  "agent.md.llmFailed": "LLM unavailable: {error}",
  "agent.md.toolRunCollection": "The model wants to **run the active collection**. Confirm to execute every request in it.",
  "agent.md.toolSendRequest": "The model wants to **send the active request**. Confirm to fire it now.",
  "agent.md.toolRemember": "The model wants to remember `{key}` = `{value}`. Confirm to store it.",
  "agent.md.sendStarted": "Sending the active request…",
  "agent.settings.nav": "Agent / LLM",
  "agent.settings.title": "Agent & LLM",
  "agent.settings.description": "Turn the local assistant on or off and pick which intents it may run. Optional OpenAI/Anthropic enrich explain and unknown replies with RAG context.",
  "agent.settings.enabled": "Enable in-app agent",
  "agent.settings.enabledHint": "Shows Agent in the rail and command palette. Off hides the desk completely.",
  "agent.settings.capabilities": "Expand capabilities",
  "agent.settings.capabilitiesHint": "{enabled} of {total} intents enabled — open to toggle each one",
  "agent.settings.provider": "LLM provider",
  "agent.settings.providerNone": "None (local intents only)",
  "agent.settings.providerSoon": "Optional cloud explain — offline mode and per-job toggles below control when it runs.",
  "agent.settings.apiKey": "API key",
  "agent.settings.apiKeyHint": "Stored on this device. Used only when cloud is allowed for a job.",
  "agent.settings.offlineOnly": "Offline-only agent",
  "agent.settings.offlineOnlyHint": "Never call OpenAI/Anthropic, even if an API key is set. Local intents and RAG stay available.",
  "agent.settings.cloudJobs": "Cloud jobs",
  "agent.settings.cloudJobsHint": "Which agent jobs may use the cloud provider when offline-only is off.",
  "agent.settings.cloudJob.explain": "Explain (response / tests)",
  "agent.settings.cloudJob.unknown": "Unknown prompts",
  "agent.settings.cloudJob.tools": "Tool-calling (send / run / remember)",
  "agent.settings.saved": "Agent settings saved",
  "agent.settings.save": "Save agent settings",
  "settings.release.channel": "Release channel",
  "settings.release.channelHint": "Stable for production builds; beta unlocks experimental UI copy and early feature flags.",
  "settings.release.stable": "Stable",
  "settings.release.beta": "Beta",
  "agent.disabled.title": "Agent is off",
  "agent.disabled.description": "Enable the in-app assistant in Settings → Agent / LLM, or during first-run setup.",
  "agent.capability.import_curl": "Import cURL",
  "agent.capability.import_curlHint": "Paste curl → open a request tab",
  "agent.capability.explain_response": "Explain response",
  "agent.capability.explain_responseHint": "Summarize the last response body",
  "agent.capability.explain_tests": "Explain test failures",
  "agent.capability.explain_testsHint": "Walk the last test run",
  "agent.capability.workspace_status": "Workspace status",
  "agent.capability.workspace_statusHint": "Git root and pending mutations",
  "agent.capability.workspace_history": "Agent history",
  "agent.capability.workspace_historyHint": "Recent entries from .pulse/history.jsonl",
  "agent.capability.run_collection": "Run collection",
  "agent.capability.run_collectionHint": "Run the active collection (needs confirm)",
  "agent.capability.graphql_summarize": "GraphQL summarize",
  "agent.capability.graphql_summarizeHint": "Summarize introspection payloads",
  "agent.capability.sse_parse": "Parse SSE",
  "agent.capability.sse_parseHint": "Parse pasted Server-Sent Events documents",
  "agent.capability.memory": "Structured memory",
  "agent.capability.memoryHint": "Remember / recall / forget facts in the workspace",
  "agent.capability.memory_rag": "RAG over history",
  "agent.capability.memory_ragHint": "Search request history + facts via hashed n-gram TF-IDF",
  "agent.capability.draft_tests": "Draft tests",
  "agent.capability.draft_testsHint": "Generate assertions from the last response",
  "agent.capability.draft_pre_request": "Draft pre-request",
  "agent.capability.draft_pre_requestHint": "Generate a pre-request script from the last response",
  "agent.capability.openapi": "OpenAPI",
  "agent.capability.openapiHint": "Import or list operations from an OpenAPI/Swagger JSON",
  "agent.capability.mock": "Mock server",
  "agent.capability.mockHint": "Start a local mock from saved response examples",
  "agent.capability.diff": "Response diff",
  "agent.capability.diffHint": "Compare the last response to a saved example",
  "agent.capability.env_show": "Show environment",
  "agent.capability.env_showHint": "List enabled variables (secrets masked)",
  "agent.capability.curl_export": "Export cURL",
  "agent.capability.curl_exportHint": "Export the active request as a cURL command",
  "agent.capability.contract_check": "Contract check",
  "agent.capability.contract_checkHint": "Validate workspace examples against schemas/snapshots",
  "agent.memory.title": "Memory",
  "agent.memory.description": "Workspace facts sync via memory/facts.yaml. Local facts stay on this device.",
  "agent.memory.count": "{count} facts indexed",
  "agent.memory.none": "No workspace attached or memory is empty.",
  "agent.memory.refresh": "Reindex",
  "agent.memory.clearLocal": "Clear local facts",
  "agent.memory.cleared": "Cleared {count} local facts",
  "agent.rag.title": "RAG index",
  "agent.rag.description": "Lightweight embeddings over request history and facts — no PyTorch. Supports method:/status:/env: filters.",
  "agent.rag.count": "{count} documents indexed",
  "agent.rag.none": "No workspace attached or RAG index is empty.",
  "agent.rag.refresh": "Rebuild index",
  "agent.rag.prune": "Prune old 4xx",
  "agent.rag.pruned": "Pruned to {count} documents",
  "agent.settings.languageHint": "UI language follows the app locale — use Languages on the rail or Settings → Appearance.",
  "agent.md.helpIntro": "I understand these intents (local; optional LLM for explain/unknown):",
  "agent.md.helpOff": "The in-app agent is **turned off**. Enable it in **Settings → Agent / LLM**.",
  "agent.md.helpNone": "The agent is on, but every capability is disabled. Expand capabilities in **Settings → Agent / LLM**.",
  "agent.md.helpFooter": "Or use the quick-action chips below.",
  "agent.md.cap.import_curl": "• **Import cURL** — paste a curl command → opens a request tab",
  "agent.md.cap.explain_response": "• **Explain last response** — summarize status, body, GraphQL errors",
  "agent.md.cap.explain_tests": "• **Explain test failures** — walk the last test run",
  "agent.md.cap.workspace_status": "• **Workspace status** — Git workspace root + pending mutations",
  "agent.md.cap.workspace_history": "• **Agent history** — recent agent/MCP history from `.pulse/history.jsonl`",
  "agent.md.cap.run_collection": "• **Run active collection** — needs confirm (mutating requests)",
  "agent.md.cap.graphql_summarize": "• **GraphQL summarize** — summarize introspection body on the active tab",
  "agent.md.cap.sse_parse": "• **Parse SSE** — paste an SSE document",
  "agent.md.cap.memory": "• **Memory** — `remember key=value`, `recall key`, `forget key`, `list memory`",
  "agent.md.cap.memory_rag": "• **RAG** — `search history …` / `rag method:POST status:4xx …` (TF-IDF + filters; `reindex rag`)",
  "agent.md.cap.draft_tests": "• **Draft tests** — generate assertions from the last response",
  "agent.md.cap.draft_pre_request": "• **Draft pre-request** — generate a pre-request script from the last response",
  "agent.md.cap.openapi": "• **OpenAPI** — `import openapi` / paste OpenAPI JSON · `list openapi ops`",
  "agent.md.cap.mock": "• **Mock server** — `start mock` (needs confirm)",
  "agent.md.cap.diff": "• **Response diff** — `diff response` / compare last body vs saved example",
  "agent.md.cap.env_show": "• **Show env** — `show env` / `list variables` (secrets masked)",
  "agent.md.cap.curl_export": "• **Export cURL** — `export curl` / `as curl` from the active request",
  "agent.md.cap.contract_check": "• **Contract check** — `check contract` against workspace schemas",
  "agent.md.usageRemember": "Usage: remember key=value  (optional --local)",
  "agent.md.pasteCurl": "Paste a cURL command (or wrap it in a ```bash fence).",
  "agent.md.pasteSse": "Paste an SSE document to parse (event/data blocks).",
  "agent.md.pasteOpenapi": "Paste an OpenAPI/Swagger JSON document (or wrap it in a ```json fence).",
  "agent.md.openapiImported": "Imported **{name}** — **{count}** request(s) added to the workspace.",
  "agent.md.openapiListEmpty": "No HTTP operations found in the OpenAPI document.",
  "agent.md.openapiListTitle": "**{count} OpenAPI operation(s):**",
  "agent.md.noDiffBodies": "Need a saved response example and a last response body to diff.",
  "agent.md.diffTitle": "**Response diff** — +{added} / −{removed}",
  "agent.md.mockReady": "Ready to start the mock server from collection examples. Confirm to bind `:4010`.",
  "agent.md.envEmpty": "No environments in this workspace.",
  "agent.md.envTitle": "**Environments**",
  "agent.md.envNoVars": "_No enabled variables._",
  "agent.md.curlExportMissing": "No active request to export. Open a request tab first.",
  "agent.md.contractOk": "**Contract check passed** — no schema/snapshot breaks found.",
  "agent.md.contractFail": "**Contract check failed** — {count} issue(s):",
  "agent.md.toolImportOpenapi": "The model wants to **import an OpenAPI spec**. Confirm to add the collection.",
  "agent.md.toolSwitchEnv": "The model wants to switch environment to **{name}**. Confirm to apply.",
  "agent.md.toolSetHeader": "The model wants to set header `{key}` = `{value}` on the active request. Confirm to apply.",
  "agent.md.toolDiff": "Comparing last response to the saved example…",
  "agent.md.toolMockStart": "Start the local mock server from collection examples?",
  "agent.md.toolApplyDraftTests": "Apply drafted tests from the last response to the active request?",
  "agent.md.toolWriteRequest": "Update active request fields?",
  "agent.confirm.title": "Confirm action",
  "agent.confirm.tool": "Tool: `{tool}`",
  "agent.confirm.payload": "Payload",
  "agent.empty.capabilities": "What I can do",
  "agent.md.capabilityOff": "**{capability}** is turned off. Expand agent capabilities in **Settings → Agent / LLM**.",
  "agent.md.parsedCurl": "Parsed **{method}** `{url}`.\n\nOpen it as a new request tab?",
  "agent.md.curlFailed": "Could not parse cURL: {error}",
  "agent.md.noResponse": "No response on the active tab yet. Send a request first.",
  "agent.md.noTests": "No test results on the active tab. Run tests after a response.",
  "agent.md.noWorkspace": "No Git workspace attached. Set one in **Settings → Data & storage** (collections folder).",
  "agent.md.noWorkspaceHistory": "No Git workspace attached — cannot read `.pulse/history.jsonl`.",
  "agent.md.noWorkspaceMemory": "No Git workspace attached — cannot recall memory.",
  "agent.md.noWorkspaceForget": "No Git workspace attached — cannot forget memory.",
  "agent.md.noWorkspaceMemoryList": "No Git workspace attached — memory list is empty.",
  "agent.md.noWorkspaceRemember": "No Git workspace attached. Set one in **Settings → Data & storage** before remembering facts.",
  "agent.md.noWorkspaceRag": "No Git workspace attached — cannot search RAG index.",
  "agent.md.noWorkspaceRagReindex": "No Git workspace attached — cannot rebuild RAG index.",
  "agent.md.workspaceLabel": "**Workspace:** `{root}`",
  "agent.md.pendingLabel": "**Pending mutations:** {count}",
  "agent.md.historyCountLabel": "**Agent history entries:** {count}",
  "agent.md.workspaceFailed": "Workspace status failed: {error}",
  "agent.md.historyEmpty": "Agent history is empty.",
  "agent.md.historyRecent": "**Recent agent history** (newest first):",
  "agent.md.historyFailed": "History read failed: {error}",
  "agent.md.noCollection": "No active collection with saved requests. Select a collection in the explorer first.",
  "agent.md.runReady": "Ready to run **{name}** ({count} requests). Mutating methods may hit your API — confirm to proceed.",
  "agent.md.noGraphqlBody": "No response body to summarize. Send an introspection query (or any GraphQL response) first.",
  "agent.md.notGraphql": "Body is not a GraphQL introspection payload. Tip: use Docs / GraphQL explorer introspect, then ask again.",
  "agent.md.noSse": "No SSE events found in the pasted document.",
  "agent.md.sseParsed": "**Parsed {count} SSE event(s):**",
  "agent.md.remembered": "Remembered `{key}` = {value} (`{scope}`).",
  "agent.md.rememberFailed": "Remember failed: {error}",
  "agent.md.usageRecall": "Usage: recall <key or search>",
  "agent.md.recallTitle": "Recall “{query}”",
  "agent.md.recallFailed": "Recall failed: {error}",
  "agent.md.forgot": "Forgot `{key}`.",
  "agent.md.forgetMissing": "No memory found for `{key}`.",
  "agent.md.forgetFailed": "Forget failed: {error}",
  "agent.md.memoryTitle": "Agent memory",
  "agent.md.memoryEmpty": "_(empty)_",
  "agent.md.memoryListFailed": "Memory list failed: {error}",
  "agent.md.usageRag": "Usage: search history <query>  ·  rag <query>\n\nFilters: `method:POST status:500 env:staging`",
  "agent.md.ragFailed": "RAG search failed: {error}",
  "agent.md.ragRebuilt": "Rebuilt RAG index with **{count}** documents (history + facts).\n\n_Embedding runtime: hashed n-gram TF-IDF_",
  "agent.md.ragReindexFailed": "RAG reindex failed: {error}",
  "agent.md.ragHits": "**RAG** for “{query}” ({count} hit{plural})",
  "agent.md.ragNoHits": "**RAG** for “{query}”\n\n_(no matches — try reindex or a broader query)_",
  "agent.md.ragRuntime": "_Embedding runtime: hashed n-gram TF-IDF · filters: `method:POST status:4xx env:staging`_",
  "agent.md.ragContext": "**Related context** ({count} hit{plural})",
  "agent.md.collectionGone": "Collection is no longer available.",
  "agent.md.collectionRun": "**Collection run:** {name}",
  "agent.md.collectionStats": "Steps: {steps} · Passed: {passed} · Failed: {failed} · Tests: {tests}",
  "agent.md.statusLabel": "**Status:** {status}",
  "agent.md.timeSize": "**Time:** {time} ms · **Size:** {size} B",
  "agent.md.cacheHit": "**Cache:** hit",
  "agent.md.bodyPreview": "**Body preview:**",
  "agent.md.emptyBody": "(empty)",
  "agent.md.testsSummary": "**Tests:** {passed} passed · {failed} failed · {total} total",
  "agent.md.testsAllPassed": "All assertions passed.",
  "agent.md.testsFailures": "**Failures:**",
  "onboarding.agent.title": "In-app agent",
  "onboarding.agent.hint": "Optional local assistant. Turn it off anytime, or expand which intents it may use.",

  "mcp.eyebrow": "Agent bridge",
  "mcp.openDocs": "MCP in Docs",
  "mcp.openCliDocs": "Python CLI docs",
  "mcp.onThisPage": "On this page",
  "mcp.copy": "Copy",
  "mcp.copied": "Copied",
  "mcp.copyFailed": "Could not copy",

  "auth.headline": "Your API workspace, locally.",
  "auth.subhead": "Collections, environments, history, and tests — all in one fast desktop client.",
  "auth.feature.http": "Send HTTP, GraphQL, and WebSocket requests",
  "auth.feature.local": "Local-first workspaces stored on your device",
  "auth.stays": "Data stays on this device",
  "auth.privacy": "Local accounts only. No Pulse cloud — read the privacy policy in Docs after sign-in.",
  "auth.welcome": "Welcome back",
  "auth.create": "Create account",
  "auth.signInLead": "Sign in to open your workspace.",
  "auth.registerLead": "Register to get started.",
  "auth.login": "Login",
  "auth.register": "Register",
  "auth.fullName": "Full name",
  "auth.email": "Email",
  "auth.password": "Password",
  "auth.confirmPassword": "Confirm password",
  "auth.passwordPlaceholder": "Your password",
  "auth.passwordNewPlaceholder": "At least 6 characters",
  "auth.confirmPlaceholder": "Repeat password",
  "auth.signIn": "Sign in",
  "auth.createAccount": "Create account",
  "auth.noAccount": "Don't have an account?",
  "auth.hasAccount": "Already have an account?",
  "auth.signInFailed": "Sign in failed",
  "auth.registerFailed": "Registration failed",

  "settings.nav.appearance": "Appearance",
  "settings.nav.data": "Data & storage",
  "settings.nav.http": "HTTP engine",
  "settings.nav.layout": "Layout",
  "settings.nav.cookies": "Cookie jar",
  "settings.nav.collections": "Collections",
  "settings.nav.folders": "Folders",
  "settings.nav.aria": "Settings sections",
  "settings.sections": "Sections",
  "settings.appearance.title": "Appearance",
  "settings.appearance.description": `Choose how ${APP_NAME} looks and reads on this device.`,

  "settings.language.title": "Language",
  "settings.language.hint":
    "Built-in UI language. A custom JSON pack overlays any string; missing keys fall back here.",
  "settings.language.system": "Match system",
  "settings.language.en": "English",
  "settings.language.sk": "Slovenčina",
  "settings.language.systemHint": "Uses the OS language when Pulse has a match; otherwise English.",
  "settings.language.customTitle": "Custom language pack",
  "settings.language.customHint":
    "Upload a JSON object of key → string overrides. Missing keys fall back to the language above.",
  "settings.language.browse": "Browse",
  "settings.language.export": "Export template",
  "settings.language.clear": "Clear",
  "settings.language.reload": "Reload",
  "settings.language.load": "Load file",
  "settings.language.apply": "Apply JSON",
  "settings.language.loaded": "Loaded {count} keys from {name}",
  "settings.language.empty": "No custom pack loaded — Pulse uses the built-in language.",
  "settings.language.keys": "{count} keys",
  "settings.language.path": "Load from file",
  "settings.language.browserHint":
    "In the browser preview, the pack is stored locally in this browser. Use the desktop app to keep a file path and reload edits from disk.",
  "settings.language.removed": "Custom language pack removed",
  "settings.language.applied": "Custom language pack loaded",
  "settings.language.exported": "Template exported",
  "settings.language.loadFailed": "Could not load language pack",
  "settings.language.clearFailed": "Failed to clear language pack",
  "settings.language.placeholder": "/path/to/language.json",
  "settings.language.noFile": "No JSON file selected",
  "settings.language.paste": "Or paste JSON",
  "settings.language.pastePlaceholder": `{
  "meta": { "name": "Deutsch", "code": "de" },
  "strings": {
    "rail.overview": "Übersicht"
  }
}`,

  "whatsNew.kicker": "Release notes",
  "whatsNew.takeTour": "Walk through",
  "whatsNew.dismiss": "Got it",
  "whatsNew.closeOverlay": "Close release notes",
  "whatsNew.replay": "What's new",
  "whatsNew.tour": "Product tour",
  "whatsNew.tourHint": "Replay the guided walkthrough of this release.",

  "onboarding.kicker": "First launch",
  "onboarding.title": "Set up Pulse",
  "onboarding.summary": "Language, theme, start view, and the optional in-app agent. Change any of this later in Settings.",
  "onboarding.step": "Step {current} of {total}",
  "onboarding.language.title": "How should Pulse read?",
  "onboarding.language.hint": "Built-in English or Slovenčina. Match system follows the OS.",
  "onboarding.theme.title": "Pick a workspace skin",
  "onboarding.theme.hint": "Applies immediately. Settings → Appearance has the same picker.",
  "onboarding.workspace.title": "How the desk opens",
  "onboarding.workspace.hint": "A starting view. You can switch anytime from the rail.",
  "onboarding.home.overview": "Overview",
  "onboarding.home.overviewHint": "Saved requests and recent history",
  "onboarding.home.request": "Requests",
  "onboarding.home.requestHint": "URL bar, explorer, and the last tab",
  "onboarding.home.agent": "Agent",
  "onboarding.home.agentHint": "Local assistant for cURL, explain, and collection runs",
  "onboarding.home.agentOff": "Enable the agent (next step or Settings) to use this start view",
  "onboarding.explorer": "Start with explorer hidden",
  "onboarding.explorerHint": "Icon rail only until you open the panel. Same toggle as Settings → Layout.",
  "onboarding.back": "Back",
  "onboarding.next": "Next",
  "onboarding.finish": "Open Pulse",
  "onboarding.close": "Close setup",
  "onboarding.replay": "First-run setup",
  "onboarding.replayHint": "Replay language, theme, and start-view setup. The same controls live below.",

  "loading.app": "Loading app",
  "loading.view": "Loading view",
  "loading.start": "Starting Pulse",
  "loading.console": "Loading console",
  "loading.request": "Loading request",
  "loading.panel": "Loading panel",
  "loading.kicker": "Desk boot",
  "loading.method": "GET",
  "loading.path": "/workspace",
  "chrome.theme": "Theme",
  "chrome.language": "Language",
  "chrome.appearanceMore": "Language, CSS & appearance",

  "secrets.missing.title": "Missing secrets",
  "secrets.missing.body": "Not found in the workspace .env or environment: {names}. Unresolved placeholders are sent as-is.",
  "secrets.missing.sendBody": "{names} — sending with unresolved placeholders.",
  "contract.title": "Contract check",
  "contract.description": "Compare the last response to the response schema and a saved example.",
  "contract.baseline": "Baseline example",
  "contract.baseline.none": "None — schema only",
  "contract.schema.set": "Response schema set (OpenAPI / JSON Schema)",
  "contract.schema.none": "No response schema on this request",
  "contract.run": "Check contract",
  "contract.running": "Checking…",
  "contract.noResponse": "Send the request first.",
  "contract.nothing": "Add a response JSON Schema or save an example to compare against.",
  "contract.pass": "Contract OK — no schema errors or breaking changes.",
  "contract.fail": "Contract broken — {count} issue(s).",
  "contract.schemaErrors": "Schema",
  "contract.breaking": "Breaking vs example",
  "contract.failed": "Contract check failed",
  "agent.route.title": "Intent router (debug)",
  "agent.route.description": "Shows how pulse-core classifies input via route_agent. Nothing is executed.",
  "agent.route.placeholder": "e.g. curl https://api.test/users",
  "agent.route.run": "Route",
  "agent.route.kind": "Intent",
  "agent.route.empty": "Route an input to inspect its intent.",
  "agent.route.noExecute": "Dry run — not executed",
  "agent.route.fromLast": "Use last message",
  "history.analytics.title": "Latency & failures",
  "history.analytics.window": "Last {count} requests",
  "history.analytics.empty": "No timed history yet — send a few requests.",
  "history.analytics.failRate": "Fail rate",
  "history.analytics.p50": "Median",
  "history.analytics.p95": "p95",
  "history.analytics.avg": "Average",
  "history.analytics.slowest": "Slowest endpoints",
  "history.analytics.failing": "Most failing",
  "history.analytics.calls": "{count} calls",
  "history.analytics.failuresOf": "{failed}/{total} failed",
  "history.analytics.statusMix": "Status mix",
  "history.analytics.failed": "failed",
  "history.analytics.sparkHint": "Click a bar to open that request",
  "history.analytics.slowDetail": "avg {avg} · {count} calls",
  "snippets.workspace.title": "Workspace snippets",
  "snippets.workspace.empty": "No snippets yet. Add *.pre.js or *.test.js files under snippets/ in the Git workspace.",
  "snippets.workspace.noWorkspace": "Attach a Git workspace in Settings to share snippets.",
  "snippets.workspace.refresh": "Refresh",
  "snippets.workspace.insert": "Insert {name}",
  "snippets.workspace.saveCurrent": "Save script as snippet",
  "snippets.workspace.namePrompt": "Snippet name",
  "snippets.workspace.saved": "Snippet saved",
  "snippets.workspace.saveFailed": "Could not save snippet",
  "snippets.workspace.loadFailed": "Could not load snippets",
  "snippets.workspace.origin.local": "local",
  "snippets.workspace.origin.shared": "shared",
} as const;

export type MessageKey = keyof typeof EN_MESSAGES;

export const SK_MESSAGES: Record<MessageKey, string> = {
  "rail.overview": "Prehľad",
  "rail.requests": "Požiadavky",
  "rail.environments": "Prostredia",
  "rail.docs": "Dokumentácia",
  "rail.agent": "Agent",
  "rail.mcp": "MCP",
  "rail.settings": "Nastavenia",

  "view.overview.title": "Prehľad",
  "view.overview.description": "Nedávne požiadavky a uložené endpointy v pracovnom priestore.",
  "view.environments.title": "Prostredia",
  "view.environments.description": "Premenné pre URL, hlavičky, autentifikáciu a telá požiadaviek.",
  "view.docs.title": "Dokumentácia",
  "view.docs.description": "Sprievodca každou funkciou Pulse — požiadavky, autentifikácia, testy, témy a ďalšie.",
  "view.agent.title": "Agent",
  "view.agent.description": "Lokálny asistent na import cURL, vysvetlenie odpovede, stav workspace a beh kolekcií.",
  "view.mcp.title": "MCP",
  "view.mcp.description": "Prepoj Cursor s Pulse engine — setup, tools, prompty a bezpečnosť.",
  "view.settings.title": "Nastavenia",
  "view.settings.description": "Vzhľad, dáta, kolekcie a HTTP engine.",
  "view.explorer": "Prieskumník",
  "view.hideExplorer": "Skryť prieskumník",
  "view.newTab": "Nová karta požiadavky",
  "view.closeTab": "Zavrieť kartu",

  "window.overview": "Prehľad",
  "window.settings": "Nastavenia",
  "window.environments": "Prostredia",
  "window.docs": "Dokumentácia",
  "window.agent": "Agent",
  "window.mcp": "MCP",

  "agent.eyebrow": "Lokálny asistent",
  "agent.placeholder": "Skús: search history users, remember env=staging, recall env, list memory",
  "agent.send": "Odoslať",
  "agent.clear": "Vymazať chat",
  "agent.confirm": "Potvrdiť",
  "agent.cancel": "Zrušiť",
  "agent.quick.curl": "Import cURL",
  "agent.quick.explain": "Vysvetli poslednú odpoveď",
  "agent.quick.workspace": "Stav workspace",
  "agent.quick.run": "Spusti aktívnu kolekciu",
  "agent.quick.tests": "Vysvetli zlyhania testov",
  "agent.quick.history": "História agenta",
  "agent.quick.memory": "Zoznam pamäte",
  "agent.quick.rag": "Reindex RAG",
  "agent.quick.draftTests": "Draft testy",
  "agent.quick.draftPreRequest": "Draft pre-request",
  "agent.quick.openapi": "Import OpenAPI",
  "agent.quick.mock": "Spustiť mock",
  "agent.quick.diff": "Diff vs example",
  "agent.quick.env": "Zobraziť env",
  "agent.quick.curlExport": "Export cURL",
  "agent.quick.contract": "Kontrola kontraktu",
  "agent.empty": "Pýtaj sa prirodzene alebo použi rýchlu akciu. Mutujúce behy vyžadujú potvrdenie.",
  "agent.working": "Pracujem…",
  "agent.openRequest": "Otvoriť request",
  "agent.sendCitation": "Otvor citáciu a odošli",
  "agent.openMcp": "Cursor MCP most",
  "agent.md.draftTests": "Testy z poslednej odpovede sú draftnuté a aplikované na aktívny request.",
  "agent.md.draftPreRequest": "Pre-request skript z poslednej odpovede je draftnutý a aplikovaný na aktívny request.",
  "agent.md.llmLocalFooter": "Lokálne zhrnutie",
  "agent.md.llmFailed": "LLM nedostupné: {error}",
  "agent.md.toolRunCollection": "Model chce **spustiť aktívnu kolekciu**. Potvrď, aby sa vykonali všetky requesty.",
  "agent.md.toolSendRequest": "Model chce **odoslať aktívny request**. Potvrď, aby sa odoslal teraz.",
  "agent.md.toolRemember": "Model chce zapamätať `{key}` = `{value}`. Potvrď uloženie.",
  "agent.md.sendStarted": "Odosielam aktívny request…",
  "agent.settings.nav": "Agent / LLM",
  "agent.settings.title": "Agent a LLM",
  "agent.settings.description": "Zapni alebo vypni lokálneho asistenta a vyber intentty. Voliteľné OpenAI/Anthropic obohatia explain a unknown o RAG kontext.",
  "agent.settings.enabled": "Zapnúť in-app agenta",
  "agent.settings.enabledHint": "Zobrazí Agent v lište a command palette. Vypnuté skryje celý pohľad.",
  "agent.settings.capabilities": "Rozšíriť možnosti",
  "agent.settings.capabilitiesHint": "{enabled} z {total} intentov zapnutých — otvor a prepni každý zvlášť",
  "agent.settings.provider": "LLM poskytovateľ",
  "agent.settings.providerNone": "Žiadny (iba lokálne intentty)",
  "agent.settings.providerSoon": "Voliteľný cloud explain — offline režim a per-job prepínače nižšie riadia, kedy beží.",
  "agent.settings.apiKey": "API kľúč",
  "agent.settings.apiKeyHint": "Uložené na tomto zariadení. Používa sa len keď je cloud povolený pre danú úlohu.",
  "agent.settings.offlineOnly": "Iba offline agent",
  "agent.settings.offlineOnlyHint": "Nikdy nevolaj OpenAI/Anthropic, aj keď je nastavený API kľúč. Lokálne intentty a RAG ostávajú.",
  "agent.settings.cloudJobs": "Cloud úlohy",
  "agent.settings.cloudJobsHint": "Ktoré agent úlohy môžu použiť cloud providera, keď nie je offline-only.",
  "agent.settings.cloudJob.explain": "Explain (odpoveď / testy)",
  "agent.settings.cloudJob.unknown": "Neznáme promptty",
  "agent.settings.cloudJob.tools": "Tool-calling (send / run / remember)",
  "agent.settings.saved": "Nastavenia agenta uložené",
  "agent.settings.save": "Uložiť nastavenia agenta",
  "settings.release.channel": "Kanál vydaní",
  "settings.release.channelHint": "Stable pre produkciu; beta odomkne experimentálne texty a skoré feature flagy.",
  "settings.release.stable": "Stable",
  "settings.release.beta": "Beta",
  "agent.disabled.title": "Agent je vypnutý",
  "agent.disabled.description": "Zapni in-app asistenta v Nastavenia → Agent / LLM, alebo pri úvodnom nastavení.",
  "agent.capability.import_curl": "Import cURL",
  "agent.capability.import_curlHint": "Vlož curl → otvor request tab",
  "agent.capability.explain_response": "Vysvetliť odpoveď",
  "agent.capability.explain_responseHint": "Zhrň poslednú odpoveď",
  "agent.capability.explain_tests": "Vysvetliť zlyhania testov",
  "agent.capability.explain_testsHint": "Prejdi posledný beh testov",
  "agent.capability.workspace_status": "Stav workspace",
  "agent.capability.workspace_statusHint": "Git root a čakajúce mutácie",
  "agent.capability.workspace_history": "História agenta",
  "agent.capability.workspace_historyHint": "Nedávne záznamy z .pulse/history.jsonl",
  "agent.capability.run_collection": "Spustiť kolekciu",
  "agent.capability.run_collectionHint": "Spusti aktívnu kolekciu (vyžaduje potvrdenie)",
  "agent.capability.graphql_summarize": "GraphQL zhrnutie",
  "agent.capability.graphql_summarizeHint": "Zhrň introspection payloady",
  "agent.capability.sse_parse": "Parsovať SSE",
  "agent.capability.sse_parseHint": "Parsuj vložené Server-Sent Events dokumenty",
  "agent.capability.memory": "Štruktúrovaná pamäť",
  "agent.capability.memoryHint": "Zapamätaj / vyvolaj / zabudni fakty vo workspace",
  "agent.capability.memory_rag": "RAG nad históriou",
  "agent.capability.memory_ragHint": "Hľadaj v histórii requestov + faktoch cez hashed n-gram TF-IDF",
  "agent.capability.draft_tests": "Draft testy",
  "agent.capability.draft_testsHint": "Vygeneruj assertions z poslednej odpovede",
  "agent.capability.draft_pre_request": "Draft pre-request",
  "agent.capability.draft_pre_requestHint": "Vygeneruj pre-request skript z poslednej odpovede",
  "agent.capability.openapi": "OpenAPI",
  "agent.capability.openapiHint": "Import alebo zoznam operácií z OpenAPI/Swagger JSON",
  "agent.capability.mock": "Mock server",
  "agent.capability.mockHint": "Spusti lokálny mock zo uložených response examples",
  "agent.capability.diff": "Response diff",
  "agent.capability.diffHint": "Porovnaj poslednú odpoveď s uloženým example",
  "agent.capability.env_show": "Zobraziť environment",
  "agent.capability.env_showHint": "Zoznam enabled premenných (secret-y maskované)",
  "agent.capability.curl_export": "Export cURL",
  "agent.capability.curl_exportHint": "Exportuj aktívny request ako cURL",
  "agent.capability.contract_check": "Kontrola kontraktu",
  "agent.capability.contract_checkHint": "Validuj workspace examples voči schémam/snapshotom",
  "agent.memory.title": "Pamäť",
  "agent.memory.description": "Workspace fakty idú do memory/facts.yaml. Lokálne fakty ostanú na tomto zariadení.",
  "agent.memory.count": "{count} faktov v indexe",
  "agent.memory.none": "Nie je pripojený workspace alebo je pamäť prázdna.",
  "agent.memory.refresh": "Reindexovať",
  "agent.memory.clearLocal": "Vymazať lokálne fakty",
  "agent.memory.cleared": "Vymazaných {count} lokálnych faktov",
  "agent.rag.title": "RAG index",
  "agent.rag.description": "Ľahké embeddingy nad históriou requestov a faktami — bez PyTorch. Filtre method:/status:/env:.",
  "agent.rag.count": "{count} dokumentov v indexe",
  "agent.rag.none": "Nie je pripojený workspace alebo je RAG index prázdny.",
  "agent.rag.refresh": "Obnoviť index",
  "agent.rag.prune": "Vyčistiť staré 4xx",
  "agent.rag.pruned": "Po prune: {count} dokumentov",
  "agent.settings.languageHint": "Jazyk UI berie app locale — Languages na raili alebo Nastavenia → Appearance.",
  "agent.md.helpIntro": "Rozumiem týmto intentom (lokálne; voliteľné LLM pre explain/unknown):",
  "agent.md.helpOff": "In-app agent je **vypnutý**. Zapni ho v **Nastavenia → Agent / LLM**.",
  "agent.md.helpNone": "Agent je zapnutý, ale všetky možnosti sú vypnuté. Rozšír capabilities v **Nastavenia → Agent / LLM**.",
  "agent.md.helpFooter": "Alebo použi rýchle akcie nižšie.",
  "agent.md.cap.import_curl": "• **Import cURL** — vlož curl → otvorí request tab",
  "agent.md.cap.explain_response": "• **Vysvetli poslednú odpoveď** — status, body, GraphQL chyby",
  "agent.md.cap.explain_tests": "• **Vysvetli zlyhania testov** — prejdi posledný beh",
  "agent.md.cap.workspace_status": "• **Stav workspace** — Git root + čakajúce mutácie",
  "agent.md.cap.workspace_history": "• **História agenta** — záznamy z `.pulse/history.jsonl`",
  "agent.md.cap.run_collection": "• **Spusti aktívnu kolekciu** — vyžaduje potvrdenie",
  "agent.md.cap.graphql_summarize": "• **GraphQL zhrnutie** — introspection na aktívnom tabe",
  "agent.md.cap.sse_parse": "• **Parsovať SSE** — vlož SSE dokument",
  "agent.md.cap.memory": "• **Pamäť** — `remember key=value`, `recall key`, `forget key`, `list memory`",
  "agent.md.cap.memory_rag": "• **RAG** — `search history …` / `rag method:POST status:4xx …` (TF-IDF + filtre; `reindex rag`)",
  "agent.md.cap.draft_tests": "• **Draft testy** — assertions z poslednej odpovede",
  "agent.md.cap.draft_pre_request": "• **Draft pre-request** — pre-request skript z poslednej odpovede",
  "agent.md.cap.openapi": "• **OpenAPI** — `import openapi` / vlož OpenAPI JSON · `list openapi ops`",
  "agent.md.cap.mock": "• **Mock server** — `start mock` (vyžaduje potvrdenie)",
  "agent.md.cap.diff": "• **Response diff** — `diff response` / porovnaj body s example",
  "agent.md.cap.env_show": "• **Zobraziť env** — `show env` / `list variables` (secret-y maskované)",
  "agent.md.cap.curl_export": "• **Export cURL** — `export curl` / `as curl` z aktívneho requestu",
  "agent.md.cap.contract_check": "• **Kontrola kontraktu** — `check contract` voči workspace schémam",
  "agent.md.usageRemember": "Použitie: remember key=value  (voliteľne --local)",
  "agent.md.pasteCurl": "Vlož cURL príkaz (alebo ho zabal do ```bash bloku).",
  "agent.md.pasteSse": "Vlož SSE dokument na parsovanie (event/data bloky).",
  "agent.md.pasteOpenapi": "Vlož OpenAPI/Swagger JSON dokument (alebo ```json fence).",
  "agent.md.openapiImported": "Importované **{name}** — **{count}** request(ov) do workspace.",
  "agent.md.openapiListEmpty": "V OpenAPI dokumente neboli nájdené HTTP operácie.",
  "agent.md.openapiListTitle": "**{count} OpenAPI operácií:**",
  "agent.md.noDiffBodies": "Na diff treba uložený response example a poslednú odpoveď.",
  "agent.md.diffTitle": "**Response diff** — +{added} / −{removed}",
  "agent.md.mockReady": "Pripravené spustiť mock server z examples. Potvrď bind `:4010`.",
  "agent.md.envEmpty": "V tomto workspace nie sú environments.",
  "agent.md.envTitle": "**Environments**",
  "agent.md.envNoVars": "_Žiadne enabled premenné._",
  "agent.md.curlExportMissing": "Žiadny aktívny request na export. Najprv otvor request tab.",
  "agent.md.contractOk": "**Kontrola kontraktu OK** — žiadne schema/snapshot chyby.",
  "agent.md.contractFail": "**Kontrola kontraktu zlyhala** — {count} problém(ov):",
  "agent.md.toolImportOpenapi": "Model chce **importovať OpenAPI spec**. Potvrď pridanie kolekcie.",
  "agent.md.toolSwitchEnv": "Model chce prepnúť environment na **{name}**. Potvrď.",
  "agent.md.toolSetHeader": "Model chce nastaviť header `{key}` = `{value}` na aktívnom requeste. Potvrď.",
  "agent.md.toolDiff": "Porovnávam poslednú odpoveď s uloženým example…",
  "agent.md.toolMockStart": "Spustiť lokálny mock server z collection examples?",
  "agent.md.toolApplyDraftTests": "Aplikovať draftované testy z poslednej odpovede na aktívny request?",
  "agent.md.toolWriteRequest": "Aktualizovať polia aktívneho requestu?",
  "agent.confirm.title": "Potvrdiť akciu",
  "agent.confirm.tool": "Tool: `{tool}`",
  "agent.confirm.payload": "Payload",
  "agent.empty.capabilities": "Čo viem",
  "agent.md.capabilityOff": "**{capability}** je vypnuté. Rozšír capabilities v **Nastavenia → Agent / LLM**.",
  "agent.md.parsedCurl": "Parsované **{method}** `{url}`.\n\nOtvoriť ako nový request tab?",
  "agent.md.curlFailed": "cURL sa nepodarilo parsovať: {error}",
  "agent.md.noResponse": "Na aktívnom tabe ešte nie je odpoveď. Najprv odošli request.",
  "agent.md.noTests": "Na aktívnom tabe nie sú výsledky testov. Spusti testy po odpovedi.",
  "agent.md.noWorkspace": "Nie je pripojený Git workspace. Nastav ho v **Nastavenia → Data & storage** (priečinok kolekcií).",
  "agent.md.noWorkspaceHistory": "Nie je pripojený Git workspace — nedá sa čítať `.pulse/history.jsonl`.",
  "agent.md.noWorkspaceMemory": "Nie je pripojený Git workspace — nedá sa vyvolať pamäť.",
  "agent.md.noWorkspaceForget": "Nie je pripojený Git workspace — nedá sa zabudnúť fakt.",
  "agent.md.noWorkspaceMemoryList": "Nie je pripojený Git workspace — zoznam pamäte je prázdny.",
  "agent.md.noWorkspaceRemember": "Nie je pripojený Git workspace. Nastav ho v **Nastavenia → Data & storage** pred zapamätaním faktov.",
  "agent.md.noWorkspaceRag": "Nie je pripojený Git workspace — nedá sa hľadať v RAG indexe.",
  "agent.md.noWorkspaceRagReindex": "Nie je pripojený Git workspace — nedá sa obnoviť RAG index.",
  "agent.md.workspaceLabel": "**Workspace:** `{root}`",
  "agent.md.pendingLabel": "**Čakajúce mutácie:** {count}",
  "agent.md.historyCountLabel": "**Záznamy histórie agenta:** {count}",
  "agent.md.workspaceFailed": "Stav workspace zlyhal: {error}",
  "agent.md.historyEmpty": "História agenta je prázdna.",
  "agent.md.historyRecent": "**Nedávna história agenta** (najnovšie prvé):",
  "agent.md.historyFailed": "Čítanie histórie zlyhalo: {error}",
  "agent.md.noCollection": "Žiadna aktívna kolekcia s requestami. Najprv vyber kolekciu v exploreri.",
  "agent.md.runReady": "Pripravené spustiť **{name}** ({count} requestov). Mutujúce metódy môžu trafiť API — potvrď pokračovanie.",
  "agent.md.noGraphqlBody": "Žiadne telo odpovede na zhrnutie. Najprv pošli introspection (alebo GraphQL odpoveď).",
  "agent.md.notGraphql": "Telo nie je GraphQL introspection. Tip: introspect v Docs / GraphQL exploreri a spýtaj sa znova.",
  "agent.md.noSse": "V dokumente som nenašiel žiadne SSE eventy.",
  "agent.md.sseParsed": "**Parsovaných {count} SSE event(ov):**",
  "agent.md.remembered": "Zapamätané `{key}` = {value} (`{scope}`).",
  "agent.md.rememberFailed": "Zapamätanie zlyhalo: {error}",
  "agent.md.usageRecall": "Použitie: recall <kľúč alebo hľadanie>",
  "agent.md.recallTitle": "Recall „{query}“",
  "agent.md.recallFailed": "Recall zlyhal: {error}",
  "agent.md.forgot": "Zabudnuté `{key}`.",
  "agent.md.forgetMissing": "Pre `{key}` som nenašiel pamäť.",
  "agent.md.forgetFailed": "Forget zlyhal: {error}",
  "agent.md.memoryTitle": "Pamäť agenta",
  "agent.md.memoryEmpty": "_(prázdne)_",
  "agent.md.memoryListFailed": "Zoznam pamäte zlyhal: {error}",
  "agent.md.usageRag": "Použitie: search history <dotaz>  ·  rag <dotaz>\n\nFiltre: `method:POST status:500 env:staging`",
  "agent.md.ragFailed": "RAG hľadanie zlyhalo: {error}",
  "agent.md.ragRebuilt": "RAG index obnovený s **{count}** dokumentmi (história + fakty).\n\n_Embedding runtime: hashed n-gram TF-IDF_",
  "agent.md.ragReindexFailed": "RAG reindex zlyhal: {error}",
  "agent.md.ragHits": "**RAG** pre „{query}“ ({count} zásah{plural})",
  "agent.md.ragNoHits": "**RAG** pre „{query}“\n\n_(žiadne zhody — skús reindex alebo širší dotaz)_",
  "agent.md.ragRuntime": "_Embedding runtime: hashed n-gram TF-IDF · filtre: `method:POST status:4xx env:staging`_",
  "agent.md.ragContext": "**Súvisiaci kontext** ({count} zásah{plural})",
  "agent.md.collectionGone": "Kolekcia už nie je dostupná.",
  "agent.md.collectionRun": "**Beh kolekcie:** {name}",
  "agent.md.collectionStats": "Kroky: {steps} · OK: {passed} · Zlyhania: {failed} · Testy: {tests}",
  "agent.md.statusLabel": "**Status:** {status}",
  "agent.md.timeSize": "**Čas:** {time} ms · **Veľkosť:** {size} B",
  "agent.md.cacheHit": "**Cache:** hit",
  "agent.md.bodyPreview": "**Náhľad tela:**",
  "agent.md.emptyBody": "(prázdne)",
  "agent.md.testsSummary": "**Testy:** {passed} OK · {failed} zlyhaní · {total} spolu",
  "agent.md.testsAllPassed": "Všetky asercie prešli.",
  "agent.md.testsFailures": "**Zlyhania:**",
  "onboarding.agent.title": "Agent v aplikácii",
  "onboarding.agent.hint": "Voliteľný lokálny asistent. Kedykoľvek ho vypneš, alebo rozšíriš, ktoré intentty smie použiť.",

  "mcp.eyebrow": "Agent most",
  "mcp.openDocs": "MCP v Docs",
  "mcp.openCliDocs": "Python CLI docs",
  "mcp.onThisPage": "Na tejto stránke",
  "mcp.copy": "Kopírovať",
  "mcp.copied": "Skopírované",
  "mcp.copyFailed": "Nepodarilo sa skopírovať",

  "auth.headline": "Tvoj API workspace, lokálne.",
  "auth.subhead": "Kolekcie, prostredia, história a testy — v jednom rýchlom desktopovom klientovi.",
  "auth.feature.http": "Posielaj HTTP, GraphQL a WebSocket požiadavky",
  "auth.feature.local": "Workspace ostáva na tomto zariadení",
  "auth.stays": "Dáta ostávajú na tomto zariadení",
  "auth.privacy": "Účty sú len lokálne. Žiadny Pulse cloud — privacy policy nájdeš v Docs po prihlásení.",
  "auth.welcome": "Vitaj späť",
  "auth.create": "Vytvoriť účet",
  "auth.signInLead": "Prihlás sa a otvor workspace.",
  "auth.registerLead": "Zaregistruj sa a začni.",
  "auth.login": "Prihlásenie",
  "auth.register": "Registrácia",
  "auth.fullName": "Meno a priezvisko",
  "auth.email": "E-mail",
  "auth.password": "Heslo",
  "auth.confirmPassword": "Potvrď heslo",
  "auth.passwordPlaceholder": "Tvoje heslo",
  "auth.passwordNewPlaceholder": "Aspoň 6 znakov",
  "auth.confirmPlaceholder": "Zopakuj heslo",
  "auth.signIn": "Prihlásiť sa",
  "auth.createAccount": "Vytvoriť účet",
  "auth.noAccount": "Ešte nemáš účet?",
  "auth.hasAccount": "Už máš účet?",
  "auth.signInFailed": "Prihlásenie zlyhalo",
  "auth.registerFailed": "Registrácia zlyhala",

  "settings.nav.appearance": "Vzhľad",
  "settings.nav.data": "Dáta a úložisko",
  "settings.nav.http": "HTTP engine",
  "settings.nav.layout": "Rozloženie",
  "settings.nav.cookies": "Cookie jar",
  "settings.nav.collections": "Kolekcie",
  "settings.nav.folders": "Priečinky",
  "settings.nav.aria": "Sekcie nastavení",
  "settings.sections": "Sekcie",
  "settings.appearance.title": "Vzhľad",
  "settings.appearance.description": `Vyber, ako ${APP_NAME} vyzerá a v akom jazyku čítaš na tomto zariadení.`,

  "settings.language.title": "Jazyk",
  "settings.language.hint":
    "Vstavaný jazyk rozhrania. Vlastný JSON pretiahne ktorýkoľvek reťazec; chýbajúce kľúče padnú sem.",
  "settings.language.system": "Podľa systému",
  "settings.language.en": "English",
  "settings.language.sk": "Slovenčina",
  "settings.language.systemHint": "Použije jazyk systému, ak ho Pulse pozná; inak angličtinu.",
  "settings.language.customTitle": "Vlastný jazykový balík",
  "settings.language.customHint":
    "Nahraj JSON objekt pretiahnutých reťazcov (kľúč → text). Chýbajúce kľúče padnú na jazyk vyššie.",
  "settings.language.browse": "Prehľadávať",
  "settings.language.export": "Exportovať šablónu",
  "settings.language.clear": "Vymazať",
  "settings.language.reload": "Znova načítať",
  "settings.language.load": "Načítať súbor",
  "settings.language.apply": "Použiť JSON",
  "settings.language.loaded": "Načítaných {count} kľúčov z {name}",
  "settings.language.empty": "Žiadny vlastný balík — Pulse používa vstavaný jazyk.",
  "settings.language.keys": "{count} kľúčov",
  "settings.language.path": "Načítať zo súboru",
  "settings.language.browserHint":
    "V prehliadači sa balík uloží lokálne. V desktopovej aplikácii ostane cesta k súboru a môžeš ho znova načítať z disku.",
  "settings.language.removed": "Vlastný jazykový balík odstránený",
  "settings.language.applied": "Vlastný jazykový balík načítaný",
  "settings.language.exported": "Šablóna exportovaná",
  "settings.language.loadFailed": "Jazykový balík sa nepodarilo načítať",
  "settings.language.clearFailed": "Jazykový balík sa nepodarilo vymazať",
  "settings.language.placeholder": "/path/to/language.json",
  "settings.language.noFile": "Žiadny JSON súbor",
  "settings.language.paste": "Alebo vlož JSON",
  "settings.language.pastePlaceholder": `{
  "meta": { "name": "Deutsch", "code": "de" },
  "strings": {
    "rail.overview": "Übersicht"
  }
}`,

  "whatsNew.kicker": "Poznámky k verzii",
  "whatsNew.takeTour": "Prejsť zmeny",
  "whatsNew.dismiss": "Rozumiem",
  "whatsNew.closeOverlay": "Zavrieť poznámky",
  "whatsNew.replay": "Novinky",
  "whatsNew.tour": "Prehliadka produktu",
  "whatsNew.tourHint": "Znova spustiť sprievodcu touto verziou.",

  "onboarding.kicker": "Prvé spustenie",
  "onboarding.title": "Nastav si Pulse",
  "onboarding.summary": "Jazyk, téma, úvodný pohľad a voliteľný in-app agent. Neskôr to zmeníš v Nastaveniach.",
  "onboarding.step": "Krok {current} z {total}",
  "onboarding.language.title": "V akom jazyku má Pulse čítať?",
  "onboarding.language.hint": "Vstavaná angličtina alebo slovenčina. Systém berie jazyk OS.",
  "onboarding.theme.title": "Vyber si tému",
  "onboarding.theme.hint": "Platí hneď. Rovnaký výber je v Nastavenia → Vzhľad.",
  "onboarding.workspace.title": "Ako sa otvorí stôl",
  "onboarding.workspace.hint": "Úvodný pohľad. Kedykoľvek ho prepneš z lišty vľavo.",
  "onboarding.home.overview": "Prehľad",
  "onboarding.home.overviewHint": "Uložené requesty a nedávna história",
  "onboarding.home.request": "Požiadavky",
  "onboarding.home.requestHint": "URL lišta, explorer a posledný tab",
  "onboarding.home.agent": "Agent",
  "onboarding.home.agentHint": "Lokálny asistent na cURL, vysvetlenie a beh kolekcií",
  "onboarding.home.agentOff": "Na tento úvodný pohľad najprv zapni agenta (ďalší krok alebo Nastavenia)",
  "onboarding.explorer": "Začať so skrytým explorerom",
  "onboarding.explorerHint": "Len ikonová lišta, kým panel neotvoríš. Rovnaký prepínač je v Nastavenia → Rozloženie.",
  "onboarding.back": "Späť",
  "onboarding.next": "Ďalej",
  "onboarding.finish": "Otvoriť Pulse",
  "onboarding.close": "Zavrieť nastavenie",
  "onboarding.replay": "Úvodné nastavenie",
  "onboarding.replayHint": "Znova prejsť jazyk, tému a úvodný pohľad. Tie isté ovládania sú nižšie.",

  "loading.app": "Načítavam aplikáciu",
  "loading.view": "Načítavam pohľad",
  "loading.start": "Spúšťam Pulse",
  "loading.console": "Načítavam konzolu",
  "loading.request": "Načítavam požiadavku",
  "loading.panel": "Načítavam panel",
  "loading.kicker": "Štart stola",
  "loading.method": "GET",
  "loading.path": "/workspace",
  "chrome.theme": "Téma",
  "chrome.language": "Jazyk",
  "chrome.appearanceMore": "Jazyk, CSS a vzhľad",

  "secrets.missing.title": "Chýbajúce secrets",
  "secrets.missing.body": "Nenájdené vo workspace .env ani environmente: {names}. Nevyriešené placeholdery sa odošlú tak, ako sú.",
  "secrets.missing.sendBody": "{names} — odosielam s nevyriešenými placeholdermi.",
  "contract.title": "Kontrola kontraktu",
  "contract.description": "Porovná poslednú odpoveď so schémou odpovede a uloženým príkladom.",
  "contract.baseline": "Základný príklad",
  "contract.baseline.none": "Žiadny — iba schéma",
  "contract.schema.set": "Schéma odpovede nastavená (OpenAPI / JSON Schema)",
  "contract.schema.none": "Tento request nemá schému odpovede",
  "contract.run": "Skontrolovať kontrakt",
  "contract.running": "Kontrolujem…",
  "contract.noResponse": "Najprv odošli request.",
  "contract.nothing": "Pridaj JSON schému odpovede alebo ulož príklad na porovnanie.",
  "contract.pass": "Kontrakt OK — žiadne chyby schémy ani breaking changes.",
  "contract.fail": "Kontrakt porušený — {count} problém(ov).",
  "contract.schemaErrors": "Schéma",
  "contract.breaking": "Breaking oproti príkladu",
  "contract.failed": "Kontrola kontraktu zlyhala",
  "agent.route.title": "Intent router (debug)",
  "agent.route.description": "Ukáže, ako pulse-core klasifikuje vstup cez route_agent. Nič sa nevykoná.",
  "agent.route.placeholder": "napr. curl https://api.test/users",
  "agent.route.run": "Smerovať",
  "agent.route.kind": "Intent",
  "agent.route.empty": "Zadaj vstup a zobrazí sa jeho intent.",
  "agent.route.noExecute": "Dry run — nevykonané",
  "agent.route.fromLast": "Použiť poslednú správu",
  "history.analytics.title": "Latencia a chyby",
  "history.analytics.window": "Posledných {count} requestov",
  "history.analytics.empty": "Zatiaľ žiadna história s časmi — odošli pár requestov.",
  "history.analytics.failRate": "Miera zlyhaní",
  "history.analytics.p50": "Medián",
  "history.analytics.p95": "p95",
  "history.analytics.avg": "Priemer",
  "history.analytics.slowest": "Najpomalšie endpointy",
  "history.analytics.failing": "Najviac zlyhaní",
  "history.analytics.calls": "{count} volaní",
  "history.analytics.failuresOf": "{failed}/{total} zlyhaní",
  "history.analytics.statusMix": "Mix statusov",
  "history.analytics.failed": "zlyhalo",
  "history.analytics.sparkHint": "Klikni na stĺpec a otvoríš request",
  "history.analytics.slowDetail": "avg {avg} · {count} volaní",
  "snippets.workspace.title": "Workspace snippety",
  "snippets.workspace.empty": "Zatiaľ žiadne snippety. Pridaj súbory *.pre.js alebo *.test.js do snippets/ v Git workspace.",
  "snippets.workspace.noWorkspace": "Pripoj Git workspace v Nastaveniach, aby si mohol zdieľať snippety.",
  "snippets.workspace.refresh": "Obnoviť",
  "snippets.workspace.insert": "Vložiť {name}",
  "snippets.workspace.saveCurrent": "Uložiť skript ako snippet",
  "snippets.workspace.namePrompt": "Názov snippetu",
  "snippets.workspace.saved": "Snippet uložený",
  "snippets.workspace.saveFailed": "Snippet sa nepodarilo uložiť",
  "snippets.workspace.loadFailed": "Snippety sa nepodarilo načítať",
  "snippets.workspace.origin.local": "lokálny",
  "snippets.workspace.origin.shared": "zdieľaný",
};

const CATALOGS: Record<BuiltInLocale, Record<MessageKey, string>> = {
  en: EN_MESSAGES,
  sk: SK_MESSAGES,
};

export type LanguagePackMeta = {
  name: string;
  code: string;
};

export type LanguagePack = {
  meta: LanguagePackMeta;
  strings: Record<string, string>;
};

const LOCALE_STORAGE_SUFFIX = "locale";
const PACK_CONTENT_SUFFIX = "custom-language-json";
const PACK_PATH_SUFFIX = "custom-language-json-path";

let locale: LocalePreference = "system";
let pack: LanguagePack | null = null;
let version = 0;
const listeners = new Set<() => void>();

function emit(): void {
  version += 1;
  for (const listener of listeners) listener();
}

export function subscribeI18n(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function getI18nVersion(): number {
  return version;
}

export function isLocalePreference(value: string): value is LocalePreference {
  return (LOCALE_PREFERENCES as readonly string[]).includes(value);
}

export function isBuiltInLocale(value: string): value is BuiltInLocale {
  return (BUILTIN_LOCALES as readonly string[]).includes(value);
}

function readStoredLocale(): LocalePreference {
  try {
    const value = readStorageItem(LOCALE_STORAGE_SUFFIX);
    if (value && isLocalePreference(value)) return value;
  } catch {
    // ignore storage errors
  }
  return "system";
}

function readStoredPack(): LanguagePack | null {
  try {
    const raw = readStorageItem(PACK_CONTENT_SUFFIX);
    if (!raw?.trim()) return null;
    return parseLanguagePack(raw);
  } catch {
    return null;
  }
}

export function getLocale(): LocalePreference {
  return locale;
}

export function getResolvedLocale(): BuiltInLocale {
  return resolveLocale(locale);
}

export function getCustomLanguagePack(): LanguagePack | null {
  return pack;
}

export function getBrowserCustomLanguagePath(): string | null {
  return readStorageItem(PACK_PATH_SUFFIX);
}

export function resolveLocale(preference: LocalePreference): BuiltInLocale {
  if (preference === "en" || preference === "sk") return preference;
  const language =
    typeof navigator === "undefined" ? "en" : navigator.language || navigator.languages?.[0] || "en";
  const base = language.toLowerCase().split("-")[0];
  return base === "sk" ? "sk" : "en";
}

export function interpolate(template: string, vars?: Record<string, string | number>): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : match,
  );
}

export function t(key: MessageKey, vars?: Record<string, string | number>): string {
  const overlay = pack?.strings[key];
  const resolved = resolveLocale(locale);
  const raw = overlay || CATALOGS[resolved][key] || EN_MESSAGES[key] || key;
  return interpolate(raw, vars);
}

export function applyDocumentLang(): void {
  if (typeof document === "undefined") return;
  const htmlLang = pack?.meta.code.trim() || getResolvedLocale();
  document.documentElement.lang = htmlLang;
}

export function setLocale(next: LocalePreference, options?: { persist?: boolean }): void {
  locale = next;
  if (options?.persist !== false) {
    writeStorageItem(LOCALE_STORAGE_SUFFIX, next);
  }
  applyDocumentLang();
  emit();
}

export function hydrateLocale(next: string): void {
  if (!isLocalePreference(next)) return;
  setLocale(next, { persist: true });
}

export function applyCustomLanguagePack(next: LanguagePack | null, path?: string | null): void {
  if (!next) {
    clearCustomLanguagePackState();
    return;
  }

  pack = next;
  writeStorageItem(PACK_CONTENT_SUFFIX, serializeLanguagePack(next));
  if (path !== undefined) {
    if (path?.trim()) writeStorageItem(PACK_PATH_SUFFIX, path.trim());
    else removeStorageItem(PACK_PATH_SUFFIX);
  }
  applyDocumentLang();
  emit();
}

export function saveCustomLanguagePath(path: string): void {
  writeStorageItem(PACK_PATH_SUFFIX, path);
}

export function clearCustomLanguagePackState(): void {
  pack = null;
  removeStorageItem(PACK_CONTENT_SUFFIX);
  removeStorageItem(PACK_PATH_SUFFIX);
  applyDocumentLang();
  emit();
}

export function parseLanguagePack(raw: string): LanguagePack {
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    throw new Error("Language file is not valid JSON");
  }

  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error("Language file must be a JSON object");
  }

  const record = value as Record<string, unknown>;
  const metaRaw = record.meta;
  const stringsSource =
    record.strings && typeof record.strings === "object" && !Array.isArray(record.strings)
      ? (record.strings as Record<string, unknown>)
      : record;

  const strings: Record<string, string> = {};
  for (const [key, text] of Object.entries(stringsSource)) {
    if (key === "meta" || key === "strings") continue;
    if (typeof text === "string" && text.length > 0) {
      strings[key] = text;
    }
  }

  if (Object.keys(strings).length === 0) {
    throw new Error("Language file has no string keys");
  }

  let name = "Custom";
  let code = "";
  if (metaRaw && typeof metaRaw === "object" && !Array.isArray(metaRaw)) {
    const meta = metaRaw as Record<string, unknown>;
    if (typeof meta.name === "string" && meta.name.trim()) name = meta.name.trim();
    if (typeof meta.code === "string") code = meta.code.trim();
  }

  return { meta: { name, code }, strings };
}

export function serializeLanguagePack(next: LanguagePack): string {
  return `${JSON.stringify(
    {
      meta: next.meta,
      strings: next.strings,
    },
    null,
    2,
  )}\n`;
}

export function languagePackTemplate(): LanguagePack {
  return {
    meta: { name: "English (template)", code: "en" },
    strings: { ...EN_MESSAGES },
  };
}

export function languagePackTemplateJson(): string {
  return serializeLanguagePack(languagePackTemplate());
}

export function bootstrapLocale(): void {
  locale = readStoredLocale();
  pack = readStoredPack();
  applyDocumentLang();
}
