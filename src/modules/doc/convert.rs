use super::*;

// ════════════════════════════════════════════════════════════════════════
//  MAIN CONVERSION (pure Rust — without pandoc)
// ════════════════════════════════════════════════════════════════════════

/// General conversion: detects input/output formats and converts
pub fn convertir(input: &Path, output: &Path) -> Result<(), String> {
    crate::log_info(&format!(
        "doc::convertir | {:?} -> {}",
        input,
        output.display()
    ));

    let fmt_in = detecter_format_entree(input);
    let fmt_out = detecter_format_sortie(output);

    let result = match (fmt_in, fmt_out) {
        // ── To PDF ────
        (Some(FormatEntree::Md), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|t| {
                let html = md_vers_html(&t);
                let texte = html_vers_texte(&html);
                texte_vers_pdf(&texte, output)
            })
        }
        (Some(FormatEntree::Html), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|html| {
                let texte = html_vers_texte(&html);
                texte_vers_pdf(&texte, output)
            })
        }
        (Some(FormatEntree::Txt) | Some(FormatEntree::Log) | Some(FormatEntree::Csv) |
         Some(FormatEntree::Json) | Some(FormatEntree::Yaml) | Some(FormatEntree::Tex) |
         Some(FormatEntree::Rst) | Some(FormatEntree::Typst), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|t| texte_vers_pdf(&t, output))
        }
        // ── From DOCX / ODT, keeping formatting ────
        (Some(entree @ (FormatEntree::Docx | FormatEntree::Dotx | FormatEntree::Odt)), Some(sortie)) => {
            convertir_bureautique(input, output, entree, sortie)
        }
        (Some(FormatEntree::Pptx), Some(FormatSortie::Pdf)) => {
            office_vers_pdf(input, output, office2pdf::config::Format::Pptx)
        }

        // ── From PDF, keeping headings and images ────
        (Some(FormatEntree::Pdf), Some(sortie @ (FormatSortie::Docx | FormatSortie::Odt | FormatSortie::Rtf | FormatSortie::Epub | FormatSortie::Html | FormatSortie::Md))) => {
            lire_pdf(input).and_then(|c| ecrire_riche(&c, output, sortie))
        }

        // ── To HTML ────
        (Some(FormatEntree::Md), Some(FormatSortie::Html)) => {
            lire_texte(input).map(|t| {
                let html = md_vers_html(&t);
                let full = format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"></head><body>\n{}\n</body></html>", html);
                std::fs::write(output, full)
                    .map_err(|e| format!("Write error: {}", e))
            }).and_then(|r| r)
        }
        (Some(FormatEntree::Txt) | Some(FormatEntree::Log) | Some(FormatEntree::Csv) |
         Some(FormatEntree::Json) | Some(FormatEntree::Yaml) | Some(FormatEntree::Tex) |
         Some(FormatEntree::Rst) | Some(FormatEntree::Typst), Some(FormatSortie::Html)) => {
            lire_texte(input).and_then(|t| {
                let html = texte_vers_html(&t);
                std::fs::write(output, html).map_err(|e| format!("Write error: {}", e))
            })
        }
        // ── To Markdown ────
        (Some(FormatEntree::Html), Some(FormatSortie::Md)) => {
            lire_texte(input).and_then(|html| {
                let md = html_vers_md(&html)?;
                std::fs::write(output, md).map_err(|e| format!("Write error: {}", e))
            })
        }
        // ── To plain text ────
        (Some(FormatEntree::Html), Some(FormatSortie::Plain)) => {
            lire_texte(input).and_then(|html| {
                let texte = html_vers_texte(&html);
                std::fs::write(output, texte).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Md), Some(FormatSortie::Plain)) => {
            lire_texte(input).and_then(|md| {
                let html = md_vers_html(&md);
                let texte = html_vers_texte(&html);
                std::fs::write(output, texte).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Pdf), Some(FormatSortie::Plain | FormatSortie::Tex)) => {
            lire_pdf_texte(input).and_then(|t| {
                std::fs::write(output, t).map_err(|e| format!("Write error: {}", e))
            })
        }

        // ── From Markdown, keeping formatting ────
        (Some(FormatEntree::Md), Some(sortie @ (FormatSortie::Docx | FormatSortie::Odt | FormatSortie::Rtf | FormatSortie::Epub))) => {
            lire_markdown(input).and_then(|c| ecrire_riche(&c, output, sortie))
        }

        (Some(FormatEntree::Pptx), _) => Err(format!("PPTX can only be converted to PDF: {:?}", input)),

        // ── From other formats: plain paragraphs ────
        (_, Some(sortie @ (FormatSortie::Docx | FormatSortie::Odt | FormatSortie::Rtf | FormatSortie::Epub))) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_riche(&paragraphes(&t), output, sortie))
        }

        // ── Direct copy: same format, or text to a text format ────
        (Some(FormatEntree::Pdf), Some(FormatSortie::Pdf))
        | (Some(FormatEntree::Html), Some(FormatSortie::Html))
        | (
            Some(
                FormatEntree::Txt
                | FormatEntree::Log
                | FormatEntree::Csv
                | FormatEntree::Json
                | FormatEntree::Yaml
                | FormatEntree::Md
                | FormatEntree::Html
                | FormatEntree::Tex
                | FormatEntree::Rst
                | FormatEntree::Typst,
            ),
            Some(FormatSortie::Md | FormatSortie::Plain | FormatSortie::Tex),
        ) => copier(input, output),

        _ => Err(format!("Unsupported conversion: {:?} -> {}", input, output.display())),
    };

    match result {
        Ok(()) => {
            crate::log_info(&format!(
                "doc::convertir OK | {:?} -> {}",
                input,
                output.display()
            ));
            Ok(())
        }
        Err(e) => {
            crate::log_error(&format!("doc::convertir FAILED | {}", e));
            Err(e)
        }
    }
}

