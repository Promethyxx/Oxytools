use super::*;

/// Reads EXIF metadata (GPS, camera, date)
pub fn lire_exif(input: &Path) -> Vec<String> {
    let mut resultats = Vec::new();
    if let Ok(file) = File::open(input) {
        let mut reader = BufReader::new(file);
        let exifreader = exif::Reader::new();
        if let Ok(exdata) = exifreader.read_from_container(&mut reader) {
            for f in exdata.fields() {
                resultats.push(format!(
                    "{}: {}",
                    f.tag,
                    f.display_value().with_unit(&exdata)
                ));
            }
        }
    }
    resultats
}

/// Removes the metadata. A JPEG is cleaned without re-encoding its pixels.
pub fn supprimer_exif(input: &Path, output: &Path) -> Result<(), String> {
    let res = if matches!(extension_de(input).as_str(), "jpg" | "jpeg")
        && matches!(extension_de(output).as_str(), "jpg" | "jpeg")
        && format_reel(input) == Some(image::ImageFormat::Jpeg)
    {
        nettoyer_fichier_jpeg(input, output)
    } else {
        reecrire_sans_exif(input, output)
    };
    journaliser("supprimer_exif", input, res)
}

pub(super) fn reecrire_sans_exif(input: &Path, output: &Path) -> Result<(), String> {
    let qualite = qualite_de_sortie(input, output, QUALITE_RETOUCHE);
    let meta = Meta {
        exif: None,
        ..metadonnees(input)
    };
    match lire_animation(input, output)? {
        Some(images) => ecrire_animation(images, output, qualite, meta, Ok),
        None => enregistrer(&charger(input)?, output, qualite, meta),
    }
}

pub(super) fn nettoyer_fichier_jpeg(input: &Path, output: &Path) -> Result<(), String> {
    let orientation = image::ImageReader::open(input)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?
        .into_decoder()
        .and_then(|mut d| d.orientation())
        .map_err(|e| e.to_string())?;
    let data = std::fs::read(input).map_err(|e| e.to_string())?;
    let propre = nettoyer_jpeg(&data, orientation.to_exif()).ok_or("malformed JPEG")?;
    std::fs::write(output, propre).map_err(|e| e.to_string())
}

/// Copies a JPEG without its metadata segments. The colour profile stays, and so does the
/// orientation, alone in a new EXIF block. Anything after the end of the image is dropped.
pub(super) fn nettoyer_jpeg(data: &[u8], orientation: u8) -> Option<Vec<u8>> {
    let mut propre = data.get(..2).filter(|d| *d == [0xFF, 0xD8])?.to_vec();
    if orientation > 1 {
        propre.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x22]);
        propre.extend_from_slice(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01");
        propre.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation, 0, 0]);
        propre.extend_from_slice(&[0; 4]);
    }
    let mut pos = 2;
    loop {
        if *data.get(pos)? != 0xFF {
            return None;
        }
        let marker = *data.get(pos + 1)?;
        match marker {
            0xFF => {
                pos += 1;
                continue;
            }
            0xD9 => {
                propre.extend_from_slice(&[0xFF, 0xD9]);
                return Some(propre);
            }
            _ => {}
        }
        let longueur = usize::from(u16::from_be_bytes([
            *data.get(pos + 2)?,
            *data.get(pos + 3)?,
        ]));
        let fin = pos + 2 + longueur;
        let segment = data.get(pos..fin)?;
        let contenu = segment.get(4..)?;
        let garder = match marker {
            0xE0 => !contenu.starts_with(b"JFXX"),
            0xE2 => contenu.starts_with(b"ICC_PROFILE\0"),
            0xEE => true,
            0xE1..=0xEF | 0xFE => false,
            _ => true,
        };
        if garder {
            propre.extend_from_slice(segment);
        }
        pos = fin;
        if marker == 0xDA {
            // Entropy coded data runs up to the next marker that is not a restart
            let suite = data.get(pos..)?;
            let taille = suite
                .windows(2)
                .position(|w| w[0] == 0xFF && !matches!(w[1], 0x00 | 0xFF | 0xD0..=0xD7))?;
            propre.extend_from_slice(&suite[..taille]);
            pos += taille;
        }
    }
}

/// What an edited image takes from its source. The orientation is reset since the pixels
/// are already turned, and the thumbnail is erased since it still shows the original.
pub(super) fn metadonnees(input: &Path) -> Meta {
    // The HEIC colours are converted to sRGB, so its profile no longer applies
    if matches!(extension_de(input).as_str(), "heic" | "heif") {
        let exif = File::open(input).ok().and_then(|f| {
            let exif = exif::Reader::new()
                .read_from_container(&mut BufReader::new(f))
                .ok()?;
            preparer_exif(exif.buf().to_vec())
        });
        return Meta { exif, icc: None };
    }
    let Some(mut decoder) = image::ImageReader::open(input)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.into_decoder().ok())
    else {
        return Meta::default();
    };
    Meta {
        exif: decoder
            .exif_metadata()
            .ok()
            .flatten()
            .and_then(preparer_exif),
        // A grey or CMYK profile would not match the RGB pixels written
        icc: decoder
            .icc_profile()
            .ok()
            .flatten()
            .filter(|p| p.get(16..20) == Some(b"RGB ")),
    }
}

pub(super) fn preparer_exif(mut exif: Vec<u8>) -> Option<Vec<u8>> {
    let _ = image::metadata::Orientation::remove_from_exif_chunk(&mut exif);
    effacer_vignette(&mut exif)?;
    Some(exif)
}

/// Erases the second TIFF directory and the thumbnail it points to
pub(super) fn effacer_vignette(exif: &mut [u8]) -> Option<()> {
    let petit_boutiste = exif.get(..2)? == b"II";
    let lire = |d: &[u8], pos: usize, taille: usize| -> Option<usize> {
        let octets = d.get(pos..pos.checked_add(taille)?)?;
        let ajouter = |total: usize, octet: &u8| (total << 8) | usize::from(*octet);
        Some(if petit_boutiste {
            octets.iter().rev().fold(0, ajouter)
        } else {
            octets.iter().fold(0, ajouter)
        })
    };
    let ifd0 = lire(exif, 4, 4)?;
    let pointeur = ifd0.checked_add(2 + 12 * lire(exif, ifd0, 2)?)?;
    let ifd1 = lire(exif, pointeur, 4)?;
    if ifd1 == 0 {
        return Some(());
    }
    let entrees = lire(exif, ifd1, 2)?;
    let (mut debut, mut taille) = (0, 0);
    for i in 0..entrees {
        let entree = ifd1 + 2 + 12 * i;
        match lire(exif, entree, 2)? {
            0x0201 => debut = lire(exif, entree + 8, 4)?,
            0x0202 => taille = lire(exif, entree + 8, 4)?,
            _ => {}
        }
    }
    for (from, len) in [(debut, taille), (ifd1, 2 + 12 * entrees), (pointeur, 4)] {
        let to = from.saturating_add(len).min(exif.len());
        exif.get_mut(from..to)?.fill(0);
    }
    Some(())
}
