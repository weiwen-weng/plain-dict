use std::collections::HashMap;

const LINK_PREFIX: &str = "@@@LINK=";
const MAX_LINK_HOPS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleRule {
    pub open: String,
    pub close: String,
}

pub fn stylesheet_from_header(raw: Option<&str>) -> HashMap<String, StyleRule> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return HashMap::new();
    };

    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut rules = HashMap::new();
    let mut index = 0;

    while index < lines.len() {
        let id = lines[index].trim().trim_matches('`');
        if id.is_empty() {
            index += 1;
            continue;
        }
        if index + 2 >= lines.len() {
            break;
        }
        rules.insert(
            id.to_string(),
            StyleRule {
                open: lines[index + 1].to_string(),
                close: lines[index + 2].to_string(),
            },
        );
        index += 3;
    }

    rules
}

pub fn expand_stylesheet(text: &str, rules: &HashMap<String, StyleRule>) -> String {
    if rules.is_empty() || !text.contains('`') {
        return text.to_string();
    }

    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    let mut open_markers: HashMap<String, bool> = HashMap::new();

    while let Some(start) = rest.find('`') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('`') {
            let id = &after[..end];
            if let Some(rule) = rules.get(id) {
                let open = open_markers.entry(id.to_string()).or_insert(true);
                if *open {
                    output.push_str(&rule.open);
                } else {
                    output.push_str(&rule.close);
                }
                *open = !*open;
                rest = &after[end + 1..];
                continue;
            }
        }
        output.push('`');
        rest = after;
    }

    output.push_str(rest);
    output
}

pub fn redirect_target(text: &str) -> Option<String> {
    let trimmed = text.trim();
    trimmed
        .strip_prefix(LINK_PREFIX)
        .map(|target| target.trim().trim_end_matches('\0').trim().to_string())
        .filter(|target| !target.is_empty())
}

pub fn max_link_hops() -> usize {
    MAX_LINK_HOPS
}

pub fn wrap_entry_html(body: &str, format: Option<&str>, dict_id: &str) -> String {
    let is_text = format
        .map(|value| value.eq_ignore_ascii_case("text"))
        .unwrap_or(false);
    let rewritten = rewrite_resource_urls(body, dict_id);
    let content = if is_text {
        format!("<pre class=\"plain-dict-text\">{}</pre>", escape_html(&rewritten))
    } else {
        rewritten
    };

    let looks_complete = {
        let lower = content.to_ascii_lowercase();
        lower.contains("<html") || lower.contains("<!doctype")
    };

    let injected = inject_bridge(&content);
    if looks_complete {
        return injected;
    }

    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>{}</style></head><body>{}</body></html>",
        default_entry_css(),
        injected
    )
}

pub fn rewrite_resource_urls(html: &str, dict_id: &str) -> String {
    let mut output = rewrite_quoted_attributes(html, dict_id);
    output = rewrite_sound_scheme(&output, dict_id);
    output
}

pub fn resource_candidates(path: &str) -> Vec<String> {
    let decoded = percent_decode(path);
    let trimmed = decoded.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return Vec::new();
    }

    let slash = trimmed.replace('\\', "/");
    let backslash = slash.replace('/', "\\");
    let mut candidates = Vec::new();
    push_unique(&mut candidates, format!("\\{backslash}"));
    push_unique(&mut candidates, backslash.clone());
    push_unique(&mut candidates, format!("/{slash}"));
    push_unique(&mut candidates, slash.clone());
    push_unique(&mut candidates, trimmed.to_string());
    candidates
}

pub fn mime_type(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".mp3") {
        "audio/mpeg"
    } else if lower.ends_with(".wav") {
        "audio/wav"
    } else if lower.ends_with(".ogg") {
        "audio/ogg"
    } else if lower.ends_with(".spx") {
        "audio/speex"
    } else if lower.ends_with(".ttf") {
        "font/ttf"
    } else if lower.ends_with(".otf") {
        "font/otf"
    } else if lower.ends_with(".woff") {
        "font/woff"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn default_entry_css() -> &'static str {
    "html,body{margin:0;padding:12px 16px;font:15px/1.55 'Segoe UI',sans-serif;color:#1f2933;background:#fff;}img{max-width:100%;height:auto;}a{color:#0f6cbd;}pre.plain-dict-text{white-space:pre-wrap;font:inherit;}"
}

