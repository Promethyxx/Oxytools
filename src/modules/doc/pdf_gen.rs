use super::helvetica_metrics::HELVETICA;
use super::*;

// ════════════════════════════════════════════════════════════════════════
//  PDF GENERATOR (pure lopdf — builtin fonts)
// ════════════════════════════════════════════════════════════════════════

const PAGE_W: f64 = 595.0;
const PAGE_H: f64 = 842.0;
const MARGE: f64 = 50.0;
const TAILLE_POLICE: f64 = 11.0;
const INTERLIGNE: f64 = TAILLE_POLICE * 1.4;

/// Generates a PDF from plain text, with line wrapping and pagination
pub(super) fn texte_vers_pdf(texte: &str, output: &Path) -> Result<(), String> {
    let texte: String = texte
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t' | '\u{c}'))
        .collect::<String>()
        .replace('\t', "    ");

    let perdus = texte
        .chars()
        .filter(|&c| {
            c != '?'
                && !matches!(c, '\n' | '\r' | '\u{c}')
                && encoder_winansi(c.encode_utf8(&mut [0u8; 4])) == *b"?"
        })
        .count();
    if perdus > 0 {
        crate::log_warn(&format!(
            "texte_vers_pdf | {} character(s) outside WinAnsi written as '?'",
            perdus
        ));
    }

    let largeur_utile = PAGE_W - 2.0 * MARGE;
    let lignes_par_page = (((PAGE_H - 2.0 * MARGE) / INTERLIGNE) as usize).max(1);

    let segments: Vec<&str> = texte.split('\u{c}').collect();
    let mut pages_contenu: Vec<Vec<String>> = Vec::new();
    for (i, segment) in segments.iter().enumerate() {
        if i > 0 && i + 1 == segments.len() && segment.is_empty() {
            continue;
        }
        let lignes = decouper_texte(segment, TAILLE_POLICE, largeur_utile);
        for bloc in lignes.chunks(lignes_par_page) {
            pages_contenu.push(bloc.to_vec());
        }
    }
    if pages_contenu.is_empty() {
        pages_contenu.push(Vec::new());
    }

    let mut doc = Document::with_version("1.5");
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let pages_id = doc.new_object_id();

    let mut page_ids = Vec::with_capacity(pages_contenu.len());
    for page_lignes in &pages_contenu {
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), TAILLE_POLICE.into()]),
            Operation::new("TL", vec![INTERLIGNE.into()]),
            Operation::new(
                "Td",
                vec![MARGE.into(), (PAGE_H - MARGE - TAILLE_POLICE).into()],
            ),
        ];
        for ligne in page_lignes {
            ops.push(Operation::new(
                "Tj",
                vec![Object::string_literal(encoder_winansi(ligne))],
            ));
            ops.push(Operation::new("T*", vec![]));
        }
        ops.push(Operation::new("ET", vec![]));

        let content_bytes = Content { operations: ops }
            .encode()
            .map_err(|e| format!("Encoding error: {}", e))?;
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => vec![0.into(), 0.into(), PAGE_W.into(), PAGE_H.into()],
            "Resources" => dictionary! {
                "Font" => dictionary! { "F1" => Object::Reference(font_id) },
            },
            "Contents" => Object::Reference(stream_id),
        });
        page_ids.push(page_id);
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),
            "Count" => Object::Integer(page_ids.len() as i64),
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();

    sauvegarder(&mut doc, output)
}

/// Advance of `texte` in Helvetica at `taille` points, from the standard metrics
pub(super) fn largeur_texte(texte: &str, taille: f64) -> f64 {
    let somme: u32 = encoder_winansi(texte)
        .iter()
        .map(|&b| u32::from(HELVETICA[usize::from(b)]))
        .sum();
    f64::from(somme) * taille / 1000.0
}

/// Greedy line breaking within `largeur` points; words wider than a line are broken by character
pub(super) fn decouper_texte(texte: &str, taille: f64, largeur: f64) -> Vec<String> {
    let mut lignes = Vec::new();
    let espace = largeur_texte(" ", taille);
    for paragraphe in texte.replace("\r\n", "\n").split(['\n', '\r']) {
        let mut ligne = String::new();
        let mut largeur_ligne = 0.0;
        let mut debut = true;
        for mot in paragraphe.split(' ') {
            let largeur_mot = largeur_texte(mot, taille);
            let candidat = if debut {
                largeur_mot
            } else {
                largeur_ligne + espace + largeur_mot
            };
            if candidat <= largeur {
                if !debut {
                    ligne.push(' ');
                }
                ligne.push_str(mot);
                largeur_ligne = candidat;
                debut = false;
                continue;
            }
            if ligne.trim().is_empty() {
                ligne.clear();
            } else {
                lignes.push(std::mem::take(&mut ligne));
            }
            largeur_ligne = 0.0;
            for c in mot.chars() {
                let largeur_c = largeur_texte(c.encode_utf8(&mut [0u8; 4]), taille);
                if !ligne.is_empty() && largeur_ligne + largeur_c > largeur {
                    lignes.push(std::mem::take(&mut ligne));
                    largeur_ligne = 0.0;
                }
                ligne.push(c);
                largeur_ligne += largeur_c;
            }
            debut = ligne.is_empty();
        }
        lignes.push(ligne);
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
