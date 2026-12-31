use super::*;
use crate::modules::doc::PositionNumero;

// ════════════════════════════════════════════════════════════════════════
//  PDF PROTECT — AES-256, V5
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_proteger_interne(
    input: &Path,
    output: &Path,
    mot_de_passe_owner: &str,
    mot_de_passe_user: &str,
    autoriser_impression: bool,
    autoriser_copie: bool,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let mut perms = Permissions::empty();
    if autoriser_impression {
        perms |= Permissions::PRINTABLE;
        perms |= Permissions::PRINTABLE_IN_HIGH_QUALITY;
    }
    if autoriser_copie {
        perms |= Permissions::COPYABLE;
        perms |= Permissions::COPYABLE_FOR_ACCESSIBILITY;
    }

    let mut cle = [0u8; 32];
    getrandom::fill(&mut cle).map_err(|e| format!("Random generator error: {}", e))?;

    if doc.trailer.get(b"ID").is_err() {
        let mut identifiant = [0u8; 16];
        getrandom::fill(&mut identifiant).map_err(|e| format!("Random generator error: {}", e))?;
        let chaine = Object::String(identifiant.to_vec(), lopdf::StringFormat::Hexadecimal);
        doc.trailer
            .set("ID", Object::Array(vec![chaine.clone(), chaine]));
    }

    let crypt_filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let version = EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), crypt_filter)]),
        file_encryption_key: &cle,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: mot_de_passe_owner,
        user_password: mot_de_passe_user,
        permissions: perms,
    };

    let state =
        EncryptionState::try_from(version).map_err(|e| format!("Encryption setup error: {}", e))?;

    doc.encrypt(&state)
        .map_err(|e| format!("Encryption error: {}", e))?;

    sauvegarder(&mut doc, output)
}

