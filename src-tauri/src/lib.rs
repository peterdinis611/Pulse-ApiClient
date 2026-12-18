#[cfg(test)]
#[path = "__tests__/http_integration.rs"]
mod http_integration;

pub mod agent_memory;
pub mod agent_rag;
pub mod cache;
pub mod collection_run;
pub mod collections_folder;
pub mod cookies;
pub mod curl;
pub mod custom_language;
pub mod custom_theme;
pub mod db;
pub mod dns_timing;
pub mod engine;
pub mod git_workspace;
pub mod history;
pub mod http;
pub mod mock_server;
pub mod oauth;
pub mod search;
pub mod secrets_store;
pub mod settings;
pub mod sql_safety;
pub mod sse;
pub mod state;
pub mod test_runner;
pub mod tls_identity;
pub mod websocket;
pub mod windows;
pub mod workspace_store;
pub mod ws_state;

use agent_memory::{
    agent_memory_clear_local, agent_memory_delete, agent_memory_get, agent_memory_list,
    agent_memory_reindex, agent_memory_upsert,
};
use agent_rag::{agent_rag_prune, agent_rag_reindex, agent_rag_search, agent_rag_search_markdown};
use cache::CacheConfig;
use db::{DbState, DbUserSession};
use engine::HttpEngineStats;
use git_workspace::{
    git_workspace_add, git_workspace_agent_history, git_workspace_append_agent_history,
    git_workspace_commit, git_workspace_diff_stat, git_workspace_load, git_workspace_migrate,
    git_workspace_open, git_workspace_pending, git_workspace_read_file, git_workspace_save,
    git_workspace_save_request, git_workspace_snippet_save, git_workspace_snippets_list,
    git_workspace_status, git_workspace_unwatch, git_workspace_watch,
    GitWatchState,
};
use mock_server::{mock_server_start, mock_server_stop, MockServerState};
use history::HistoryEntryPayload;
use http::{BatchItemResult, HttpRequestPayload, HttpResponsePayload};
use search::{SearchDocument, SearchMatch};
use secrets_store::{secret_delete, secret_get, secret_set};
use settings::AppSettings;
use state::HttpState;
use std::sync::Arc;
use test_runner::{PreRequestResult, TestRunResult};
use pulse_core::CollectionRunInput;
use tauri::{AppHandle, Manager, State};
use sse::SseConnectResult;
use websocket::WsConnectResult;
use windows::{AppWindowInfo, PendingWindowInit};
use ws_state::WsState;

#[tauri::command]
async fn send_http_request(
    state: State<'_, HttpState>,
    payload: HttpRequestPayload,
) -> Result<HttpResponsePayload, String> {
    http::execute_request(state.inner(), payload).await
}

#[tauri::command]
async fn send_http_requests_batch(
    state: State<'_, HttpState>,
    payloads: Vec<HttpRequestPayload>,
) -> Result<Vec<BatchItemResult>, String> {
    Ok(http::execute_requests_batch(state.inner(), payloads).await)
}

#[tauri::command]
fn cancel_http_request(state: State<'_, HttpState>, request_id: String) -> Result<bool, String> {
    Ok(http::cancel_request(state.inner(), &request_id))
}

#[tauri::command]
fn cancel_all_http_requests(state: State<'_, HttpState>) -> Result<u64, String> {
    Ok(http::cancel_all_requests(state.inner()))
}

#[tauri::command]
fn get_http_engine_stats(state: State<'_, HttpState>) -> Result<HttpEngineStats, String> {
    Ok(http::engine_stats(state.inner()))
}

#[tauri::command]
fn clear_http_cache(state: State<'_, HttpState>) -> Result<u64, String> {
    Ok(http::clear_cache(state.inner()))
}

#[tauri::command]
fn get_http_cache_size(state: State<'_, HttpState>) -> Result<u64, String> {
    Ok(http::cache_size(state.inner()))
}

#[tauri::command]
fn parse_curl(command: String) -> Result<HttpRequestPayload, String> {
    curl::curl_to_payload(&command)
}

#[tauri::command]
fn format_curl(payload: HttpRequestPayload) -> Result<String, String> {
    Ok(curl::payload_to_curl(&payload))
}

#[tauri::command]
fn validate_json_schema(
    instance: serde_json::Value,
    schema: serde_json::Value,
) -> Result<Vec<String>, String> {
    Ok(pulse_core::validate_json_schema(&instance, &schema, "$"))
}

