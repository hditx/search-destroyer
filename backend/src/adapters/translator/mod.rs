use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde_json::Value;

use crate::domain::error::DomainError;
use crate::domain::ports::TranslatorPort;

const MAX_CHUNK_CHARS: usize = 450;

pub struct FreeHttpTranslator {
    client: Client,
}

impl FreeHttpTranslator {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("PaperPulseTranslator/0.1")
            .timeout(Duration::from_secs(20))
            .build()
            .expect("Failed to build translator HTTP client");
        Self { client }
    }

    async fn translate_chunk(&self, chunk: &str, target_lang: &str) -> Result<String, DomainError> {
        let trimmed = chunk.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }

        // Primary: Google Translate public free endpoint (fast, accurate for academic prose)
        if let Ok(translated) = self.translate_via_gtx(trimmed, target_lang).await {
            if !translated.trim().is_empty() {
                return Ok(translated);
            }
        }

        // Fallback: MyMemory free translation API
        self.translate_via_mymemory(trimmed, target_lang).await
    }

    async fn translate_via_gtx(
        &self,
        text: &str,
        target_lang: &str,
    ) -> Result<String, DomainError> {
        let resp = self
            .client
            .get("https://translate.googleapis.com/translate_a/single")
            .query(&[
                ("client", "gtx"),
                ("sl", "auto"),
                ("tl", target_lang),
                ("dt", "t"),
                ("q", text),
            ])
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("Error de traducción: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "Servicio de traducción devolvió HTTP {}",
                resp.status()
            )));
        }

        let payload: Value = resp.json().await.map_err(|e| {
            DomainError::ExternalSource(format!("Respuesta de traducción inválida: {e}"))
        })?;

        let mut out = String::new();
        if let Some(sentences) = payload.get(0).and_then(|v| v.as_array()) {
            for item in sentences {
                if let Some(part) = item.get(0).and_then(|v| v.as_str()) {
                    out.push_str(part);
                }
            }
        }
        Ok(out)
    }

    async fn translate_via_mymemory(
        &self,
        text: &str,
        target_lang: &str,
    ) -> Result<String, DomainError> {
        let langpair = format!("en|{target_lang}");
        let resp = self
            .client
            .get("https://api.mymemory.translated.net/get")
            .query(&[("q", text), ("langpair", langpair.as_str())])
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("MyMemory error: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "MyMemory HTTP {}",
                resp.status()
            )));
        }

        let payload: Value = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("MyMemory JSON inválido: {e}")))?;

        let translated = payload
            .get("responseData")
            .and_then(|d| d.get("translatedText"))
            .and_then(|t| t.as_str())
            .map(ToString::to_string)
            .ok_or_else(|| DomainError::ExternalSource("Sin texto traducido".to_string()))?;

        if translated.contains("QUERY LENGTH LIMIT") || translated.contains("MYMEMORY WARNING") {
            return Err(DomainError::ExternalSource(translated));
        }

        Ok(translated)
    }
}

impl Default for FreeHttpTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TranslatorPort for FreeHttpTranslator {
    async fn translate_text(&self, text: &str, target_lang: &str) -> Result<String, DomainError> {
        let chunks = split_into_chunks(text, MAX_CHUNK_CHARS);
        let futures = chunks
            .into_iter()
            .map(|chunk| async move { self.translate_chunk(&chunk, target_lang).await });
        let results = futures_util::future::join_all(futures).await;
        let mut translated_parts = Vec::with_capacity(results.len());
        for res in results {
            translated_parts.push(res?);
        }
        Ok(translated_parts.join("\n\n"))
    }
}

pub fn split_into_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();

    for paragraph in text.split("\n\n") {
        let p = paragraph.trim();
        if p.is_empty() {
            continue;
        }
        if current.len() + p.len() + 2 <= max_chars {
            if !current.is_empty() {
                current.push_str("\n\n");
            }
            current.push_str(p);
        } else {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            if p.len() <= max_chars {
                current.push_str(p);
            } else {
                // Split long paragraph by sentences/words
                let mut buf = String::new();
                for word in p.split_whitespace() {
                    if buf.len() + word.len() + 1 > max_chars && !buf.is_empty() {
                        chunks.push(std::mem::take(&mut buf));
                    }
                    if !buf.is_empty() {
                        buf.push(' ');
                    }
                    buf.push_str(word);
                }
                if !buf.is_empty() {
                    current = buf;
                }
            }
        }
    }

    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}
