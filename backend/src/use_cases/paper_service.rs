use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use futures_util::future::join_all;

use crate::adapters::cache::TtlCache;
use crate::adapters::security::{
    parse_page_cursor, sanitize_search_term, validate_paper_id, validate_range_header,
    validate_target_lang,
};
use crate::adapters::summarizer::HybridSummarizer;
use crate::domain::error::DomainError;
use crate::domain::models::{
    ArticleSection, InteractionKind, LibraryEntry, PaginatedPapers, Paper, PaperContent,
    PaperFormat, PaperSummary, PdfPageIndex, ReadingStatus, RecommendationItem,
    RecommendationsResponse, SearchQuery, TopicAffinity,
};
use crate::domain::ports::{
    ContentExtractorPort, LibraryRepository, PaperSourcePort, PdfResolverPort, PdfStreamResponse,
    SummarizerPort, TopicProfileRepository, TranslatorPort,
};
use crate::use_cases::field_classifier::enrich_paper_field_tag;

pub struct PaperService {
    source: Arc<dyn PaperSourcePort>,
    library_repo: Arc<dyn LibraryRepository>,
    topic_repo: Arc<dyn TopicProfileRepository>,
    extractor: Arc<dyn ContentExtractorPort>,
    pdf_resolver: Arc<dyn PdfResolverPort>,
    translator: Arc<dyn TranslatorPort>,
    summarizer: Arc<dyn SummarizerPort>,
    query_cache: TtlCache<PaginatedPapers>,
    pdf_index_cache: TtlCache<PdfPageIndex>,
}

impl PaperService {
    pub fn new(
        source: Arc<dyn PaperSourcePort>,
        library_repo: Arc<dyn LibraryRepository>,
        topic_repo: Arc<dyn TopicProfileRepository>,
        extractor: Arc<dyn ContentExtractorPort>,
        pdf_resolver: Arc<dyn PdfResolverPort>,
        translator: Arc<dyn TranslatorPort>,
    ) -> Self {
        Self {
            source,
            library_repo,
            topic_repo,
            extractor,
            pdf_resolver,
            translator,
            summarizer: Arc::new(HybridSummarizer::from_env()),
            query_cache: TtlCache::new(Duration::from_secs(300), 256),
            pdf_index_cache: TtlCache::new(Duration::from_secs(1800), 64),
        }
    }

    pub fn with_summarizer(mut self, summarizer: Arc<dyn SummarizerPort>) -> Self {
        self.summarizer = summarizer;
        self
    }

    pub async fn get_recent_papers(
        &self,
        topic: Option<&str>,
        limit: usize,
        cursor: Option<&str>,
    ) -> Result<PaginatedPapers, DomainError> {
        let clamped_limit = limit.clamp(1, 50);
        let page = parse_page_cursor(cursor)?;
        let sanitized_topic = topic
            .map(|s| sanitize_search_term(s, 100))
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("todos"));

        let cache_key = format!(
            "recent:{}:{}:{}",
            sanitized_topic.as_deref().unwrap_or("all").to_lowercase(),
            clamped_limit,
            page
        );
        if let Some(mut hit) = self.query_cache.get(&cache_key).await {
            hit.cached = true;
            return Ok(hit);
        }

        let papers = self
            .source
            .fetch_recent(sanitized_topic.as_deref(), clamped_limit, page)
            .await?;
        let raw_count = papers.len();
        let mut deduped = deduplicate_papers(papers);

        for paper in &mut deduped {
            enrich_paper_field_tag(paper);
            let _ = self.library_repo.upsert_paper(paper).await;
        }

        let next_cursor = if raw_count >= clamped_limit && page < 50 {
            Some((page + 1).to_string())
        } else {
            None
        };

