use crate::models::GeneratedContent;
use crate::search::ReferenceData;
use futures::StreamExt;
use serde_json::json;
use tauri::Emitter;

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

pub const AVAILABLE_MODELS: &[(&str, &str)] = &[
    ("gemini-2.5-flash", "Gemini 2.5 Flash - 빠르고 경제적 (추천)"),
    ("gemini-2.5-flash-lite", "Gemini 2.5 Flash Lite - 가장 빠름, 최저 비용"),
    ("gemini-2.5-pro", "Gemini 2.5 Pro - 최고 품질, 느림"),
];

fn build_seo_prompt(keyword: &str, promotion_content: Option<&str>, additional_prompt: Option<&str>, include_images: bool, reference_analysis: Option<&str>, feedback_context: Option<&str>) -> String {
    let mut prompt = format!(
        r#"당신은 SEO 전문 블로그 콘텐츠 작성자입니다. 다음 키워드를 기반으로 SEO에 최적화된 블로그 글을 작성해주세요.

키워드: {keyword}"#
    );

    if let Some(promotion) = promotion_content {
        prompt.push_str(&format!(
            r#"

--- 홍보할 서비스/제품 정보 ---
{promotion}
---

중요 지침 (홍보 콘텐츠 작성 규칙):
- 위 서비스/제품을 키워드와 자연스럽게 연결하여 홍보하는 것이 이 글의 핵심 목적입니다
- 글의 전반부에서는 키워드 관련 유익한 정보를 충분히 제공하여 독자의 신뢰를 확보하세요
- 중반부 이후에 위 서비스/제품을 해결책이나 추천으로 자연스럽게 소개하세요
- 노골적인 광고 톤을 피하고, 독자에게 실질적 가치를 제공하는 정보성 글 안에 자연스럽게 녹여내세요
- 서비스/제품의 구체적인 장점이나 특징을 키워드 맥락에 맞게 언급하세요
- 가능하다면 서비스 URL이나 이름을 본문에 1-2회 자연스럽게 포함하세요"#
        ));
    }

    prompt.push_str(&format!(
        r#"

다음 SEO 규칙을 반드시 따라주세요:
1. 제목(H1)에 키워드를 포함하세요
2. 소제목(H2, H3)을 활용해 구조화된 글을 작성하세요
3. 키워드 밀도를 2-3% 수준으로 유지하세요
4. 메타 디스크립션(150-160자)을 포함하세요
5. 도입부에서 키워드를 자연스럽게 사용하세요
6. 최소 1500자 이상의 상세한 콘텐츠를 작성하세요
7. 가독성을 위해 짧은 문단, 리스트, 소제목을 활용하세요
8. 자연스럽고 유익한 톤으로 작성하세요"#
    ));

    if include_images {
        prompt.push_str(r#"

--- 이미지 삽입 지침 ---
본문 중간중간에 적절한 위치에 이미지를 삽입할 곳을 추천해주세요.
다음 형식을 사용하세요: [이미지:이미지 생성을 위한 상세한 프롬프트]

규칙:
- 글 전체에서 2~4개의 이미지를 추천하세요
- 각 이미지 프롬프트는 AI 이미지 생성 도구에서 바로 사용할 수 있도록 구체적으로 작성하세요
- 키워드와 해당 섹션 내용에 맞는 이미지를 추천하세요
- 프롬프트는 한국어로 작성하세요
- 예시: [이미지:깔끔한 사무실에서 노트북으로 디지털 마케팅 데이터를 분석하는 비즈니스맨, 밝은 조명, 모던한 인테리어]
---"#);
    }

    if let Some(analysis) = reference_analysis {
        prompt.push_str(&format!(
            r#"

--- 경쟁 페이지 분석 결과 ---
아래는 이 키워드로 검색했을 때 상위에 노출되는 경쟁 페이지들의 분석 결과입니다.
이 분석을 참고하여 경쟁 페이지보다 더 나은 콘텐츠를 작성하세요:

{analysis}

위 분석을 바탕으로:
- 경쟁 페이지들이 공통으로 다루는 핵심 주제를 빠짐없이 포함하세요
- 경쟁 페이지에서 부족한 부분을 보완하여 차별화하세요
- 더 나은 제목과 구조로 작성하세요
---"#
        ));
    }

    if let Some(feedback) = feedback_context {
        prompt.push_str(&format!(
            r#"

--- 사용자 피드백 반영 ---
{feedback}
위 피드백을 반드시 반영하여 콘텐츠 품질을 개선하세요.
---"#
        ));
    }

    prompt.push_str(&format!(
        r#"

반드시 다음 JSON 형식으로만 응답하세요 (다른 텍스트 없이):
{{
  "title": "블로그 제목",
  "body": "마크다운 형식의 블로그 본문 (메타 디스크립션을 본문 최상단에 <!-- meta: ... --> 형식으로 포함)"
}}"#
    ));

    if let Some(additional) = additional_prompt {
        prompt.push_str(&format!("\n\n추가 지시사항: {additional}"));
    }

    prompt
}

fn format_api_error(status: reqwest::StatusCode, response_text: &str, api_key: &str) -> String {
    let error_reason = serde_json::from_str::<serde_json::Value>(response_text)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(|s| s.to_string()));

    match status.as_u16() {
        429 => "API 할당량이 초과되었습니다. 잠시 후 다시 시도하거나, Google AI Studio에서 유료 플랜으로 업그레이드하세요.".to_string(),
        400 => {
            if let Some(ref reason) = error_reason {
                if reason.contains("API key not valid") {
                    format!("API 키가 유효하지 않습니다. 설정에서 올바른 API 키를 입력해주세요. (키 길이: {}자)", api_key.len())
                } else {
                    format!("요청 오류: {}", reason)
                }
            } else {
                "잘못된 요청입니다.".to_string()
            }
        }
        401 | 403 => "API 키가 유효하지 않습니다. 설정에서 올바른 API 키를 입력해주세요.".to_string(),
        404 => "API 모델을 찾을 수 없습니다. 모델명을 확인해주세요.".to_string(),
        500..=599 => "Google API 서버 오류입니다. 잠시 후 다시 시도해주세요.".to_string(),
        _ => format!("API 오류 ({}): {}", status, response_text),
    }
}

