use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("Recurso no encontrado: {0}")]
    NotFound(String),

    #[error("Entrada inválida: {0}")]
    InvalidInput(String),

    #[error("No autorizado: {0}")]
    Unauthorized(String),

    #[error("Conflicto: {0}")]
    Conflict(String),

    #[error("URL externa bloqueada por seguridad: {0}")]
    UnsafeUrl(String),

    #[error("Error consultando fuente externa: {0}")]
    ExternalSource(String),

    #[error("Error de persistencia: {0}")]
    Storage(String),

    #[error("Error al extraer contenido: {0}")]
    Extraction(String),
}
