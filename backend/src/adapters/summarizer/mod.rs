use std::collections::HashSet;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;

use crate::domain::error::DomainError;
use crate::domain::models::{ArticleSection, GlossaryTerm, Paper, PaperSummary};
use crate::domain::ports::SummarizerPort;

/// Built-in Spanish academic glossary for zero-cost offline term explanations.
const BUILTIN_GLOSSARY: &[(&str, &str)] = &[
    (
        "lock-free",
        "Algoritmo concurrente que garantiza progreso global sin bloqueos mutuos (mutex).",
    ),
    (
        "work-stealing",
        "Estrategia de planificación paralela donde hilos ociosos toman tareas de las colas de otros hilos.",
    ),
    (
        "simd",
        "Single Instruction, Multiple Data: ejecuta una misma operación sobre múltiples datos en paralelo.",
    ),
    (
        "numa",
        "Non-Uniform Memory Access: arquitectura multiprocesador donde la latencia depende de la localidad de memoria.",
    ),
    (
        "cuda",
        "Plataforma de cómputo paralelo en GPU para acelerar cargas matriciales y científicas.",
    ),
    (
        "cache coherence",
        "Protocolo de hardware que mantiene consistentes los datos replicados en cachés de distintos núcleos.",
    ),
    (
        "cognitive load",
        "Cantidad de esfuerzo mental utilizado en la memoria de trabajo durante una tarea.",
    ),
    (
        "cognitive bias",
        "Patrón sistemático de desviación en el juicio o toma de decisiones humanas.",
    ),
    (
        "omnichannel",
        "Estrategia de marketing que integra de forma continua canales físicos y digitales del consumidor.",
    ),
    (
        "attribution",
        "Modelo analítico para asignar crédito de conversión a cada punto de contacto de una campaña.",
    ),
    (
        "bayesian",
        "Enfoque estadístico que actualiza probabilidades a medida que se incorpora nueva evidencia empírica.",
    ),
    (
        "transformer",
        "Arquitectura neuronal basada en mecanismos de autoatención para procesar secuencias en paralelo.",
    ),
    (
        "social capital",
        "Recursos y beneficios derivados de las redes de confianza, reciprocidad y cooperación social.",
    ),
    (
        "p-value",
        "Probabilidad de observar un resultado igual o más extremo asumiendo que la hipótesis nula es cierta.",
    ),
];

/// Hybrid summarizer: uses Gemini API when `GEMINI_API_KEY` is configured,
/// and falls back cleanly to a fast, deterministic local extractive summarizer
/// requiring zero external API keys or network access.
pub struct HybridSummarizer {
    gemini_api_key: Option<String>,
    client: Client,
}

impl HybridSummarizer {
    pub fn from_env() -> Self {
        let gemini_api_key = std::env::var("GEMINI_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self::new(gemini_api_key)
    }

    pub fn new(gemini_api_key: Option<String>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .expect("Failed to construct summarizer HTTP client");
        Self {
            gemini_api_key,
            client,
        }
    }

    async fn try_gemini_summary(
        &self,
        api_key: &str,
        paper: &Paper,
        sections: &[ArticleSection],
        target_lang: &str,
    ) -> Option<PaperSummary> {
        let mut corpus = String::new();
        if let Some(ref abs) = paper.abstract_text {
            corpus.push_str(abs);
            corpus.push('\n');
        }
        for sec in sections.iter().take(6) {
            corpus.push_str(&format!("\n## {}\n{}", sec.heading, sec.body));
            if corpus.len() > 7000 {
                break;
            }
        }
        let clipped: String = corpus.chars().take(7000).collect();

        let prompt = format!(
            "Analiza el siguiente paper científico y responde ÚNICAMENTE en JSON válido con las claves exactas: \
             objective (string), methodology (string), findings (string), limitations (string o null), \
             glossary (array de máximo 5 objetos {{\"term\": string, \"definition\": string}}). \
             Idioma de respuesta: {target_lang}. Sé conciso (máximo 2 frases por campo).\n\n\
             Título: {}\nContenido:\n{clipped}",
            paper.title
        );

        let url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent";
        let payload = serde_json::json!({
            "contents": [{ "parts": [{ "text": prompt }] }],
            "generationConfig": { "responseMimeType": "application/json" }
        });

        let resp = self
            .client
            .post(url)
            .header("x-goog-api-key", api_key)
            .json(&payload)
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }

        let body: serde_json::Value = resp.json().await.ok()?;
        let text = body["candidates"][0]["content"]["parts"][0]["text"].as_str()?;

        #[derive(Deserialize)]
        struct LlmJson {
            objective: String,
            methodology: String,
            findings: String,
            #[serde(default)]
            limitations: Option<String>,
            #[serde(default)]
            glossary: Vec<GlossaryTerm>,
        }

        let parsed: LlmJson = serde_json::from_str(text).ok()?;
        Some(PaperSummary {
            paper_id: paper.id.clone(),
            language: target_lang.to_string(),
            objective: parsed.objective.trim().to_string(),
            methodology: parsed.methodology.trim().to_string(),
            findings: parsed.findings.trim().to_string(),
            limitations: parsed
                .limitations
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            glossary: parsed.glossary.into_iter().take(6).collect(),
            provider: "gemini".to_string(),
            generated_at: Utc::now(),
        })
    }
}

