// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Conversion job orchestration (business logic)
// ═══════════════════════════════════════════════════════════════

use crate::app_state::{ModuleType, OxytoolsApp};
use crate::{log_error, log_info, log_warn, modules, utils};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl OxytoolsApp {
    pub(crate) fn verifier_deps(&mut self) {
        self.deps_manquantes = Vec::new();
    }
    pub(crate) fn lancer_batch(&mut self, ctx: egui::Context) {
        log_info(&format!(
            "=== BATCH START | {} file(s) | {} workers max | module={:?} | action={} ===",
            self.current_files.len(),
            self.max_parallel_jobs,
            self.module_actif,
            match self.module_actif {
                ModuleType::Doc => self.doc_action.as_str(),
                ModuleType::Image => self.image_action.as_str(),
                _ => "-",
            }
        ));
        for f in &self.current_files {
            log_info(&format!("  Queued file: {:?}", f));
        }

        // The progress is shared: a backup has to end first.
        if self.backup_running.load(Ordering::Relaxed) {
            return;
        }
        self.archive_progress.reset();
        *self
            .completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = 0;
        let mut jobs = self.current_files.clone();
        if self.groups_into_one_archive() {
            jobs.truncate(1);
        }
        *self.total_jobs.lock().unwrap_or_else(|e| e.into_inner()) = jobs.len();
        *self.active_jobs.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        self.batch_outputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        *self
            .batch_failures
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = 0;
        self.batch_errors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let mut queue = self.job_queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.clear();
        let count = jobs.len();
        queue.extend(jobs);
        drop(queue);
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
            self.lang.starting_tasks.replace("{}", &count.to_string());
        for _ in 0..self.max_parallel_jobs.min(count) {
            self.spawn_worker(ctx.clone());
        }
    }
    /// The listed archive and the files unticked in it.
    fn archive_removals(&self) -> Option<(PathBuf, std::collections::HashSet<String>)> {
        if self.workflow.run.is_some() {
            return None;
        }
        let listing = self
            .archive_listing
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let listing = listing.as_ref()?;
        let entries = listing.entries.as_ref().ok()?;
        let unticked = entries.iter().filter(|(_, ticked)| !*ticked);
        Some((
            listing.path.clone(),
            unticked.map(|(entry, _)| entry.name.clone()).collect(),
        ))
    }

    /// Runs the backup on its own thread, so that the window shows its progress.
    pub(crate) fn lancer_backup(&mut self, ctx: egui::Context) {
        let exclusions = self.archive_backup_exclusions.clone();
        let source = PathBuf::from(&self.archive_backup_source);
        let dest = PathBuf::from(&self.archive_backup_dest);
        let status = Arc::clone(&self.status);
        let progress = Arc::clone(&self.archive_progress);
        let running = Arc::clone(&self.backup_running);
        let lang = self.lang;
        progress.reset();
        // The bar of the previous batch would hide the result.
        *self.total_jobs.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        *self
            .completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = 0;
        status.lock().unwrap_or_else(|e| e.into_inner()).clear();
        running.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            modules::progress::follow(progress);
            let exclusions: Vec<&str> = exclusions
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let message = match modules::archive::backup_zip(&source, &dest, &exclusions) {
                Ok(path) => lang.arc_backup_ok.replace("{}", &path),
                Err(e) => lang.arc_backup_error.replace("{}", &e),
            };
            *status.lock().unwrap_or_else(|e| e.into_inner()) = message;
            running.store(false, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }

    /// Stops the running archive job and drops those still waiting.
    pub(crate) fn cancel_archive_jobs(&mut self) {
        self.archive_progress.cancel();
        let dropped = {
            let mut queue = self.job_queue.lock().unwrap_or_else(|e| e.into_inner());
            let dropped = queue.len();
            queue.clear();
            dropped
        };
        let mut total = self.total_jobs.lock().unwrap_or_else(|e| e.into_inner());
        *total = total.saturating_sub(dropped);
    }

    /// The listed archive and the files ticked in it, when some are left out.
    fn archive_selection(&self) -> Option<(PathBuf, std::collections::HashSet<String>)> {
        if self.workflow.run.is_some() {
            return None;
        }
        let listing = self
            .archive_listing
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let listing = listing.as_ref()?;
        let entries = listing.entries.as_ref().ok()?;
        if entries.iter().all(|(_, ticked)| *ticked) {
            return None;
        }
        let ticked = entries.iter().filter(|(_, ticked)| *ticked);
        Some((
            listing.path.clone(),
            ticked.map(|(entry, _)| entry.name.clone()).collect(),
        ))
    }

    fn groups_into_one_archive(&self) -> bool {
        self.module_actif == ModuleType::Archive
            && self.archive_action == "compress"
            && self.archive_single
            && self.current_files.len() > 1
            && !modules::archive::is_single_file_format(&self.format_choisi)
    }

    pub(crate) fn spawn_worker(&mut self, ctx: egui::Context) {
        let queue = Arc::clone(&self.job_queue);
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
        };
        #[cfg(feature = "full")]
        let video_trim_start = self.video_trim_start.clone();
        #[cfg(feature = "full")]
        let video_trim_end = self.video_trim_end.clone();
        #[cfg(feature = "full")]
        let video_thumb_time = self.video_thumb_time.clone();
        #[cfg(feature = "full")]
        let audio_action = self.audio_action.clone();
        #[cfg(feature = "full")]
        let audio_qualite = if self.keep_quality_audio {
            0
        } else {
            self.audio_qualite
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
        std::thread::spawn(move || {
            modules::progress::follow(progress);
            loop {
                let job = {
                    let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                    q.pop()
                };
                let input = match job {
                    Some(path) => path,
                    None => break,
                };
                *active.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                let effective_fmt = if module == ModuleType::Doc && doc_action != "Convert" {
                    "pdf".to_string()
                } else {
                    fmt.to_lowercase()
                };
                #[cfg(feature = "full")]
                let effective_fmt = if module == ModuleType::Video {
                    match video_action.as_str() {
                        "thumbnail" => "jpg".to_string(),
                        "mux" => "mkv".to_string(),
                        "sub_extract" => "srt".to_string(),
                        _ => effective_fmt,
                    }
                } else {
                    effective_fmt
                };
                let effective_fmt = if module == ModuleType::Image {
                    match img_action.as_str() {
                        "html_to_image" => "png".to_string(),
                        "Convert" | "resize" if !effective_fmt.is_empty() => effective_fmt,
                        // The other actions have no format picker: the input keeps its own
                        _ => modules::pic::format_conserve(&input),
                    }
                } else {
                    effective_fmt
                };
                let shared_stem = grouped.as_ref().map(|_| {
                    input
                        .parent()
                        .and_then(Path::file_name)
                        .map_or_else(|| "archive".into(), |n| n.to_string_lossy().into_owned())
                });
                let stem = shared_stem
                    .or_else(|| stems.get(&input).cloned())
                    .unwrap_or_else(|| {
                        input
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    });
                // A single file format keeps the original extension: notes.txt.gz
                let effective_fmt = match input.extension() {
                    Some(ext)
                        if module == ModuleType::Archive
                            && modules::archive::is_single_file_format(&effective_fmt) =>
                    {
                        format!("{}.{effective_fmt}", ext.to_string_lossy())
                    }
                    _ => effective_fmt,
                };
                let output = match input.parent() {
                    Some(parent) => parent.join(format!("{stem}_oxytools.{effective_fmt}")),
                    None => {
                        log_error(&format!(
                            "FAILED | file={:?} | reason=file has no parent folder",
                            input
                        ));
                        *active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
                        *completed.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                        let done = *completed.lock().unwrap_or_else(|e| e.into_inner());
                        let total_count = *total.lock().unwrap_or_else(|e| e.into_inner());
                        *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
                            lang.processing_files,
                            &done.to_string(),
                            &total_count.to_string(),
                        );
                        ctx.request_repaint();
                        continue;
                    }
                };

                // Archive jobs never overwrite an existing file or folder.
                // A test writes nothing: its input stands for the output, and must never be freed.
                // Modifying rewrites the input itself, which must not be freed either.
                let testing = module == ModuleType::Archive
                    && matches!(archive_action.as_str(), "test" | "modify");
                // Conversions never overwrite either. Extraction and merge name their
                // own file, further down.
                #[cfg(feature = "full")]
                let media = match module {
                    ModuleType::Audio => audio_action != "extract",
                    ModuleType::Video => video_action != "merge",
                    _ => false,
                };
                #[cfg(not(feature = "full"))]
                let media = false;
                // ICO and the JXL modes of Convert name their own files
                let image = module == ModuleType::Image
                    && !(img_action == "Convert" && matches!(fmt.as_str(), "ico" | "jxl"));
                let (output, reserved) = if testing {
                    (input.clone(), Ok(()))
                } else if media || image {
                    match modules::archive::reserver(&output, false) {
                        Ok(path) => (path, Ok(())),
                        Err(e) => (output, Err(e)),
                    }
                } else if module == ModuleType::Archive {
                    let wanted = match archive_action.as_str() {
                        "extract" => output.with_file_name(modules::archive::folder_stem(&stem)),
                        "multi" => output.with_file_name(format!(
                            "{}.{fmt}",
                            input.file_name().unwrap_or_default().to_string_lossy()
                        )),
                        _ => output,
                    };
                    match modules::archive::reserver(&wanted, archive_action == "extract") {
                        Ok(path) => (path, Ok(())),
                        Err(e) => (wanted, Err(e)),
                    }
                } else {
                    (output, Ok(()))
                };

                // ── Timing ──────────────────────────────────────────────
                let start = std::time::Instant::now();
                log_info(&format!(
                    "START | module={:?} | file={:?} | output={:?}",
                    module, input, output
                ));

                let current = *completed.lock().unwrap_or_else(|e| e.into_inner())
                    + *active.lock().unwrap_or_else(|e| e.into_inner());
                let total_count = *total.lock().unwrap_or_else(|e| e.into_inner());
                *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
                    lang.processing_files,
                    &current.to_string(),
                    &total_count.to_string(),
                );
                ctx.request_repaint();

                // ── Execution with detailed result ──────────────────────
                // Files this job created: removed if it fails.
                #[cfg(feature = "full")]
                let mut produit = (media && reserved.is_ok()).then(|| output.clone());
                #[cfg(feature = "full")]
                let mut en_plus: Vec<PathBuf> = Vec::new();
                let mut ico_written: Vec<PathBuf> = Vec::new();
                let result: Result<(), String> = match module {
                    ModuleType::Archive => reserved.and_then(|()| {
                        let done = match archive_action.as_str() {
                            "extract" => {
                                log_info(&format!(
                                    "Archive: extraction | {:?} -> {:?}",
                                    input, output
                                ));
                                let password = archive_password.as_deref();
                                let extracted = match &selection {
                                    Some((path, wanted)) if *path == input => {
                                        modules::archive::extraire_selection(
                                            &input, &output, password, wanted,
                                        )
                                    }
                                    _ => modules::archive::extraire_avec(&input, &output, password),
                                };
                                if extracted {
                                    Ok(())
                                } else {
                                    Err(format!("extraire() failed | file={:?}", input))
                                }
                            }
                            "modify" => {
                                let nothing = std::collections::HashSet::new();
                                let removed = match &removals {
                                    Some((path, removed)) if *path == input => removed,
                                    _ => &nothing,
                                };
                                modules::archive::modifier(
                                    &input,
                                    removed,
                                    &additions,
                                    archive_niveau,
                                    archive_password.as_deref(),
                                )
                                .inspect(|()| {
                                    // The listed content is no longer what the archive holds.
                                    *listing.lock().unwrap_or_else(|e| e.into_inner()) = None;
                                })
                            }
                            "test" => modules::archive::tester(&input, archive_password.as_deref())
                                .map_err(|e| format!("Archive test failed: {e}")),
                            "convert" => {
                                log_info(&format!("Archive: convert fmt={} | {:?}", fmt, input));
                                if modules::archive::convertir_avec(
                                    &input,
                                    &output,
                                    &fmt,
                                    archive_password.as_deref(),
                                ) {
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "convertir() failed | fmt={} | file={:?}",
                                        fmt, input
                                    ))
                                }
                            }
                            // "compress", and "multi" where input is a subfolder
                            _ => {
                                log_info(&format!(
                                    "Archive: compression fmt={} level={} | {:?} -> {:?}",
                                    fmt, archive_niveau, input, output
                                ));
                                let inputs = grouped.clone().unwrap_or_else(|| vec![input.clone()]);
                                if modules::archive::compresser_en_volumes(
                                    &inputs,
                                    &output,
                                    &fmt,
                                    archive_niveau,
                                    archive_password.as_deref(),
                                    volume_size,
                                ) {
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "compresser() returned false | fmt={} | file={:?}",
                                        fmt, input
                                    ))
                                }
                            }
                        };
                        done.inspect_err(|_| {
                            if !testing {
                                // A cancelled extraction leaves half of the files in its new folder.
                                if modules::progress::cancelled() && output.is_dir() {
                                    let _ = std::fs::remove_dir_all(&output);
                                }
                                modules::archive::liberer(&output);
                            }
                        })
                    }),
                    #[cfg(feature = "full")]
                    ModuleType::Audio => reserved.and_then(|()| match audio_action.as_str() {
                        "extract" => {
                            log_info(&format!("Audio: extraction | {:?}", input));
                            match input.parent() {
                                None => Err(format!(
                                    "Audio extract: file has no parent folder | {:?}",
                                    input
                                )),
                                Some(parent) => {
                                    let ext = modules::audio::detecter_extension(&input);
                                    let extract_out = parent.join(format!(
                                        "{stem}_oxytools.{}",
                                        if ext.is_empty() {
                                            "mka".to_string()
                                        } else {
                                            ext
                                        }
                                    ));
                                    let extract_out =
                                        modules::archive::reserver(&extract_out, false)?;
                                    produit = Some(extract_out.clone());
                                    match modules::audio::extraire(&input, &extract_out) {
                                        Ok(child) => {
                                            let dur = utils::get_duration_secs(&input);
                                            utils::wait_ffmpeg_with_progress(
                                                child,
                                                dur,
                                                &conv_progress,
                                                &active_pids,
                                            )
                                        }
                                        Err(e) => {
                                            Err(format!("failed to start ffmpeg extraction: {}", e))
                                        }
                                    }
                                }
                            }
                        }
                        _ => {
                            log_info(&format!("Audio: conversion | {:?}", input));
                            match modules::audio::convertir(&input, &output, audio_qualite) {
                                Ok(child) => {
                                    let dur = utils::get_duration_secs(&input);
                                    utils::wait_ffmpeg_with_progress(
                                        child,
                                        dur,
                                        &conv_progress,
                                        &active_pids,
                                    )
                                }
                                Err(e) => Err(format!("failed to start ffmpeg audio: {}", e)),
                            }
                        }
                    }),
                    #[cfg(feature = "full")]
                    ModuleType::Video => reserved.and_then(|()| {
                        let attendre = |child: std::process::Child, dur: Option<f64>| {
                            utils::wait_ffmpeg_with_progress(
                                child,
                                dur,
                                &conv_progress,
                                &active_pids,
                            )
                        };
                        match video_action.as_str() {
                            "trim" => modules::video::plage_decoupe(
                                &video_trim_start,
                                &video_trim_end,
                                utils::get_duration_secs(&input),
                            )
                            .and_then(|(_, longueur)| {
                                match modules::video::decouper(
                                    &input,
                                    &output,
                                    &video_trim_start,
                                    &video_trim_end,
                                ) {
                                    Ok(child) => attendre(child, longueur),
                                    Err(e) => Err(format!("failed to start ffmpeg trim: {}", e)),
                                }
                            }),
                            "merge" => {
                                if pdf_merge_list.first() != Some(&input) {
                                    Ok(())
                                } else {
                                    let sortie = input
                                        .parent()
                                        .unwrap_or(Path::new("."))
                                        .join(format!("merged_oxytools.{}", fmt.to_lowercase()));
                                    let sortie = modules::archive::reserver(&sortie, false)?;
                                    produit = Some(sortie.clone());
                                    let dur: f64 = pdf_merge_list
                                        .iter()
                                        .filter_map(|p| utils::get_duration_secs(p))
                                        .sum();
                                    let resultat =
                                        match modules::video::fusionner(&pdf_merge_list, &sortie) {
                                            Ok((child, liste)) => {
                                                let resultat = attendre(child, Some(dur));
                                                let _ = std::fs::remove_file(liste);
                                                if resultat.is_ok() {
                                                    *fichiers_produits
                                                        .lock()
                                                        .unwrap_or_else(|e| e.into_inner()) =
                                                        Some(vec![sortie.clone()]);
                                                }
                                                resultat
                                            }
                                            Err(e) => Err(format!("failed to start merge: {}", e)),
                                        };
                                    modules::video::nettoyer_pochettes(&sortie);
                                    resultat
                                }
                            }
                            "mux" => {
                                let externes = modules::video::trouver_pistes_externes(&input);
                                if externes.is_empty() {
                                    Err(format!(
                                        "no external audio or subtitle file found next to {:?}",
                                        input
                                    ))
                                } else {
                                    match modules::video::ajouter_pistes(&input, &externes, &output)
                                    {
                                        Ok(child) => utils::wait_mkvmerge_with_progress(
                                            child,
                                            &conv_progress,
                                            &active_pids,
                                        ),
                                        Err(e) => Err(format!("failed to start mkvmerge: {}", e)),
                                    }
                                }
                            }
                            "sub_extract" => {
                                match modules::video::extraire_sous_titres(&input, &output) {
                                    Ok((child, autres)) => {
                                        en_plus = autres;
                                        attendre(child, None)
                                    }
                                    Err(e) => Err(format!("failed to start ffmpeg: {}", e)),
                                }
                            }
                            "sub_burn" => {
                                match modules::video::incruster_sous_titres(&input, &output) {
                                    Ok(child) => attendre(child, utils::get_duration_secs(&input)),
                                    Err(e) => Err(format!("failed to start ffmpeg: {}", e)),
                                }
                            }
                            "thumbnail" => {
                                match modules::video::miniature(&input, &output, &video_thumb_time)
                                {
                                    Ok(child) => attendre(child, None),
                                    Err(e) => Err(format!("failed to start ffmpeg: {}", e)),
                                }
                            }
                            _ => {
                                log_info(&format!(
                                    "Video: copie_flux={} speed={} codec={} accel={} | {:?}",
                                    copie, video_speed, video_codec, video_accel, input
                                ));
                                match modules::video::traiter_video_opts(
                                    &input,
                                    &output,
                                    copie,
                                    false,
                                    video_speed,
                                    &video_codec,
                                    &video_accel,
                                    keep_video,
                                    &video_opts,
                                ) {
                                    Ok(child) => {
                                        if modules::video::utilise_mkvmerge(
                                            &input,
                                            &output,
                                            copie,
                                            false,
                                            &video_opts,
                                        ) {
                                            utils::wait_mkvmerge_with_progress(
                                                child,
                                                &conv_progress,
                                                &active_pids,
                                            )
                                        } else {
                                            attendre(child, utils::get_duration_secs(&input))
                                        }
                                    }
                                    Err(e) => Err(format!("failed to start video process: {}", e)),
                                }
                            }
                        }
                    }),
                    ModuleType::Doc => {
                        log_info(&format!("Doc: action={} | {:?}", doc_action, input));
                        match doc_action.as_str() {
                            "Convert" => {
                                let format_entree = modules::doc::detecter_format_entree(&input);
                                let format_sortie = modules::doc::detecter_format_sortie(&output);
                                log_info(&format!(
                                    "Doc Convert: input={:?} output={:?}",
                                    format_entree, format_sortie
                                ));
                                if modules::doc::convertir_avec_formats(
                                    &input,
                                    &output,
                                    format_entree,
                                    format_sortie,
                                ) {
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "Convert_avec_formats failed | input={:?} output={:?} | file={:?}",
                                        format_entree, format_sortie, input
                                    ))
                                }
                            }
                            "pdf_split" => match input.parent() {
                                None => Err(format!(
                                    "pdf_split: file has no parent folder | {:?}",
                                    input
                                )),
                                Some(parent) => {
                                    let output_dir = parent.join(format!("{stem}_pages"));
                                    std::fs::create_dir_all(&output_dir).ok();
                                    log_info(&format!(
                                        "Doc pdf_split: output_dir={:?}",
                                        output_dir
                                    ));
                                    modules::doc::pdf_split(&input, &output_dir)
                                        .map(|_| ())
                                        .map_err(|e| format!("pdf_split failed: {}", e))
                                }
                            },
                            // The first file of the list merges them all.
                            "pdf_merge" if pdf_merge_list.first() != Some(&input) => Ok(()),
                            "pdf_merge" => {
                                match input.parent() {
                                    None => Err(format!(
                                        "pdf_merge: file has no parent folder | {:?}",
                                        input
                                    )),
                                    Some(parent) => {
                                        let paths: Vec<&Path> =
                                            pdf_merge_list.iter().map(|p| p.as_path()).collect();
                                        let output_merge = parent.join("merged_oxytools.pdf");
                                        log_info(&format!(
                                            "Doc pdf_merge: {} files -> {:?}",
                                            paths.len(),
                                            output_merge
                                        ));
                                        let resultat =
                                            modules::doc::pdf_merge(&paths, &output_merge)
                                                .map_err(|e| format!("pdf_merge failed: {}", e));
                                        if resultat.is_ok() {
                                            // Merge combines several files into one, so the queue must
                                            // switch to this result, otherwise any following operation
                                            // (delete pages, etc.) would wrongly run on the original
                                            // files instead of the merged one.
                                            *fichiers_produits
                                                .lock()
                                                .unwrap_or_else(|e| e.into_inner()) =
                                                Some(vec![output_merge.clone()]);
                                        }
                                        resultat
                                    }
                                }
                            }
                            "pdf_rotate" => {
                                utils::parse_pages_spec(&pdf_pages).and_then(|pages_opt| {
                                    log_info(&format!(
                                        "Doc pdf_rotate: angle={} pages={:?}",
                                        pdf_angle, pages_opt
                                    ));
                                    modules::doc::pdf_rotate(
                                        &input,
                                        &output,
                                        pdf_angle,
                                        pages_opt.as_deref(),
                                    )
                                    .map_err(|e| format!("pdf_rotate failed: {}", e))
                                })
                            }
                            "pdf_compress" => {
                                log_info(&format!(
                                    "Doc pdf_compress: level={} images={} | {:?}",
                                    pdf_compress_niveau, pdf_compress_images, input
                                ));
                                if pdf_compress_images {
                                    modules::doc::pdf_compresser_images(
                                        &input,
                                        &output,
                                        pdf_compress_niveau,
                                    )
                                } else {
                                    modules::doc::pdf_compresser(
                                        &input,
                                        &output,
                                        pdf_compress_niveau,
                                    )
                                }
                                .map(|_| ())
                                .map_err(|e| format!("pdf_compress failed: {}", e))
                            }
                            "pdf_crop" => {
                                utils::parse_pages_spec(&pdf_pages).and_then(|pages_opt| {
                                    log_info(&format!(
                                        "Doc pdf_crop: x={} y={} w={} h={} pages={:?}",
                                        pdf_crop_x, pdf_crop_y, pdf_crop_w, pdf_crop_h, pages_opt
                                    ));
                                    modules::doc::pdf_crop(
                                        &input,
                                        &output,
                                        pdf_crop_x,
                                        pdf_crop_y,
                                        pdf_crop_w,
                                        pdf_crop_h,
                                        pages_opt.as_deref(),
                                    )
                                    .map_err(|e| format!("pdf_crop failed: {}", e))
                                })
                            }
                            "pdf_organize" => {
                                utils::parse_pages_spec(&pdf_nouvel_ordre).and_then(|pages| {
                                    let ordre = pages.unwrap_or_default();
                                    log_info(&format!("Doc pdf_organize: order={:?}", ordre));
                                    if ordre.is_empty() {
                                        Err("pdf_organize: empty or invalid order".to_string())
                                    } else {
                                        modules::doc::pdf_organiser(&input, &output, &ordre)
                                            .map_err(|e| format!("pdf_organize failed: {}", e))
                                    }
                                })
                            }
                            "pdf_delete_pages" => {
                                utils::parse_pages_spec(&pdf_pages).and_then(|pages| {
                                    let pages_a_sup = pages.unwrap_or_default();
                                    log_info(&format!(
                                        "Doc pdf_delete_pages: pages={:?}",
                                        pages_a_sup
                                    ));
                                    if pages_a_sup.is_empty() {
                                        Err("pdf_delete_pages: empty or invalid page list"
                                            .to_string())
                                    } else {
                                        modules::doc::pdf_supprimer_pages(
                                            &input,
                                            &output,
                                            &pages_a_sup,
                                        )
                                        .map_err(|e| format!("pdf_delete_pages failed: {}", e))
                                    }
                                })
                            }
                            "pdf_numbers" => {
                                let position = match pdf_num_position.as_str() {
                                    "BasGauche" => modules::doc::PositionNumero::BasGauche,
                                    "BasDroite" => modules::doc::PositionNumero::BasDroite,
                                    "HautCentre" => modules::doc::PositionNumero::HautCentre,
                                    "HautGauche" => modules::doc::PositionNumero::HautGauche,
                                    "HautDroite" => modules::doc::PositionNumero::HautDroite,
                                    _ => modules::doc::PositionNumero::BasCentre,
                                };
                                log_info(&format!(
                                    "Doc pdf_numbers: start={} position={} size={}",
                                    pdf_num_debut, pdf_num_position, pdf_num_taille
                                ));
                                modules::doc::pdf_numeroter(
                                    &input,
                                    &output,
                                    pdf_num_debut,
                                    position,
                                    pdf_num_taille,
                                )
                                .map_err(|e| format!("pdf_number_pages failed: {}", e))
                            }
                            "pdf_protect" => {
                                log_info(&format!(
                                    "Doc pdf_protect: print={} copy={}",
                                    pdf_allow_print, pdf_allow_copy
                                ));
                                modules::doc::pdf_proteger(
                                    &input,
                                    &output,
                                    &pdf_owner_pass,
                                    &pdf_user_pass,
                                    pdf_allow_print,
                                    pdf_allow_copy,
                                )
                                .map_err(|e| format!("pdf_protect failed: {}", e))
                            }
                            "pdf_unlock" => {
                                log_info("Doc pdf_unlock");
                                modules::doc::pdf_dechiffrer(&input, &output, &pdf_unlock_pass)
                                    .map_err(|e| format!("pdf_unlock failed: {}", e))
                            }
                            "pdf_repair" => {
                                log_info(&format!("Doc pdf_repair: {:?}", input));
                                modules::doc::pdf_reparer(&input, &output)
                                    .map_err(|e| format!("pdf_repair failed: {}", e))
                            }
                            "pdf_watermark" => {
                                utils::parse_pages_spec(&pdf_pages).and_then(|pages_opt| {
                                    log_info(&format!(
                                        "Doc pdf_watermark: text='{}' size={} opacity={}",
                                        pdf_wm_texte, pdf_wm_taille, pdf_wm_opacite
                                    ));
                                    modules::doc::pdf_watermark(
                                        &input,
                                        &output,
                                        &pdf_wm_texte,
                                        pdf_wm_taille,
                                        pdf_wm_opacite,
                                        pages_opt.as_deref(),
                                    )
                                    .map_err(|e| format!("pdf_watermark failed: {}", e))
                                })
                            }
                            "pdf_annotate" => {
                                utils::parse_pages_spec(&pdf_pages).and_then(|pages_opt| {
                                    log_info(&format!(
                                        "Doc pdf_annotate: text='{}' x={} y={} w={} h={}",
                                        pdf_annot_texte,
                                        pdf_annot_x,
                                        pdf_annot_y,
                                        pdf_annot_w,
                                        pdf_annot_h
                                    ));
                                    modules::doc::pdf_annoter(
                                        &input,
                                        &output,
                                        &pdf_annot_texte,
                                        modules::doc::RectPct {
                                            x: pdf_annot_x,
                                            y: pdf_annot_y,
                                            largeur: pdf_annot_w,
                                            hauteur: pdf_annot_h,
                                        },
                                        pages_opt.as_deref(),
                                    )
                                    .map_err(|e| format!("pdf_annotate failed: {}", e))
                                })
                            }
                            "pdf_sign" => {
                                utils::parse_pages_spec(&pdf_pages).and_then(|pages_opt| {
                                    let sign_pos = match pdf_sign_position.as_str() {
                                        "BasGauche" => modules::doc::PositionNumero::BasGauche,
                                        "BasDroite" => modules::doc::PositionNumero::BasDroite,
                                        "HautCentre" => modules::doc::PositionNumero::HautCentre,
                                        "HautGauche" => modules::doc::PositionNumero::HautGauche,
                                        "HautDroite" => modules::doc::PositionNumero::HautDroite,
                                        _ => modules::doc::PositionNumero::BasDroite,
                                    };
                                    log_info(&format!(
                                        "Doc pdf_sign: name='{}' position={} size={}",
                                        pdf_sign_nom, pdf_sign_position, pdf_sign_taille
                                    ));
                                    modules::doc::pdf_signer(
                                        &input,
                                        &output,
                                        &pdf_sign_nom,
                                        sign_pos,
                                        pdf_sign_taille,
                                        pages_opt.as_deref(),
                                    )
                                    .map_err(|e| format!("pdf_sign failed: {}", e))
                                })
                            }
                            autre => {
                                log_warn(&format!(
                                    "Doc: unknown action '{}', fallback Convert()",
                                    autre
                                ));
                                if modules::doc::convertir(&input, &output) {
                                    Ok(())
                                } else {
                                    Err(format!("Convert() fallback failed for {:?}", input))
                                }
                            }
                        }
                    }
                    ModuleType::Image => reserved.and_then(|()| {
                        log_info(&format!(
                            "Image: action={} fmt={} ratio={} | {:?}",
                            img_action, fmt, ratio, input
                        ));
                        let done = match img_action.as_str() {
                            "Convert" => {
                                // If JXL format, dispatch according to jxl_mode
                                if fmt.to_uppercase() == "JXL" {
                                    match jxl_mode.as_str() {
                                        "folder" => {
                                            modules::pic::convertir_jxl_dossier(&input, &stem)
                                        }
                                        "pivot" => modules::pic::convertir_jxl_pivot(&input, &stem),
                                        _ => modules::pic::convertir_jxl_lossless(&input, &stem),
                                    }
                                } else if fmt.to_uppercase() == "ICO" {
                                    // ICO: one file per size
                                    log_info(&format!("Image ICO: sizes={:?}", ico_sizes));
                                    match input.parent() {
                                        None => Err(format!(
                                            "ICO: file has no parent folder | {:?}",
                                            input
                                        )),
                                        Some(parent) => {
                                            let mut all_ok = true;
                                            for &(w, h) in &ico_sizes {
                                                let wanted =
                                                    parent.join(format!("{stem}_{w}x{h}.ico"));
                                                let ico_out = match modules::archive::reserver(
                                                    &wanted, false,
                                                ) {
                                                    Ok(path) => path,
                                                    Err(e) => {
                                                        log_error(&e);
                                                        all_ok = false;
                                                        continue;
                                                    }
                                                };
                                                log_info(&format!(
                                                    "ICO entry: {}x{} -> {:?}",
                                                    w, h, ico_out
                                                ));
                                                if modules::pic::generer_ico_multi(
                                                    &input,
                                                    &ico_out,
                                                    &[(w, h)],
                                                ) {
                                                    ico_written.push(ico_out);
                                                } else {
                                                    let _ = std::fs::remove_file(&ico_out);
                                                    all_ok = false;
                                                }
                                            }
                                            if all_ok {
                                                Ok(())
                                            } else {
                                                Err(format!("ICO: some sizes failed | {:?}", input))
                                            }
                                        }
                                    }
                                } else if convert_resize_w > 0 || convert_resize_h > 0 {
                                    // Resize while converting
                                    log_info(&format!(
                                        "Image Convert+resize: {}x{} fmt={}",
                                        convert_resize_w, convert_resize_h, fmt
                                    ));
                                    if modules::pic::convertir_redimensionne(
                                        &input,
                                        &output,
                                        convert_resize_w,
                                        convert_resize_h,
                                        ratio,
                                    ) {
                                        Ok(())
                                    } else {
                                        Err(format!(
                                            "pic::resize for convert failed | {}x{} | {:?}",
                                            convert_resize_w, convert_resize_h, input
                                        ))
                                    }
                                } else if modules::pic::compresser(&input, &output, ratio) {
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "pic::compresser failed | fmt={} ratio={} | {:?}",
                                        fmt, ratio, input
                                    ))
                                }
                            }
                            "resize" => {
                                log_info(&format!(
                                    "Image resize: w={} h={} kb={}",
                                    resize_w, resize_h, resize_kb
                                ));
                                if resize_w > 0 || resize_h > 0 {
                                    if resize_kb > 0 {
                                        // Lossless step before the size search; GIF and the
                                        // other lossless formats keep their own
                                        let ext = match modules::pic::format_conserve(&output) {
                                            e if matches!(e.as_str(), "jpg" | "jpeg" | "webp") => {
                                                "png".to_string()
                                            }
                                            e => e,
                                        };
                                        let mut temp_name = output.as_os_str().to_os_string();
                                        temp_name.push(format!("_temp.{ext}"));
                                        let temp = PathBuf::from(temp_name);
                                        let done = if !modules::pic::redimensionner_pixels(
                                            &input, &temp, resize_w, resize_h,
                                        ) {
                                            Err(format!(
                                                "resize by pixels failed | w={} h={} | file={:?}",
                                                resize_w, resize_h, input
                                            ))
                                        } else if modules::pic::redimensionner_poids(
                                            &temp, &output, resize_kb,
                                        ) {
                                            Ok(())
                                        } else {
                                            Err(format!(
                                                "resize by size failed | max_kb={} | file={:?}",
                                                resize_kb, input
                                            ))
                                        };
                                        let _ = std::fs::remove_file(&temp);
                                        done
                                    } else if modules::pic::redimensionner_pixels(
                                        &input, &output, resize_w, resize_h,
                                    ) {
                                        Ok(())
                                    } else {
                                        Err(format!(
                                            "resize by pixels failed | w={} h={} | file={:?}",
                                            resize_w, resize_h, input
                                        ))
                                    }
                                } else if resize_kb > 0 {
                                    if modules::pic::redimensionner_poids(
                                        &input, &output, resize_kb,
                                    ) {
                                        Ok(())
                                    } else {
                                        Err(format!(
                                            "resize by size only failed | max_kb={} | file={:?}",
                                            resize_kb, input
                                        ))
                                    }
                                } else {
                                    log_warn("Image resize: no size given, converting only");
                                    if modules::pic::convertir(&input, &output) {
                                        Ok(())
                                    } else {
                                        Err(format!("pic::convertir failed for {:?}", input))
                                    }
                                }
                            }
                            "rotate" => {
                                log_info(&format!("Image rotate: angle={}", angle));
                                if modules::pic::pivoter(&input, &output, angle) {
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "pic::rotate failed | angle={} | file={:?}",
                                        angle, input
                                    ))
                                }
                            }
                            "crop" => {
                                log_info(&format!(
                                    "Image crop: x={} y={} w={} h={}",
                                    crop_x, crop_y, crop_w, crop_h
                                ));
                                if modules::pic::recadrer(
                                    &input, &output, crop_x, crop_y, crop_w, crop_h,
                                ) {
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "pic::crop failed | x={} y={} w={} h={} | file={:?}",
                                        crop_x, crop_y, crop_w, crop_h, input
                                    ))
                                }
                            }
                            "watermark" => {
                                log_info(&format!(
                                    "Image watermark: text='{}' size={} opacity={}",
                                    img_wm_texte, img_wm_taille, img_wm_opacite
                                ));
                                if modules::pic::watermark(
                                    &input,
                                    &output,
                                    &img_wm_texte,
                                    img_wm_taille,
                                    img_wm_opacite,
                                ) {
                                    Ok(())
                                } else {
                                    Err(format!("pic::watermark failed for {:?}", input))
                                }
                            }
                            "meme" => {
                                log_info(&format!(
                                    "Image meme: top='{}' bottom='{}'",
                                    img_meme_top, img_meme_bottom
                                ));
                                if modules::pic::meme(
                                    &input,
                                    &output,
                                    &img_meme_top,
                                    &img_meme_bottom,
                                ) {
                                    Ok(())
                                } else {
                                    Err(format!("pic::meme failed for {:?}", input))
                                }
                            }
                            "upscale" => {
                                log_info(&format!("Image upscale: factor={}x", img_upscale_factor));
                                if modules::pic::upscale(&input, &output, img_upscale_factor) {
                                    Ok(())
                                } else {
                                    Err(format!("pic::upscale failed for {:?}", input))
                                }
                            }
                            "exif" => {
                                if modules::pic::supprimer_exif(&input, &output) {
                                    Ok(())
                                } else {
                                    Err(format!("pic::supprimer_exif failed for {:?}", input))
                                }
                            }
                            "html_to_image" => {
                                log_info(&format!(
                                    "Image html_to_image: {:?} -> {:?}",
                                    input, output
                                ));
                                if modules::pic::html_to_image(&input, &output, 1024) {
                                    Ok(())
                                } else {
                                    Err(format!("pic::html_to_image failed for {:?}", input))
                                }
                            }
                            autre => {
                                log_warn(&format!(
                                    "Image: unknown action '{}', fallback compresser",
                                    autre
                                ));
                                if modules::pic::compresser(&input, &output, ratio) {
                                    Ok(())
                                } else {
                                    Err(format!("pic::compresser fallback failed for {:?}", input))
                                }
                            }
                        };
                        done.inspect_err(|_| {
                            if image {
                                let _ = std::fs::remove_file(&output);
                            }
                        })
                    }),
                    _ => Ok(()),
                };

                #[cfg(feature = "full")]
                let result = {
                    if module == ModuleType::Video {
                        modules::video::nettoyer_pochettes(&output);
                    }
                    let result = result.and_then(|()| match &produit {
                        Some(p) if std::fs::metadata(p).is_ok_and(|m| m.len() == 0) => {
                            Err("nothing was written to the output file".to_string())
                        }
                        _ => Ok(()),
                    });
                    if result.is_err() {
                        for path in produit.iter().chain(&en_plus) {
                            let _ = std::fs::remove_file(path);
                        }
                    }
                    result
                };

                // ── Result + timing ──────────────────────────────────────
                let elapsed = start.elapsed();
                match &result {
                    Ok(()) => {
                        let action = match module {
                            ModuleType::Archive => archive_action.as_str(),
                            #[cfg(feature = "full")]
                            ModuleType::Audio => audio_action.as_str(),
                            ModuleType::Doc => doc_action.as_str(),
                            ModuleType::Image => img_action.as_str(),
                            _ => "",
                        };
                        let written = || {
                            if !ico_written.is_empty() {
                                return ico_written.clone();
                            }
                            crate::workflow::job_outputs(
                                module, action, &fmt, &jxl_mode, &input, &stem, &output,
                            )
                        };
                        #[cfg(feature = "full")]
                        let outputs = match module {
                            ModuleType::Audio | ModuleType::Video => {
                                produit.iter().chain(&en_plus).cloned().collect()
                            }
                            _ => written(),
                        };
                        #[cfg(not(feature = "full"))]
                        let outputs = written();
                        batch_outputs
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .extend(outputs);
                        if elapsed.as_secs() > 30 {
                            log_warn(&format!(
                                "OK but SLOW ({:.1}s) | module={:?} | {:?}",
                                elapsed.as_secs_f32(),
                                module,
                                input
                            ));
                        } else {
                            log_info(&format!(
                                "OK ({:.2}s) | module={:?} | {:?}",
                                elapsed.as_secs_f32(),
                                module,
                                input
                            ));
                        }
                    }
                    Err(raison) => {
                        *batch_failures.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                        batch_errors
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push((input.clone(), raison.clone()));
                        log_error(&format!(
                            "FAILED ({:.2}s) | module={:?} | file={:?} | reason={}",
                            elapsed.as_secs_f32(),
                            module,
                            input,
                            raison
                        ));
                    }
                }

                *active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
                *completed.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                let done = *completed.lock().unwrap_or_else(|e| e.into_inner());
                let total_count = *total.lock().unwrap_or_else(|e| e.into_inner());
                if done >= total_count {
                    log_info(&format!(
                        "=== BATCH END | {}/{} files processed ===",
                        done, total_count
                    ));
                    *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
                        lang.done_files,
                        &done.to_string(),
                        &total_count.to_string(),
                    );
                } else {
                    *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
                        lang.processing_files,
                        &done.to_string(),
                        &total_count.to_string(),
                    );
                }
                ctx.request_repaint();
            }
        });
    }
}