fn inject_bridge(html: &str) -> String {
    let script = r#"<script>
(function () {
  function lookup(word) {
    if (!word) return;
    parent.postMessage({ type: "plain-dict-lookup", word: word }, "*");
  }
  function play(url) {
    try { new Audio(url).play(); } catch (err) {}
  }
  document.addEventListener("click", function (event) {
    var node = event.target;
    while (node && node.tagName !== "A") node = node.parentElement;
    if (!node) return;
    var href = node.getAttribute("href") || "";
    if (!href) return;
    var lower = href.toLowerCase();
    if (lower.indexOf("entry://") === 0 || lower.indexOf("bword://") === 0) {
      event.preventDefault();
      lookup(decodeURIComponent(href.replace(/^[^:]+:\/\//, "")));
      return;
    }
    if (lower.indexOf("sound://") === 0 || /\.(mp3|wav|ogg|spx)(\?|$)/i.test(href)) {
      event.preventDefault();
      play(node.href);
    }
  }, true);
})();
</script>"#;

    let lower = html.to_ascii_lowercase();
    if let Some(index) = lower.rfind("</body>") {
        let mut output = String::with_capacity(html.len() + script.len());
        output.push_str(&html[..index]);
        output.push_str(script);
        output.push_str(&html[index..]);
        output
    } else {
        format!("{html}{script}")
    }
}

fn rewrite_quoted_attributes(html: &str, dict_id: &str) -> String {
    let mut output = String::with_capacity(html.len());
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0;

    while cursor < html.len() {
        let rest_lower = &lower[cursor..];
        let src_at = rest_lower.find("src=");
        let href_at = rest_lower.find("href=");
        let next = match (src_at, href_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        let Some(rel) = next else {
            output.push_str(&html[cursor..]);
            break;
        };

        let abs = cursor + rel;
        output.push_str(&html[cursor..abs]);
        let attr_len = if lower[abs..].starts_with("src=") { 4 } else { 5 };
        output.push_str(&html[abs..abs + attr_len]);
        let value_start = abs + attr_len;
        let Some((quote, raw, consumed)) = read_attr_value(&html[value_start..]) else {
            cursor = value_start;
            continue;
        };
        let rewritten = rewrite_one_url(raw, dict_id);
        if let Some(quote) = quote {
            output.push(quote);
            output.push_str(&rewritten);
            output.push(quote);
        } else {
            output.push_str(&rewritten);
        }
        cursor = value_start + consumed;
    }

    output
}

fn read_attr_value(input: &str) -> Option<(Option<char>, &str, usize)> {
    let mut chars = input.char_indices();
    let (_, first) = chars.next()?;
    if first == '"' || first == '\'' {
        if let Some(end) = input[1..].find(first) {
            return Some((Some(first), &input[1..1 + end], 1 + end + 1));
        }
        return None;
    }

    let end = input
        .find(|ch: char| ch.is_whitespace() || ch == '>')
        .unwrap_or(input.len());
    Some((None, &input[..end], end))
}

fn rewrite_sound_scheme(html: &str, dict_id: &str) -> String {
    html.replace("sound://", &format!("/{dict_id}/res/"))
        .replace("SOUND://", &format!("/{dict_id}/res/"))
}

fn rewrite_one_url(raw: &str, dict_id: &str) -> String {
    let value = raw.trim();
    if value.is_empty() || value.starts_with('#') {
        return raw.to_string();
    }

    let lower = value.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("data:")
        || lower.starts_with("mailto:")
        || lower.starts_with("javascript:")
        || lower.starts_with("entry://")
        || lower.starts_with("bword://")
        || lower.starts_with("/" )
    {
        if lower.starts_with('/') && !lower.starts_with(&format!("/{dict_id}/")) {
            return resource_url(dict_id, value);
        }
        return raw.to_string();
    }

    if lower.starts_with("sound://") {
        return resource_url(dict_id, &value[8..]);
    }

    if lower.starts_with("file://") {
        let path = value.trim_start_matches("file://").trim_start_matches('/');
        return resource_url(dict_id, path);
    }

    if looks_like_resource(value) {
        return resource_url(dict_id, value);
    }

    raw.to_string()
}

fn looks_like_resource(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains('.')
        || lower.contains('/')
        || lower.contains('\\')
        || lower.starts_with("sound:")
}

fn resource_url(dict_id: &str, path: &str) -> String {
    let cleaned = path
        .trim()
        .trim_start_matches("sound://")
        .trim_start_matches('/')
        .replace('\\', "/");
    format!("/{dict_id}/res/{}", encode_path(&cleaned))
}

const PATH_SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

fn encode_path(path: &str) -> String {
    path.split('/')
        .map(|segment| percent_encoding::utf8_percent_encode(segment, PATH_SEGMENT).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

fn percent_decode(value: &str) -> String {
    percent_encoding::percent_decode_str(value)
        .decode_utf8_lossy()
        .into_owned()
}

fn push_unique(items: &mut Vec<String>, value: String) {
    if !items.iter().any(|item| item == &value) {
        items.push(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_stylesheet_markers() {
        let rules = stylesheet_from_header(Some("1\r\n<i>\r\n</i>\r\n2\r\n<b>\r\n</b>"));
        let expanded = expand_stylesheet("`1`hello`1` `2`world`2`", &rules);
        assert_eq!(expanded, "<i>hello</i> <b>world</b>");
    }

    #[test]
    fn reads_link_redirects() {
        assert_eq!(
            redirect_target("@@@LINK=colour\r\n").as_deref(),
            Some("colour")
        );
        assert_eq!(redirect_target("<div>colour</div>"), None);
    }

    #[test]
    fn rewrites_relative_and_sound_urls() {
        let html = r#"<img src="pic/a.png"><a href="sound://uk/a.mp3">play</a><a href="entry://hello">hello</a>"#;
        let rewritten = rewrite_resource_urls(html, "dict-1");
        assert!(rewritten.contains("/dict-1/res/pic/a.png"));
        assert!(rewritten.contains("/dict-1/res/uk/a.mp3"));
        assert!(rewritten.contains("entry://hello"));
    }

    #[test]
    fn builds_mdd_key_candidates() {
        let keys = resource_candidates("pic/a.png");
        assert!(keys.contains(&"\\pic\\a.png".to_string()));
        assert!(keys.contains(&"/pic/a.png".to_string()));
    }
}
