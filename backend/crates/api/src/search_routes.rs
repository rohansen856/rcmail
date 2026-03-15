use actix_web::{get, web, HttpRequest, HttpResponse, Responder};

use crate::app::AppState;
use crate::auth::{access_user_id, json_error};
use crate::search::{SearchClient, SearchParams};

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(search_emails);
}

/// GET /search?q=&mailbox=&has_attachment=&from=&limit=&offset=
///
/// Performs full-text and filtered search across the user's indexed emails.
/// Gracefully degrades if Elasticsearch is unavailable — returns an error
/// message rather than crashing.
#[get("/search")]
async fn search_emails(
    state: web::Data<AppState>,
    query: web::Query<SearchParams>,
    request: HttpRequest,
) -> impl Responder {
    let user_id = match access_user_id(&state, &request) {
        Ok(id) => id,
        Err(resp) => return resp,
    };

    let client = SearchClient::new(&state.config.elasticsearch_url);

    match client.search(user_id, &query.into_inner()).await {
        Ok(result) => HttpResponse::Ok().json(result),
        Err(e) => {
            // Graceful degradation: search is unavailable, mailbox ops continue
            json_error(
                HttpResponse::ServiceUnavailable(),
                &format!("Search is temporarily unavailable: {e}"),
            )
        }
    }
}