/// SSE 스트림을 읽어서 텍스트를 누적하고, 청크마다 콜백을 호출
async fn read_sse_stream<F>(
    response: reqwest::Response,
    mut on_chunk: F,
) -> Result<String, String>
where
    F: FnMut(&str),
{
    let mut accumulated = String::new();
    let mut stream = response.bytes_stream();
    let mut buffer = String::new();

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result.map_err(|e| format!("스트림 읽기 실패: {}", e))?;
        let chunk_str = String::from_utf8_lossy(&chunk);
        buffer.push_str(&chunk_str);

        while let Some(line_end) = buffer.find('\n') {
            let line = buffer[..line_end].trim_end_matches('\r').to_string();
            buffer = buffer[line_end + 1..].to_string();

            if let Some(data) = line.strip_prefix("data: ") {
                if data.is_empty() {
                    continue;
                }
                if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(data) {
                    if let Some(text) =
                        json_val["candidates"][0]["content"]["parts"][0]["text"].as_str()
                    {
                        accumulated.push_str(text);
                        on_chunk(&accumulated);
                    }
                }
            }
        }
    }

    if accumulated.is_empty() {
        return Err("API 응답이 비어있습니다.".to_string());
    }

    Ok(accumulated)
}

pub async fn analyze_references(
    app: &tauri::AppHandle,
    api_key: &str,
    keyword: &str,
    reference_data: &ReferenceData,
) -> Result<String, String> {
    let mut context = format!("키워드: {}\n\n", keyword);

    context.push_str("## 검색 결과 (상위 페이지)\n");
    for (i, result) in reference_data.search_results.iter().enumerate() {
        context.push_str(&format!(
            "{}. 제목: {}\n   URL: {}\n   스니펫: {}\n\n",
            i + 1,
            result.title,
            result.url,
            result.snippet
        ));
    }

    if !reference_data.fetched_pages.is_empty() {
        context.push_str("\n## 상위 페이지 상세 분석\n");
        for page in &reference_data.fetched_pages {
            context.push_str(&format!("\n### {}\nURL: {}\n", page.title, page.url));
            if !page.headings.is_empty() {
                context.push_str("헤딩 구조:\n");
                for heading in &page.headings {
                    context.push_str(&format!("  - {}\n", heading));
                }
            }
            let body_preview = truncate_utf8(&page.body_text, 1000);
            context.push_str(&format!("본문 미리보기: {}\n", body_preview));
        }
    }

    let prompt = format!(
        r#"당신은 SEO 분석 전문가입니다. 아래는 "{keyword}" 키워드로 검색한 상위 경쟁 페이지 정보입니다.

{context}

다음을 분석해서 한국어로 정리해주세요:
1. **제목 패턴**: 상위 페이지들의 제목에서 발견되는 공통 패턴
2. **헤딩 구조**: 자주 사용되는 소제목(H2/H3) 주제와 구조
3. **반복 키워드**: 본문에서 반복적으로 등장하는 핵심 키워드/주제
4. **콘텐츠 유형**: 리스트형, 가이드형, 비교형 등 콘텐츠 형식
5. **차별화 포인트**: 경쟁 페이지 대비 차별화할 수 있는 영역

간결하게 요약해주세요."#
    );

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-lite:streamGenerateContent?alt=sse&key={}",
        api_key
    );

    let body = json!({
        "contents": [{
            "parts": [{
                "text": prompt
            }]
        }],
        "generationConfig": {
            "temperature": 0.3,
            "maxOutputTokens": 2048
        }
    });

    let client = reqwest::Client::new();
    let response = client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("분석 API 요청 실패: {}", e))?;

    let status = response.status();
    if !status.is_success() {
        let response_text = response
            .text()
            .await
            .map_err(|e| format!("분석 응답 읽기 실패: {}", e))?;
        return Err(format!("분석 API 오류 ({}): {}", status, response_text));
    }

    let app_clone = app.clone();
    let result = read_sse_stream(response, move |accumulated| {
        let _ = app_clone.emit("analysis-chunk", accumulated);
    })
    .await?;

    Ok(result)
}

