use super::*;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, ExtendedColorType, ImageBuffer, ImageFormat, Luma, Rgb};

const SEUIL_PPI: f64 = 225.0;
const CIBLE_PPI: f64 = 150.0;
const QUALITE_JPEG: u8 = 75;
const PROFONDEUR_MAX: u32 = 12;
const APPELS_MAX: u32 = 100_000;

type Matrice = [f64; 6];

struct Mesures {
    ppi: BTreeMap<ObjectId, f64>,
    fiable: bool,
    appels: u32,
}

fn multiplier(a: &Matrice, b: &Matrice) -> Matrice {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn nombre(objet: &Object) -> Option<f64> {
    match objet {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

fn matrice(operandes: &[Object]) -> Option<Matrice> {
    if operandes.len() != 6 {
        return None;
    }
    let mut m = [0.0; 6];
    for (case, operande) in m.iter_mut().zip(operandes) {
        *case = nombre(operande)?;
    }
    Some(m)
}

fn dict_resolu<'a>(doc: &'a Document, objet: &'a Object) -> Option<&'a lopdf::Dictionary> {
    match objet {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn parcourir(
    doc: &Document,
    contenu: &[u8],
    ressources: Option<&lopdf::Dictionary>,
    depart: Matrice,
    profondeur: u32,
    mesures: &mut Mesures,
) {
    let Ok(content) = Content::decode(contenu) else {
        mesures.fiable = false;
        return;
    };
    let xobjets = ressources
        .and_then(|r| r.get(b"XObject").ok())
        .and_then(|o| dict_resolu(doc, o));
    let mut ctm = depart;
    let mut pile: Vec<Matrice> = Vec::new();

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => pile.push(ctm),
            "Q" => {
                if let Some(m) = pile.pop() {
                    ctm = m;
                }
            }
            "cm" => match matrice(&op.operands) {
                Some(m) => ctm = multiplier(&m, &ctm),
                None => mesures.fiable = false,
            },
            "Do" => {
                mesures.appels += 1;
                if mesures.appels > APPELS_MAX {
                    mesures.fiable = false;
                    return;
                }
                let Some(Object::Name(nom)) = op.operands.first() else {
                    mesures.fiable = false;
                    continue;
                };
                let Some(Object::Reference(id)) = xobjets.and_then(|x| x.get(nom).ok()) else {
                    mesures.fiable = false;
                    continue;
                };
                let Ok(Object::Stream(flux)) = doc.get_object(*id) else {
                    mesures.fiable = false;
                    continue;
                };
                match flux.dict.get(b"Subtype").and_then(Object::as_name) {
                    Ok(b"Image") => enregistrer(flux, *id, &ctm, mesures),
                    Ok(b"Form") => {
                        if profondeur >= PROFONDEUR_MAX {
                            mesures.fiable = false;
                            continue;
                        }
                        let Ok(interne) =
                            flux.decompressed_content_with_limit(crate::modules::doc::MAX_STREAM)
                        else {
                            mesures.fiable = false;
                            continue;
                        };
                        let matrice_forme = flux
                            .dict
                            .get(b"Matrix")
                            .ok()
                            .and_then(|o| o.as_array().ok())
                            .and_then(|a| matrice(a))
                            .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                        let ressources_forme = flux
                            .dict
                            .get(b"Resources")
                            .ok()
                            .and_then(|o| dict_resolu(doc, o))
                            .or(ressources);
                        parcourir(
                            doc,
                            &interne,
                            ressources_forme,
                            multiplier(&matrice_forme, &ctm),
                            profondeur + 1,
                            mesures,
                        );
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn enregistrer(flux: &Stream, id: ObjectId, ctm: &Matrice, mesures: &mut Mesures) {
    let dimension = |cle: &[u8]| {
        flux.dict
            .get(cle)
            .and_then(Object::as_i64)
            .ok()
            .filter(|v| *v > 0)
    };
    let (Some(largeur), Some(hauteur)) = (dimension(b"Width"), dimension(b"Height")) else {
        return;
    };
    let largeur_pt = ctm[0].hypot(ctm[1]);
    let hauteur_pt = ctm[2].hypot(ctm[3]);
    if largeur_pt < 1e-6 || hauteur_pt < 1e-6 {
        return;
    }
    let ppi = (largeur as f64 * 72.0 / largeur_pt).min(hauteur as f64 * 72.0 / hauteur_pt);
    mesures
        .ppi
        .entry(id)
        .and_modify(|actuel| *actuel = actuel.min(ppi))
        .or_insert(ppi);
}

fn mesurer(doc: &Document) -> Option<BTreeMap<ObjectId, f64>> {
    let mut mesures = Mesures {
        ppi: BTreeMap::new(),
        fiable: true,
        appels: 0,
    };
    for page_id in obtenir_pages_ordonnees(doc) {
        let page = page_aplatie(doc, page_id)?;
        let ressources = page
            .get(b"Resources")
            .ok()
            .and_then(|o| dict_resolu(doc, o));
        let contenu = doc.get_page_content(page_id);
        parcourir(
            doc,
            &contenu,
            ressources,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            0,
            &mut mesures,
        );
        if !mesures.fiable {
            return None;
        }
    }
    Some(mesures.ppi)
}

pub(super) fn composantes(doc: &Document, dict: &lopdf::Dictionary) -> Option<u8> {
    let space = match dict.get(b"ColorSpace").ok()? {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        direct => direct,
    };
    match space {
        Object::Name(nom) => match nom.as_slice() {
            b"DeviceGray" => Some(1),
            b"DeviceRGB" => Some(3),
            _ => None,
        },
        Object::Array(a) => match (a.first(), a.get(1)) {
            (Some(Object::Name(nom)), Some(Object::Reference(profil)))
                if nom.as_slice() == b"ICCBased" =>
            {
                let Object::Stream(flux) = doc.get_object(*profil).ok()? else {
                    return None;
                };
                match flux.dict.get(b"N").and_then(Object::as_i64).ok()? {
                    1 => Some(1),
                    3 => Some(3),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn encoder_jpeg(
    brut: &[u8],
    largeur: u32,
    hauteur: u32,
    couleur: ExtendedColorType,
) -> Option<Vec<u8>> {
    let mut sortie = Vec::new();
    JpegEncoder::new_with_quality(&mut sortie, QUALITE_JPEG)
        .encode(brut, largeur, hauteur, couleur)
        .ok()?;
    Some(sortie)
}

fn recompresser(doc: &Document, id: ObjectId, ppi: f64) -> Option<Stream> {
    let Object::Stream(flux) = doc.get_object(id).ok()? else {
        return None;
    };
    let dict = &flux.dict;
    if dict.get(b"Subtype").and_then(Object::as_name).ok()? != b"Image" {
        return None;
    }
    if [&b"SMask"[..], b"Mask", b"Decode", b"Matte"]
        .iter()
        .any(|cle| dict.has(cle))
    {
        return None;
    }
    if matches!(dict.get(b"ImageMask"), Ok(Object::Boolean(true))) {
        return None;
    }
    if dict
        .get(b"BitsPerComponent")
        .and_then(Object::as_i64)
        .ok()?
        != 8
    {
        return None;
    }
    let largeur = u32::try_from(dict.get(b"Width").and_then(Object::as_i64).ok()?).ok()?;
    let hauteur = u32::try_from(dict.get(b"Height").and_then(Object::as_i64).ok()?).ok()?;
    let nb = composantes(doc, dict)?;

    let filtres = flux.filters().ok()?;
    if filtres.len() != 1 {
        return None;
    }
    let octets: Vec<u8> = match filtres[0] {
        b"DCTDecode" | b"DCT" => {
            let image =
                image::load_from_memory_with_format(&flux.content, ImageFormat::Jpeg).ok()?;
            let attendu = if nb == 1 {
                ColorType::L8
            } else {
                ColorType::Rgb8
            };
            if image.color() != attendu || image.width() != largeur || image.height() != hauteur {
                return None;
            }
            image.into_bytes()
        }
        b"FlateDecode" | b"Fl" => {
            if let Ok(parametres) = dict.get(b"DecodeParms") {
                let predicteur = dict_resolu(doc, parametres)?
                    .get(b"Predictor")
                    .and_then(Object::as_i64)
                    .unwrap_or(1);
                if predicteur > 1 {
                    return None;
                }
            }
            flux.decompressed_content_with_limit(crate::modules::doc::MAX_STREAM)
                .ok()?
        }
        _ => return None,
    };
    let attendu = usize::try_from(largeur)
        .ok()?
        .checked_mul(usize::try_from(hauteur).ok()?)?
        .checked_mul(usize::from(nb))?;
    if octets.len() != attendu {
        return None;
    }

    let facteur = ppi / CIBLE_PPI;
    let nouvelle_largeur = ((f64::from(largeur) / facteur).round() as u32).max(1);
    let nouvelle_hauteur = ((f64::from(hauteur) / facteur).round() as u32).max(1);
    if nouvelle_largeur >= largeur || nouvelle_hauteur >= hauteur {
        return None;
    }

    let jpeg = if nb == 1 {
        let tampon = ImageBuffer::<Luma<u8>, Vec<u8>>::from_raw(largeur, hauteur, octets)?;
        let petit = image::imageops::resize(
            &tampon,
            nouvelle_largeur,
            nouvelle_hauteur,
            FilterType::CatmullRom,
        );
        encoder_jpeg(
            petit.as_raw(),
            nouvelle_largeur,
            nouvelle_hauteur,
            ExtendedColorType::L8,
        )?
    } else {
        let tampon = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(largeur, hauteur, octets)?;
        let petit = image::imageops::resize(
            &tampon,
            nouvelle_largeur,
            nouvelle_hauteur,
            FilterType::CatmullRom,
        );
        encoder_jpeg(
            petit.as_raw(),
            nouvelle_largeur,
            nouvelle_hauteur,
            ExtendedColorType::Rgb8,
        )?
    };
    if jpeg.len() >= flux.content.len() {
        return None;
    }

    let mut nouveau = flux.clone();
    nouveau.dict.set("Width", i64::from(nouvelle_largeur));
    nouveau.dict.set("Height", i64::from(nouvelle_hauteur));
    nouveau
        .dict
        .set("Filter", Object::Name(b"DCTDecode".to_vec()));
    nouveau.dict.remove(b"DecodeParms");
    nouveau.dict.set("Length", jpeg.len() as i64);
    nouveau.content = jpeg;
    nouveau.allows_compression = false;
    Some(nouveau)
}

/// Downsamples the images drawn above 225 ppi to 150 ppi; returns how many were replaced
pub(super) fn reduire_images(doc: &mut Document) -> usize {
    let Some(mesures) = mesurer(doc) else {
        crate::log_warn(
            "reduire_images | page content could not be fully measured, images left as is",
        );
        return 0;
    };
    let cibles: Vec<(ObjectId, f64)> = mesures
        .into_iter()
        .filter(|(_, ppi)| *ppi > SEUIL_PPI)
        .collect();
    let mut remplacees = 0;
    for (id, ppi) in cibles {
        if let Some(nouveau) = recompresser(doc, id, ppi)
            && let Some(Object::Stream(flux)) = doc.objects.get_mut(&id)
        {
            *flux = nouveau;
            remplacees += 1;
        }
    }
    remplacees
}