#[tauri::command]
fn generate_code_snippet(
    payload: HttpRequestPayload,
    format: String,
) -> Result<String, String> {
    pulse_core::generate_snippet(&payload, &format)
}

#[tauri::command]
fn openapi_convert_spec(spec: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(pulse_core::openapi_convert(&spec))
}

#[tauri::command]
fn openapi_export_collection(payload: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(pulse_core::openapi_export_spec(&payload))
}

#[tauri::command]
fn openapi_list_operations(spec: serde_json::Value) -> Result<serde_json::Value, String> {
    serde_json::to_value(pulse_core::openapi_list_operations(&spec)).map_err(|e| e.to_string())
}

#[tauri::command]
fn unified_lines(left: String, right: String) -> Result<Vec<pulse_core::json_diff::DiffRow>, String> {
    Ok(pulse_core::unified_lines(&left, &right))
}

#[tauri::command]
fn pretty_any(raw: String) -> Result<String, String> {
    Ok(pulse_core::pretty_any(&raw))
}

#[tauri::command]
fn parse_sse_text(text: String) -> Result<Vec<pulse_core::ParsedSseEvent>, String> {
    pulse_core::parse_sse_text(&text)
}

#[tauri::command]
fn graphql_build_body(
    query: String,
    variables_json: Option<String>,
    operation_name: Option<String>,
) -> Result<String, String> {
    pulse_core::build_graphql_body_raw(
        &query,
        variables_json.as_deref().unwrap_or("{}"),
        operation_name.as_deref(),
    )
}

#[tauri::command]
fn graphql_format_response(body: String) -> Result<String, String> {
    Ok(pulse_core::format_graphql_response(&body))
}

#[tauri::command]
fn graphql_summarize_schema(body: String) -> Result<Option<serde_json::Value>, String> {
    match pulse_core::summarize_graphql_schema(&body) {
        Some(summary) => Ok(Some(serde_json::to_value(summary).map_err(|e| e.to_string())?)),
        None => Ok(None),
    }
}

#[tauri::command]
fn graphql_validate(
    query: String,
    variables_json: Option<String>,
    operation_name: Option<String>,
) -> Result<Option<String>, String> {
    Ok(pulse_core::validate_graphql(
        &query,
        variables_json.as_deref().unwrap_or("{}"),
        operation_name.as_deref(),
    ))
}

#[tauri::command]
fn graphql_list_operations(document: String) -> Result<serde_json::Value, String> {
    serde_json::to_value(pulse_core::list_graphql_operations(&document)).map_err(|e| e.to_string())
}

#[tauri::command]
fn graphql_introspection_query() -> Result<String, String> {
    Ok(pulse_core::INTROSPECTION_QUERY.to_string())
}

#[tauri::command]
fn prepare_request(
    request: pulse_core::types::ApiRequestDto,
    variables: Vec<pulse_core::EnvVariable>,
) -> Result<pulse_core::types::ApiRequestDto, String> {
    Ok(pulse_core::interpolate_request(request, &variables))
}

#[tauri::command]
fn substitute_variables(
    template: String,
    variables: Vec<pulse_core::EnvVariable>,
) -> Result<String, String> {
    Ok(pulse_core::substitute_variables(&template, &variables))
}

#[tauri::command]
fn mock_routes_from_collections(
    collections: Vec<pulse_core::types::SavedRequestDto>,
) -> Result<Vec<pulse_core::MockRoute>, String> {
    Ok(pulse_core::routes_from_saved_requests(&collections))
}

