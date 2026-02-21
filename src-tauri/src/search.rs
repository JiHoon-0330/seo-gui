use scraper::{Html, Selector};
use std::time::Duration;

/// UTF-8 안전하게 문자열을 max_bytes 이하로 자름
fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FetchedPage {
    pub url: String,
    pub title: String,
    pub headings: Vec<String>,
    pub body_text: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ReferenceData {
    pub keyword: String,
    pub search_results: Vec<SearchResult>,
    pub fetched_pages: Vec<FetchedPage>,
}

fn build_search_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("HTTP 클라이언트 생성 실패: {}", e))
}

fn build_fetch_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .danger_accept_invalid_certs(true)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| format!("HTTP 클라이언트 생성 실패: {}", e))
}

pub async fn search_naver(keyword: &str, max_results: usize) -> Result<Vec<SearchResult>, String> {
    let client = build_search_client()?;
    let query = urlencoding::encode(keyword);
    // 모바일 블로그 검색 (SSR로 결과 포함됨)
    let url = format!("https://m.search.naver.com/search.naver?query={}&where=blog", query);

    let response = client
        .get(&url)
        .header("Accept-Language", "ko-KR,ko;q=0.9")
        .send()
        .await
        .map_err(|e| format!("Naver 검색 요청 실패: {}", e))?;

    let html = response
        .text()
        .await
        .map_err(|e| format!("Naver 응답 읽기 실패: {}", e))?;

    let document = Html::parse_document(&html);
    let link_selector = Selector::parse("a[href]").unwrap();

    // 1단계: 블로그 포스트 URL 수집 (중복 제거)
    let mut seen_urls = std::collections::HashSet::new();
    let mut blog_urls: Vec<String> = Vec::new();

    for el in document.select(&link_selector) {
        if let Some(href) = el.value().attr("href") {
            if href.contains("blog.naver.com/") {
                // 포스트 ID가 있는 URL만 (프로필 링크 제외)
                let is_post = href.split('/').last().map_or(false, |s| s.chars().all(|c| c.is_ascii_digit()) && s.len() > 5);
                if is_post {
                    // m.blog → blog 통일
                    let normalized = href.replace("://m.blog.naver.com/", "://blog.naver.com/");
                    if seen_urls.insert(normalized.clone()) {
                        blog_urls.push(normalized);
                    }
                }
            }
        }
    }

    // 2단계: 각 URL에 대해 제목/스니펫 추출 (해당 URL을 가진 <a> 태그의 텍스트)
    let mut results = Vec::new();

    for blog_url in &blog_urls {
        if results.len() >= max_results {
            break;
        }

        // 모바일 URL 형태로도 검색
        let mobile_url = blog_url.replace("://blog.naver.com/", "://m.blog.naver.com/");
        let mut title = String::new();
        let mut snippet = String::new();

        for el in document.select(&link_selector) {
            let href = el.value().attr("href").unwrap_or_default();
            if href != mobile_url && href != *blog_url {
                continue;
            }

            let text: String = el.text().collect::<Vec<_>>().join(" ");
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");

            if text.len() < 5 {
                continue;
            }

            if title.is_empty() {
                title = text;
            } else if snippet.is_empty() && text != title {
                snippet = text;
                break;
            }
        }

        if !title.is_empty() {
            results.push(SearchResult {
                title,
                url: blog_url.clone(),
                snippet,
            });
        }
    }

    Ok(results)
}

async fn fetch_page(client: &reqwest::Client, url: &str) -> Result<FetchedPage, String> {
    let response = client
        .get(url)
        .header("Accept-Language", "ko-KR,ko;q=0.9")
        .send()
        .await
        .map_err(|e| format!("페이지 fetch 실패 ({}): {}", url, e))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {} ({})", status, url));
    }

    let mut html = response
        .text()
        .await
        .map_err(|e| format!("페이지 읽기 실패 ({}): {}", url, e))?;

    // 네이버 블로그 iframe 대응: mainFrame src를 추출하여 실제 본문을 다시 fetch
    if url.contains("blog.naver.com") {
        let real_url = {
            let doc = Html::parse_document(&html);
            let iframe_sel = Selector::parse("iframe#mainFrame").unwrap();
            doc.select(&iframe_sel).next().and_then(|iframe| {
                iframe.value().attr("src").map(|src| {
                    if src.starts_with("http") {
                        src.to_string()
                    } else {
                        format!("https://blog.naver.com{}", src)
                    }
                })
            })
        };
        if let Some(real_url) = real_url {
            let inner_resp = client
                .get(&real_url)
                .header("Accept-Language", "ko-KR,ko;q=0.9")
                .send()
                .await
                .map_err(|e| format!("블로그 본문 fetch 실패 ({}): {}", real_url, e))?;
            if inner_resp.status().is_success() {
                html = inner_resp
                    .text()
                    .await
                    .map_err(|e| format!("블로그 본문 읽기 실패: {}", e))?;
            }
        }
    }

    let document = Html::parse_document(&html);

    // Extract title
    let title_selector = Selector::parse("title").unwrap();
    let title = document
        .select(&title_selector)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    // Extract headings (H1, H2, H3)
    let mut headings = Vec::new();
    for tag in &["h1", "h2", "h3"] {
        let sel = Selector::parse(tag).unwrap();
        for el in document.select(&sel) {
            let text = el.text().collect::<String>().trim().to_string();
            if !text.is_empty() {
                headings.push(format!("{}: {}", tag.to_uppercase(), text));
            }
        }
    }

    // Extract body text
    let body_selector = Selector::parse("body").unwrap();
    let body_text = document
        .select(&body_selector)
        .next()
        .map(|el| {
            let text = el.text().collect::<Vec<_>>().join(" ");
            // Clean up whitespace
            let cleaned: String = text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            // Limit to ~3000 bytes (UTF-8 safe)
            truncate_utf8(&cleaned, 3000).to_string()
        })
        .unwrap_or_default();

    Ok(FetchedPage {
        url: url.to_string(),
        title,
        headings,
        body_text,
    })
}

pub struct FetchPagesResult {
    pub pages: Vec<FetchedPage>,
    pub errors: Vec<String>,
}

pub async fn fetch_pages(urls: &[String], max_pages: usize) -> FetchPagesResult {
    let client = match build_fetch_client() {
        Ok(c) => c,
        Err(e) => return FetchPagesResult { pages: Vec::new(), errors: vec![e] },
    };

    let mut pages = Vec::new();
    let mut errors = Vec::new();
    let limit = urls.len().min(max_pages);

    for url in &urls[..limit] {
        match fetch_page(&client, url).await {
            Ok(page) => pages.push(page),
            Err(e) => {
                eprintln!("페이지 fetch 스킵: {}", e);
                errors.push(e);
            }
        }
        // 1000ms delay between requests (크롤링 예의)
        tokio::time::sleep(Duration::from_millis(1000)).await;
    }

    FetchPagesResult { pages, errors }
}
