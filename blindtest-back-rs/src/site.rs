//! Serves the exported Next.js site.

use std::path::Path;

use axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::api::error_response;

/// Next exports /host as host.html, so a path that isn't a file is retried with ".html".
pub async fn serve(dir: &Path, method: &Method, uri: &Uri, headers: &HeaderMap) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return error_response(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed");
    }
    let path = uri.path().trim_end_matches('/');
    let candidates = if path.is_empty() {
        vec!["/index.html".to_owned()]
    } else {
        vec![
            path.to_owned(),
            format!("{path}.html"),
            format!("{path}/index.html"),
        ]
    };
    for candidate in &candidates {
        if let Some(response) = file(dir, candidate, method, headers).await {
            return response;
        }
    }
    match file(dir, "/404.html", method, &HeaderMap::new()).await {
        Some(page) => (StatusCode::NOT_FOUND, page).into_response(),
        None => error_response(StatusCode::NOT_FOUND, "Not Found"),
    }
}

/// `ServeDir` takes care of content types, browser caching and refusing paths outside `dir`.
async fn file(dir: &Path, path: &str, method: &Method, headers: &HeaderMap) -> Option<Response> {
    let mut request = Request::new(Body::empty());
    *request.uri_mut() = Uri::builder().path_and_query(path).build().ok()?;
    *request.method_mut() = method.clone();
    *request.headers_mut() = headers.clone();
    let files = ServeDir::new(dir).append_index_html_on_directories(false);
    let response = files.oneshot(request).await.into_response();
    (response.status() != StatusCode::NOT_FOUND).then_some(response)
}
