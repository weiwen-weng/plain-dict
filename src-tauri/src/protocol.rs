use mdictlib::MdxFile;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime};

use crate::error::format_mdict_error;
use crate::library::AppState;
use crate::lookup::resolve_headword;
use crate::render::{
    escape_html, mime_type, redirect_target, resource_candidates, stylesheet_from_header,
    wrap_entry_html, expand_stylesheet,
};

pub fn handle_dict_request<R: Runtime>(
    app: &AppHandle<R>,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    match serve(app, request.uri().path()) {
        Ok(response) => response,
        Err(error) => text_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

fn serve<R: Runtime>(app: &AppHandle<R>, raw_path: &str) -> Result<Response<Vec<u8>>, String> {
    let path = percent_decode(raw_path);
    let trimmed = path.trim_start_matches('/');
    let mut parts = trimmed.splitn(3, '/');
    let dict_id = parts.next().unwrap_or_default();
    let kind = parts.next().unwrap_or_default();
    let rest = parts.next().unwrap_or_default();

    if dict_id.is_empty() || kind.is_empty() {
        return Ok(text_response(StatusCode::NOT_FOUND, "Not found"));
    }

    let state = app.state::<AppState>();
    let library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    let Some(open) = library.dictionary(dict_id) else {
        return Ok(text_response(StatusCode::NOT_FOUND, "Dictionary not found"));
    };

    match kind {
        "entry" => serve_entry(open.mdx.as_ref(), dict_id, rest, open.record.title.as_str()),
        "res" => serve_resource(open, rest),
        _ => Ok(text_response(StatusCode::NOT_FOUND, "Not found")),
    }
}

fn serve_entry(
    mdx: Option<&MdxFile>,
    dict_id: &str,
    encoded_word: &str,
    title: &str,
) -> Result<Response<Vec<u8>>, String> {
    let Some(mdx) = mdx else {
        return Ok(html_response(
            StatusCode::NOT_FOUND,
            &error_page(title, "Dictionary file is missing."),
        ));
    };

    let word = percent_decode(encoded_word);
    let Some(headword) = resolve_headword(mdx, &word)? else {
        return Ok(html_response(
            StatusCode::NOT_FOUND,
            &error_page(title, "No entry for this word."),
        ));
    };

    let mut current = headword;
    let mut body = String::new();
    for _ in 0..crate::render::max_link_hops() {
        let Some(entry) = mdx.lookup(&current).map_err(format_mdict_error)? else {
            break;
        };
        if let Some(target) = redirect_target(entry.text()) {
            current = target;
            continue;
        }
        body = entry.text().to_string();
        break;
    }

    if body.is_empty() {
        return Ok(html_response(
            StatusCode::NOT_FOUND,
            &error_page(title, "No entry for this word."),
        ));
    }

    let rules = stylesheet_from_header(mdx.header().attribute("StyleSheet"));
    let expanded = expand_stylesheet(&body, &rules);
    let html = wrap_entry_html(&expanded, mdx.header().format(), dict_id);
    Ok(html_response(StatusCode::OK, &html))
}

fn serve_resource(
    open: &crate::library::OpenDictionary,
    resource_path: &str,
) -> Result<Response<Vec<u8>>, String> {
    let candidates = resource_candidates(resource_path);
    for mdd in &open.mdds {
        for candidate in &candidates {
            if let Some(resource) = mdd.lookup(candidate).map_err(format_mdict_error)? {
                return Ok(bytes_response(
                    StatusCode::OK,
                    mime_type(candidate),
                    resource.bytes().to_vec(),
                ));
            }
        }
    }
    Ok(text_response(StatusCode::NOT_FOUND, "Resource not found"))
}

fn html_response(status: StatusCode, html: &str) -> Response<Vec<u8>> {
    bytes_response(status, "text/html; charset=utf-8", html.as_bytes().to_vec())
}

fn text_response(status: StatusCode, text: &str) -> Response<Vec<u8>> {
    bytes_response(status, "text/plain; charset=utf-8", text.as_bytes().to_vec())
}

fn bytes_response(status: StatusCode, content_type: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn error_page(title: &str, message: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>body{{font:15px/1.5 'Segoe UI',sans-serif;padding:16px;color:#52606d;}}</style></head><body><strong>{}</strong><p>{}</p></body></html>",
        escape_html(title),
        escape_html(message)
    )
}

fn percent_decode(value: &str) -> String {
    percent_encoding::percent_decode_str(value)
        .decode_utf8_lossy()
        .into_owned()
}
