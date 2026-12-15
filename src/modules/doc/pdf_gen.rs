use super::*;

// ════════════════════════════════════════════════════════════════════════
//  PDF GENERATOR (pure lopdf — builtin fonts)
// ════════════════════════════════════════════════════════════════════════

/// Generates a PDF from plain text, with line wrapping and pagination
pub(super) fn texte_vers_pdf(texte: &str, output: &Path) -> Result<(), String> {
    let mut doc = Document::with_version("1.5");

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    let font_bold_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });

    // A4 dimensions in points
    let page_w = 595.0_f64;
    let page_h = 842.0_f64;
    let marge_gauche = 50.0_f64;
    let marge_droite = 50.0_f64;
    let marge_haut = 50.0_f64;
    let marge_bas = 50.0_f64;
    let taille_police = 11.0_f64;
    let interligne = taille_police * 1.4;
    let largeur_utile = page_w - marge_gauche - marge_droite;
    // Approximation: ~0.5 * font_size per character in Helvetica
    let chars_par_ligne = (largeur_utile / (taille_police * 0.5)) as usize;

    let lignes = decouper_texte(texte, chars_par_ligne);
    let lignes_par_page = ((page_h - marge_haut - marge_bas) / interligne) as usize;

    let pages_contenu: Vec<Vec<&str>> = lignes
        .chunks(lignes_par_page)
        .map(|c| c.iter().map(|s| s.as_str()).collect())
        .collect();

    if pages_contenu.is_empty() {
        // Empty document: one blank page
        let content = Content { operations: vec![] };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Encoding error: {}", e))?;
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
        let resources = dictionary! {
            "Font" => dictionary! {
                "F1" => Object::Reference(font_id),
            },
        };
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources,
            "Contents" => Object::Reference(stream_id),
        });
        let pages_id = doc.add_object(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page_id)],
            "Count" => Object::Integer(1),
        });
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
        });
        doc.trailer.set("Root", catalog_id);
        return sauvegarder(&mut doc, output);
    }

    let mut page_ids = Vec::new();
    for page_lignes in &pages_contenu {
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), taille_police.into()]),
            Operation::new("TL", vec![interligne.into()]),
            Operation::new(
                "Td",
                vec![marge_gauche.into(), (page_h - marge_haut).into()],
            ),
        ];

        for ligne in page_lignes {
            // Encode to WinAnsi (replace unsupported characters)
            let encoded = encoder_winansi(ligne);
            ops.push(Operation::new("Tj", vec![Object::string_literal(encoded)]));
            ops.push(Operation::new("T*", vec![]));
        }

        ops.push(Operation::new("ET", vec![]));

        let content = Content { operations: ops };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Encoding error: {}", e))?;
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

        let resources = dictionary! {
            "Font" => dictionary! {
                "F1" => Object::Reference(font_id),
                "F2" => Object::Reference(font_bold_id),
            },
        };

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources,
            "Contents" => Object::Reference(stream_id),
        });
        page_ids.push(page_id);
    }

    let pages_id = doc.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),
        "Count" => Object::Integer(page_ids.len() as i64),
    });

    for &pid in &page_ids {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(pid) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();

    sauvegarder(&mut doc, output)
}

/// Splits text into lines respecting a max width in characters
pub(super) fn decouper_texte(texte: &str, max_chars: usize) -> Vec<String> {
    let mut lignes = Vec::new();
    for ligne_brute in texte.lines() {
        if ligne_brute.is_empty() {
            lignes.push(String::new());
            continue;
        }
        let mut restant = ligne_brute;
        while !restant.is_empty() {
            if restant.len() <= max_chars {
                lignes.push(restant.to_string());
                break;
            }
            // Look for the last space before the limit
            let point_coupe = restant[..max_chars].rfind(' ').unwrap_or(max_chars);
            lignes.push(restant[..point_coupe].to_string());
            restant = restant[point_coupe..].trim_start();
        }
    }
    lignes
}

/// Encodes a string for WinAnsi (PDF Type1 builtin)
/// Replaces unsupported UTF-8 characters with '?'
pub(super) fn encoder_winansi(texte: &str) -> Vec<u8> {
    texte
        .chars()
        .map(|c| {
            match c as u32 {
                // Standard ASCII
                0x20..=0x7E => c as u8,
                // WinAnsi 0x80-0x9F (cp1252 specific)
                0x20AC => 0x80, // €
                0x201A => 0x82, // ‚
                0x0192 => 0x83, // ƒ
                0x201E => 0x84, // „
                0x2026 => 0x85, // …
                0x2020 => 0x86, // †
                0x2021 => 0x87, // ‡
                0x02C6 => 0x88, // ˆ
                0x2030 => 0x89, // ‰
                0x0160 => 0x8A, // Š
                0x2039 => 0x8B, // ‹
                0x0152 => 0x8C, // Œ
                0x017D => 0x8E, // Ž
                0x2018 => 0x91, // '
                0x2019 => 0x92, // '
                0x201C => 0x93, // "
                0x201D => 0x94, // "
                0x2022 => 0x95, // •
                0x2013 => 0x96, // –
                0x2014 => 0x97, // —
                0x02DC => 0x98, // ˜
                0x2122 => 0x99, // ™
                0x0161 => 0x9A, // š
                0x203A => 0x9B, // ›
                0x0153 => 0x9C, // œ
                0x017E => 0x9E, // ž
                0x0178 => 0x9F, // Ÿ
                // Latin-1 0xA0-0xFF (identical in WinAnsi and Unicode)
                0xA0..=0xFF => c as u8,
                // Tab → space
                0x09 => 0x20,
                // Everything else
                _ => b'?',
            }
        })
        .collect()
}
