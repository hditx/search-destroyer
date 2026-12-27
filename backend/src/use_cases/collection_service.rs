use std::sync::Arc;

use ring::rand::{SecureRandom, SystemRandom};

use crate::adapters::security::{validate_collection_id, validate_hex_color, validate_paper_id};
use crate::domain::error::DomainError;
use crate::domain::models::PaperCollection;
use crate::domain::ports::CollectionRepository;
use crate::use_cases::citation_formatter::{
    format_collection, safe_export_filename, CitationFormat,
};

pub struct CollectionService {
    repo: Arc<dyn CollectionRepository>,
}

impl CollectionService {
    pub fn new(repo: Arc<dyn CollectionRepository>) -> Self {
        Self { repo }
    }

    pub async fn list_collections(
        &self,
        user_id: &str,
    ) -> Result<Vec<PaperCollection>, DomainError> {
        self.repo.list_collections(user_id).await
    }

    pub async fn create_collection(
        &self,
        user_id: &str,
        client_id: Option<&str>,
        name: &str,
        description: Option<&str>,
        color_hex: Option<&str>,
    ) -> Result<PaperCollection, DomainError> {
        let clean_name = sanitize_collection_text(name, 80);
        if clean_name.is_empty() {
            return Err(DomainError::InvalidInput(
                "El nombre de la colección no puede estar vacío".to_string(),
            ));
        }
        let clean_desc = description
            .map(|d| sanitize_collection_text(d, 240))
            .filter(|d| !d.is_empty());
        let valid_color = validate_hex_color(color_hex)?;

        let id = match client_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(cid) => validate_collection_id(cid)?.to_string(),
            None => generate_collection_id()?,
        };

        self.repo
            .create_collection(
                user_id,
                &id,
                &clean_name,
                clean_desc.as_deref(),
                valid_color.as_deref(),
            )
            .await
    }

    pub async fn update_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        name: &str,
        description: Option<&str>,
        color_hex: Option<&str>,
    ) -> Result<PaperCollection, DomainError> {
        let cid = validate_collection_id(collection_id)?;
        let clean_name = sanitize_collection_text(name, 80);
        if clean_name.is_empty() {
            return Err(DomainError::InvalidInput(
                "El nombre de la colección no puede estar vacío".to_string(),
            ));
        }
        let clean_desc = description
            .map(|d| sanitize_collection_text(d, 240))
            .filter(|d| !d.is_empty());
        let valid_color = validate_hex_color(color_hex)?;

        self.repo
            .update_collection(
                user_id,
                cid,
                &clean_name,
                clean_desc.as_deref(),
                valid_color.as_deref(),
            )
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Colección '{cid}' no encontrada")))
    }

    pub async fn delete_collection(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<(), DomainError> {
        let cid = validate_collection_id(collection_id)?;
        let deleted = self.repo.delete_collection(user_id, cid).await?;
        if deleted {
            Ok(())
        } else {
            Err(DomainError::NotFound(format!(
                "Colección '{cid}' no encontrada"
            )))
        }
    }

    pub async fn add_paper_to_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        paper_id: &str,
    ) -> Result<PaperCollection, DomainError> {
        let cid = validate_collection_id(collection_id)?;
        let pid = validate_paper_id(paper_id)?;

        self.repo
            .add_paper_to_collection(user_id, cid, pid)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Colección '{cid}' no encontrada")))
    }

    pub async fn remove_paper_from_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        paper_id: &str,
    ) -> Result<(), DomainError> {
        let cid = validate_collection_id(collection_id)?;
        let pid = validate_paper_id(paper_id)?;

        let removed = self
            .repo
            .remove_paper_from_collection(user_id, cid, pid)
            .await?;
        if removed {
            Ok(())
        } else {
            Err(DomainError::NotFound(format!(
                "Paper '{pid}' no estaba en la colección '{cid}'"
            )))
        }
    }

    pub async fn export_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        raw_format: &str,
    ) -> Result<(String, &'static str, String), DomainError> {
        let cid = validate_collection_id(collection_id)?;
        let format = CitationFormat::parse(raw_format)?;
        let Some((collection, papers)) = self.repo.get_collection_papers(user_id, cid).await?
        else {
            return Err(DomainError::NotFound(format!(
                "Colección '{cid}' no encontrada"
            )));
        };

        let filename = safe_export_filename(&collection.name, format);
        let body = format_collection(&papers, format);
        Ok((filename, format.content_type(), body))
    }
}

fn generate_collection_id() -> Result<String, DomainError> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 16];
    rng.fill(&mut bytes)
        .map_err(|_| DomainError::Storage("No se pudo generar identificador".to_string()))?;
    Ok(format!("col_{}", hex::encode(bytes)))
}

fn sanitize_collection_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_chars)
        .collect()
}