pub async fn generate_blog_content_stream(
    app: &tauri::AppHandle,
    api_key: &str,
    keyword: &str,
    promotion_content: Option<&str>,
    additional_prompt: Option<&str>,
    include_images: bool,
    model: &str,
    reference_analysis: Option<&str>,
    feedback_context: Option<&str>,
) -> Result<GeneratedContent, String> {
    let valid = AVAILABLE_MODELS.iter().any(|(id, _)| *id == model);
    if !valid {
        return Err(format!("지원하지 않는 모델입니다: {}", model));
    }

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse&key={}",
        model, api_key
    );

    let prompt = build_seo_prompt(keyword, promotion_content, additional_prompt, include_images, reference_analysis, feedback_context);

    let body = json!({
        "contents": [{
            "parts": [{
                "text": prompt
            }]
        }],
        "generationConfig": {
            "temperature": 0.7,
            "topP": 0.9,
            "maxOutputTokens": 8192,
            "responseMimeType": "application/json"
        }
    });

    let client = reqwest::Client::new();
    let response = client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("API 요청 실패: {}", e))?;

    let status = response.status();
    if !status.is_success() {
        let response_text = response
            .text()
            .await
            .map_err(|e| format!("응답 읽기 실패: {}", e))?;
        return Err(format_api_error(status, &response_text, api_key));
    }

    let app_clone = app.clone();
    let accumulated = read_sse_stream(response, move |text| {
        let _ = app_clone.emit("generation-chunk", text);
    })
    .await?;

    let content: GeneratedContent = serde_json::from_str(&accumulated)
        .map_err(|e| format!("콘텐츠 파싱 실패: {}. 원본: {}", e, accumulated))?;

    Ok(content)
}

pub fn default_model() -> &'static str {
    AVAILABLE_MODELS[0].0
}
