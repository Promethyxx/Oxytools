use super::*;
use crate::app_state::ArchiveListing;
use crate::choices::{ArchiveAction, DocAction, ImageAction, JxlMode};
#[cfg(feature = "full")]
use crate::choices::{AudioAction, VideoAction};
use crate::lang::Lang;
use crate::modules::doc::PositionNumero;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// What the workers need from the interface, copied when the batch starts.
pub(super) struct Batch {
    pub(super) state: SharedBatch,
    pub(super) saved: crate::queue::Queue,
    /// Entry of this batch in the saved queue.
    pub(super) ticket: Option<u64>,
    pub(super) status_arc: Arc<Mutex<String>>,
    #[cfg(feature = "full")]
    pub(super) conv_progress: utils::Progress,
    #[cfg(feature = "full")]
    pub(super) active_pids: Arc<Mutex<Vec<u32>>>,
    pub(super) fichiers_produits: Arc<Mutex<Option<Vec<PathBuf>>>>,
    pub(super) lang: &'static Lang,
    pub(super) module: ModuleType,
    pub(super) fmt: String,
    pub(super) ratio: u32,
    #[cfg(feature = "full")]
    pub(super) copie: bool,
    #[cfg(feature = "full")]
    pub(super) keep_video: bool,
    #[cfg(feature = "full")]
    pub(super) video_speed: u32,
    #[cfg(feature = "full")]
    pub(super) video_codec: String,
    #[cfg(feature = "full")]
    pub(super) video_accel: String,
    #[cfg(feature = "full")]
    pub(super) video_action: VideoAction,
    #[cfg(feature = "full")]
    pub(super) video_opts: modules::video::ConvertOpts,
    #[cfg(feature = "full")]
    pub(super) video_trim_start: String,
    #[cfg(feature = "full")]
    pub(super) video_trim_end: String,
    #[cfg(feature = "full")]
    pub(super) video_thumb_time: String,
    #[cfg(feature = "full")]
    pub(super) video_sub_format: String,
    #[cfg(feature = "full")]
    pub(super) video_sub_offset: f64,
    #[cfg(feature = "full")]
    pub(super) audio_action: AudioAction,
    #[cfg(feature = "full")]
    pub(super) audio_qualite: u32,
    #[cfg(feature = "full")]
    pub(super) volume: modules::audio::Volume,
    pub(super) archive_niveau: u32,
    pub(super) archive_action: ArchiveAction,
    pub(super) archive_password: Option<String>,
    pub(super) img_action: ImageAction,
    pub(super) jxl_mode: JxlMode,
    pub(super) angle: u32,
    pub(super) crop_x: u32,
    pub(super) crop_y: u32,
    pub(super) crop_w: u32,
    pub(super) crop_h: u32,
    pub(super) resize_w: u32,
    pub(super) resize_h: u32,
    pub(super) resize_kb: u32,
    pub(super) doc_action: DocAction,
    pub(super) pdf_angle: u16,
    pub(super) pdf_pages: String,
    pub(super) pdf_merge_list: Vec<PathBuf>,
    pub(super) pdf_crop_x: f64,
    pub(super) pdf_crop_y: f64,
    pub(super) pdf_crop_w: f64,
    pub(super) pdf_crop_h: f64,
    pub(super) pdf_num_debut: u32,
    pub(super) pdf_num_position: PositionNumero,
    pub(super) pdf_num_taille: f64,
    pub(super) pdf_compress_niveau: u32,
    pub(super) pdf_compress_images: bool,
    pub(super) pdf_owner_pass: String,
    pub(super) pdf_user_pass: String,
    pub(super) pdf_allow_print: bool,
    pub(super) pdf_allow_copy: bool,
    pub(super) pdf_unlock_pass: String,
    pub(super) pdf_wm_texte: String,
    pub(super) pdf_wm_taille: f64,
    pub(super) pdf_wm_opacite: f64,
    pub(super) pdf_nouvel_ordre: String,
    pub(super) pdf_annot_texte: String,
    pub(super) pdf_annot_x: f64,
    pub(super) pdf_annot_y: f64,
    pub(super) pdf_annot_w: f64,
    pub(super) pdf_annot_h: f64,
    pub(super) pdf_sign_nom: String,
    pub(super) pdf_sign_position: PositionNumero,
    pub(super) pdf_sign_taille: f64,
    pub(super) img_wm_texte: String,
    pub(super) img_wm_taille: f32,
    pub(super) img_wm_opacite: f32,
    pub(super) img_meme_top: String,
    pub(super) img_meme_bottom: String,
    pub(super) img_upscale_factor: u32,
    pub(super) ico_sizes: Vec<(u32, u32)>,
    pub(super) convert_resize_w: u32,
    pub(super) convert_resize_h: u32,
    pub(super) selection: Option<(PathBuf, HashSet<String>)>,
    pub(super) removals: Option<(PathBuf, HashSet<String>)>,
    pub(super) additions: Vec<PathBuf>,
    pub(super) volume_size: u64,
    pub(super) stems: HashMap<PathBuf, String>,
    pub(super) grouped: Option<Vec<PathBuf>>,
    pub(super) progress: Arc<modules::progress::Progress>,
    pub(super) listing: Arc<Mutex<Option<ArchiveListing>>>,
}