        let result = PaginatedPapers {
            items: deduped,
            next_cursor,
            cached: false,
        };
        self.query_cache.insert(cache_key, result.clone()).await;
        Ok(result)
    }

    pub async fn search_papers(
        &self,
        mut query: SearchQuery,
        cursor: Option<&str>,
    ) -> Result<PaginatedPapers, DomainError> {
        if query.query.trim().len() > 250 {
            return Err(DomainError::InvalidInput(
                "La búsqueda excede el límite máximo de 250 caracteres".to_string(),
            ));
        }
        query.page = parse_page_cursor(cursor)?;
        query.query = sanitize_search_term(&query.query, 200);
        if query.query.is_empty() {
            return Err(DomainError::InvalidInput(
                "El parámetro de búsqueda 'q' no puede estar vacío ni contener solo símbolos"
                    .to_string(),
            ));
        }
        query.limit = query.limit.clamp(1, 50);
        query.topic = query
            .topic
            .map(|t| sanitize_search_term(&t, 100))
            .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("todos"));
        query.author = query
            .author
            .map(|a| sanitize_search_term(&a, 100))
            .filter(|a| !a.is_empty());

        if let Some(year) = query.year_from {
            if !(1900..=2100).contains(&year) {
                return Err(DomainError::InvalidInput(
                    "El año debe estar entre 1900 y 2100".to_string(),
                ));
            }
        }

        let cache_key = format!(
            "search:{}:{}:{}:{}:{}:{}:{}",
            query.query.to_lowercase(),
            query.topic.as_deref().unwrap_or("").to_lowercase(),
            query.author.as_deref().unwrap_or("").to_lowercase(),
            query.format.map(|f| f.as_str()).unwrap_or("all"),
            query.year_from.unwrap_or(0),
            query.limit,
            query.page
        );
        if let Some(mut hit) = self.query_cache.get(&cache_key).await {
            hit.cached = true;
            return Ok(hit);
        }

        let raw = self.source.search(&query).await?;
        let raw_count = raw.len();
        let mut deduped = deduplicate_papers(raw);

        if let Some(expected_format) = query.format {
            deduped.retain(|p| p.format == expected_format);
        }

        for paper in &mut deduped {
            enrich_paper_field_tag(paper);
            let _ = self.library_repo.upsert_paper(paper).await;
        }

        let next_cursor = if raw_count >= query.limit && query.page < 50 {
            Some((query.page + 1).to_string())
        } else {
            None
        };

        let result = PaginatedPapers {
            items: deduped,
            next_cursor,
            cached: false,
        };
        self.query_cache.insert(cache_key, result.clone()).await;
        Ok(result)
    }

    pub async fn record_interaction(
        &self,
        user_id: &str,
        paper_id: &str,
        kind: InteractionKind,
    ) -> Result<Vec<TopicAffinity>, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        let paper = self.ensure_paper_loaded(paper_id).await?;
        let delta = kind.topic_delta();

        // Primary topic gets full delta; secondary topics get 40%
        self.topic_repo
            .record_topic_delta(user_id, &paper.topic, delta)
            .await?;
        for extra_topic in paper.topics.iter().filter(|t| *t != &paper.topic).take(2) {
            self.topic_repo
                .record_topic_delta(user_id, extra_topic, delta * 0.4)
                .await?;
        }

        self.topic_repo.get_topic_affinities(user_id).await
    }

    pub async fn get_recommendations(
        &self,
        user_id: &str,
        limit: usize,
    ) -> Result<RecommendationsResponse, DomainError> {
        let clamped_limit = limit.clamp(1, 40);
        let mut profile = self.topic_repo.get_topic_affinities(user_id).await?;

        // Cold-start fallback topics so first-time users immediately see multidisciplinary papers
        let default_topics = [
            "Arquitecturas Paralelas",
            "Psicología",
            "Sociología",
            "Marketing",
        ];

        let query_topics: Vec<(String, i32)> = if profile.is_empty() {
            profile = default_topics
                .iter()
                .map(|t| TopicAffinity {
                    topic: (*t).to_string(),
                    score: 1.0,
                    percentage: 25,
                })
                .collect();
            default_topics
                .iter()
                .map(|t| ((*t).to_string(), 25))
                .collect()
        } else {
            profile
                .iter()
                .take(4)
                .map(|t| (t.topic.clone(), t.percentage))
                .collect()
        };

        let profile_topics_lower: HashSet<String> =
            profile.iter().map(|t| t.topic.to_lowercase()).collect();

        let read_entries = self
            .library_repo
            .list_library(user_id, Some(ReadingStatus::Read))
            .await?;
        let mut excluded_ids: HashSet<String> =
            read_entries.into_iter().map(|e| e.paper_id).collect();
        if let Ok(dismissed) = self.topic_repo.list_dismissed_paper_ids(user_id).await {
            excluded_ids.extend(dismissed);
        }

        let per_topic = (clamped_limit / query_topics.len().max(1)).clamp(3, 12);
        let fetches = query_topics.iter().map(|(topic_name, pct)| {
            let source = Arc::clone(&self.source);
            let topic_owned = topic_name.clone();
            let pct_val = *pct;
            async move {
                let res = source.fetch_recent(Some(&topic_owned), per_topic, 1).await;
                (topic_owned, pct_val, res)
            }
        });

        let results = join_all(fetches).await;

        let mut candidates: Vec<(Paper, i32, String, String)> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();

        for (topic_name, pct, res) in results {
            if let Ok(papers) = res {
                for mut paper in papers {
                    if excluded_ids.contains(&paper.id) || !seen_ids.insert(paper.id.clone()) {
                        continue;
                    }
                    enrich_paper_field_tag(&mut paper);
                    let _ = self.library_repo.upsert_paper(&paper).await;

                    // Multi-field cross-affinity bonus when both primary & secondary match user interests
                    let secondary_bonus = paper
                        .secondary_field_tag
                        .as_deref()
                        .filter(|sec| {
                            !sec.eq_ignore_ascii_case(&topic_name)
                                && profile_topics_lower.contains(&sec.to_lowercase())
                        })
                        .map(|_| 6)
                        .unwrap_or(0);

                    let citation_bonus = ((paper.citations as f64).ln_1p() * 4.0) as i32;
                    let match_score = (pct + 35 + citation_bonus + secondary_bonus).clamp(50, 99);

                    let reason_summary = build_recommendation_reason(&paper, &topic_name);
                    candidates.push((paper, match_score, topic_name.clone(), reason_summary));
                }
            }
        }

        candidates.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.0.citations.cmp(&a.0.citations))
        });
        candidates.truncate(clamped_limit);

        let items = candidates
            .into_iter()
            .map(
                |(paper, match_score, reason_topic, reason_summary)| RecommendationItem {
                    paper,
                    match_score,
                    reason_topic,
                    reason_summary: Some(reason_summary),
                },
            )
            .collect();

        Ok(RecommendationsResponse {
            topic_profile: profile,
            items,
        })
    }

    /// Negative feedback: hides a paper from future recommendations and lowers weight of its topic.
    pub async fn dismiss_recommendation(
        &self,
        user_id: &str,
        paper_id: Option<&str>,
        topic: Option<&str>,
        reason: Option<&str>,
    ) -> Result<Vec<TopicAffinity>, DomainError> {
        let valid_paper_id = match paper_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(pid) => Some(validate_paper_id(pid)?.to_string()),
            None => None,
        };
        let sanitized_topic = topic
            .map(|t| sanitize_search_term(t, 100))
            .filter(|t| !t.is_empty());

        if valid_paper_id.is_none() && sanitized_topic.is_none() {
            return Err(DomainError::InvalidInput(
                "Debes indicar 'paperId' o 'topic' para descartar una recomendación".to_string(),
            ));
        }

        let clean_reason = match reason.map(str::trim) {
            Some("not_interested") => "not_interested",
            _ => "less_topic",
        };

        let mut topics_to_penalize: Vec<String> = Vec::new();
        if let Some(ref t) = sanitized_topic {
            topics_to_penalize.push(t.clone());
        }

        if let Some(ref pid) = valid_paper_id {
            if let Ok(Some(paper)) = self.library_repo.get_paper(pid).await {
                if !paper.topic.trim().is_empty()
                    && !topics_to_penalize
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case(&paper.topic))
                {
                    topics_to_penalize.push(paper.topic.clone());
                }
                if let Some(ref ft) = paper.field_tag {
                    if !topics_to_penalize
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case(ft))
                    {
                        topics_to_penalize.push(ft.clone());
                    }
                }
            }
            self.topic_repo
                .record_dismissed_paper(user_id, pid, sanitized_topic.as_deref(), clean_reason)
                .await?;
        }

        // Apply negative weight penalty so the topic drops out or decreases in the user's profile
        for (idx, t) in topics_to_penalize.iter().take(2).enumerate() {
            let penalty = if idx == 0 { -12.0 } else { -6.0 };
            self.topic_repo
                .record_topic_delta(user_id, t, penalty)
                .await?;
        }

        self.topic_repo.get_topic_affinities(user_id).await
    }

    /// Manually sets or replaces the user's active topic interests for "Para ti".
    pub async fn set_manual_interests(
        &self,
        user_id: &str,
        topics: Vec<String>,
    ) -> Result<Vec<TopicAffinity>, DomainError> {
        let mut clean_topics: Vec<String> = Vec::new();
        let mut seen_lower: HashSet<String> = HashSet::new();

        for raw in topics {
            let sanitized = sanitize_search_term(&raw, 80);
            if sanitized.is_empty() {
                continue;
            }
            let lower = sanitized.to_lowercase();
            if seen_lower.insert(lower) {
                clean_topics.push(sanitized);
            }
            if clean_topics.len() >= 8 {
                break;
            }
        }

        if clean_topics.is_empty() {
            return Err(DomainError::InvalidInput(
                "Selecciona al menos un tópico de interés válido".to_string(),
            ));
        }

        self.topic_repo
            .set_manual_interests(user_id, &clean_topics)
            .await?;
        self.topic_repo.get_topic_affinities(user_id).await
    }

    pub async fn list_library(
        &self,
        user_id: &str,
        status: Option<ReadingStatus>,
    ) -> Result<Vec<LibraryEntry>, DomainError> {
        self.library_repo.list_library(user_id, status).await
    }

    pub async fn upsert_library_entry(
        &self,
        user_id: &str,
        paper_id: &str,
        status: ReadingStatus,
        progress_pct: Option<i32>,
        current_page: Option<i32>,
        total_pages: Option<i32>,
    ) -> Result<LibraryEntry, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        let _paper = self.ensure_paper_loaded(paper_id).await?;

        let computed_progress = match status {
            ReadingStatus::Read => 100,
            ReadingStatus::ToRead => progress_pct.unwrap_or(0).clamp(0, 100),
            ReadingStatus::Reading => if let (Some(cp), Some(tp)) = (current_page, total_pages) {
                if tp > 0 {
                    ((cp as f64 / tp as f64) * 100.0).round() as i32
                } else {
                    progress_pct.unwrap_or(10)
                }
            } else {
                progress_pct.unwrap_or(10)
            }
            .clamp(0, 100),
        };

        let entry = self
            .library_repo
            .upsert_library_entry(
                user_id,
                paper_id,
                status,
                computed_progress,
                current_page,
                total_pages,
            )
            .await?;

        // Boost user topic affinity based on reading lifecycle event
        let interaction = match status {
            ReadingStatus::ToRead => InteractionKind::SaveToRead,
            ReadingStatus::Reading => InteractionKind::StartReading,
            ReadingStatus::Read => InteractionKind::FinishRead,
        };
        let _ = self
            .record_interaction(user_id, paper_id, interaction)
            .await;

        Ok(entry)
    }

    pub async fn delete_library_entry(
        &self,
        user_id: &str,
        paper_id: &str,
    ) -> Result<bool, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        self.library_repo
            .delete_library_entry(user_id, paper_id)
            .await
    }

    pub async fn reset_topic_profile(&self, user_id: &str) -> Result<(), DomainError> {
        self.topic_repo.reset_profile(user_id).await
    }

    /// Resolves either a validated PDF proxy endpoint or an extracted structured Article
    /// so Android WorkManager can ALWAYS persist content for offline reading.
    pub async fn resolve_paper_content(
        &self,
        paper_id: &str,
        force_extract: bool,
    ) -> Result<PaperContent, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        if !force_extract {
            if let Some(cached) = self.library_repo.get_cached_content(paper_id).await? {
                return Ok(cached);
            }
        }

        let paper = self.ensure_paper_loaded(paper_id).await?;

        if let Some(ref pdf_url) = paper.pdf_url {
            if let Ok(Some(probe)) = self.pdf_resolver.probe_pdf(pdf_url).await {
                let content = PaperContent::Pdf {
                    paper_id: paper.id.clone(),
                    pdf_endpoint: format!("/v1/papers/{}/pdf", urlencoding::encode(&paper.id)),
                    source_url: Some(pdf_url.clone()),
                    content_length: probe.content_length,
                    supports_range: probe.supports_range,
                };
                let _ = self
                    .library_repo
                    .save_cached_content(paper_id, &content)
                    .await;
                return Ok(content);
            }
        }

        // Paper has no direct valid PDF -> extract clean structured content for offline Reader Mode
        let extracted = match self.extractor.extract_article(&paper).await {
            Ok(article) => article,
            Err(_) => build_partial_offline_fallback(&paper),
        };

        let _ = self
            .library_repo
            .save_cached_content(paper_id, &extracted)
            .await;

        Ok(extracted)
    }

    pub async fn translate_paper(
        &self,
        paper_id: &str,
        target_lang: &str,
    ) -> Result<PaperContent, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        let lang = validate_target_lang(target_lang)?;
        let cache_key = format!("{paper_id}:{lang}");

        if let Some(cached) = self.library_repo.get_cached_content(&cache_key).await? {
            return Ok(cached);
        }

        let paper = self.ensure_paper_loaded(paper_id).await?;

        // Obtain base readable article (from cached article, PDF text extraction, HTML extraction, or abstract fallback)
        let base_article = match self.library_repo.get_cached_content(paper_id).await? {
            Some(art @ PaperContent::Article { .. }) => art,
            _ => {
                if paper.pdf_url.is_some() {
                    match self.extractor.extract_from_pdf_url(&paper).await {
                        Ok(art) => art,
                        Err(_) => match self.extractor.extract_article(&paper).await {
                            Ok(art) => art,
                            Err(_) => build_partial_offline_fallback(&paper),
                        },
                    }
                } else {
                    match self.extractor.extract_article(&paper).await {
                        Ok(art) => art,
                        Err(_) => build_partial_offline_fallback(&paper),
                    }
                }
            }
        };

        let PaperContent::Article {
            title,
            authors,
            abstract_text,
            sections,
            source_url,
            is_partial_fallback,
            ..
        } = base_article
        else {
            return Err(DomainError::Extraction(
                "No se pudo preparar texto para traducir".to_string(),
            ));
        };

        let translated_title = self
            .translator
            .translate_text(&title, &lang)
            .await
            .unwrap_or(title);

        let translated_abstract = match abstract_text {
            Some(abs) if !abs.trim().is_empty() => Some(
                self.translator
                    .translate_text(&abs, &lang)
                    .await
                    .unwrap_or(abs),
            ),
            other => other,
        };

        let mut translated_sections = Vec::with_capacity(sections.len().min(10));
        for sec in sections.into_iter().take(10) {
            let heading = self
                .translator
                .translate_text(&sec.heading, &lang)
                .await
                .unwrap_or(sec.heading);
            let body = self
                .translator
                .translate_text(&sec.body, &lang)
                .await
                .unwrap_or(sec.body);
            translated_sections.push(ArticleSection { heading, body });
        }

        let translated_content = PaperContent::Article {
            paper_id: paper.id.clone(),
            title: translated_title,
            authors,
            abstract_text: translated_abstract,
            sections: translated_sections,
            source_url,
            extracted_at: Utc::now(),
            is_partial_fallback,
            translated_to: Some(lang),
        };

        let _ = self
            .library_repo
            .save_cached_content(&cache_key, &translated_content)
            .await;

        Ok(translated_content)
    }

    pub async fn stream_paper_pdf(
        &self,
        paper_id: &str,
        range_header: Option<&str>,
    ) -> Result<PdfStreamResponse, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        let validated_range = match range_header {
            Some(r) => Some(validate_range_header(r)?),
            None => None,
        };
        let paper = self.ensure_paper_loaded(paper_id).await?;
        let pdf_url = paper.pdf_url.as_deref().ok_or_else(|| {
            DomainError::NotFound(format!(
                "El paper '{paper_id}' no tiene archivo PDF directo"
            ))
        })?;

        self.pdf_resolver
            .stream_pdf(pdf_url, validated_range.as_deref())
            .await
    }

    pub async fn get_pdf_page_index(&self, paper_id: &str) -> Result<PdfPageIndex, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        if let Some(hit) = self.pdf_index_cache.get(paper_id).await {
            return Ok(hit);
        }
        let paper = self.ensure_paper_loaded(paper_id).await?;
        let index = self.extractor.extract_pdf_page_index(&paper).await?;
        self.pdf_index_cache
            .insert(paper_id.to_string(), index.clone())
            .await;
        Ok(index)
    }

    pub async fn summarize_paper(
        &self,
        paper_id: &str,
        target_lang: &str,
    ) -> Result<PaperSummary, DomainError> {
        let paper_id = validate_paper_id(paper_id)?;
        let lang = validate_target_lang(target_lang)?;

        if let Some(cached) = self
            .library_repo
            .get_cached_summary(paper_id, &lang)
            .await?
        {
            return Ok(cached);
        }

        let paper = self.ensure_paper_loaded(paper_id).await?;

        let sections = match self.library_repo.get_cached_content(paper_id).await? {
            Some(PaperContent::Article { sections, .. }) => sections,
            _ => {
                if paper.pdf_url.is_some() {
                    match self.extractor.extract_from_pdf_url(&paper).await {
                        Ok(PaperContent::Article { sections, .. }) => sections,
                        _ => Vec::new(),
                    }
                } else {
                    match self.extractor.extract_article(&paper).await {
                        Ok(PaperContent::Article { sections, .. }) => sections,
                        _ => Vec::new(),
                    }
                }
            }
        };

        let mut summary = self.summarizer.summarize(&paper, &sections, &lang).await?;

        // When extractive fallback ran on a non-Spanish paper and Spanish was requested,
        // translate the 3 concise fields cleanly (with fallback to original text if offline).
        let is_source_same_lang = paper
            .language
            .as_deref()
            .is_some_and(|l| l.trim().to_lowercase().starts_with(&lang));
        if summary.provider == "extractive" && !is_source_same_lang {
            if let Ok(t) = self
                .translator
                .translate_text(&summary.objective, &lang)
                .await
            {
                if !t.trim().is_empty() {
                    summary.objective = t;
                }
            }
            if let Ok(t) = self
                .translator
                .translate_text(&summary.methodology, &lang)
                .await
            {
                if !t.trim().is_empty() {
                    summary.methodology = t;
                }
            }
            if let Ok(t) = self
                .translator
                .translate_text(&summary.findings, &lang)
                .await
            {
                if !t.trim().is_empty() {
                    summary.findings = t;
                }
            }
        }

        let _ = self
            .library_repo
            .save_cached_summary(paper_id, &lang, &summary)
            .await;

        Ok(summary)
    }

    async fn ensure_paper_loaded(&self, paper_id: &str) -> Result<Paper, DomainError> {
        if let Some(cached) = self.library_repo.get_paper(paper_id).await? {
            return Ok(cached);
        }

        if let Some(fetched) = self.source.fetch_by_id(paper_id).await? {
            let _ = self.library_repo.upsert_paper(&fetched).await;
            return Ok(fetched);
        }

        Err(DomainError::NotFound(format!(
            "Paper '{paper_id}' no encontrado"
        )))
    }
}

