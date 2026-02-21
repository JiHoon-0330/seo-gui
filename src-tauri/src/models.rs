use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Content {
    pub id: i64,
    pub keyword: String,
    pub promotion: Option<String>,
    pub title: String,
    pub body: String,
    pub model: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Feedback {
    pub id: i64,
    pub content_id: i64,
    pub is_positive: bool,
    pub comment: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ContentWithFeedbacks {
    #[serde(flatten)]
    pub content: Content,
    pub feedbacks: Vec<Feedback>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ContentListResponse {
    pub contents: Vec<Content>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GeneratedContent {
    pub title: String,
    pub body: String,
}
