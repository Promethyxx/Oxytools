use super::*;
use crate::app_state::ArchiveListing;
use crate::choices::{ArchiveAction, DocAction, ImageAction, JxlMode};
use crate::lang::Lang;
use crate::modules::doc::PositionNumero;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// What the workers need from the interface, copied when the batch starts.
pub(crate) struct Batch {
    pub(crate) exec: Execution,
    pub(crate) saved: crate::queue::Queue,
    /// Entry of this batch in the saved queue.
    pub(crate) ticket: Option<u64>,
    pub(crate) lang: &'static Lang,
    pub(crate) module: ModuleType,
    pub(crate) fmt: String,
    pub(crate) ratio: u32,
    #[cfg(feature = "full")]
    pub(crate) media: crate::full::batch::Media,
    pub(crate) archive_niveau: u32,
    pub(crate) archive_action: ArchiveAction,
    pub(crate) archive_password: Option<String>,
    pub(crate) img_action: ImageAction,
    pub(crate) jxl_mode: JxlMode,
    pub(crate) angle: u32,
    pub(crate) crop_x: u32,
    pub(crate) crop_y: u32,
    pub(crate) crop_w: u32,
    pub(crate) crop_h: u32,
    pub(crate) resize_w: u32,
    pub(crate) resize_h: u32,
    pub(crate) resize_kb: u32,
    pub(crate) doc_action: DocAction,
    pub(crate) pdf_angle: u16,
    pub(crate) pdf_pages: String,
    pub(crate) pdf_merge_list: Vec<PathBuf>,
    pub(crate) pdf_crop_x: f64,
    pub(crate) pdf_crop_y: f64,
    pub(crate) pdf_crop_w: f64,
    pub(crate) pdf_crop_h: f64,
    pub(crate) pdf_num_debut: u32,
    pub(crate) pdf_num_position: PositionNumero,
    pub(crate) pdf_num_taille: f64,
    pub(crate) pdf_compress_niveau: u32,
    pub(crate) pdf_compress_images: bool,
    pub(crate) pdf_owner_pass: String,
    pub(crate) pdf_user_pass: String,
    pub(crate) pdf_allow_print: bool,
    pub(crate) pdf_allow_copy: bool,
    pub(crate) pdf_unlock_pass: String,
    pub(crate) pdf_wm_texte: String,
    pub(crate) pdf_wm_taille: f64,
    pub(crate) pdf_wm_opacite: f64,
    pub(crate) pdf_nouvel_ordre: String,
    pub(crate) pdf_annot_texte: String,
    pub(crate) pdf_annot_x: f64,
    pub(crate) pdf_annot_y: f64,
    pub(crate) pdf_annot_w: f64,
    pub(crate) pdf_annot_h: f64,
    pub(crate) pdf_sign_nom: String,
    pub(crate) pdf_sign_position: PositionNumero,
    pub(crate) pdf_sign_taille: f64,
    pub(crate) img_wm_texte: String,
    pub(crate) img_wm_taille: f32,
    pub(crate) img_wm_opacite: f32,
    pub(crate) img_meme_top: String,
    pub(crate) img_meme_bottom: String,
    pub(crate) img_upscale_factor: u32,
    pub(crate) ico_sizes: Vec<(u32, u32)>,
    pub(crate) convert_resize_w: u32,
    pub(crate) convert_resize_h: u32,
    pub(crate) selection: Option<(PathBuf, HashSet<String>)>,
    pub(crate) removals: Option<(PathBuf, HashSet<String>)>,
    pub(crate) additions: Vec<PathBuf>,
    pub(crate) volume_size: u64,
    pub(crate) stems: HashMap<PathBuf, String>,
    pub(crate) grouped: Option<Vec<PathBuf>>,
    pub(crate) progress: Arc<modules::progress::Progress>,
    pub(crate) listing: Arc<Mutex<Option<ArchiveListing>>>,
}

