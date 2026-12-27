use std::sync::Arc;

use async_trait::async_trait;
use futures_util::future::join_all;

use crate::domain::error::DomainError;
use crate::domain::models::{Paper, SearchQuery};
use crate::domain::ports::PaperSourcePort;
use crate::use_cases::paper_service::deduplicate_papers;

/// Multi-source Open Access aggregator:
/// Uses OpenAlex first when available, and concurrently fans out across DOAJ,
/// Europe PMC, arXiv, CORE, and Semantic Scholar whenever OpenAlex hits its
/// anonymous daily budget (HTTP 429) or returns no matches.
pub struct MultiSourceAggregator {
    primary: Arc<dyn PaperSourcePort>,
    fallbacks: Vec<Arc<dyn PaperSourcePort>>,
}

impl MultiSourceAggregator {
    pub fn new(
        primary: Arc<dyn PaperSourcePort>,
        fallbacks: Vec<Arc<dyn PaperSourcePort>>,
    ) -> Self {
        Self { primary, fallbacks }
    }
}

#[async_trait]
impl PaperSourcePort for MultiSourceAggregator {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        if let Ok(items) = self.primary.fetch_recent(topic, limit, page).await {
            if !items.is_empty() {
                return Ok(items);
            }
        }

        let per_fb = (limit / self.fallbacks.len().max(1)).clamp(4, 15);
        let futures = self
            .fallbacks
            .iter()
            .map(|fb| fb.fetch_recent(topic, per_fb, page));
        let results = join_all(futures).await;

        let mut combined = Vec::new();
        for items in results.into_iter().flatten() {
            combined.extend(items);
        }

        if combined.is_empty() {
            Err(DomainError::ExternalSource(
                "No se pudieron obtener papers recientes desde ninguna fuente".to_string(),
            ))
        } else {
            let mut deduped = deduplicate_papers(combined);
            deduped.truncate(limit);
            Ok(deduped)
        }
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        if let Ok(items) = self.primary.search(query).await {
            if !items.is_empty() {
                return Ok(items);
            }
        }

        let futures = self.fallbacks.iter().map(|fb| fb.search(query));
        let results = join_all(futures).await;

        let mut combined = Vec::new();
        for items in results.into_iter().flatten() {
            combined.extend(items);
        }

        let mut deduped = deduplicate_papers(combined);
        deduped.truncate(query.limit);
        Ok(deduped)
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        if let Ok(Some(found)) = self.primary.fetch_by_id(paper_id).await {
            return Ok(Some(found));
        }
        let futures = self.fallbacks.iter().map(|fb| fb.fetch_by_id(paper_id));
        for res in join_all(futures).await {
            if let Ok(Some(found)) = res {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}
