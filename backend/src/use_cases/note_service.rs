use std::sync::Arc;

use chrono::Utc;
use ring::rand::{SecureRandom, SystemRandom};

use crate::adapters::security::{validate_hex_color, validate_note_id, validate_paper_id};
use crate::domain::error::DomainError;
use crate::domain::models::{NoteKind, PaperNote};
use crate::domain::ports::NoteRepository;

pub struct CreateNoteInput {
    pub id: Option<String>,
    pub kind: NoteKind,
    pub page_number: Option<i32>,
    pub section_heading: Option<String>,
    pub quote_text: Option<String>,
    pub body: Option<String>,
    pub color_hex: Option<String>,
}

pub struct NoteService {
    repo: Arc<dyn NoteRepository>,
}

impl NoteService {
    pub fn new(repo: Arc<dyn NoteRepository>) -> Self {
        Self { repo }
    }

    pub async fn list_notes(
        &self,
        user_id: &str,
        paper_id: &str,
    ) -> Result<Vec<PaperNote>, DomainError> {
        let pid = validate_paper_id(paper_id)?;
        self.repo.list_notes(user_id, pid).await
    }

    pub async fn create_note(
        &self,
        user_id: &str,
        paper_id: &str,
        input: CreateNoteInput,
    ) -> Result<PaperNote, DomainError> {
        let pid = validate_paper_id(paper_id)?;

        if let Some(page) = input.page_number {
            if !(1..=50_000).contains(&page) {
                return Err(DomainError::InvalidInput(
                    "pageNumber debe estar entre 1 y 50000".to_string(),
                ));
            }
        }

        let section_heading = input
            .section_heading
            .as_deref()
            .map(|s| sanitize_multiline_text(s, 160, false))
            .filter(|s| !s.is_empty());
        let quote_text = input
            .quote_text
            .as_deref()
            .map(|s| sanitize_multiline_text(s, 1200, true))
            .filter(|s| !s.is_empty());
        let body = input
            .body
            .as_deref()
            .map(|s| sanitize_multiline_text(s, 4000, true))
            .filter(|s| !s.is_empty());
        let color_hex = validate_hex_color(input.color_hex.as_deref())?;

        match input.kind {
            NoteKind::Note => {
                if body.is_none() {
                    return Err(DomainError::InvalidInput(
                        "La nota debe incluir contenido en 'body'".to_string(),
                    ));
                }
            }
            NoteKind::Highlight => {
                if quote_text.is_none() && body.is_none() {
                    return Err(DomainError::InvalidInput(
                        "El subrayado debe incluir 'quoteText' o 'body'".to_string(),
                    ));
                }
            }
            NoteKind::Bookmark => {
                if input.page_number.is_none() && section_heading.is_none() && body.is_none() {
                    return Err(DomainError::InvalidInput(
                        "El marcador debe indicar 'pageNumber' o 'sectionHeading'".to_string(),
                    ));
                }
            }
        }

        let id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(cid) => validate_note_id(cid)?.to_string(),
            None => generate_note_id()?,
        };

        let now = Utc::now();
        let note = PaperNote {
            id,
            paper_id: pid.to_string(),
            kind: input.kind,
            page_number: input.page_number,
            section_heading,
            quote_text,
            body,
            color_hex,
            created_at: now,
            updated_at: now,
        };

        self.repo.upsert_note(user_id, &note).await
    }

    pub async fn delete_note(
        &self,
        user_id: &str,
        paper_id: &str,
        note_id: &str,
    ) -> Result<(), DomainError> {
        let pid = validate_paper_id(paper_id)?;
        let nid = validate_note_id(note_id)?;
        let deleted = self.repo.delete_note(user_id, pid, nid).await?;
        if deleted {
            Ok(())
        } else {
            Err(DomainError::NotFound(format!("Nota '{nid}' no encontrada")))
        }
    }
}

fn generate_note_id() -> Result<String, DomainError> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 16];
    rng.fill(&mut bytes)
        .map_err(|_| DomainError::Storage("No se pudo generar identificador".to_string()))?;
    Ok(format!("note_{}", hex::encode(bytes)))
}

fn sanitize_multiline_text(raw: &str, max_chars: usize, preserve_newlines: bool) -> String {
    let filtered: String = raw
        .chars()
        .filter(|c| !c.is_control() || (preserve_newlines && (*c == '\n' || *c == '\t')))
        .collect();
    if preserve_newlines {
        filtered.trim().chars().take(max_chars).collect()
    } else {
        filtered
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(max_chars)
            .collect()
    }
}
