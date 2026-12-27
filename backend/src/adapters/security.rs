use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use reqwest::redirect::Policy;
use url::Url;

use crate::domain::error::DomainError;

const ALLOWED_TARGET_LANGS: &[&str] = &["es", "en", "pt", "fr", "de", "it"];

/// Validates external URL syntax, scheme, host, and literal IP addresses to prevent SSRF.
pub fn validate_external_url(raw: &str) -> Result<Url, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err(DomainError::UnsafeUrl(
            "URL vacía o excede el límite permitido".to_string(),
        ));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|_| DomainError::UnsafeUrl("URL con formato inválido".to_string()))?;

    match parsed.scheme() {
        "http" | "https" => {}
        _ => {
            return Err(DomainError::UnsafeUrl(
                "Solo se permiten esquemas http y https".to_string(),
            ));
        }
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(DomainError::UnsafeUrl(
            "No se permiten credenciales embebidas en la URL".to_string(),
        ));
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| DomainError::UnsafeUrl("La URL no contiene host".to_string()))?;

    let host_lower = host.to_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".arpa")
    {
        return Err(DomainError::UnsafeUrl(format!(
            "Host interno bloqueado: {host}"
        )));
    }

    // Strip IPv6 brackets if present before parsing IpAddr
    let host_clean = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = host_clean.parse::<IpAddr>() {
        if is_blocked_ip(ip) {
            return Err(DomainError::UnsafeUrl(format!(
                "IP privada o reservada bloqueada: {ip}"
            )));
        }
    }

    Ok(parsed)
}

/// Validates external URL AND checks all DNS-resolved IP addresses to prevent
/// DNS rebinding / nip.io / localtest.me SSRF bypasses.
pub async fn validate_external_url_async(raw: &str) -> Result<Url, DomainError> {
    let parsed = validate_external_url(raw)?;
    let host = parsed
        .host_str()
        .ok_or_else(|| DomainError::UnsafeUrl("La URL no contiene host".to_string()))?;
    let port = parsed.port_or_known_default().unwrap_or(443);

    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| DomainError::UnsafeUrl(format!("No se pudo resolver el host: {host}")))?;

    let mut resolved_any = false;
    for sock in addrs {
        resolved_any = true;
        if is_blocked_ip(sock.ip()) {
            return Err(DomainError::UnsafeUrl(format!(
                "El host '{host}' resuelve a una IP privada/interna bloqueada"
            )));
        }
    }

    if !resolved_any {
        return Err(DomainError::UnsafeUrl(format!(
            "El host '{host}' no devolvió direcciones IP válidas"
        )));
    }

    Ok(parsed)
}

/// Redirect policy that validates every hop before following it (blocks open redirect to SSRF).
pub fn safe_redirect_policy(max_hops: usize) -> Policy {
    Policy::custom(move |attempt| {
        if attempt.previous().len() >= max_hops {
            return attempt.error("Demasiadas redirecciones HTTP");
        }
        if validate_external_url(attempt.url().as_str()).is_err() {
            return attempt.error("Redirección hacia destino no permitido bloqueada");
        }
        attempt.follow()
    })
}

/// Strict allowlist validation for paper IDs (blocks path traversal and cache-key `:` injection).
pub fn validate_paper_id(paper_id: &str) -> Result<&str, DomainError> {
    let trimmed = paper_id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(DomainError::InvalidInput(
            "paperId vacío o demasiado largo".to_string(),
        ));
    }
    if trimmed.contains("..")
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(DomainError::InvalidInput(
            "paperId contiene caracteres no permitidos".to_string(),
        ));
    }
    Ok(trimmed)
}

/// Strict allowlist validation for collection IDs.
pub fn validate_collection_id(collection_id: &str) -> Result<&str, DomainError> {
    let trimmed = collection_id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(DomainError::InvalidInput(
            "collectionId vacío o demasiado largo".to_string(),
        ));
    }
    if trimmed.contains("..")
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        return Err(DomainError::InvalidInput(
            "collectionId contiene caracteres no permitidos".to_string(),
        ));
    }
    Ok(trimmed)
}

