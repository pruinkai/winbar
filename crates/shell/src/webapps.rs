//! Omarchy-style Web App Creator: turns any URL into a standalone chromeless `--app=` Start menu shortcut,
//! with automatic favicon extraction from HTML `<link rel="icon">`, `data:` URIs, raster/SVG files, and local/HTTPS origins.
use crate::jobs::{self, Link, Msg};
use winbar_core::config::WebApp;
use winbar_platform::image::{self, Pixels};
use winbar_platform::{apps, util, web};
use std::path::{Path, PathBuf};

pub fn links_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs\Winbar Web Apps")
}

pub fn icons_dir() -> PathBuf {
    util::data_dir().join("webapps")
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '-' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "Web App".into()
    } else {
        trimmed.to_string()
    }
}

pub fn link_path(name: &str) -> PathBuf {
    links_dir().join(format!("{}.lnk", sanitize_filename(name)))
}

/// Smooth's web apps are Winbar's from now on: their shortcuts in Start go where Winbar looks, and their icons to
/// where the data went. Once, while the old folder is there and the new one is not.
pub fn bring_along() {
    let new = links_dir();
    let old = new.with_file_name(format!("{} Web Apps", winbar_core::FORMER));
    if !old.is_dir() || new.exists() || std::fs::rename(&old, &new).is_err() {
        return;
    }
    let now = util::data_dir();
    let was = now.with_file_name(winbar_core::FORMER);
    // Only once the data is there too; else the icons would be looked for where they are not.
    if !now.join("webapps").is_dir() {
        return;
    }
    let links = std::fs::read_dir(&new).map(|l| l.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "lnk")).collect::<Vec<_>>()).unwrap_or_default();
    for link in links {
        let _ = apps::move_icon(&link, &was, &now);
    }
}

/// Extract `scheme://host[:port]` preserving exact scheme and port.
pub fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }
    Some(format!("{}://{}", scheme.to_ascii_lowercase(), authority))
}

/// Whether `host` is a local, loopback, or private-LAN host that external favicon services cannot reach.
pub fn is_local_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if h.is_empty()
        || h == "localhost"
        || h == "::1"
        || h == "0.0.0.0"
        || h.ends_with(".local")
        || h.ends_with(".localhost")
        || !h.contains('.')
    {
        return true;
    }
    let parts: Vec<u8> = h.split('.').filter_map(|p| p.parse::<u8>().ok()).collect();
    if parts.len() == 4 {
        let [a, b, ..] = [parts[0], parts[1]];
        return a == 127
            || a == 10
            || (a == 192 && b == 168)
            || (a == 172 && (16..=31).contains(&b))
            || (a == 100 && (64..=127).contains(&b));
    }
    false
}

/// Resolve an icon `href` relative to `base_url`, preserving scheme and port.
pub fn resolve_url(base_url: &str, href: &str) -> Option<String> {
    let h = href.trim();
    if h.is_empty() || h.starts_with('#') || h.to_ascii_lowercase().starts_with("javascript:") {
        return None;
    }
    let low = h.to_ascii_lowercase();
    if low.starts_with("data:") || low.starts_with("http://") || low.starts_with("https://") {
        return Some(h.to_string());
    }
    let scheme = base_url.split_once("://")?.0.to_ascii_lowercase();
    if h.starts_with("//") {
        return Some(format!("{scheme}:{h}"));
    }
    let orig = origin(base_url)?;
    if h.starts_with('/') {
        return Some(format!("{orig}{h}"));
    }
    let without_query = base_url.split(['?', '#']).next().unwrap_or(base_url);
    let after_orig = &without_query[orig.len()..];
    let dir = match after_orig.rfind('/') {
        Some(idx) => &after_orig[..=idx],
        None => "/",
    };
    Some(format!("{orig}{dir}{h}"))
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let target = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'<' || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            break;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'>' && bytes[i] != b'/' {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let key = &bytes[start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vs = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let slice = &tag[vs..i];
                if i < bytes.len() {
                    i += 1;
                }
                Some(slice)
            } else {
                let vs = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                Some(&tag[vs..i])
            }
        } else {
            None
        };
        if key.eq_ignore_ascii_case(target) {
            return val.map(|s| s.replace("&amp;", "&"));
        }
    }
    None
}