fn build_recommendation_reason(paper: &Paper, reason_topic: &str) -> String {
    let primary = paper.field_tag.as_deref().unwrap_or(reason_topic);
    let base = match paper.secondary_field_tag.as_deref() {
        Some(sec) if !sec.eq_ignore_ascii_case(primary) => {
            format!("Cruce {primary} + {sec}")
        }
        _ => format!("Porque sigues {reason_topic}"),
    };
    if paper.citations >= 10 {
        format!("{base} · {} citas", paper.citations)
    } else {
        base
    }
}

pub fn build_partial_offline_fallback(paper: &Paper) -> PaperContent {
    let mut sections = Vec::new();
    if let Some(ref abs) = paper.abstract_text {
        if !abs.trim().is_empty() {
            sections.push(ArticleSection {
                heading: "Resumen disponible".to_string(),
                body: abs.clone(),
            });
        }
    }
    if sections.is_empty() {
        sections.push(ArticleSection {
            heading: "Información guardada offline".to_string(),
            body: format!(
                "No fue posible extraer el texto completo automáticamente desde la fuente original ({}). Puedes abrir el enlace original cuando tengas conexión.",
                paper.source
            ),
        });
    }

    PaperContent::Article {
        paper_id: paper.id.clone(),
        title: paper.title.clone(),
        authors: paper.authors.clone(),
        abstract_text: paper.abstract_text.clone(),
        sections,
        source_url: paper.oa_url.clone().or_else(|| paper.landing_url.clone()),
        extracted_at: Utc::now(),
        is_partial_fallback: true,
        translated_to: None,
    }
}

pub fn deduplicate_papers(papers: Vec<Paper>) -> Vec<Paper> {
    let mut by_key: HashMap<String, Paper> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for paper in papers {
        let key = paper
            .doi
            .as_ref()
            .map(|d| d.trim().to_lowercase())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| paper.title.trim().to_lowercase());

        if let Some(existing) = by_key.get_mut(&key) {
            // Prefer the copy that has a direct PDF URL or longer abstract
            let replace_pdf =
                existing.format != PaperFormat::Pdf && paper.format == PaperFormat::Pdf;
            let better_abstract = existing.abstract_text.as_ref().map_or(0, String::len)
                < paper.abstract_text.as_ref().map_or(0, String::len);
            if replace_pdf {
                existing.format = paper.format;
                existing.pdf_url = paper.pdf_url.clone();
            }
            if better_abstract {
                existing.abstract_text = paper.abstract_text.clone();
            }
        } else {
            order.push(key.clone());
            by_key.insert(key, paper);
        }
    }

    order
        .into_iter()
        .filter_map(|k| by_key.remove(&k))
        .collect()
}
