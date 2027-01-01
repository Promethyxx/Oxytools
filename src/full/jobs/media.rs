use crate::choices::{AudioAction, VideoAction};
use crate::jobs::batch::Batch;
use crate::jobs::worker::Job;
use crate::{log_info, modules, utils};
use std::path::{Path, PathBuf};

pub(crate) fn audio(batch: &Batch, job: &Job, produit: &mut Option<PathBuf>) -> Result<(), String> {
    let conv_progress = &batch.exec.progress;
    let active_pids = &batch.exec.pids;
    let audio_action = &batch.media.audio_action;
    let audio_qualite = batch.media.audio_qualite;
    let volume = batch.media.volume;
    let input = job.input;
    let output = job.output;
    let stem = job.stem;

    if *audio_action == AudioAction::Check {
        log_info(&format!("Audio: integrity check | {:?}", input));
        return modules::integrity::check(input, false, active_pids);
    }

    // The loudness is measured first, so that the second pass stays linear.
    let target = volume
        .normalize
        .filter(|_| *audio_action != AudioAction::Extract);
    let measured = if let Some(target) = target {
        let mut tracks: Vec<u32> = utils::probe_streams(input)
            .iter()
            .filter(|s| s.kind == "audio")
            .map(|s| s.index)
            .collect();
        // A conversion keeps the first track only.
        if *audio_action != AudioAction::Volume {
            tracks.truncate(1);
        }
        modules::loudness::measure(input, &tracks, target, active_pids)?
    } else {
        Vec::new()
    };

    match audio_action {
        AudioAction::Extract => {
            log_info(&format!("Audio: extraction | {:?}", input));
            match input.parent() {
                None => Err(format!(
                    "Audio extract: file has no parent folder | {:?}",
                    input
                )),
                Some(parent) => {
                    let ext = modules::audio::detecter_extension(input);
                    let extract_out = parent.join(format!(
                        "{stem}_oxytools.{}",
                        if ext.is_empty() {
                            "mka".to_string()
                        } else {
                            ext
                        }
                    ));
                    let extract_out = modules::archive::reserver(&extract_out, false)?;
                    *produit = Some(extract_out.clone());
                    match modules::audio::extraire(input, &extract_out) {
                        Ok(child) => {
                            let dur = utils::get_duration_secs(input);
                            utils::wait_ffmpeg_with_progress(child, dur, conv_progress, active_pids)
                        }
                        Err(e) => Err(format!("failed to start ffmpeg extraction: {}", e)),
                    }
                }
            }
        }
        AudioAction::Volume => {
            log_info(&format!("Audio: volume {} % | {:?}", volume.percent, input));
            let child = modules::audio::regler_volume_mesure(input, output, volume, &measured)?;
            let dur = utils::get_duration_secs(input);
            utils::wait_ffmpeg_with_progress(child, dur, conv_progress, active_pids)
        }
        _ => {
            log_info(&format!("Audio: conversion | {:?}", input));
            match modules::audio::convertir_mesure(input, output, audio_qualite, volume, &measured)
            {
                Ok(child) => {
                    let dur = utils::get_duration_secs(input);
                    utils::wait_ffmpeg_with_progress(child, dur, conv_progress, active_pids)
                }
                Err(e) => Err(format!("failed to start ffmpeg audio: {}", e)),
            }
        }
    }
}