fn parse_icon_size(sizes: Option<&str>) -> u32 {
    let Some(s) = sizes else { return 0 };
    s.split_whitespace()
        .filter_map(|tok| tok.split(['x', 'X']).next()?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
}

/// Extract favicon URLs from an HTML document, ranked with crisp raster icons first and SVGs as fallback.
pub fn extract_favicon_urls(base_url: &str, html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut ranked: Vec<(i32, usize, String)> = Vec::new();
    let mut pos = 0usize;
    let mut idx = 0usize;
    while let Some(rel_pos) = lower[pos..].find("<link") {
        let start = pos + rel_pos;
        let after_name = start + 5;
        if after_name < html.len() && !html.as_bytes()[after_name].is_ascii_whitespace() && html.as_bytes()[after_name] != b'/' {
            pos = after_name;
            continue;
        }
        let Some(end_rel) = html[start..].find('>') else { break };
        let tag = &html[start..=start + end_rel];
        pos = start + end_rel + 1;

        let Some(rel) = attr_value(tag, "rel") else { continue };
        let rel_low = rel.to_ascii_lowercase();
        let is_icon = rel_low.split_whitespace().any(|tok| matches!(tok, "icon" | "apple-touch-icon" | "apple-touch-icon-precomposed" | "mask-icon"))
            || rel_low.contains("shortcut icon");
        if !is_icon {
            continue;
        }
        let Some(href) = attr_value(tag, "href") else { continue };
        let Some(resolved) = resolve_url(base_url, &href) else { continue };
        let mime = attr_value(tag, "type").unwrap_or_default().to_ascii_lowercase();
        let res_low = resolved.to_ascii_lowercase();
        let path_part = res_low.split(['?', '#']).next().unwrap_or(&res_low);
        let is_svg = mime.contains("svg") || path_part.ends_with(".svg") || res_low.starts_with("data:image/svg+xml");
        let size = parse_icon_size(attr_value(tag, "sizes").as_deref());

        let mut score = if is_svg { 10 } else { 100 };
        if rel_low.contains("apple-touch-icon") {
            score += 40;
        } else if path_part.ends_with(".png") || mime.contains("png") {
            score += 30;
        } else if path_part.ends_with(".webp") || mime.contains("webp") {
            score += 25;
        } else if path_part.ends_with(".ico") || mime.contains("icon") {
            score += 20;
        }
        if size >= 64 {
            score += 15;
        } else if size >= 32 {
            score += 8;
        }
        ranked.push((score, idx, resolved));
        idx += 1;
    }
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out = Vec::new();
    for (_, _, url) in ranked {
        if !out.contains(&url) {
            out.push(url);
        }
    }
    out
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | val as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = ((bytes[i + 1] as char).to_digit(16), (bytes[i + 2] as char).to_digit(16)) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn decode_data_uri(uri: &str) -> Option<(Vec<u8>, bool)> {
    let rest = uri.strip_prefix("data:").or_else(|| uri.get(5..).filter(|_| uri[..5].eq_ignore_ascii_case("data:")))?;
    let (meta, payload) = rest.split_once(',')?;
    let meta_low = meta.to_ascii_lowercase();
    let is_svg = meta_low.contains("image/svg+xml");
    let bytes = if meta_low.contains(";base64") { decode_base64(payload)? } else { percent_decode(payload) };
    (!bytes.is_empty()).then_some((bytes, is_svg))
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let Ok(s) = std::str::from_utf8(head) else { return false };
    s.to_ascii_lowercase().contains("<svg")
}

/// Wrap PNG bytes in a valid single-image Windows ICO container.
pub fn encode_png_as_ico(png: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(22 + png.len());
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    out.extend_from_slice(&1u16.to_le_bytes()); // count = 1
    out.push(if w >= 256 { 0 } else { w as u8 });
    out.push(if h >= 256 { 0 } else { h as u8 });
    out.push(0); // color count
    out.push(0); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bit count
    out.extend_from_slice(&(png.len() as u32).to_le_bytes()); // bytes in res
    out.extend_from_slice(&22u32.to_le_bytes()); // image offset
    out.extend_from_slice(png);
    out
}

/// Save decoded/rasterized icon pixels as a `.ico` file and update the web app's Start menu `.lnk`.
pub fn save_ico_pixels(app: &WebApp, px: &Pixels, browser_pref: Option<&str>) -> Option<String> {
    let ico_dir = icons_dir();
    let dir = links_dir();
    std::fs::create_dir_all(&ico_dir).ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    let png_bytes = image::png(px).ok()?;
    let ico_bytes = encode_png_as_ico(&png_bytes, px.w, px.h);
    let slug = WebApp::slug(&app.name);
    let ico_path = ico_dir.join(format!("{slug}.ico"));
    std::fs::write(&ico_path, ico_bytes).ok()?;
    if let Some(browser) = apps::chromium_browser_exe(browser_pref) {
        let lnk = link_path(&app.name);
        let args = format!("--app=\"{}\"", app.url);
        let about = format!("Web app: {}", app.url);
        let _ = apps::write_link_icon(&lnk, &browser, &args, &about, Some(&ico_path));
    }
    Some(ico_path.to_string_lossy().into_owned())
}

pub fn fetch_icon_async(name: String, url: String, browser: String, link: &Link) {
    let lnk = link_path(&name);
    let ico_dir = icons_dir();
    let args = format!("--app=\"{url}\"");
    let about = format!("Web app: {url}");
    let slug = WebApp::slug(&name);
    let host = WebApp::host(&url);
    let link = link.clone();

    util::thread("webapp-icon", move || {
        let mut candidates: Vec<String> = Vec::new();
        if let Ok(html_bytes) = web::fetch_any(&url, 512 * 1024) {
            let html = String::from_utf8_lossy(&html_bytes);
            candidates.extend(extract_favicon_urls(&url, &html));
        }
        if let Some(orig) = origin(&url) {
            for suffix in ["/apple-touch-icon.png", "/favicon.png", "/favicon.ico", "/favicon.svg"] {
                let u = format!("{orig}{suffix}");
                if !candidates.contains(&u) {
                    candidates.push(u);
                }
            }
        }
        if !is_local_host(&host) {
            for u in [
                format!("https://www.google.com/s2/favicons?domain={host}&sz=128"),
                format!("https://icons.duckduckgo.com/ip3/{host}.ico"),
            ] {
                if !candidates.contains(&u) {
                    candidates.push(u);
                }
            }
        }

        let mut first_svg: Option<Vec<u8>> = None;
        for cand in candidates {
            let (bytes, hinted_svg) = if cand.len() >= 5 && cand[..5].eq_ignore_ascii_case("data:") {
                let Some(d) = decode_data_uri(&cand) else { continue };
                d
            } else {
                let Ok(b) = web::fetch_any(&cand, 512 * 1024) else { continue };
                (b, false)
            };
            if !hinted_svg {
                if let Ok(px) = image::decode(&bytes, 128) {
                    if px.w >= 8 && px.h >= 8 {
                        if let Ok(png_bytes) = image::png(&px) {
                            let ico_bytes = encode_png_as_ico(&png_bytes, px.w, px.h);
                            let _ = std::fs::create_dir_all(&ico_dir);
                            let ico_path = ico_dir.join(format!("{slug}.ico"));
                            if std::fs::write(&ico_path, ico_bytes).is_ok() {
                                let _ = apps::write_link_icon(&lnk, &browser, &args, &about, Some(&ico_path));
                                link.send(Msg::WebAppIcon(name.clone(), ico_path.to_string_lossy().into_owned()));
                                return;
                            }
                        }
                    }
                }
            }
            if first_svg.is_none() && (hinted_svg || looks_like_svg(&bytes)) {
                first_svg = Some(bytes);
            }
        }

        if let Some(svg) = first_svg {
            link.send(Msg::WebAppSvg(name, svg));
        }
    });
}

pub fn create(name: &str, url: &str, browser_pref: Option<&str>, link: &Link) -> Result<WebApp, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter an app name".into());
    }
    let normalized = WebApp::normalize_url(url).ok_or_else(|| "Enter a valid http(s) URL".to_string())?;
    let browser = apps::chromium_browser_exe(browser_pref).ok_or_else(|| "No Chromium browser found (Edge, Chrome, Brave, or Vivaldi)".to_string())?;
    let dir = links_dir();
    let ico_dir = icons_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&ico_dir).map_err(|e| e.to_string())?;

    let lnk = link_path(name);
    let args = format!("--app=\"{normalized}\"");
    let about = format!("Web app: {normalized}");
    apps::write_link_icon(&lnk, &browser, &args, &about, None).map_err(|e| e.message())?;

    fetch_icon_async(name.to_string(), normalized.clone(), browser, link);

    Ok(WebApp { name: name.to_string(), url: normalized, icon: String::new() })
}