#[async_trait]
impl SummarizerPort for HybridSummarizer {
    async fn summarize(
        &self,
        paper: &Paper,
        sections: &[ArticleSection],
        target_lang: &str,
    ) -> Result<PaperSummary, DomainError> {
        if let Some(ref key) = self.gemini_api_key {
            if let Some(llm_summary) = self
                .try_gemini_summary(key, paper, sections, target_lang)
                .await
            {
                return Ok(llm_summary);
            }
        }
        Ok(build_extractive_summary(paper, sections, target_lang))
    }
}

/// Pure, deterministic extractive summarizer & glossary extractor (100% offline).
pub fn build_extractive_summary(
    paper: &Paper,
    sections: &[ArticleSection],
    target_lang: &str,
) -> PaperSummary {
    let mut sentences: Vec<String> = Vec::new();
    if let Some(ref abs) = paper.abstract_text {
        sentences.extend(split_sentences(abs));
    }
    for sec in sections.iter().take(8) {
        sentences.extend(split_sentences(&sec.body));
        if sentences.len() >= 48 {
            break;
        }
    }

    let objective = pick_best_sentence(
        &sentences,
        &[
            "we propose",
            "this paper",
            "this study",
            "aims to",
            "objective",
            "we investigate",
            "we present",
            "we examine",
            "objetivo",
            "propone",
            "analiza",
        ],
    )
    .or_else(|| sentences.first().cloned())
    .unwrap_or_else(|| {
        format!(
            "Estudio centrado en {} ({}, {}).",
            paper.title, paper.topic, paper.year
        )
    });

    let methodology = pick_best_sentence(
        &sentences,
        &[
            "method",
            "methodology",
            "approach",
            "algorithm",
            "architecture",
            "experiment",
            "dataset",
            "evaluated",
            "bayesian",
            "survey",
            "sample",
            "metodología",
            "modelo",
            "experimento",
        ],
    )
    .or_else(|| {
        sections
            .iter()
            .find(|s| {
                let h = s.heading.to_lowercase();
                h.contains("method") || h.contains("metodolog") || h.contains("approach")
            })
            .and_then(|s| split_sentences(&s.body).into_iter().next())
    })
    .or_else(|| sentences.get(1).cloned())
    .unwrap_or_else(|| {
        format!(
            "Análisis científico publicado en {} dentro del área de {}.",
            paper.source,
            paper.field_tag.as_deref().unwrap_or(&paper.topic)
        )
    });

    let findings = pick_best_sentence(
        &sentences,
        &[
            "results",
            "findings",
            "demonstrate",
            "show that",
            "outperform",
            "improves",
            "achieves",
            "significant",
            "conclude",
            "reduces",
            "resultados",
            "demuestra",
            "confirman",
            "conclusiones",
        ],
    )
    .or_else(|| {
        sections
            .iter()
            .find(|s| {
                let h = s.heading.to_lowercase();
                h.contains("result") || h.contains("conclus") || h.contains("finding")
            })
            .and_then(|s| split_sentences(&s.body).into_iter().next())
    })
    .or_else(|| sentences.last().cloned())
    .unwrap_or_else(|| {
        format!(
            "Aporta evidencia empírica relevante en {} ({} citas registradas).",
            paper.field_tag.as_deref().unwrap_or(&paper.topic),
            paper.citations
        )
    });

    let limitations = pick_best_sentence(
        &sentences,
        &[
            "limitation",
            "limitations",
            "future work",
            "caveat",
            "however,",
            "limitaciones",
            "trabajo futuro",
        ],
    );

    let full_text = format!(
        "{}\n{}\n{}",
        paper.title,
        paper.abstract_text.as_deref().unwrap_or(""),
        sections
            .iter()
            .take(6)
            .map(|s| format!("{} {}", s.heading, s.body))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let glossary = extract_glossary(&full_text, paper);

    PaperSummary {
        paper_id: paper.id.clone(),
        language: target_lang.to_string(),
        objective,
        methodology,
        findings,
        limitations,
        glossary,
        provider: "extractive".to_string(),
        generated_at: Utc::now(),
    }
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        current.push(ch);
        let at_boundary = chars.peek().is_none_or(|next| next.is_whitespace());
        if matches!(ch, '.' | '!' | '?') && at_boundary {
            let trimmed = current.split_whitespace().collect::<Vec<_>>().join(" ");
            if trimmed.len() >= 35 && trimmed.len() <= 380 {
                out.push(trimmed);
            }
            current.clear();
        }
    }
    let rest = current.split_whitespace().collect::<Vec<_>>().join(" ");
    if rest.len() >= 35 && rest.len() <= 380 {
        out.push(rest);
    }
    out
}