/// PPTX or DOCX → PDF with layout, images, tables and charts (office2pdf)
fn office_vers_pdf(
    input: &Path,
    output: &Path,
    format: office2pdf::config::Format,
) -> Result<(), String> {
    let data = std::fs::read(input).map_err(|e| format!("Read error {:?}: {}", input, e))?;
    // A malformed file must not take the job thread down with it
    let converted = std::panic::catch_unwind(|| {
        office2pdf::convert_bytes(
            &data,
            format,
            &office2pdf::config::ConvertOptions::default(),
        )
    })
    .map_err(|_| format!("Office conversion crashed: {:?}", input))?
    .map_err(|e| format!("Office conversion failed: {}", e))?;
    for warning in &converted.warnings {
        crate::log_warn(&format!("doc::office_vers_pdf | {:?}", warning));
    }
    std::fs::write(output, converted.pdf).map_err(|e| format!("Write error: {}", e))
}

fn ecrire_riche(content: &Contenu, output: &Path, sortie: FormatSortie) -> Result<(), String> {
    let ecrire =
        |text: String| std::fs::write(output, text).map_err(|e| format!("Write error: {}", e));
    match sortie {
        FormatSortie::Docx => ecrire_docx(content, output),
        FormatSortie::Odt => ecrire_odt(content, output),
        FormatSortie::Rtf => ecrire_rtf(content, output),
        FormatSortie::Epub => ecrire_epub(content, output),
        FormatSortie::Html => ecrire(format!(
            "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"></head><body>\n{}</body></html>",
            blocs_vers_html(&content.blocks)
        )),
        FormatSortie::Md => ecrire(blocs_vers_md(&content.blocks)),
        FormatSortie::Plain | FormatSortie::Tex => ecrire(blocs_vers_texte(&content.blocks)),
        // office2pdf renders the DOCX written from the content
        FormatSortie::Pdf => {
            let tmp = chemin_temporaire(output, "docx");
            let result = ecrire_docx(content, &tmp)
                .and_then(|()| office_vers_pdf(&tmp, output, office2pdf::config::Format::Docx));
            nettoyer_temp(&tmp);
            result
        }
    }
}