pub fn pdf_proteger(
    input: &Path,
    output: &Path,
    mot_de_passe_owner: &str,
    mot_de_passe_user: &str,
    autoriser_impression: bool,
    autoriser_copie: bool,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_proteger_interne(
            pdf_in,
            pdf_out,
            mot_de_passe_owner,
            mot_de_passe_user,
            autoriser_impression,
            autoriser_copie,
        )
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF UNLOCK
// ════════════════════════════════════════════════════════════════════════

pub fn pdf_dechiffrer(input: &Path, output: &Path, mot_de_passe: &str) -> Result<(), String> {
    // Document::load() alone does not work here: its automatic attempt to
    // decrypt with an empty password fails on a PDF protected by a real
    // password, and almost none of the objects get loaded, so a later
    // decrypt() has almost nothing left to decrypt.
    // load_with_password() loads and decrypts in one pass with the right password.
    let mut doc = Document::load_with_password(input, mot_de_passe)
        .map_err(|e| format!("Wrong password or load/decryption error: {}", e))?;

    doc.trailer.remove(b"Encrypt");

    sauvegarder(&mut doc, output)
}

// ════════════════════════════════════════════════════════════════════════
//  PDF REPAIR
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_reparer_interne(input: &Path, output: &Path) -> Result<(), String> {
    let mut doc = Document::load(input)
        .map_err(|e| format!("PDF load error (file too corrupted?): {}", e))?;

    doc.delete_zero_length_streams();
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();

    sauvegarder(&mut doc, output)
}

pub fn pdf_reparer(input: &Path, output: &Path) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_reparer_interne(pdf_in, pdf_out)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF WATERMARK
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_watermark_interne(
    input: &Path,
    output: &Path,
    texte: &str,
    taille_police: f64,
    opacite: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let gs_dict = dictionary! {
        "Type" => "ExtGState",
        "CA"  => opacite,
        "ca"  => opacite,
    };
    let gs_id = doc.add_object(gs_dict);

    let font_dict = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    };
    let font_id = doc.add_object(font_dict);

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let geo = geometrie_page(&doc, page_id);
        let cx = geo.largeur / 2.0;
        let cy = geo.hauteur / 2.0;

        let angle: f64 = 45.0_f64.to_radians();
        let cos_a = angle.cos();
        let sin_a = angle.sin();

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new("gs", vec!["GSwm".into()]),
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["Fwm".into(), taille_police.into()]),
                Operation::new("rg", vec![0.5.into(), 0.5.into(), 0.5.into()]),
                Operation::new(
                    "Tm",
                    vec![
                        cos_a.into(),
                        sin_a.into(),
                        (-sin_a).into(),
                        cos_a.into(),
                        cx.into(),
                        cy.into(),
                    ],
                ),
                Operation::new(
                    "Tj",
                    vec![Object::String(
                        encoder_winansi(texte),
                        lopdf::StringFormat::Literal,
                    )],
                ),
                Operation::new("ET", vec![]),
                Operation::new("Q", vec![]),
            ],
        };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Watermark encoding error: {}", e))?;

        ajouter_overlay_page(
            &mut doc,
            page_id,
            content_bytes,
            "Fwm",
            font_id,
            Some(("GSwm", gs_id)),
            geo.matrice,
        )?;
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_watermark(
    input: &Path,
    output: &Path,
    texte: &str,
    taille_police: f64,
    opacite: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let texte = texte.to_string();
    let taille = taille_police;
    let pages = pages_cibles.map(|p| p.to_vec());
    appliquer_operation_doc(input, output, move |pdf_in, pdf_out| {
        pdf_watermark_interne(pdf_in, pdf_out, &texte, taille, opacite, pages.as_deref())
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF ANNOTATE — adds a text note (annotation) on pages
// ════════════════════════════════════════════════════════════════════════

/// Rectangle expressed as page percentages (0-100), used to
/// position a PDF annotation.
#[derive(Debug, Clone, Copy)]
pub struct RectPct {
    pub x: f64,
    pub y: f64,
    pub largeur: f64,
    pub hauteur: f64,
}

fn texte_pdf(texte: &str) -> Object {
    if texte.is_ascii() {
        return Object::string_literal(texte.to_string());
    }
    let mut octets = vec![0xFE, 0xFF];
    for unite in texte.encode_utf16() {
        octets.extend_from_slice(&unite.to_be_bytes());
    }
    Object::String(octets, lopdf::StringFormat::Hexadecimal)
}

pub(super) fn pdf_annoter_interne(
    input: &Path,
    output: &Path,
    texte: &str,
    rect: RectPct,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        // Percentages apply to the page as displayed, rotation and crop included
        let geo = geometrie_page(&doc, page_id);
        let coins = rect_utilisateur(
            &geo.matrice,
            geo.largeur * rect.x / 100.0,
            geo.hauteur * rect.y / 100.0,
            geo.largeur * rect.largeur / 100.0,
            geo.hauteur * rect.hauteur / 100.0,
        );
        let rotation = match attribut_herite(&doc, page_id, b"Rotate") {
            Some(Object::Integer(r)) => r.rem_euclid(360),
            _ => 0,
        };

        let annot_dict = dictionary! {
            "Type" => "Annot",
            "Subtype" => "FreeText",
            "Rect" => coins.iter().map(|&v| Object::Real(v)).collect::<Vec<_>>(),
            "Rotate" => rotation,
            "Contents" => texte_pdf(texte),
            "DA" => Object::string_literal("/Helv 12 Tf 0 0 0 rg".to_string()),
            "C" => vec![Object::Real(1.0), Object::Real(1.0), Object::Real(0.8)],
            "Border" => vec![0.into(), 0.into(), 1.into()],
        };
        let annot_id = doc.add_object(annot_dict);

        // The existing list may be written directly or behind a reference
        let mut annots = match doc.get_dictionary(page_id).and_then(|d| d.get(b"Annots")) {
            Ok(Object::Array(arr)) => arr.clone(),
            Ok(Object::Reference(ref_id)) => doc
                .get_object(*ref_id)
                .and_then(Object::as_array)
                .cloned()
                .map_err(|e| format!("Unreadable annotations on page {}: {}", page_num, e))?,
            _ => Vec::new(),
        };
        annots.push(Object::Reference(annot_id));
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            dict.set("Annots", Object::Array(annots));
        }
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_annoter(
    input: &Path,
    output: &Path,
    texte: &str,
    rect: RectPct,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let texte = texte.to_string();
    let pages = pages_cibles.map(|p| p.to_vec());
    appliquer_operation_doc(input, output, move |pdf_in, pdf_out| {
        pdf_annoter_interne(pdf_in, pdf_out, &texte, rect, pages.as_deref())
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF SIGN — adds a signature text (name + date) at the bottom of the page
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_signer_interne(
    input: &Path,
    output: &Path,
    nom_signataire: &str,
    position: PositionNumero,
    taille_police: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let font_dict = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Oblique",
        "Encoding" => "WinAnsiEncoding",
    };
    let font_id = doc.add_object(font_dict);

    // Generate the date in YYYY-MM-DD format
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let days = secs / 86400;
    // Simple approximation: days since epoch → date
    let (year, month, day) = jours_vers_date(days);
    let date_str = format!("{:04}-{:02}-{:02}", year, month, day);
    let texte_sign = format!("Signed: {} - {}", nom_signataire, date_str);
    let encoded = encoder_winansi(&texte_sign);

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let geo = geometrie_page(&doc, page_id);
        let largeur = geo.largeur;
        let hauteur = geo.hauteur;

        let (x, y) = match position {
            PositionNumero::BasCentre => (largeur / 2.0 - 80.0, 40.0),
            PositionNumero::BasGauche => (40.0, 40.0),
            PositionNumero::BasDroite => (largeur - 200.0, 40.0),
            PositionNumero::HautCentre => (largeur / 2.0 - 80.0, hauteur - 40.0),
            PositionNumero::HautGauche => (40.0, hauteur - 40.0),
            PositionNumero::HautDroite => (largeur - 200.0, hauteur - 40.0),
        };

        // Signature line + text
        let content = Content {
            operations: vec![
                // Horizontal line
                Operation::new("q", vec![]),
                Operation::new("w", vec![0.5.into()]),
                Operation::new("m", vec![x.into(), (y + taille_police + 2.0).into()]),
                Operation::new(
                    "l",
                    vec![(x + 160.0).into(), (y + taille_police + 2.0).into()],
                ),
                Operation::new("S", vec![]),
                Operation::new("Q", vec![]),
                // Text
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["Fsig".into(), taille_police.into()]),
                Operation::new("rg", vec![0.2.into(), 0.2.into(), 0.2.into()]),
                Operation::new("Td", vec![x.into(), y.into()]),
                Operation::new(
                    "Tj",
                    vec![Object::String(
                        encoded.clone(),
                        lopdf::StringFormat::Literal,
                    )],
                ),
                Operation::new("ET", vec![]),
            ],
        };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Signature encoding error: {}", e))?;

        ajouter_overlay_page(
            &mut doc,
            page_id,
            content_bytes,
            "Fsig",
            font_id,
            None,
            geo.matrice,
        )?;
    }

    sauvegarder(&mut doc, output)
}

/// Converts a number of days since the Unix epoch into (year, month, day)
pub(super) fn jours_vers_date(jours_epoch: u64) -> (u64, u64, u64) {
    // Simplified algorithm from Unix days
    let z = jours_epoch + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

pub fn pdf_signer(
    input: &Path,
    output: &Path,
    nom_signataire: &str,
    position: PositionNumero,
    taille_police: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let nom = nom_signataire.to_string();
    let taille = taille_police;
    let pages = pages_cibles.map(|p| p.to_vec());
    appliquer_operation_doc(input, output, move |pdf_in, pdf_out| {
        pdf_signer_interne(pdf_in, pdf_out, &nom, position, taille, pages.as_deref())
    })
}
