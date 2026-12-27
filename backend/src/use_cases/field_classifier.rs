use crate::domain::models::Paper;

struct FieldRule {
    label: &'static str,
    strong_terms: &'static [&'static str],
    medium_terms: &'static [&'static str],
}

const FIELD_RULES: &[FieldRule] = &[
    FieldRule {
        label: "Arquitecturas Paralelas",
        strong_terms: &[
            "parallel architecture",
            "many-core",
            "manycore",
            "multicore",
            "multi-core",
            "simd",
            "cuda",
            "openmp",
            "mpi",
            "numa",
            "work-stealing",
            "lock-free",
            "gpu acceleration",
            "heterogeneous computing",
            "cs.dc",
            "cs.ar",
            "cs.pf",
            "arquitectura paralela",
            "computación paralela",
        ],
        medium_terms: &[
            "parallel",
            "concurrency",
            "concurrent",
            "throughput",
            "latency",
            "distributed computing",
            "cluster",
            "cache coherence",
            "scheduling",
            "hardware accelerator",
            "fpga",
            "gpu",
            "thread",
            "vectorization",
        ],
    },
    FieldRule {
        label: "Marketing",
        strong_terms: &[
            "marketing",
            "consumer behavior",
            "consumer behaviour",
            "brand loyalty",
            "brand perception",
            "brand equity",
            "advertising",
            "digital marketing",
            "omnichannel",
            "attribution modeling",
            "purchase intention",
            "customer retention",
            "e-commerce",
            "mercadeo",
            "mercadotecnia",
        ],
        medium_terms: &[
            "consumer",
            "brand",
            "customer",
            "retail",
            "pricing",
            "promotion",
            "campaign",
            "conversion",
            "segmentation",
            "influencer",
            "sales",
            "market share",
            "buyer",
        ],
    },
    FieldRule {
        label: "Psicología",
        strong_terms: &[
            "psychology",
            "psychological",
            "psicología",
            "psicologico",
            "cognitive load",
            "cognitive bias",
            "mental health",
            "psychometric",
            "behavioral economics",
            "behavioural",
            "neuropsychology",
            "clinical psychology",
            "developmental psychology",
            "social psychology",
            "psychotherapy",
        ],
        medium_terms: &[
            "cognitive",
            "perception",
            "emotion",
            "anxiety",
            "depression",
            "motivation",
            "memory",
            "attention",
            "resilience",
            "personality",
            "mindfulness",
            "self-efficacy",
            "behavior",
            "behaviour",
            "well-being",
            "wellbeing",
            "stress",
        ],
    },
    FieldRule {
        label: "Sociología",
        strong_terms: &[
            "sociology",
            "sociological",
            "sociología",
            "social capital",
            "social inequality",
            "ethnography",
            "ethnographic",
            "social movement",
            "stratification",
            "micro-communities",
            "social cohesion",
            "cs.si",
            "physics.soc-ph",
        ],
        medium_terms: &[
            "community",
            "communities",
            "society",
            "cultural",
            "culture",
            "migration",
            "gender",
            "civic",
            "public policy",
            "governance",
            "institution",
            "social network",
            "social media",
            "identity",
            "inequality",
            "collective",
            "demographic",
        ],
    },
    FieldRule {
        label: "Inteligencia Artificial",
        strong_terms: &[
            "artificial intelligence",
            "machine learning",
            "deep learning",
            "large language model",
            "neural network",
            "reinforcement learning",
            "computer vision",
            "natural language processing",
            "generative ai",
            "transformer",
            "cs.ai",
            "cs.lg",
            "cs.cv",
            "cs.cl",
        ],
        medium_terms: &[
            "llm",
            "agentic",
            "embedding",
            "classification",
            "diffusion",
            "inference",
            "fine-tuning",
            "prompt",
            "reasoning",
            "autonomous",
            "robotics",
            "model training",
        ],
    },
    FieldRule {
        label: "Ingeniería de Software",
        strong_terms: &[
            "software engineering",
            "software architecture",
            "programming language",
            "static analysis",
            "unit testing",
            "code generation",
            "cs.se",
            "cs.pl",
        ],
        medium_terms: &[
            "software",
            "developer",
            "compiler",
            "codebase",
            "debugging",
            "refactoring",
            "microservices",
            "repository",
            "devops",
            "api design",
        ],
    },
    FieldRule {
        label: "Economía y Negocios",
        strong_terms: &[
            "microeconomics",
            "macroeconomics",
            "econometrics",
            "financial market",
            "corporate governance",
            "supply chain",
            "entrepreneurship",
            "econ.",
            "q-fin.",
        ],
        medium_terms: &[
            "economic",
            "economy",
            "finance",
            "investment",
            "firm",
            "business",
            "management",
            "productivity",
            "gdp",
            "trade",
            "inflation",
            "innovation management",
        ],
    },
    FieldRule {
        label: "Educación",
        strong_terms: &[
            "pedagogy",
            "pedagogical",
            "higher education",
            "microlearning",
            "curriculum",
            "efl/esl",
            "language education",
            "educational technology",
            "classroom",
            "educación",
        ],
        medium_terms: &[
            "students",
            "student",
            "teaching",
            "teacher",
            "school",
            "university",
            "academic achievement",
            "instructional",
            "learner",
        ],
    },
    FieldRule {
        label: "Salud y Medicina",
        strong_terms: &[
            "clinical trial",
            "epidemiology",
            "biomedical",
            "public health",
            "diagnosis",
            "pathology",
            "pharmacology",
            "oncology",
            "cardiology",
        ],
        medium_terms: &[
            "patient",
            "patients",
            "hospital",
            "medical",
            "healthcare",
            "disease",
            "treatment",
            "therapy",
            "syndrome",
            "nursing",
        ],
    },
    FieldRule {
        label: "Ciencias Exactas",
        strong_terms: &[
            "quantum mechanics",
            "astrophysics",
            "topology",
            "algebraic geometry",
            "differential equation",
            "statistical physics",
            "math.",
            "quant-ph",
        ],
        medium_terms: &[
            "quantum",
            "theorem",
            "polynomial",
            "stochastic",
            "matrix",
            "eigenvalue",
            "spectroscopy",
            "thermodynamics",
            "particle",
        ],
    },
];

