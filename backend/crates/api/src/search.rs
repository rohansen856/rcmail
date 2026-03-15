use serde::{Deserialize, Serialize};
use tracing::{info, warn};

/// Elasticsearch query client for the search API.
/// Gracefully degrades — search failures never break mailbox operations.
pub struct SearchClient {
    pub es_url: String,
    client: reqwest::Client,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub mailbox: Option<String>,
    pub has_attachment: Option<bool>,
    pub from: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub results: Vec<SearchHit>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub email_id: i64,
    pub user_id: i64,
    pub mailbox_id: i64,
    pub subject: String,
    pub snippet: String,
    pub from: String,
    pub is_read: bool,
    pub is_starred: bool,
    pub has_attachment: bool,
    pub created_at: String,
}

const ES_INDEX: &str = "emails";

impl SearchClient {
    pub fn new(es_url: &str) -> Self {
        Self {
            es_url: es_url.to_string(),
            client: reqwest::Client::new(),
        }
    }

    /// Execute a search query against Elasticsearch.
    /// Returns an empty result set if ES is unreachable (graceful degradation).
    pub async fn search(
        &self,
        user_id: i64,
        params: &SearchParams,
    ) -> Result<SearchResult, String> {
        let query = build_es_query(user_id, params);
        let limit = params.limit.unwrap_or(25).min(100);
        let offset = params.offset.unwrap_or(0).max(0);

        let url = format!("{}/{ES_INDEX}/_search", self.es_url);

        let body = serde_json::json!({
            "query": query,
            "from": offset,
            "size": limit,
            "sort": [{ "created_at": { "order": "desc" } }],
            "_source": [
                "email_id", "user_id", "mailbox_id", "subject", "snippet",
                "from", "is_read", "is_starred", "has_attachment", "created_at"
            ]
        });

        let resp = self.client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("elasticsearch request failed: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body_text = resp.text().await.unwrap_or_default();
            warn!(status = %status, body = %body_text, "elasticsearch search returned non-success");
            return Err(format!("elasticsearch returned status {status}"));
        }

        let es_resp: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("elasticsearch response parse failed: {e}"))?;

        let total = es_resp["hits"]["total"]["value"]
            .as_i64()
            .unwrap_or(0);

        let hits = es_resp["hits"]["hits"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        let results: Vec<SearchHit> = hits
            .iter()
            .filter_map(|hit| {
                let src = &hit["_source"];
                Some(SearchHit {
                    email_id: src["email_id"].as_i64()?,
                    user_id: src["user_id"].as_i64()?,
                    mailbox_id: src["mailbox_id"].as_i64()?,
                    subject: src["subject"].as_str().unwrap_or("").to_string(),
                    snippet: src["snippet"].as_str().unwrap_or("").to_string(),
                    from: src["from"].as_str().unwrap_or("").to_string(),
                    is_read: src["is_read"].as_bool().unwrap_or(false),
                    is_starred: src["is_starred"].as_bool().unwrap_or(false),
                    has_attachment: src["has_attachment"].as_bool().unwrap_or(false),
                    created_at: src["created_at"].as_str().unwrap_or("").to_string(),
                })
            })
            .collect();

        info!(total, returned = results.len(), "search completed");
        Ok(SearchResult { results, total })
    }
}

/// Build an Elasticsearch bool query scoped to the given user.
pub fn build_es_query(user_id: i64, params: &SearchParams) -> serde_json::Value {
    let mut must = vec![
        // Tenant isolation: always filter by user_id
        serde_json::json!({ "term": { "user_id": user_id } }),
    ];

    // Free-text query across subject, body, from, to, cc
    if let Some(ref q) = params.q {
        if !q.is_empty() {
            must.push(serde_json::json!({
                "multi_match": {
                    "query": q,
                    "fields": ["subject^3", "text_body", "html_body", "from", "to", "cc"],
                    "type": "best_fields",
                    "fuzziness": "AUTO"
                }
            }));
        }
    }

    // Filter: from address (keyword match)
    if let Some(ref from) = params.from {
        if !from.is_empty() {
            must.push(serde_json::json!({
                "term": { "from.keyword": from }
            }));
        }
    }

    // Filter: has_attachment
    if let Some(has_att) = params.has_attachment {
        must.push(serde_json::json!({
            "term": { "has_attachment": has_att }
        }));
    }

    // Filter: mailbox by name (requires a lookup — for simplicity, expect mailbox_id)
    // Future: resolve mailbox name to ID in the route handler
    // For now, mailbox filter is passed as mailbox_id if provided as a number
    if let Some(ref mailbox) = params.mailbox {
        if let Ok(mailbox_id) = mailbox.parse::<i64>() {
            must.push(serde_json::json!({
                "term": { "mailbox_id": mailbox_id }
            }));
        }
    }

    serde_json::json!({
        "bool": {
            "must": must
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_query_always_includes_user_id_filter() {
        let params = SearchParams {
            q: None,
            mailbox: None,
            has_attachment: None,
            from: None,
            limit: None,
            offset: None,
        };

        let query = build_es_query(42, &params);
        let must = query["bool"]["must"].as_array().unwrap();
        assert_eq!(must.len(), 1);
        assert_eq!(must[0]["term"]["user_id"], 42);
    }

    #[test]
    fn build_query_includes_free_text() {
        let params = SearchParams {
            q: Some("hello world".to_string()),
            mailbox: None,
            has_attachment: None,
            from: None,
            limit: None,
            offset: None,
        };

        let query = build_es_query(1, &params);
        let must = query["bool"]["must"].as_array().unwrap();
        assert_eq!(must.len(), 2);
        assert_eq!(must[1]["multi_match"]["query"], "hello world");
    }

    #[test]
    fn build_query_includes_all_filters() {
        let params = SearchParams {
            q: Some("test".to_string()),
            mailbox: Some("5".to_string()),
            has_attachment: Some(true),
            from: Some("alice@example.com".to_string()),
            limit: None,
            offset: None,
        };

        let query = build_es_query(1, &params);
        let must = query["bool"]["must"].as_array().unwrap();
        // user_id + q + from + has_attachment + mailbox = 5 clauses
        assert_eq!(must.len(), 5);
    }
}
