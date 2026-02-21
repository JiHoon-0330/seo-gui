mod db;
mod gemini;
mod models;
mod search;

use db::Database;
use models::{Content, ContentListResponse, ContentWithFeedbacks, Feedback};
use serde::Serialize;
use tauri::{Emitter, Manager};

struct AppState {
    db: Database,
}

#[derive(Clone, Serialize)]
struct ProgressEvent {
    stage: String,
    message: String,
    status: String,
}

fn emit_progress(app: &tauri::AppHandle, stage: &str, message: &str, status: &str) {
    let _ = app.emit(
        "generation-progress",
        ProgressEvent {
            stage: stage.to_string(),
            message: message.to_string(),
            status: status.to_string(),
        },
    );
}

#[tauri::command]
async fn generate_content(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    keyword: String,
    additional_prompt: Option<String>,
    model: Option<String>,
) -> Result<Content, String> {
    let api_key = state
        .db
        .get_setting("api_key")?
        .ok_or_else(|| "API 키가 설정되지 않았습니다. 설정에서 API 키를 입력해주세요.".to_string())?;

    let model_id = model.unwrap_or_else(|| gemini::default_model().to_string());

    // Step 1: Search Naver for competitor pages
    let mut reference_analysis: Option<String> = None;

    emit_progress(&app, "searching", "경쟁 페이지를 검색하고 있습니다...", "running");
    match search::search_naver(&keyword, 10).await {
        Ok(search_results) if !search_results.is_empty() => {
            emit_progress(&app, "searching", &format!("검색 완료: {}건 발견", search_results.len()), "success");
            let urls: Vec<String> = search_results.iter().map(|r| r.url.clone()).collect();

            // Step 2: Fetch top pages
            emit_progress(&app, "fetching", "상위 페이지 내용을 가져오고 있습니다...", "running");
            let fetch_result = search::fetch_pages(&urls, 5).await;
            for err in &fetch_result.errors {
                eprintln!("페이지 수집 오류: {}", err);
            }
            if fetch_result.pages.is_empty() {
                emit_progress(&app, "fetching", "페이지 수집 실패, 계속 진행합니다...", "error");
            } else {
                emit_progress(&app, "fetching", &format!("{}개 페이지 수집 완료", fetch_result.pages.len()), "success");
            }

            let ref_data = search::ReferenceData {
                keyword: keyword.clone(),
                search_results,
                fetched_pages: fetch_result.pages,
            };

            // Step 3: Analyze with Gemini (streaming)
            emit_progress(&app, "analyzing", "경쟁 페이지를 분석하고 있습니다...", "running");
            match gemini::analyze_references(&app, &api_key, &keyword, &ref_data).await {
                Ok(analysis) => {
                    reference_analysis = Some(analysis);
                    emit_progress(&app, "analyzing", "경쟁 분석 완료", "success");
                }
                Err(e) => {
                    eprintln!("경쟁 페이지 분석 실패 (fallback): {}", e);
                    emit_progress(
                        &app,
                        "analyzing",
                        "분석을 건너뛰고 콘텐츠를 생성합니다...",
                        "error",
                    );
                }
            }
        }
        Ok(_) => {
            eprintln!("Naver 검색 결과 없음 (fallback)");
            emit_progress(&app, "searching", "검색 결과 없음, 계속 진행합니다...", "error");
        }
        Err(e) => {
            eprintln!("Naver 검색 실패 (fallback): {}", e);
            emit_progress(&app, "searching", &format!("검색 실패: {}", e), "error");
        }
    }

    // Step 4: Generate content (streaming)
    emit_progress(&app, "generating", "SEO 콘텐츠를 생성하고 있습니다...", "running");
    let generated = gemini::generate_blog_content_stream(
        &app,
        &api_key,
        &keyword,
        additional_prompt.as_deref(),
        &model_id,
        reference_analysis.as_deref(),
    )
    .await?;

    let content = state
        .db
        .insert_content(&keyword, &generated.title, &generated.body, &model_id)?;

    emit_progress(&app, "generating", "콘텐츠 생성 완료", "success");
    emit_progress(&app, "done", "콘텐츠 생성이 완료되었습니다!", "success");

    Ok(content)
}

