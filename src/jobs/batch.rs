use super::*;
use crate::app_state::ArchiveListing;
use crate::lang::Lang;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// What the workers need from the interface, copied when the batch starts.
pub(super) struct Batch {
    pub(super) queue: Arc<Mutex<Vec<PathBuf>>>,
    pub(super) saved: crate::queue::Queue,
    /// Entry of this batch in the saved queue.
    pub(super) ticket: Option<u64>,
    pub(super) active: Arc<Mutex<usize>>,
    pub(super) completed: Arc<Mutex<usize>>,
    pub(super) total: Arc<Mutex<usize>>,
    pub(super) status_arc: Arc<Mutex<String>>,
    #[cfg(feature = "full")]
    pub(super) conv_progress: utils::Progress,
    #[cfg(feature = "full")]
    pub(super) active_pids: Arc<Mutex<Vec<u32>>>,
    pub(super) fichiers_produits: Arc<Mutex<Option<Vec<PathBuf>>>>,
    pub(super) batch_outputs: Arc<Mutex<Vec<PathBuf>>>,
    pub(super) batch_failures: Arc<Mutex<usize>>,
    pub(super) batch_errors: Arc<Mutex<Vec<(PathBuf, String)>>>,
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
    pub(super) video_action: String,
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
    pub(super) audio_action: String,
    #[cfg(feature = "full")]
    pub(super) audio_qualite: u32,
    #[cfg(feature = "full")]
    pub(super) volume: modules::audio::Volume,
    pub(super) archive_niveau: u32,
    pub(super) archive_action: String,
    pub(super) archive_password: Option<String>,
    pub(super) img_action: String,
    pub(super) jxl_mode: String,
    pub(super) angle: u32,
    pub(super) crop_x: u32,
    pub(super) crop_y: u32,
    pub(super) crop_w: u32,
    pub(super) crop_h: u32,
    pub(super) resize_w: u32,
    pub(super) resize_h: u32,
    pub(super) resize_kb: u32,
    pub(super) doc_action: String,
    pub(super) pdf_angle: u16,
    pub(super) pdf_pages: String,
    pub(super) pdf_merge_list: Vec<PathBuf>,
    pub(super) pdf_crop_x: f64,
    pub(super) pdf_crop_y: f64,
    pub(super) pdf_crop_w: f64,
    pub(super) pdf_crop_h: f64,
    pub(super) pdf_num_debut: u32,
    pub(super) pdf_num_position: String,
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
    pub(super) pdf_sign_position: String,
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
        let queue = Arc::clone(&self.job_queue);
        let saved = self.queue.clone();
        let ticket = saved.journal().current;
        let active = Arc::clone(&self.active_jobs);
        let completed = Arc::clone(&self.completed_jobs);
        let total = Arc::clone(&self.total_jobs);
        let status_arc = Arc::clone(&self.status);
        #[cfg(feature = "full")]
        let conv_progress = Arc::clone(&self.conv_progress);
        #[cfg(feature = "full")]
        let active_pids = Arc::clone(&self.active_pids);
        let fichiers_produits = Arc::clone(&self.fichiers_produits);
        let batch_outputs = Arc::clone(&self.batch_outputs);
        let batch_failures = Arc::clone(&self.batch_failures);
        let batch_errors = Arc::clone(&self.batch_errors);
        let lang = self.lang;
        let module = self.module_actif;
        let fmt = self.format_choisi.clone();
        let ratio = if self.keep_quality_image {
            10
        } else {
            self.ratio_img
        };
        #[cfg(feature = "full")]
        let copie = self.copie_flux;
        #[cfg(feature = "full")]
        let keep_video = self.keep_quality_video;
        #[cfg(feature = "full")]
        let video_speed = self.video_speed;
        #[cfg(feature = "full")]
        let video_codec = self.video_codec.clone();
        #[cfg(feature = "full")]
        let video_accel = self.video_accel.clone();
        #[cfg(feature = "full")]
        let video_action = self.video_action.clone();
        #[cfg(feature = "full")]
        let video_opts = modules::video::ConvertOpts {
            rate_mode: self.video_rate_mode.clone(),
            crf: self.video_crf,
            bitrate_kbps: self.video_bitrate,
            height: self.video_height,
            tonemap: self.video_tonemap,
            audio_langs: self.video_audio_langs.clone(),
            no_subs: self.video_no_subs,
            normalize: self
                .video_normalize
                .then(|| modules::loudness::target(self.video_broadcast)),
            loudness: Vec::new(),
        };
        #[cfg(feature = "full")]
        let video_trim_start = self.video_trim_start.clone();
        #[cfg(feature = "full")]
        let video_trim_end = self.video_trim_end.clone();
        #[cfg(feature = "full")]
        let video_thumb_time = self.video_thumb_time.clone();
        #[cfg(feature = "full")]
        let video_sub_format = self.video_sub_format.clone();
        #[cfg(feature = "full")]
        let video_sub_offset = self.video_sub_offset;
        #[cfg(feature = "full")]
        let audio_action = self.audio_action.clone();
        #[cfg(feature = "full")]
        let audio_qualite = if self.keep_quality_audio {
            0
        } else {
            self.audio_qualite
        };
        #[cfg(feature = "full")]
        let volume = modules::audio::Volume {
            percent: self.audio_volume,
            limiter: self.audio_limiter,
            normalize: self
                .audio_normalize
                .then(|| modules::loudness::target(self.audio_broadcast)),
        };
        let archive_niveau = if self.keep_quality_archive {
            0
        } else {
            self.archive_niveau
        };
        let archive_action = self.archive_action.clone();
        // A password left in the field must not apply to a format that hides the field.
        let archive_password = Some(self.archive_password.clone()).filter(|p| {
            !p.is_empty()
                && (matches!(
                    self.archive_action.as_str(),
                    "extract" | "convert" | "test" | "modify"
                ) || matches!(fmt.as_str(), "zip" | "7z" | "rar"))
        });
        let img_action = self.image_action.clone();
        let jxl_mode = self.jxl_mode.clone();
        let angle = self.rotation_angle;
        let crop_x = self.crop_x;
        let crop_y = self.crop_y;
        let crop_w = self.crop_width;
        let crop_h = self.crop_height;
        let resize_w = self.resize_width.parse::<u32>().unwrap_or(0);
        let resize_h = self.resize_height.parse::<u32>().unwrap_or(0);
        let resize_kb = self.resize_max_kb.parse::<u32>().unwrap_or(0);
        let doc_action = self.doc_action.clone();
        let pdf_angle = self.pdf_rotation_angle;
        let pdf_pages = self.pdf_pages_spec.clone();
        let pdf_merge_list = self.current_files.clone();
        let pdf_crop_x = self.pdf_crop_x;
        let pdf_crop_y = self.pdf_crop_y;
        let pdf_crop_w = self.pdf_crop_w;
        let pdf_crop_h = self.pdf_crop_h;
        let pdf_num_debut = self.pdf_num_debut;
        let pdf_num_position = self.pdf_num_position.clone();
        let pdf_num_taille = self.pdf_num_taille;
        let pdf_compress_niveau = self.pdf_compress_niveau;
        let pdf_compress_images = self.pdf_compress_images;
        let pdf_owner_pass = self.pdf_owner_pass.clone();
        let pdf_user_pass = self.pdf_user_pass.clone();
        let pdf_allow_print = self.pdf_allow_print;
        let pdf_allow_copy = self.pdf_allow_copy;
        let pdf_unlock_pass = self.pdf_unlock_pass.clone();
        let pdf_wm_texte = self.pdf_wm_texte.clone();
        let pdf_wm_taille = self.pdf_wm_taille;
        let pdf_wm_opacite = self.pdf_wm_opacite;
        let pdf_nouvel_ordre = self.pdf_nouvel_ordre.clone();
        let pdf_annot_texte = self.pdf_annot_texte.clone();
        let pdf_annot_x = self.pdf_annot_x;
        let pdf_annot_y = self.pdf_annot_y;
        let pdf_annot_w = self.pdf_annot_w;
        let pdf_annot_h = self.pdf_annot_h;
        let pdf_sign_nom = self.pdf_sign_nom.clone();
        let pdf_sign_position = self.pdf_sign_position.clone();
        let pdf_sign_taille = self.pdf_sign_taille;
        let img_wm_texte = self.img_wm_texte.clone();
        let img_wm_taille = self.img_wm_taille;
        let img_wm_opacite = self.img_wm_opacite;
        let img_meme_top = self.img_meme_top.clone();
        let img_meme_bottom = self.img_meme_bottom.clone();
        let img_upscale_factor = self.img_upscale_factor;
        let ico_sizes: Vec<(u32, u32)> = {
            let mut s = Vec::new();
            if self.ico_size_16 {
                s.push((16, 16));
            }
            if self.ico_size_32 {
                s.push((32, 32));
            }
            if self.ico_size_64 {
                s.push((64, 64));
            }
            if self.ico_size_128 {
                s.push((128, 128));
            }
            if self.ico_size_256 {
                s.push((256, 256));
            }
            if self.ico_size_512 {
                s.push((512, 512));
            }
            if self.ico_size_custom
                && let Ok(w) = self.ico_custom_w.parse::<u32>()
                && w > 0
            {
                let h = self.ico_custom_h.parse::<u32>().ok().filter(|h| *h > 0);
                s.push((w, h.unwrap_or(w)));
            }
            if s.is_empty() {
                s.push((256, 256));
            }
            s
        };
        let convert_resize_w = self.resize_width.parse::<u32>().unwrap_or(0);
        let convert_resize_h = self.resize_height.parse::<u32>().unwrap_or(0);
        let selection = self.archive_selection();
        let removals = self.archive_removals();
        let additions = self.archive_additions.clone();
        let volume_size = u64::from(self.archive_volume) * 1024 * 1024;
        let stems = utils::output_stems(&self.current_files);
        let grouped = self
            .groups_into_one_archive()
            .then(|| self.current_files.clone());
        let progress = Arc::clone(&self.archive_progress);
        let listing = Arc::clone(&self.archive_listing);
        Batch {
            queue,
            saved,
            ticket,
            active,
            completed,
            total,
            status_arc,
            #[cfg(feature = "full")]
            conv_progress,
            #[cfg(feature = "full")]
            active_pids,
            fichiers_produits,
            batch_outputs,
            batch_failures,
            batch_errors,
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