/// Strict allowlist validation for note IDs.
pub fn validate_note_id(note_id: &str) -> Result<&str, DomainError> {
    let trimmed = note_id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(DomainError::InvalidInput(
            "noteId vacío o demasiado largo".to_string(),
        ));
    }
    if trimmed.contains("..")
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        return Err(DomainError::InvalidInput(
            "noteId contiene caracteres no permitidos".to_string(),
        ));
    }
    Ok(trimmed)
}

/// Validates an optional `#RRGGBB` hex color string.
pub fn validate_hex_color(raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let bytes = trimmed.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit()) {
        Ok(Some(trimmed.to_uppercase()))
    } else {
        Err(DomainError::InvalidInput(
            "colorHex debe tener el formato #RRGGBB".to_string(),
        ))
    }
}

/// Strict allowlist validation for translation target language codes.
pub fn validate_target_lang(lang: &str) -> Result<String, DomainError> {
    let clean = lang.trim().to_lowercase();
    let effective = if clean.is_empty() {
        "es".to_string()
    } else {
        clean
    };
    if !ALLOWED_TARGET_LANGS.contains(&effective.as_str()) {
        return Err(DomainError::InvalidInput(format!(
            "Idioma de destino no soportado: '{effective}'"
        )));
    }
    Ok(effective)
}

/// Validates HTTP single byte-range header (e.g. `bytes=0-1023` or `bytes=1024-`).
/// Rejects multi-range DoS, negative ranges, or CRLF/header injection.
pub fn validate_range_header(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    let Some(spec) = trimmed.strip_prefix("bytes=") else {
        return Err(DomainError::InvalidInput(
            "Cabecera Range inválida".to_string(),
        ));
    };
    if spec.contains(',') || spec.len() > 40 {
        return Err(DomainError::InvalidInput(
            "No se permiten rangos múltiples ni cabeceras Range extensas".to_string(),
        ));
    }
    let Some((start_s, end_s)) = spec.split_once('-') else {
        return Err(DomainError::InvalidInput(
            "Formato de cabecera Range inválido".to_string(),
        ));
    };
    let start: u64 = start_s
        .parse()
        .map_err(|_| DomainError::InvalidInput("Inicio de Range inválido".to_string()))?;

    if end_s.is_empty() {
        return Ok(format!("bytes={start}-"));
    }

    let end: u64 = end_s
        .parse()
        .map_err(|_| DomainError::InvalidInput("Fin de Range inválido".to_string()))?;
    if end < start {
        return Err(DomainError::InvalidInput(
            "Range inválido: fin menor que inicio".to_string(),
        ));
    }
    Ok(format!("bytes={start}-{end}"))
}

/// Sanitizes search queries, topics, and author filters before sending to upstream academic APIs.
/// Strips control characters and query-syntax metacharacters (Lucene/arXiv boolean injection)
/// and enforces a strict maximum character length.
pub fn sanitize_search_term(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '(' | ')' | '[' | ']' | '{' | '}' | ':' | '~' | '^' | '*' | '?' | '\\' | ';' | '<'
            | '>' | '"' | '\'' | '`' | '|' | '&' => ' ',
            _ => c,
        })
        .collect();

    cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_chars)
        .collect()
}

/// Parses and validates a pagination cursor (1-based page number, capped at 1..=50).
pub fn parse_page_cursor(cursor: Option<&str>) -> Result<usize, DomainError> {
    match cursor.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(1),
        Some(raw) => {
            let page = raw.parse::<usize>().map_err(|_| {
                DomainError::InvalidInput("El cursor de paginación debe ser numérico".to_string())
            })?;
            if !(1..=50).contains(&page) {
                return Err(DomainError::InvalidInput(
                    "El cursor de paginación debe estar entre 1 y 50".to_string(),
                ));
            }
            Ok(page)
        }
    }
}

pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4),
        IpAddr::V6(v6) => is_blocked_v6(v6),
    }
}

fn is_blocked_v4(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (ip.octets()[0] == 100 && (ip.octets()[1] & 0b1100_0000) == 64) // CGNAT 100.64.0.0/10
        || ip.octets()[0] == 0
}

fn is_blocked_v6(ip: Ipv6Addr) -> bool {
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || ip.to_ipv4_mapped().is_some_and(is_blocked_v4)
}
