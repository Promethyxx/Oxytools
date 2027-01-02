use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lopdf::content::{Content, Operation};
use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};
use lopdf::{Document, Object, ObjectId, SaveOptions, Stream, dictionary};

/// Largest PDF stream unpacked in memory.
const MAX_STREAM: usize = 256 * 1024 * 1024;

mod convert;
mod helvetica_metrics;
mod model;
mod office;
mod pdf_core;
mod pdf_document;
mod pdf_gen;
mod pdf_images;
mod pdf_pages;
mod pdf_read;
mod text;
mod writers;

pub use convert::*;
use model::*;
use office::*;
use pdf_core::*;
pub use pdf_document::*;
use pdf_gen::*;
use pdf_images::*;
pub use pdf_pages::*;
use pdf_read::*;
pub(crate) use text::html_vers_texte;
use text::*;
use writers::*;

// ════════════════════════════════════════════════════════════════════════
//  ENUMS FORMATS
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy)]
pub enum FormatEntree {
    Docx,
    Csv,
    Dotx,
    Json,
    Log,
    Md,
    Odt,
    Typst,
    Yaml,
    Html,
    Tex,
    Rst,
    Pdf,
    Pptx,
    Txt,
}

#[derive(Debug, Clone, Copy)]
pub enum FormatSortie {
    Docx,
    Html,
    Md,
    Odt,
    Tex,
    Plain,
    Pdf,
    Rtf,
    Epub,
}

pub fn detecter_format_entree(path: &Path) -> Option<FormatEntree> {
    path.extension()?
        .to_str()
        .and_then(|ext| match ext.to_lowercase().as_str() {
            "docx" => Some(FormatEntree::Docx),
            "dotx" => Some(FormatEntree::Dotx),
            "csv" => Some(FormatEntree::Csv),
            "json" => Some(FormatEntree::Json),
            "log" => Some(FormatEntree::Log),
            "md" | "markdown" => Some(FormatEntree::Md),
            "odt" => Some(FormatEntree::Odt),
            "typst" | "typ" => Some(FormatEntree::Typst),
            "yaml" | "yml" => Some(FormatEntree::Yaml),
            "html" | "htm" => Some(FormatEntree::Html),
            "tex" => Some(FormatEntree::Tex),
            "rst" => Some(FormatEntree::Rst),
            "pdf" => Some(FormatEntree::Pdf),
            "pptx" => Some(FormatEntree::Pptx),
            "txt" | "text" | "nfo" => Some(FormatEntree::Txt),
            _ => None,
        })
}

pub fn detecter_format_sortie(output: &Path) -> Option<FormatSortie> {
    output
        .extension()?
        .to_str()
        .and_then(|ext| match ext.to_lowercase().as_str() {
            "docx" => Some(FormatSortie::Docx),
            "html" | "htm" => Some(FormatSortie::Html),
            "md" | "markdown" => Some(FormatSortie::Md),
            "odt" => Some(FormatSortie::Odt),
            "tex" => Some(FormatSortie::Tex),
            "txt" => Some(FormatSortie::Plain),
            "rtf" => Some(FormatSortie::Rtf),
            "epub" => Some(FormatSortie::Epub),
            "pdf" => Some(FormatSortie::Pdf),
            _ => None,
        })
}