fn pick_best_sentence(sentences: &[String], cues: &[&str]) -> Option<String> {
    let mut best: Option<(&String, usize)> = None;
    for s in sentences {
        let lower = s.to_lowercase();
        let hits = cues.iter().filter(|cue| lower.contains(*cue)).count();
        if hits > 0 && best.is_none_or(|(_, b)| hits > b) {
            best = Some((s, hits));
        }
    }
    best.map(|(s, _)| s.clone())
}

pub fn extract_glossary(full_text: &str, paper: &Paper) -> Vec<GlossaryTerm> {
    let mut terms: Vec<GlossaryTerm> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let lower = full_text.to_lowercase();

    // 1. Match built-in Spanish academic glossary entries present in the paper
    for &(term, def) in BUILTIN_GLOSSARY {
        if lower.contains(term) && seen.insert(term.to_string()) {
            let display = if term.len() <= 4 {
                term.to_uppercase()
            } else {
                capitalize_words(term)
            };
            terms.push(GlossaryTerm {
                term: display,
                definition: def.to_string(),
            });
            if terms.len() >= 5 {
                return terms;
            }
        }
    }

    // 2. Detect inline acronym definitions like "Parallel Execution Engine (PEE)"
    let tokens: Vec<&str> = full_text.split_whitespace().collect();
    for (idx, tok) in tokens.iter().enumerate() {
        let clean = tok.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | '.' | ';'));
        if tok.starts_with('(')
            && tok.trim_end_matches([',', '.', ';']).ends_with(')')
            && (2..=6).contains(&clean.len())
            && clean.chars().all(|c| c.is_ascii_uppercase())
            && idx >= clean.len()
        {
            let expansion = tokens[idx.saturating_sub(clean.len())..idx]
                .join(" ")
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_string();
            let key = clean.to_lowercase();
            if !expansion.is_empty() && seen.insert(key) {
                terms.push(GlossaryTerm {
                    term: clean.to_string(),
                    definition: format!("Sigla utilizada en el artículo para: {expansion}."),
                });
                if terms.len() >= 6 {
                    return terms;
                }
            }
        }
    }

    // 3. Fallback: include primary topic / field tag if glossary is still empty
    if terms.is_empty() {
        let label = paper
            .field_tag
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&paper.topic);
        terms.push(GlossaryTerm {
            term: label.to_string(),
            definition: format!(
                "Área académica principal asociada a este estudio ({}).",
                paper.source
            ),
        });
    }

    terms
}

fn capitalize_words(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