pub(crate) fn video(
    batch: &Batch,
    job: &Job,
    produit: &mut Option<PathBuf>,
    en_plus: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let conv_progress = &batch.exec.progress;
    let active_pids = &batch.exec.pids;
    let fichiers_produits = &batch.exec.produced;
    let fmt = &batch.fmt;
    let copie = batch.media.copie;
    let keep_video = batch.media.keep_video;
    let video_speed = batch.media.video_speed;
    let video_codec = &batch.media.video_codec;
    let video_accel = &batch.media.video_accel;
    let video_action = &batch.media.video_action;
    let video_opts = &batch.media.video_opts;
    let video_trim_start = &batch.media.video_trim_start;
    let video_trim_end = &batch.media.video_trim_end;
    let video_thumb_time = &batch.media.video_thumb_time;
    let pdf_merge_list = &batch.pdf_merge_list;
    let input = job.input;
    let output = job.output;

    let attendre = |child: std::process::Child, dur: Option<f64>| {
        utils::wait_ffmpeg_with_progress(child, dur, conv_progress, active_pids)
    };
    match video_action {
        VideoAction::Check => {
            log_info(&format!("Video: integrity check | {:?}", input));
            modules::integrity::check(input, true, active_pids)
        }
        VideoAction::Trim => modules::video::plage_decoupe(
            video_trim_start,
            video_trim_end,
            utils::get_duration_secs(input),
        )
        .and_then(|(_, longueur)| {
            match modules::video::decouper(input, output, video_trim_start, video_trim_end) {
                Ok(child) => attendre(child, longueur),
                Err(e) => Err(format!("failed to start ffmpeg trim: {}", e)),
            }
        }),
        VideoAction::Merge => {
            if pdf_merge_list.first().map(PathBuf::as_path) != Some(input) {
                Ok(())
            } else {
                let sortie = input
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(format!("merged_oxytools.{}", fmt.to_lowercase()));
                let sortie = modules::archive::reserver(&sortie, false)?;
                *produit = Some(sortie.clone());
                let dur: f64 = pdf_merge_list
                    .iter()
                    .filter_map(|p| utils::get_duration_secs(p))
                    .sum();
                let resultat = match modules::video::fusionner(pdf_merge_list, &sortie) {
                    Ok((child, liste)) => {
                        let resultat = attendre(child, Some(dur));
                        let _ = std::fs::remove_file(liste);
                        if resultat.is_ok() {
                            *fichiers_produits.lock().unwrap_or_else(|e| e.into_inner()) =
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
        VideoAction::Mux => {
            let externes = modules::video::trouver_pistes_externes(input);
            if externes.is_empty() {
                Err(format!(
                    "no external audio or subtitle file found next to {:?}",
                    input
                ))
            } else {
                match modules::video::ajouter_pistes(input, &externes, output) {
                    Ok(child) => {
                        utils::wait_mkvmerge_with_progress(child, conv_progress, active_pids)
                    }
                    Err(e) => Err(format!("failed to start mkvmerge: {}", e)),
                }
            }
        }
        VideoAction::SubExtract => match modules::video::extraire_sous_titres(input, output) {
            Ok((child, autres)) => {
                *en_plus = autres;
                attendre(child, None)
            }
            Err(e) => Err(format!("failed to start ffmpeg: {}", e)),
        },
        VideoAction::SubBurn => match modules::video::incruster_sous_titres(input, output) {
            Ok(child) => attendre(child, utils::get_duration_secs(input)),
            Err(e) => Err(format!("failed to start ffmpeg: {}", e)),
        },
        VideoAction::SubConvert => {
            let offset_ms = (batch.media.video_sub_offset * 1000.0).round() as i64;
            match modules::subtitle::convert(input, output, offset_ms)? {
                Some(conversion) => {
                    let resultat = attendre(conversion.child, None);
                    if let Err(e) = std::fs::remove_file(&conversion.temporary) {
                        log_info(&format!("Subtitle: temporary file left: {e}"));
                    }
                    resultat
                }
                None => Ok(()),
            }
        }
        VideoAction::Thumbnail => {
            match modules::video::miniature(input, output, video_thumb_time) {
                Ok(child) => attendre(child, None),
                Err(e) => Err(format!("failed to start ffmpeg: {}", e)),
            }
        }
        _ => {
            log_info(&format!(
                "Video: copie_flux={} speed={} codec={} accel={} | {:?}",
                copie, video_speed, video_codec, video_accel, input
            ));
            let mut video_opts = video_opts.clone();
            if let Some(target) = video_opts.normalize {
                let tracks: Vec<u32> = utils::probe_streams(input)
                    .iter()
                    .filter(|s| s.kind == "audio")
                    .map(|s| s.index)
                    .collect();
                video_opts.loudness =
                    modules::loudness::measure(input, &tracks, target, active_pids)?;
            }
            let video_opts = &video_opts;
            match modules::video::traiter_video_opts(
                input,
                output,
                copie,
                false,
                video_speed,
                video_codec,
                video_accel,
                keep_video,
                video_opts,
            ) {
                Ok(child) => {
                    if modules::video::utilise_mkvmerge(input, output, copie, false, video_opts) {
                        utils::wait_mkvmerge_with_progress(child, conv_progress, active_pids)
                    } else {
                        attendre(child, utils::get_duration_secs(input))
                    }
                }
                Err(e) => Err(format!("failed to start video process: {}", e)),
            }
        }
    }
}