pub fn refresh_icon(app: &WebApp, browser_pref: Option<&str>, link: &Link) {
    let Some(browser) = apps::chromium_browser_exe(browser_pref) else { return };
    fetch_icon_async(app.name.clone(), app.url.clone(), browser, link);
}

pub fn launch(app: &WebApp, browser_pref: Option<&str>) -> bool {
    if let Some(browser) = apps::chromium_browser_exe(browser_pref) {
        if util::run(&browser, &format!("--app=\"{}\"", app.url), false) {
            return true;
        }
    }
    util::open(&app.url)
}

pub fn remove(app: &WebApp) {
    let _ = std::fs::remove_file(link_path(&app.name));
    if !app.icon.is_empty() {
        let p = Path::new(&app.icon);
        if p.is_file() {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn refresh_apps(link: &Link) {
    jobs::apps(link, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_header_wraps_png_correctly() {
        let fake = b"\x89PNG\r\n\x1a\nfake";
        let ico = encode_png_as_ico(fake, 64, 64);
        assert_eq!(ico.len(), 22 + fake.len());
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 64);
        assert_eq!(ico[7], 64);
        assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()), fake.len() as u32);
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 22);
        assert_eq!(&ico[22..], fake);

        let large = encode_png_as_ico(fake, 256, 256);
        assert_eq!(large[6], 0);
        assert_eq!(large[7], 0);
    }

    #[test]
    fn sanitize_filename_strips_invalid_chars() {
        assert_eq!(sanitize_filename("Chat: GPT / Web*"), "Chat- GPT - Web-");
        assert_eq!(sanitize_filename("  ...  "), "Web App");
    }

    #[test]
    fn origin_and_local_host_detection() {
        assert_eq!(origin("http://127.0.0.1:4780/app/index.html"), Some("http://127.0.0.1:4780".into()));
        assert_eq!(origin("https://music.youtube.com/library"), Some("https://music.youtube.com".into()));
        assert!(is_local_host("127.0.0.1"));
        assert!(is_local_host("localhost"));
        assert!(is_local_host("192.168.1.10"));
        assert!(is_local_host("100.88.1.2"));
        assert!(!is_local_host("github.com"));
        assert!(!is_local_host("music.youtube.com"));
    }

    #[test]
    fn resolve_and_extract_favicons_prioritize_raster_before_svg() {
        let html = r#"
            <html><head>
                <link rel="icon" type="image/svg+xml" href="/vite.svg" />
                <link href="icons/app-32.png" rel="icon" sizes="32x32" type="image/png">
                <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">
                <link rel="stylesheet" href="/style.css">
            </head></html>
        "#;
        let urls = extract_favicon_urls("http://127.0.0.1:4780/sub/page", html);
        assert_eq!(
            urls,
            vec![
                "http://127.0.0.1:4780/apple-touch-icon.png",
                "http://127.0.0.1:4780/sub/icons/app-32.png",
                "http://127.0.0.1:4780/vite.svg",
            ]
        );
    }

    #[test]
    fn decodes_base64_and_svg_data_uris() {
        let (bytes, svg) = decode_data_uri("data:image/png;base64,iVBORw==").unwrap();
        assert!(!svg);
        assert_eq!(bytes, vec![0x89, 0x50, 0x4e, 0x47]);

        let (svg_bytes, is_svg) = decode_data_uri("data:image/svg+xml,%3Csvg%3E%3C/svg%3E").unwrap();
        assert!(is_svg);
        assert_eq!(svg_bytes, b"<svg></svg>");
    }
}
