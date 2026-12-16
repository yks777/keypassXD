//! Módulo de importação/exportação avançada (Fase 3, Módulos 2 e 3).
//!
//! Suporta importadores independentes por formato (Bitwarden, 1Password,
//! Proton Pass, KeePass XML, CSV/JSON genéricos) e exportadores para
//! formatos interoperáveis (CSV, JSON, XML, HTML, KDBX).
//! Todas as operações ocorrem no backend; o frontend nunca lê arquivos de
//! origem diretamente.

mod duplicates;
mod errors;
mod export;
pub mod commands;
mod importer;
mod mapping;
mod preview;
mod validation;

pub use duplicates::{find_duplicates, DuplicateMatch};
pub use errors::ImportExportError;
pub use export::{
    default_registry as default_exporter_registry, ExportResult, ExportSelection, Exporter,
    ExporterRegistry,
};
pub use importer::{FormatDetection, ImportPayload, ImportResultDto, Importer, ImporterRegistry};
pub use mapping::{bitwarden_mapping, onepassword_mapping, proton_pass_mapping, FormatMapping, FieldMapping};
pub use preview::{build_preview, CandidatePreview, DuplicatePreview, ImportPreview};
pub use validation::{sanitize_group_path, validate_payload, ValidationReport};

mod formats;
pub use formats::{
    bitwarden::BitwardenImporter,
    generic_json::GenericJsonImporter,
    keepass_xml::KeePassXmlImporter,
    onepassword::OnePasswordImporter,
    proton_pass::ProtonPassImporter,
};

/// Cria um registro com todos os importadores nativos disponíveis.
pub fn default_registry() -> ImporterRegistry {
    let mut reg = ImporterRegistry::new();
    reg.register(Box::new(BitwardenImporter));
    reg.register(Box::new(OnePasswordImporter));
    reg.register(Box::new(ProtonPassImporter));
    reg.register(Box::new(KeePassXmlImporter));
    reg.register(Box::new(GenericJsonImporter));
    reg
}