#[tauri::command]
fn route_agent_intent(input: String) -> Result<serde_json::Value, String> {
    serde_json::to_value(pulse_core::route_agent_input(&input)).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_theme(app: AppHandle) -> Result<String, String> {
    let settings = settings::load_settings(&app)?;
    Ok(settings::normalize_theme(&settings.theme))
}

#[tauri::command]
fn set_theme(app: AppHandle, theme: String) -> Result<(), String> {
    let theme = settings::normalize_theme(&theme);
    let mut settings = settings::load_settings(&app)?;
    settings.theme = theme.clone();
    settings::save_settings(&app, &settings)?;
    settings::apply_native_theme(&app, &theme)
}

#[tauri::command]
fn get_app_settings(app: AppHandle) -> Result<AppSettings, String> {
    settings::load_settings(&app)
}

#[tauri::command]
fn set_http_settings(
    app: AppHandle,
    state: State<'_, HttpState>,
    settings: settings::HttpSettingsInput,
) -> Result<AppSettings, String> {
    let mut current = settings::load_settings(&app)?;
    current.apply_http_input(settings);
    settings::save_settings(&app, &current)?;
    state.inner().apply_engine_settings(
        current.http_max_concurrent as usize,
        current.http_timeout_ms,
    );
    state
        .inner()
        .apply_cache_settings(CacheConfig::from_settings(&current));
    state
        .inner()
        .apply_client_settings(current.client_config())?;
    Ok(current)
}

#[tauri::command]
fn read_custom_theme_css(path: String) -> Result<String, String> {
    custom_theme::read_css_file(&path)
}

#[tauri::command]
fn set_custom_theme_css(app: AppHandle, path: Option<String>) -> Result<AppSettings, String> {
    let mut settings = settings::load_settings(&app)?;
    let normalized = path
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    if let Some(ref css_path) = normalized {
        custom_theme::read_css_file(css_path)?;
    }

    settings.custom_theme_css_path = normalized;
    settings::save_settings(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
fn set_locale(app: AppHandle, locale: String) -> Result<AppSettings, String> {
    let mut settings = settings::load_settings(&app)?;
    settings.locale = settings::normalize_locale(&locale);
    settings::save_settings(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
fn read_custom_language_json(path: String) -> Result<String, String> {
    custom_language::read_json_file(&path)
}

#[tauri::command]
fn set_custom_language_json(app: AppHandle, path: Option<String>) -> Result<AppSettings, String> {
    let mut settings = settings::load_settings(&app)?;
    let normalized = path
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    if let Some(ref json_path) = normalized {
        custom_language::read_json_file(json_path)?;
    }

    settings.custom_language_json_path = normalized;
    settings::save_settings(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
fn set_collections_folder(app: AppHandle, path: Option<String>) -> Result<AppSettings, String> {
    let mut settings = settings::load_settings(&app)?;
    let normalized = path
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    if let Some(ref folder) = normalized {
        git_workspace::open_workspace(folder, "Pulse")?;
        if let Some(db) = app.try_state::<DbState>() {
            let _ = git_workspace::reindex_agent_memory(db.inner(), folder);
            let _ = db.with_user_conn(|conn| agent_rag::rebuild_with_request_history(conn, folder));
        }
    }

    settings.collections_folder_path = normalized.clone();
    settings::save_settings(&app, &settings)?;
    if let Some(state) = app.try_state::<GitWatchState>() {
        if let Some(folder) = &normalized {
            git_workspace::start_watch(app.clone(), state.inner(), folder)?;
        } else {
            git_workspace::stop_watch(state.inner())?;
        }
    }
    Ok(settings)
}

#[tauri::command]
fn write_collections_folder(
    dir: String,
    files: Vec<collections_folder::CollectionFolderFile>,
) -> Result<Vec<String>, String> {
    collections_folder::write_collection_files(&dir, files)
}

#[tauri::command]
fn read_collections_folder(dir: String) -> Result<Vec<collections_folder::CollectionFolderFile>, String> {
    collections_folder::read_collection_files(&dir)
}

#[tauri::command]
fn run_http_tests(
    script: String,
    response: HttpResponsePayload,
) -> Result<TestRunResult, String> {
    Ok(test_runner::run_http_tests(&script, &response))
}

#[tauri::command]
fn run_pre_request_script(script: String) -> Result<PreRequestResult, String> {
    Ok(test_runner::run_pre_request_script(&script))
}

#[tauri::command]
async fn run_collection(
    app: AppHandle,
    state: State<'_, HttpState>,
    input: CollectionRunInput,
) -> Result<pulse_core::CollectionRunResult, String> {
    Ok(collection_run::run_native_collection(&app, state.inner(), input).await)
}

#[tauri::command]
async fn bench_run(
    app: AppHandle,
    state: State<'_, HttpState>,
    input: CollectionRunInput,
    repeats: Option<u32>,
) -> Result<serde_json::Value, String> {
    collection_run::run_native_bench(&app, state.inner(), input, repeats.unwrap_or(5)).await
}

#[tauri::command]
async fn exchange_oauth_token(
    request: oauth::OAuthTokenRequest,
) -> Result<oauth::OAuthTokenResponse, String> {
    oauth::exchange_oauth_token(request).await
}

#[tauri::command]
async fn start_oauth_device_flow(
    request: oauth::OAuthDeviceStartRequest,
) -> Result<oauth::OAuthDeviceCodeStart, String> {
    oauth::start_oauth_device_flow(request).await
}

#[tauri::command]
fn contract_check_response(
    body: String,
    schema: Option<String>,
    baseline: Option<String>,
) -> Result<pulse_core::ResponseContractReport, String> {
    pulse_core::check_response_contract(&body, schema.as_deref(), baseline.as_deref())
}

#[tauri::command]
fn har_import(raw: String) -> Result<serde_json::Value, String> {
    let har: serde_json::Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("Invalid HAR JSON: {e}"))?;
    let has_entries = har
        .pointer("/log/entries")
        .or_else(|| har.get("entries"))
        .and_then(|value| value.as_array())
        .is_some();
    if !has_entries {
        return Err("Not a HAR file (missing log.entries)".into());
    }
    let dump = pulse_core::har_to_pulse(&har);
    let imported = dump
        .get("collections")
        .and_then(|value| value.as_array())
        .map(|items| items.len())
        .unwrap_or(0);
    if imported == 0 {
        return Err("HAR has no http(s) requests to import".into());
    }
    Ok(dump)
}

#[tauri::command]
fn collection_run_junit(
    result: serde_json::Value,
    suite_name: Option<String>,
) -> Result<String, String> {
    Ok(pulse_core::to_junit(&result, suite_name.as_deref()))
}

#[tauri::command]
fn contract_check_workspace(root: String) -> Result<pulse_core::ContractReport, String> {
    pulse_core::check_workspace(&root)
}

#[tauri::command]
fn db_load_workspace(db: State<'_, Arc<DbState>>) -> Result<Option<String>, String> {
    db.load_workspace()
}

#[tauri::command]
fn db_save_workspace(db: State<'_, Arc<DbState>>, payload: String) -> Result<(), String> {
    db.save_workspace(&payload)
}

#[tauri::command]
fn db_append_history(
    app: tauri::AppHandle,
    db: State<'_, Arc<DbState>>,
    entry: HistoryEntryPayload,
) -> Result<(), String> {
    db.append_history_entry(entry.clone())?;
    agent_rag::on_history_appended(&app, &entry);
    Ok(())
}

#[tauri::command]
fn db_import_history(
    db: State<'_, Arc<DbState>>,
    entries: Vec<HistoryEntryPayload>,
) -> Result<u64, String> {
    db.import_history_entries(entries)
}

#[tauri::command]
fn db_list_history(
    db: State<'_, Arc<DbState>>,
    limit: u32,
    offset: u32,
) -> Result<history::HistoryPage, String> {
    db.list_history_page(limit, offset)
}

#[tauri::command]
fn db_search_history(
    db: State<'_, Arc<DbState>>,
    query: String,
    limit: u32,
) -> Result<Vec<HistoryEntryPayload>, String> {
    db.search_history(&query, limit)
}

#[tauri::command]
fn db_history_count(db: State<'_, Arc<DbState>>) -> Result<u64, String> {
    db.history_count()
}

#[tauri::command]
fn db_clear_history(db: State<'_, Arc<DbState>>) -> Result<(), String> {
    db.clear_history()
}

#[tauri::command]
fn db_load_session(db: State<'_, Arc<DbState>>) -> Result<Option<DbUserSession>, String> {
    db.load_session()
}

#[tauri::command]
fn db_save_session(db: State<'_, Arc<DbState>>, session: DbUserSession) -> Result<(), String> {
    db.save_session(&session)
}

#[tauri::command]
fn db_clear_session(db: State<'_, Arc<DbState>>) -> Result<(), String> {
    db.clear_session()
}

#[tauri::command]
fn db_get_database_path(app: AppHandle, db: State<'_, Arc<DbState>>) -> Result<String, String> {
    db.database_path(&app)
}

#[tauri::command]
fn db_switch_user(
    app: AppHandle,
    db: State<'_, Arc<DbState>>,
    http: State<'_, HttpState>,
    user_id: Option<String>,
) -> Result<(), String> {
    if let Some(user_id) = user_id {
        crate::sql_safety::validate_user_id(&user_id)?;
        db.switch_to_user(&app, &user_id)?;
    } else {
        db.clear_user_database()?;
    }
    http::clear_cache(http.inner());
    http.inner().cache().prune_expired();
    Ok(())
}

#[tauri::command]
fn db_reset_database(
    app: AppHandle,
    db: State<'_, Arc<DbState>>,
    http: State<'_, HttpState>,
) -> Result<(), String> {
    db.reset_database(&app)?;
    http::clear_cache(http.inner());
    http.inner().cache().prune_expired();
    Ok(())
}

#[tauri::command]
fn db_register_account(
    app: AppHandle,
    db: State<'_, Arc<DbState>>,
    name: String,
    email: String,
    password: String,
) -> Result<DbUserSession, String> {
    db.register_account(&app, &name, &email, &password)
}

#[tauri::command]
fn db_login_account(
    app: AppHandle,
    db: State<'_, Arc<DbState>>,
    email: String,
    password: String,
) -> Result<DbUserSession, String> {
    db.login_account(&app, &email, &password)
}

#[tauri::command]
fn register_pending_window_init(
    label: String,
    main_view: Option<String>,
    initial_request: Option<serde_json::Value>,
) -> Result<(), String> {
    windows::register_pending_window_init(&label, main_view, initial_request)
}

#[tauri::command]
async fn create_app_window(
    app: AppHandle,
    title: Option<String>,
    main_view: Option<String>,
    initial_request: Option<serde_json::Value>,
) -> Result<AppWindowInfo, String> {
    windows::create_app_window(&app, title, main_view, initial_request)
}

#[tauri::command]
fn list_app_windows(app: AppHandle) -> Result<Vec<AppWindowInfo>, String> {
    Ok(windows::list_app_windows(&app))
}

#[tauri::command]
fn focus_app_window(app: AppHandle, label: String) -> Result<(), String> {
    windows::focus_app_window(&app, &label)
}

#[tauri::command]
fn close_app_window(app: AppHandle, label: String) -> Result<(), String> {
    windows::close_app_window(&app, &label)
}

#[tauri::command]
fn get_current_window_info(app: AppHandle, label: String) -> Result<AppWindowInfo, String> {
    windows::current_window_info(&app, &label)
}

#[tauri::command]
fn take_pending_window_init(label: String) -> Option<PendingWindowInit> {
    windows::take_pending_window_init(&label)
}

#[tauri::command]
fn set_window_title(app: AppHandle, label: String, title: String) -> Result<(), String> {
    windows::set_window_title(&app, &label, &title)
}

#[tauri::command]
fn fuzzy_search_documents(
    query: String,
    documents: Vec<SearchDocument>,
    limit: Option<usize>,
) -> Result<Vec<SearchMatch>, String> {
    Ok(search::fuzzy_search_documents(&query, &documents, limit))
}

#[tauri::command]
async fn ws_connect(
    app: AppHandle,
    ws: State<'_, WsState>,
    tab_id: String,
    payload: HttpRequestPayload,
) -> Result<WsConnectResult, String> {
    websocket::connect(app, &ws, tab_id, payload).await
}

#[tauri::command]
async fn sse_connect(
    app: AppHandle,
    http: State<'_, HttpState>,
    ws: State<'_, WsState>,
    tab_id: String,
    payload: HttpRequestPayload,
) -> Result<SseConnectResult, String> {
    sse::connect(app, http.inner(), &ws, tab_id, payload).await
}

#[tauri::command]
async fn ws_send(
    ws: State<'_, WsState>,
    connection_id: String,
    data: String,
    binary: Option<bool>,
) -> Result<(), String> {
    websocket::send_message(&ws, &connection_id, data, binary.unwrap_or(false)).await
}

#[tauri::command]
async fn ws_ping(ws: State<'_, WsState>, connection_id: String) -> Result<(), String> {
    websocket::send_ping(&ws, &connection_id).await
}

#[tauri::command]
fn get_http_cookies(state: State<'_, HttpState>) -> Vec<cookies::StoredCookie> {
    state.list_cookies()
}

#[tauri::command]
fn clear_http_cookies(state: State<'_, HttpState>) -> Result<(), String> {
    state.clear_cookies()
}

#[tauri::command]
fn set_http_cookie(
    state: State<'_, HttpState>,
    cookie: cookies::StoredCookie,
) -> Result<Vec<cookies::StoredCookie>, String> {
    state.set_cookie(cookie)
}

#[tauri::command]
fn delete_http_cookie(
    state: State<'_, HttpState>,
    name: String,
    url: String,
) -> Result<Vec<cookies::StoredCookie>, String> {
    state.delete_cookie(&name, &url)
}

#[tauri::command]
fn ws_close(ws: State<'_, WsState>, connection_id: String) -> Result<(), String> {
    websocket::close_connection(&ws, &connection_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let db_state = Arc::new(DbState::new(app.handle())?);
            let settings = settings::load_settings(app.handle()).unwrap_or_default();
            let http_state = HttpState::new(
                settings.http_max_concurrent as usize,
                settings.http_timeout_ms,
                CacheConfig::from_settings(&settings),
                settings.client_config(),
            )
            .map_err(|error| error.to_string())?;

            http_state.attach_disk_cache(db_state.clone());
            http_state.cache().prune_expired();

            app.manage(db_state);
            app.manage(http_state);
            app.manage(WsState::new());
            app.manage(GitWatchState::default());
            app.manage(MockServerState::default());
            if let Some(folder) = settings.collections_folder_path.clone() {
                if let Some(state) = app.try_state::<GitWatchState>() {
                    let _ = git_workspace::start_watch(app.handle().clone(), state.inner(), &folder);
                }
            }
            settings::apply_native_theme(app.handle(), &settings.theme)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            send_http_request,
            send_http_requests_batch,
            cancel_http_request,
            cancel_all_http_requests,
            get_http_engine_stats,
            clear_http_cache,
            get_http_cache_size,
            parse_curl,
            format_curl,
            validate_json_schema,
            generate_code_snippet,
            openapi_convert_spec,
            openapi_export_collection,
            openapi_list_operations,
            unified_lines,
            pretty_any,
            parse_sse_text,
            graphql_build_body,
            graphql_format_response,
            graphql_summarize_schema,
            graphql_validate,
            graphql_list_operations,
            graphql_introspection_query,
            prepare_request,
            substitute_variables,
            mock_routes_from_collections,
            route_agent_intent,
            get_theme,
            set_theme,
            get_app_settings,
            set_http_settings,
            read_custom_theme_css,
            set_custom_theme_css,
            set_locale,
            read_custom_language_json,
            set_custom_language_json,
            set_collections_folder,
            write_collections_folder,
            read_collections_folder,
            git_workspace_open,
            git_workspace_load,
            git_workspace_save,
            git_workspace_save_request,
            git_workspace_migrate,
            git_workspace_watch,
            git_workspace_unwatch,
            git_workspace_read_file,
            git_workspace_pending,
            git_workspace_status,
            git_workspace_add,
            git_workspace_commit,
            git_workspace_diff_stat,
            git_workspace_agent_history,
            git_workspace_append_agent_history,
            agent_memory_reindex,
            agent_memory_list,
            agent_memory_get,
            agent_memory_upsert,
            agent_memory_delete,
            agent_memory_clear_local,
            agent_rag_reindex,
            agent_rag_search,
            agent_rag_search_markdown,
            agent_rag_prune,
            mock_server_start,
            mock_server_stop,
            secret_set,
            secret_get,
            secret_delete,
            run_http_tests,
            run_pre_request_script,
            run_collection,
            bench_run,
            exchange_oauth_token,
            start_oauth_device_flow,
            contract_check_workspace,
            contract_check_response,
            har_import,
            collection_run_junit,
            git_workspace_snippets_list,
            git_workspace_snippet_save,
            db_load_workspace,
            db_save_workspace,
            db_append_history,
            db_import_history,
            db_list_history,
            db_search_history,
            db_history_count,
            db_clear_history,
            db_load_session,
            db_save_session,
            db_clear_session,
            db_get_database_path,
            db_switch_user,
            db_reset_database,
            db_register_account,
            db_login_account,
            register_pending_window_init,
            create_app_window,
            list_app_windows,
            focus_app_window,
            close_app_window,
            get_current_window_info,
            take_pending_window_init,
            set_window_title,
            fuzzy_search_documents,
            ws_connect,
            sse_connect,
            ws_send,
            ws_ping,
            ws_close,
            get_http_cookies,
            clear_http_cookies,
            set_http_cookie,
            delete_http_cookie,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