fn convertir_bureautique(
    input: &Path,
    output: &Path,
    entree: FormatEntree,
    sortie: FormatSortie,
) -> Result<(), String> {
    let odt = matches!(entree, FormatEntree::Odt);
    match sortie {
        FormatSortie::Pdf if !odt => {
            office_vers_pdf(input, output, office2pdf::config::Format::Docx)
        }
        FormatSortie::Docx if !odt => copier(input, output),
        FormatSortie::Odt if odt => copier(input, output),
        _ => {
            let content = if odt {
                lire_odt(input)?
            } else {
                lire_docx(input)?
            };
            ecrire_riche(&content, output, sortie)
        }
    }
}

/// Plain lines as paragraphs, for the formats that carry no formatting
fn paragraphes(texte: &str) -> Contenu {
    let blocks = texte
        .lines()
        .map(|line| {
            let mut inlines = Vec::new();
            push_text(&mut inlines, line, Style::default());
            Block::Paragraph(Para {
                inlines,
                ..Para::default()
            })
        })
        .collect();
    Contenu {
        blocks,
        page: Page::default(),
    }
}

fn lire_markdown(input: &Path) -> Result<Contenu, String> {
    let folder = input.parent().unwrap_or(Path::new("."));
    lire_texte(input).map(|t| Contenu {
        blocks: md_vers_blocs(&t, folder),
        page: Page::default(),
    })
}

fn copier(input: &Path, output: &Path) -> Result<(), String> {
    std::fs::copy(input, output)
        .map(|_| ())
        .map_err(|e| format!("Copy error: {}", e))
}

/// Conversion with explicit formats
pub fn convertir_avec_formats(
    input: &Path,
    output: &Path,
    _format_entree: Option<FormatEntree>,
    _format_sortie: Option<FormatSortie>,
) -> Result<(), String> {
    // Delegates to convertir(), which detects formats from extensions
    convertir(input, output)
}

/// Extracts the plain text of a document
pub fn extraire_texte(input: &Path, output: &Path) -> Result<(), String> {
    let result = match detecter_format_entree(input) {
        Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => {
            lire_docx(input).map(|c| blocs_vers_texte(&c.blocks))
        }
        Some(FormatEntree::Odt) => lire_odt(input).map(|c| blocs_vers_texte(&c.blocks)),
        Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
        Some(FormatEntree::Md) => lire_texte(input).map(|t| {
            let html = md_vers_html(&t);
            html_vers_texte(&html)
        }),
        Some(FormatEntree::Pdf) => lire_pdf_texte(input),
        _ => lire_texte(input),
    };
    match result {
        Ok(texte) => std::fs::write(output, texte).map_err(|e| format!("Write error: {}", e)),
        Err(e) => {
            crate::log_error(&format!("doc::extraire_texte FAILED | {}", e));
            Err(e)
        }
    }
}

// Compatibility functions (dead code but kept for the API)
pub fn convertir_csv(input: &Path, output: &Path, _fmt: FormatSortie) -> Result<(), String> {
    convertir(input, output)
}
pub fn traiter_log(input: &Path, output: &Path) -> Result<(), String> {
    convertir(input, output)
}
pub fn convertir_yaml(input: &Path, output: &Path, _fmt: FormatSortie) -> Result<(), String> {
    convertir(input, output)
}
pub fn convertir_typst(input: &Path, output: &Path, _fmt: FormatSortie) -> Result<(), String> {
    convertir(input, output)
}
pub fn convertir_pdf(input: &Path, output: &Path, _fmt: FormatSortie) -> Result<(), String> {
    convertir(input, output)
}
pub fn convertir_vers_pdf(
    input: &Path,
    _format_entree: Option<FormatEntree>,
) -> Result<String, String> {
    let output = input.with_extension("pdf");
    convertir(input, &output)?;
    Ok(output.to_string_lossy().to_string())
}