impl OxytoolsApp {
    pub(super) fn batch(&self) -> Batch {
        let state = self.run_state.clone();
        let saved = self.queue.clone();
        let ticket = saved.journal().current;
        let status_arc = Arc::clone(&self.status);
        #[cfg(feature = "full")]
        let conv_progress = Arc::clone(&self.conv_progress);
        #[cfg(feature = "full")]
        let active_pids = Arc::clone(&self.active_pids);
        let fichiers_produits = Arc::clone(&self.fichiers_produits);
        let lang = self.lang;
        let module = self.module_actif;
        let fmt = self.format_choisi.clone();
        let ratio = if self.image.keep_quality {
            10
        } else {
            self.image.ratio
        };
        #[cfg(feature = "full")]
        let copie = self.video.copie_flux;
        #[cfg(feature = "full")]
        let keep_video = self.video.keep_quality;
        #[cfg(feature = "full")]
        let video_speed = self.video.speed;
        #[cfg(feature = "full")]
        let video_codec = self.video.codec.clone();
        #[cfg(feature = "full")]
        let video_accel = self.video.accel.clone();
        #[cfg(feature = "full")]
        let video_action = self.video.action;
        #[cfg(feature = "full")]
        let video_opts = modules::video::ConvertOpts {
            rate_mode: self.video.rate_mode,
            crf: self.video.crf,
            bitrate_kbps: self.video.bitrate,
            height: self.video.height,
            tonemap: self.video.tonemap,
            audio_langs: self.video.audio_langs.clone(),
            no_subs: self.video.no_subs,
            normalize: self
                .video
                .normalize
                .then(|| modules::loudness::target(self.video.broadcast)),
            loudness: Vec::new(),
        };
        #[cfg(feature = "full")]
        let video_trim_start = self.video.trim_start.clone();
        #[cfg(feature = "full")]
        let video_trim_end = self.video.trim_end.clone();
        #[cfg(feature = "full")]
        let video_thumb_time = self.video.thumb_time.clone();
        #[cfg(feature = "full")]
        let video_sub_format = self.video.sub_format.clone();
        #[cfg(feature = "full")]
        let video_sub_offset = self.video.sub_offset;
        #[cfg(feature = "full")]
        let audio_action = self.audio.action;
        #[cfg(feature = "full")]
        let audio_qualite = if self.audio.keep_quality {
            0
        } else {
            self.audio.qualite
        };
        #[cfg(feature = "full")]
        let volume = modules::audio::Volume {
            percent: self.audio.volume,
            limiter: self.audio.limiter,
            normalize: self
                .audio
                .normalize
                .then(|| modules::loudness::target(self.audio.broadcast)),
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
        let pdf_merge_list = self.current_files.clone();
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
        let stems = utils::output_stems(&self.current_files);
        let grouped = self
            .groups_into_one_archive()
            .then(|| self.current_files.clone());
        let progress = Arc::clone(&self.archive.progress);
        let listing = Arc::clone(&self.archive.listing);
        Batch {
            state,
            saved,
            ticket,
            status_arc,
            #[cfg(feature = "full")]
            conv_progress,
            #[cfg(feature = "full")]
            active_pids,
            fichiers_produits,
            lang,
            module,
            fmt,
            ratio,
            #[cfg(feature = "full")]
            copie,
            #[cfg(feature = "full")]
            keep_video,
            #[cfg(feature = "full")]
            video_speed,
            #[cfg(feature = "full")]
            video_codec,
            #[cfg(feature = "full")]
            video_accel,
            #[cfg(feature = "full")]
            video_action,
            #[cfg(feature = "full")]
            video_opts,
            #[cfg(feature = "full")]
            video_trim_start,
            #[cfg(feature = "full")]
            video_trim_end,
            #[cfg(feature = "full")]
            video_thumb_time,
            #[cfg(feature = "full")]
            video_sub_format,
            #[cfg(feature = "full")]
            video_sub_offset,
            #[cfg(feature = "full")]
            audio_action,
            #[cfg(feature = "full")]
            audio_qualite,
            #[cfg(feature = "full")]
            volume,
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