#[tauri::command]
fn list_contents(
    state: tauri::State<'_, AppState>,
    page: i64,
    limit: i64,
) -> Result<ContentListResponse, String> {
    state.db.list_contents(page, limit)
}

#[tauri::command]
fn get_content(
    state: tauri::State<'_, AppState>,
    id: i64,
) -> Result<ContentWithFeedbacks, String> {
    state.db.get_content(id)
}

#[tauri::command]
fn add_feedback(
    state: tauri::State<'_, AppState>,
    content_id: i64,
    is_positive: bool,
    comment: Option<String>,
) -> Result<Feedback, String> {
    state.db.add_feedback(content_id, is_positive, comment)
}

#[tauri::command]
fn delete_content(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    state.db.delete_content(id)
}

#[tauri::command]
fn set_api_key(state: tauri::State<'_, AppState>, key: String) -> Result<(), String> {
    let trimmed = key.trim().to_string();
    if trimmed.is_empty() {
        return Err("API 키가 비어있습니다.".to_string());
    }
    state.db.set_setting("api_key", &trimmed)
}

#[tauri::command]
fn get_api_key_status(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(state.db.get_setting("api_key")?.is_some())
}

#[tauri::command]
fn get_api_key_masked(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    match state.db.get_setting("api_key")? {
        Some(key) => {
            let len = key.len();
            if len <= 8 {
                Ok(Some("****".to_string()))
            } else {
                let masked = format!("{}...{} ({}자)", &key[..4], &key[len - 4..], len);
                Ok(Some(masked))
            }
        }
        None => Ok(None),
    }
}

#[tauri::command]
fn get_api_key(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    state.db.get_setting("api_key")
}

// === Debug Commands ===

#[derive(Clone, Serialize)]
struct DebugSearchResult {
    results_count: usize,
    results: Vec<search::SearchResult>,
}

#[tauri::command]
async fn debug_search(keyword: String) -> Result<DebugSearchResult, String> {
    let results = search::search_naver(&keyword, 10).await?;
    Ok(DebugSearchResult {
        results_count: results.len(),
        results,
    })
}

#[derive(Clone, Serialize)]
struct DebugFetchResult {
    fetched_count: usize,
    pages: Vec<search::FetchedPage>,
    errors: Vec<String>,
}

#[tauri::command]
async fn debug_fetch(urls: Vec<String>) -> Result<DebugFetchResult, String> {
    let result = search::fetch_pages(&urls, 3).await;
    Ok(DebugFetchResult {
        fetched_count: result.pages.len(),
        pages: result.pages,
        errors: result.errors,
    })
}

#[tauri::command]
async fn debug_analyze(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    keyword: String,
) -> Result<String, String> {
    let api_key = state
        .db
        .get_setting("api_key")?
        .ok_or_else(|| "API 키가 설정되지 않았습니다.".to_string())?;

    let search_results = search::search_naver(&keyword, 5).await?;
    let urls: Vec<String> = search_results.iter().map(|r| r.url.clone()).collect();
    let fetch_result = search::fetch_pages(&urls, 3).await;

    let ref_data = search::ReferenceData {
        keyword: keyword.clone(),
        search_results,
        fetched_pages: fetch_result.pages,
    };

    gemini::analyze_references(&app, &api_key, &keyword, &ref_data).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .expect("failed to get app data dir");
            let db = Database::new(&app_dir).expect("failed to initialize database");
            app.manage(AppState { db });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            generate_content,
            list_contents,
            get_content,
            add_feedback,
            delete_content,
            set_api_key,
            get_api_key_status,
            get_api_key_masked,
            get_api_key,
            debug_search,
            debug_fetch,
            debug_analyze,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