impl Core {
    pub(crate) fn batch(&self) -> Batch {
        let exec = self.exec.clone();
        let saved = self.queue.clone();
        let ticket = saved.journal().current;
        let lang = self.lang;
        let module = self.selection.module_actif;
        let fmt = self.selection.format_choisi.clone();
        let ratio = if self.image.keep_quality {
            10
        } else {
            self.image.ratio
        };
        let archive_niveau = if self.archive.keep_quality {
            0
        } else {
            self.archive.niveau
        };
        let archive_action = self.archive.action;
        // A password left in the field must not apply to a format that hides the field.
        let archive_password = Some(self.archive.password.clone()).filter(|p| {
            !p.is_empty()
                && (matches!(
                    self.archive.action,
                    ArchiveAction::Extract
                        | ArchiveAction::Convert
                        | ArchiveAction::Test
                        | ArchiveAction::Modify
                ) || matches!(fmt.as_str(), "zip" | "7z" | "rar"))
        });
        let img_action = self.image.action;
        let jxl_mode = self.image.jxl_mode;
        let angle = self.image.rotation_angle;
        let crop_x = self.image.crop_x;
        let crop_y = self.image.crop_y;
        let crop_w = self.image.crop_width;
        let crop_h = self.image.crop_height;
        let resize_w = self.image.resize_width.parse::<u32>().unwrap_or(0);
        let resize_h = self.image.resize_height.parse::<u32>().unwrap_or(0);
        let resize_kb = self.image.resize_max_kb.parse::<u32>().unwrap_or(0);
        let doc_action = self.doc.action;
        let pdf_angle = self.doc.pdf_rotation_angle;
        let pdf_pages = self.doc.pdf_pages_spec.clone();
        let pdf_merge_list = self.selection.current_files.clone();
        let pdf_crop_x = self.doc.pdf_crop_x;
        let pdf_crop_y = self.doc.pdf_crop_y;
        let pdf_crop_w = self.doc.pdf_crop_w;
        let pdf_crop_h = self.doc.pdf_crop_h;
        let pdf_num_debut = self.doc.pdf_num_debut;
        let pdf_num_position = self.doc.pdf_num_position;
        let pdf_num_taille = self.doc.pdf_num_taille;
        let pdf_compress_niveau = self.doc.pdf_compress_niveau;
        let pdf_compress_images = self.doc.pdf_compress_images;
        let pdf_owner_pass = self.doc.pdf_owner_pass.clone();
        let pdf_user_pass = self.doc.pdf_user_pass.clone();
        let pdf_allow_print = self.doc.pdf_allow_print;
        let pdf_allow_copy = self.doc.pdf_allow_copy;
        let pdf_unlock_pass = self.doc.pdf_unlock_pass.clone();
        let pdf_wm_texte = self.doc.pdf_wm_texte.clone();
        let pdf_wm_taille = self.doc.pdf_wm_taille;
        let pdf_wm_opacite = self.doc.pdf_wm_opacite;
        let pdf_nouvel_ordre = self.doc.pdf_nouvel_ordre.clone();
        let pdf_annot_texte = self.doc.pdf_annot_texte.clone();
        let pdf_annot_x = self.doc.pdf_annot_x;
        let pdf_annot_y = self.doc.pdf_annot_y;
        let pdf_annot_w = self.doc.pdf_annot_w;
        let pdf_annot_h = self.doc.pdf_annot_h;
        let pdf_sign_nom = self.doc.pdf_sign_nom.clone();
        let pdf_sign_position = self.doc.pdf_sign_position;
        let pdf_sign_taille = self.doc.pdf_sign_taille;
        let img_wm_texte = self.image.wm_texte.clone();
        let img_wm_taille = self.image.wm_taille;
        let img_wm_opacite = self.image.wm_opacite;
        let img_meme_top = self.image.meme_top.clone();
        let img_meme_bottom = self.image.meme_bottom.clone();
        let img_upscale_factor = self.image.upscale_factor;
        let ico_sizes: Vec<(u32, u32)> = {
            let mut s = Vec::new();
            if self.image.ico_size_16 {
                s.push((16, 16));
            }
            if self.image.ico_size_32 {
                s.push((32, 32));
            }
            if self.image.ico_size_64 {
                s.push((64, 64));
            }
            if self.image.ico_size_128 {
                s.push((128, 128));
            }
            if self.image.ico_size_256 {
                s.push((256, 256));
            }
            if self.image.ico_size_512 {
                s.push((512, 512));
            }
            if self.image.ico_size_custom
                && let Ok(w) = self.image.ico_custom_w.parse::<u32>()
                && w > 0
            {
                let h = self
                    .image
                    .ico_custom_h
                    .parse::<u32>()
                    .ok()
                    .filter(|h| *h > 0);
                s.push((w, h.unwrap_or(w)));
            }
            if s.is_empty() {
                s.push((256, 256));
            }
            s
        };
        let convert_resize_w = self.image.resize_width.parse::<u32>().unwrap_or(0);
        let convert_resize_h = self.image.resize_height.parse::<u32>().unwrap_or(0);
        let selection = self.archive_selection();
        let removals = self.archive_removals();
        let additions = self.archive.additions.clone();
        let volume_size = u64::from(self.archive.volume) * 1024 * 1024;
        let stems = utils::output_stems(&self.selection.current_files);
        let grouped = self
            .groups_into_one_archive()
            .then(|| self.selection.current_files.clone());
        let progress = Arc::clone(&self.archive.progress);
        let listing = Arc::clone(&self.archive.listing);
        Batch {
            exec,
            saved,
            ticket,
            lang,
            module,
            fmt,
            ratio,
            #[cfg(feature = "full")]
            media: self.media_batch(),
            archive_niveau,
            archive_action,
            archive_password,
            img_action,
            jxl_mode,
            angle,
            crop_x,
            crop_y,
            crop_w,
            crop_h,
            resize_w,
            resize_h,
            resize_kb,
            doc_action,
            pdf_angle,
            pdf_pages,
            pdf_merge_list,
            pdf_crop_x,
            pdf_crop_y,
            pdf_crop_w,
            pdf_crop_h,
            pdf_num_debut,
            pdf_num_position,
            pdf_num_taille,
            pdf_compress_niveau,
            pdf_compress_images,
            pdf_owner_pass,
            pdf_user_pass,
            pdf_allow_print,
            pdf_allow_copy,
            pdf_unlock_pass,
            pdf_wm_texte,
            pdf_wm_taille,
            pdf_wm_opacite,
            pdf_nouvel_ordre,
            pdf_annot_texte,
            pdf_annot_x,
            pdf_annot_y,
            pdf_annot_w,
            pdf_annot_h,
            pdf_sign_nom,
            pdf_sign_position,
            pdf_sign_taille,
            img_wm_texte,
            img_wm_taille,
            img_wm_opacite,
            img_meme_top,
            img_meme_bottom,
            img_upscale_factor,
            ico_sizes,
            convert_resize_w,
            convert_resize_h,
            selection,
            removals,
            additions,
            volume_size,
            stems,
            grouped,
            progress,
            listing,
        }
    }
}