/// Determines the primary and optional secondary academic field/affinity tags
/// for a paper based on its title, abstract, and source topics/categories.
pub fn classify_field_tags(paper: &Paper) -> (String, Option<String>) {
    let title_lower = paper.title.to_lowercase();
    let topics_lower = format!(
        "{} {}",
        paper.topic.to_lowercase(),
        paper
            .topics
            .iter()
            .map(|t| t.to_lowercase())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let abstract_lower = paper.abstract_text.as_deref().unwrap_or("").to_lowercase();

    let mut ranked: Vec<(&'static str, i32)> = Vec::with_capacity(FIELD_RULES.len());

    for rule in FIELD_RULES {
        let mut score = 0;
        for term in rule.strong_terms {
            if topics_lower.contains(term) {
                score += 6;
            }
            if title_lower.contains(term) {
                score += 5;
            }
            if abstract_lower.contains(term) {
                score += 3;
            }
        }
        for term in rule.medium_terms {
            if topics_lower.contains(term) {
                score += 3;
            }
            if title_lower.contains(term) {
                score += 2;
            }
            if abstract_lower.contains(term) {
                score += 1;
            }
        }
        if score > 0 {
            ranked.push((rule.label, score));
        }
    }

    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));

    if let Some(&(best_label, best_score)) = ranked.first() {
        if best_score >= 2 {
            let secondary = ranked
                .get(1)
                .filter(|(_, sec_score)| *sec_score >= 4 && *sec_score * 10 >= best_score * 4)
                .map(|(sec_label, _)| (*sec_label).to_string());
            return (best_label.to_string(), secondary);
        }
    }

    // Fallback: keep primary topic if it's human-readable (not an arXiv code like "cs.CV")
    let raw = paper.topic.trim();
    let fallback = if !raw.is_empty()
        && !raw.contains('.')
        && !raw.eq_ignore_ascii_case("general")
        && !raw.eq_ignore_ascii_case("open access")
    {
        raw.to_string()
    } else {
        "Interdisciplinario".to_string()
    };
    (fallback, None)
}

/// Determines the primary academic field/affinity tag for a paper.
pub fn classify_field_tag(paper: &Paper) -> String {
    classify_field_tags(paper).0
}

pub fn enrich_paper_field_tag(paper: &mut Paper) {
    let (primary, secondary) = classify_field_tags(paper);
    paper.field_tag = Some(primary);
    paper.secondary_field_tag = secondary;
}
