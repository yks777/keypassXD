//! Trait de importador e registro de formatos suportados.

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;

/// Resultado de uma detecção/validação de formato antes da importação completa.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FormatDetection {
    pub format: String,
    pub confidence: f32, // 0.0 .. 1.0
    pub entry_count: Option<usize>,
    pub notes: Option<String>,
}

/// Resultado bruto de um importador: lista de DeepEntry prontos para inserção.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportPayload {
    pub entries: Vec<DeepEntry>,
    pub groups: Vec<Vec<String>>, // caminhos de grupo detectados
    pub warnings: Vec<String>,
}

/// Resultado final da importação (para o frontend).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportResultDto {
    pub entries_imported: usize,
    pub groups_created: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

/// Trait implementado por cada importador de formato externo.
pub trait Importer: Send + Sync {
    /// Nome do formato (ex.: "Bitwarden", "1Password").
    fn name(&self) -> &str;
    /// Extensões de arquivo aceitas (ex.: ["json", "csv"]).
    fn extensions(&self) -> Vec<&str>;
    /// Detecta se o arquivo/texto parece ser deste formato.
    fn detect(&self, text: &str) -> Result<FormatDetection, ImportExportError>;
    /// Converte o texto em um ImportPayload (sem tocar no cofre).
    fn parse(&self, text: &str) -> Result<ImportPayload, ImportExportError>;
}

/// Registro de importadores disponíveis.
#[derive(Default)]
pub struct ImporterRegistry {
    importers: Vec<Box<dyn Importer>>,
}

impl ImporterRegistry {
    pub fn new() -> Self {
        Self {
            importers: Vec::new(),
        }
    }

    pub fn register(&mut self, importer: Box<dyn Importer>) {
        self.importers.push(importer);
    }

    pub fn list(&self) -> Vec<(String, Vec<String>)> {
        self.importers
            .iter()
            .map(|i| (i.name().to_string(), i.extensions().iter().map(|e| e.to_string()).collect()))
            .collect()
    }

    /// Tenta detectar o formato de um texto, retornando o melhor match.
    pub fn detect(&self, text: &str) -> Result<Option<FormatDetection>, ImportExportError> {
        let mut best: Option<(f32, FormatDetection)> = None;
        for imp in &self.importers {
            match imp.detect(text) {
                Ok(det) if det.confidence > 0.0 => {
                    if best.as_ref().map_or(true, |(c, _)| det.confidence > *c) {
                        best = Some((det.confidence, det));
                    }
                }
                _ => {}
            }
        }
        Ok(best.map(|(_, d)| d))
    }

    /// Encontra o importador pelo nome.
    pub fn find_by_name(&self, name: &str) -> Option<&dyn Importer> {
        self.importers.iter().find(|i| i.name() == name).map(|i| i.as_ref())
    }

    /// Encontra o importador por extensão de arquivo.
    pub fn find_by_extension(&self, ext: &str) -> Option<&dyn Importer> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        self.importers
            .iter()
            .find(|i| i.extensions().iter().any(|e| e.eq_ignore_ascii_case(&ext)))
            .map(|i| i.as_ref())
    }
}
