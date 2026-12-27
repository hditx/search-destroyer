use std::time::Duration;

use async_trait::async_trait;
use futures_util::TryStreamExt;
use reqwest::header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use reqwest::Client;

use crate::adapters::security::{
    safe_redirect_policy, validate_external_url, validate_external_url_async, validate_range_header,
};
use crate::domain::error::DomainError;
use crate::domain::models::PdfProbeInfo;
use crate::domain::ports::{PdfResolverPort, PdfStreamResponse};

pub struct HttpPdfResolver {
    client: Client,
}

impl HttpPdfResolver {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("PaperPulsePdfProxy/0.1 (Academic Open Access Reader)")
            .timeout(Duration::from_secs(60))
            .redirect(safe_redirect_policy(6))
            .build()
            .expect("Failed to construct PDF client");
        Self { client }
    }

    fn is_pdf_content_type(ct: Option<&str>, final_url: &str) -> bool {
        if let Some(val) = ct {
            let lower = val.to_lowercase();
            if lower.contains("application/pdf") || lower.contains("application/octet-stream") {
                return true;
            }
            if lower.contains("text/html") {
                return false;
            }
        }
        final_url.to_lowercase().ends_with(".pdf")
    }
}

impl Default for HttpPdfResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PdfResolverPort for HttpPdfResolver {
    async fn probe_pdf(&self, url: &str) -> Result<Option<PdfProbeInfo>, DomainError> {
        let validated = validate_external_url_async(url).await?;

        // Try HEAD first; fallback to tiny byte-range GET if server rejects HEAD
        let head_res = self.client.head(validated.clone()).send().await;
        let resp = match head_res {
            Ok(r) if r.status().is_success() => r,
            _ => self
                .client
                .get(validated)
                .header(RANGE, "bytes=0-1023")
                .send()
                .await
                .map_err(|e| DomainError::ExternalSource(format!("PDF probe failed: {e}")))?,
        };

        if !resp.status().is_success() && resp.status().as_u16() != 206 {
            return Ok(None);
        }

        let final_url = resp.url().to_string();
        validate_external_url(&final_url)?;

        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|h| h.to_str().ok());

        if !Self::is_pdf_content_type(content_type, &final_url) {
            return Ok(None);
        }

        let content_length = resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        let supports_range = resp.status().as_u16() == 206
            || resp
                .headers()
                .get(ACCEPT_RANGES)
                .and_then(|h| h.to_str().ok())
                .is_some_and(|v| v.eq_ignore_ascii_case("bytes"));

        Ok(Some(PdfProbeInfo {
            content_length,
            supports_range,
        }))
    }

    async fn stream_pdf(
        &self,
        url: &str,
        range_header: Option<&str>,
    ) -> Result<PdfStreamResponse, DomainError> {
        let validated = validate_external_url_async(url).await?;
        let mut req = self.client.get(validated);
        if let Some(range) = range_header {
            let safe_range = validate_range_header(range)?;
            req = req.header(RANGE, safe_range);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("Error descargando PDF: {e}")))?;

        let status = resp.status().as_u16();
        if status != 200 && status != 206 {
            return Err(DomainError::ExternalSource(format!(
                "Origen PDF devolvió HTTP {status}"
            )));
        }

        let final_url = resp.url().to_string();
        validate_external_url(&final_url)?;

        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("application/pdf")
            .to_string();

        if content_type.to_lowercase().contains("text/html") {
            return Err(DomainError::Extraction(
                "El enlace devolvió HTML en lugar de PDF".to_string(),
            ));
        }

        let content_length = resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        let content_range = resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|h| h.to_str().ok())
            .map(ToString::to_string);

        let accept_ranges = resp
            .headers()
            .get(ACCEPT_RANGES)
            .and_then(|h| h.to_str().ok())
            .map(ToString::to_string)
            .or_else(|| Some("bytes".to_string()));

        let stream = Box::pin(resp.bytes_stream().map_err(std::io::Error::other));

        Ok(PdfStreamResponse {
            status_code: status,
            content_type,
            content_length,
            content_range,
            accept_ranges,
            stream,
        })
    }
}
