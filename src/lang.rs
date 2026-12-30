use std::sync::OnceLock;

macro_rules! lang_keys {
    ($($name:ident),* $(,)?) => {
        pub struct Lang {
            $(pub $name: &'static str,)*
        }

        pub const KEYS: &[&str] = &[$(stringify!($name)),*];

        impl Lang {
            fn build(own: &toml::Table, base: Option<&Lang>) -> Lang {
                Lang {
                    $($name: pick(own, stringify!($name), base.map(|b| b.$name)),)*
                }
            }
        }
    };
}

lang_keys! {
        // Status bar
        drop_files,
        starting_tasks,
        processing_files,
        done_files,
        files_loaded,
        done,
        missing,
        active_pending,
        done_processed,
        processing_pct,
        failed_files,
        save_report,
        picker_select,
        picker_cancel,
        picker_grant,

        // Modules tabs
        tab_archive,
        tab_audio,
        tab_doc,
        tab_image,
        tab_scrapper,
        tab_tag,
        tab_video,
        tab_settings,

        // Common
        format_label,
        action_label,
        angle_label,
        pages_label,
        pages_hint,
        save_format,
        run_all,
        queue_add,
        queue_title,
        queue_start,
        queue_pause,
        queue_resume,
        queue_time,
        queue_size,
        browse,
        clear_all,
        drop_here,

        // Archive
        compression_slider,
        keep_quality,

        // Doc actions
        doc_convert,
        doc_pdf_compress,
        doc_pdf_crop,
        doc_pdf_delete_pages,
        doc_pdf_merge,
        doc_pdf_number_pages,
        doc_pdf_organize,
        doc_pdf_protect,
        doc_pdf_repair,
        doc_pdf_rotate,
        doc_pdf_split,
        doc_pdf_unlock,
        doc_pdf_watermark,
        // Doc hints
        doc_split_hint1,
        doc_split_hint2,
        doc_merge_hint1,
        doc_merge_hint2,
        doc_compress_hint,
        doc_compress_niveau,
        doc_compress_images,
        doc_repair_hint1,
        doc_repair_hint2,
        doc_repair_hint3,
        doc_watermark_hint1,
        doc_watermark_hint2,
        doc_margins,
        doc_new_order,
        doc_delete_pages,
        doc_start,
        doc_position,
        doc_size,
        doc_owner_password,
        doc_user_password,
        doc_password,
        doc_allow_print,
        doc_allow_copy,
        doc_text,
        doc_opacity,

        // Image actions
        img_convert,
        img_crop,
        img_resize,
        img_rotate,
        img_quality_slider,
        img_resize_px,
        img_width,
        img_height,
        img_andor,
        img_max_size,
        img_coordinates,

        // Audio
        audio_extract,
        audio_volume,
        audio_volume_hint,
        audio_limiter,
        audio_convert,
        audio_detect_codec,
        audio_vbr_slider,
        audio_extract_hint1,
        audio_extract_hint2,

        // Video
        video_stream_copy,
        video_quality_slider,
        video_codec_label,
        video_accel_label,
        video_act_trim,
        video_act_merge,
        video_act_mux,
        video_act_sub_extract,
        video_act_sub_burn,
        video_act_thumbnail,
        video_check_hint,
        video_rate_label,
        video_rate_preset,
        video_rate_crf,
        video_rate_bitrate,
        video_crf_slider,
        video_bitrate_label,
        video_height_label,
        video_height_original,
        video_tonemap,
        video_audio_langs,
        video_no_subs,
        loudness_normalize,
        video_trim_start,
        video_trim_end,
        video_thumb_time,
        video_cmd_preview,
        video_mux_hint,
        video_merge_hint,
        video_sub_extract_hint,
        video_sub_burn_hint,
        media_info,
        media_info_export,
        audio_check,
        audio_check_hint,
        scrap_preview,
        video_act_sub_convert,
        video_sub_convert_hint,
        sub_same_format,
        sub_offset,

        // Scrapper
        scrap_tmdb_key,
        scrap_fanart_key,
        scrap_save_keys,
        scrap_load_keys,
        scrap_keys_path,
        scrap_browse_keys,
        scrap_movie,
        scrap_series,
        scrap_choose,
        scrap_error_no_key,
        scrap_error_fetch,
        scrap_no_results,
        scrap_fetch_fanart,
        scrap_fetch_clearlogo,
        scrap_retry_search,
        scrap_retry_hint,
        scrap_manual_search,
        scrap_rename,
        scrap_year,
        scrap_episode_title,
        lib_check,
        lib_none,
        lib_missing_nfo,
        lib_missing_poster,
        lib_missing_episodes,
        lib_duplicate,
        lib_name,
        lib_language,
        scrap_anime,
        scrap_language,
        scrap_language_app,
        scrap_queue,
        scrap_folder,
        scrap_stop,

        // Tag
        tag_mark_watched,
        tag_inject_nfo,
        tag_add_poster,
        tag_inject_nfo_and_poster,
        tag_reset_tags,
        tag_edit_title,
        tag_custom_nfo,
        tag_custom_poster,
        tag_browse,
        tag_undo,
        tag_fields,
        tag_fields_hint,
        tag_load,
        tag_add_field,
        tag_apply,
        tag_tracks,
        tag_subtitle,
        tag_track_number,
        tag_keep,
        tag_yes,
        tag_no,
        tag_default,
        tag_forced,
        tag_language,
        tag_track_name,
        tag_chapters,
        tag_chapter_minutes,
        tag_generate,
        tag_import,
        tag_export,
        tag_remove_chapters,

        // Rename
        tab_rename,
        rename_find_replace,
        rename_find,
        rename_replace_with,
        rename_insert,
        rename_text,
        rename_at_pos,
        rename_delete_range,
        rename_enable,
        rename_from,
        rename_count,
        rename_numbering,
        rename_start,
        rename_step,
        rename_padding,
        rename_separator,
        rename_position,
        rename_prefix,
        rename_suffix,
        rename_case,
        rename_clean,
        rename_trim_spaces,
        rename_double_spaces,
        rename_leading_dots,
        rename_strip_chars,
        rename_extension,
        rename_new_ext,
        rename_reset,
        rename_original,
        rename_new_name,
        rename_apply,
        rename_undo,
        rename_done,

        // Settings
        settings_heading,
        settings_theme,
        settings_performance,
        settings_max_jobs,
        settings_jobs_hint,
        settings_config_dir,
        settings_config_dir_hint,
        settings_config_dir_reset,
        settings_shell_heading,
        settings_shell_install,
        settings_shell_update,
        settings_dolphin_heading,
        settings_dolphin_hint,
        update_available,
        update_installing,
        update_failed,
        settings_updates,
        settings_shell_remove,
        settings_shell_hint,
        settings_shell_done_installed,
        settings_shell_done_removed,
        shell_scrap,
        shell_tag_vu,
        shell_tag_full,
        shell_tag_nfo,
        shell_tag_poster,
        shell_tag_reset,

        // Interface
        act_compress,
        act_extract,
        act_test,
        act_backup,
        act_multi,
        arc_extract_hint,
        arc_convert_hint,
        arc_source,
        arc_destination,
        arc_exclusions,
        arc_exclusions_hint,
        arc_run_backup,
        arc_backup_ok,
        arc_backup_error,
        arc_parent,
        arc_multi_hint,
        arc_single,
        arc_volume,
        act_modify,
        arc_modify_hint,
        arc_add_files,
        arc_add_folder,
        arc_password,
        arc_show,
        arc_select_all,
        arc_select_none,
        arc_multi_run,
        arc_no_subfolders,
        doc_pdf_annotate,
        doc_pdf_sign,
        doc_annotate_hint,
        doc_position_size,
        doc_sign_hint,
        doc_name,
        pos_bottom_center,
        pos_bottom_left,
        pos_bottom_right,
        pos_top_center,
        pos_top_left,
        pos_top_right,
        img_html_to_image,
        img_meme,
        img_upscale,
        img_exif,
        img_exif_hint,
        img_exif_none,
        img_watermark,
        img_output_size,
        img_jxl_mode,
        img_jxl_folder,
        img_jxl_pivot,
        img_jxl_lossless,
        img_jxl_folder_hint,
        img_jxl_pivot_hint,
        img_jxl_lossless_hint,
        img_ico_sizes,
        img_ico_custom,
        img_ico_hint,
        img_watermark_hint,
        img_meme_hint,
        img_top_text,
        img_bottom_text,
        img_upscale_hint,
        img_factor,
        img_html_hint1,
        img_html_hint2,
        rename_simple,
        rename_multiple,
        rename_add_rule,
        rename_forget_profile,
        rename_save,
        rename_load,
        rename_clear_rules,
        rename_set,
        rename_from_start,
        rename_from_end,
        rename_errors,
        scrap_overwrite,
        scrap_enlarge,
        settings_theme_auto,
        settings_theme_light,
        settings_theme_dark,
        settings_language,
        settings_threads,
        settings_logs,
        settings_open_log,
        settings_no_log,

        // Workflow
        tab_workflow,
        wf_hint,
        wf_choose,
        wf_editing,
        wf_validate,
        wf_cancel,
        wf_name,
        wf_need_files,
        wf_run,
        wf_running,
        wf_done,
        wf_failed,
        wf_save_error,

        // Sections
        section_search,
        section_library,
        section_api_keys,
        section_title,
        section_general,
        section_new,

        // File list
        col_duration,
        drop_more,

        // Tutorial
        tut_title,
        tut_open,
        tut_previous,
        tut_next,
        tut_close,
        tut_welcome,
        tut_files,
        tut_actions,
        tut_output,
        tut_workflow,
        tut_hide,
}

pub struct Language {
    pub id: &'static str,
    pub english: &'static str,
    pub name: &'static str,
    pub source: &'static str,
}

/// English must stay first: it is the reference and the fallback language.
pub const LANGUAGES: &[Language] = &[
    Language {
        id: "en",
        english: "English",
        name: "English",
        source: include_str!("../locales/en.toml"),
    },
    Language {
        id: "am",
        english: "Amharic",
        name: "አማርኛ",
        source: include_str!("../locales/am.toml"),
    },
    Language {
        id: "bn",
        english: "Bengali",
        name: "বাংলা",
        source: include_str!("../locales/bn.toml"),
    },
    Language {
        id: "zh",
        english: "Chinese, Simplified",
        name: "中文",
        source: include_str!("../locales/zh.toml"),
    },
    Language {
        id: "nl",
        english: "Dutch",
        name: "Nederlands",
        source: include_str!("../locales/nl.toml"),
    },
    Language {
        id: "fr",
        english: "French",
        name: "Français",
        source: include_str!("../locales/fr.toml"),
    },
    Language {
        id: "de",
        english: "German",
        name: "Deutsch",
        source: include_str!("../locales/de.toml"),
    },
    Language {
        id: "ha",
        english: "Hausa",
        name: "Hausa",
        source: include_str!("../locales/ha.toml"),
    },
    Language {
        id: "hi",
        english: "Hindi",
        name: "हिन्दी",
        source: include_str!("../locales/hi.toml"),
    },
    Language {
        id: "id",
        english: "Indonesian",
        name: "Bahasa Indonesia",
        source: include_str!("../locales/id.toml"),
    },
    Language {
        id: "it",
        english: "Italian",
        name: "Italiano",
        source: include_str!("../locales/it.toml"),
    },
    Language {
        id: "ja",
        english: "Japanese",
        name: "日本語",
        source: include_str!("../locales/ja.toml"),
    },
    Language {
        id: "ko",
        english: "Korean",
        name: "한국어",
        source: include_str!("../locales/ko.toml"),
    },
    Language {
        id: "mr",
        english: "Marathi",
        name: "मराठी",
        source: include_str!("../locales/mr.toml"),
    },
    Language {
        id: "pcm",
        english: "Nigerian Pidgin",
        name: "Naijá",
        source: include_str!("../locales/pcm.toml"),
    },
    Language {
        id: "pl",
        english: "Polish",
        name: "Polski",
        source: include_str!("../locales/pl.toml"),
    },
    Language {
        id: "pt",
        english: "Portuguese, Brazil",
        name: "Português",
        source: include_str!("../locales/pt.toml"),
    },
    Language {
        id: "ru",
        english: "Russian",
        name: "Русский",
        source: include_str!("../locales/ru.toml"),
    },
    Language {
        id: "sl",
        english: "Slovenian",
        name: "Slovenščina",
        source: include_str!("../locales/sl.toml"),
    },
    Language {
        id: "es",
        english: "Spanish",
        name: "Español",
        source: include_str!("../locales/es.toml"),
    },
    Language {
        id: "sw",
        english: "Swahili",
        name: "Kiswahili",
        source: include_str!("../locales/sw.toml"),
    },
    Language {
        id: "tl",
        english: "Tagalog",
        name: "Tagalog",
        source: include_str!("../locales/tl.toml"),
    },
    Language {
        id: "ta",
        english: "Tamil",
        name: "தமிழ்",
        source: include_str!("../locales/ta.toml"),
    },
    Language {
        id: "te",
        english: "Telugu",
        name: "తెలుగు",
        source: include_str!("../locales/te.toml"),
    },
    Language {
        id: "th",
        english: "Thai",
        name: "ไทย",
        source: include_str!("../locales/th.toml"),
    },
    Language {
        id: "tr",
        english: "Turkish",
        name: "Türkçe",
        source: include_str!("../locales/tr.toml"),
    },
    Language {
        id: "uk",
        english: "Ukrainian",
        name: "Українська",
        source: include_str!("../locales/uk.toml"),
    },
    Language {
        id: "vi",
        english: "Vietnamese",
        name: "Tiếng Việt",
        source: include_str!("../locales/vi.toml"),
    },
];

impl Language {
    pub fn label(&self) -> String {
        if self.name == self.english {
            self.english.to_string()
        } else {
            format!("{} ({})", self.english, self.name)
        }
    }
}

pub fn sorted() -> Vec<&'static Language> {
    let mut all: Vec<&'static Language> = LANGUAGES.iter().collect();
    all.sort_by_key(|l| l.english);
    all
}

/// Puts translated options in the alphabetical order of the language shown.
/// Japanese and Chinese have no alphabet: their lists keep the order given.
pub fn sort_options<T>(lang_id: &str, options: &mut [(T, &str)]) {
    if !matches!(lang_id, "ja" | "zh") {
        options.sort_by_cached_key(|(_, label)| sort_key(label));
    }
}

/// Alphabetical order for names that are not translated, such as formats.
pub fn by_name<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut names: Vec<&str> = names.into_iter().collect();
    names.sort_by_cached_key(|name| sort_key(name));
    names
}

/// Ignores icons, case, punctuation and Latin accents.
fn sort_key(label: &str) -> Vec<u32> {
    // Ukrainian and Russian letters are not all in this order in Unicode.
    const CYRILLIC: &str = "абвгґдеёєжзиіїйклмнопрстуфхцчшщъыьэюя";
    const ACCENTS: [(char, &str); 9] = [
        ('a', "àáâãäåāăąạảấầẩẫậắằẳẵặ"),
        ('c', "çćč"),
        ('e', "èéêëēėęěẹẻẽếềểễệ"),
        ('i', "ìíîïīįıịỉĩ"),
        ('n', "ñńň"),
        ('o', "òóôõöøōőơọỏốồổỗộớờởỡợ"),
        ('s', "śşšș"),
        ('u', "ùúûüūůűųưụủứừửữự"),
        ('y', "ýÿỳỵỷỹ"),
    ];
    const OTHERS: [(char, &str); 7] = [
        ('b', "ɓ"),
        ('d', "ďđɗ"),
        ('g', "ğ"),
        ('k', "ƙ"),
        ('l', "ľĺł"),
        ('t', "ťţț"),
        ('z', "źżž"),
    ];
    let mut letters: Vec<char> = label
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .chars()
        .filter(|c| !c.is_ascii_punctuation() && *c != '’')
        .flat_map(char::to_lowercase)
        // Turkish İ lowercases to i followed by a combining dot.
        .filter(|c| *c != '\u{307}')
        .collect();
    // Thai writes some vowels before the consonant they are filed under.
    let mut i = 0;
    while i + 1 < letters.len() {
        if ('เ'..='ไ').contains(&letters[i]) {
            letters.swap(i, i + 1);
            i += 1;
        }
        i += 1;
    }
    letters
        .into_iter()
        .map(|c| {
            if let Some(rank) = CYRILLIC.chars().position(|l| l == c) {
                return 0x0430 + rank as u32;
            }
            let plain = ACCENTS
                .iter()
                .chain(&OTHERS)
                .find(|(_, variants)| variants.contains(c));
            u32::from(plain.map_or(c, |(base, _)| *base))
        })
        .collect()
}

static LOADED: OnceLock<Vec<Lang>> = OnceLock::new();

fn pick(own: &toml::Table, key: &str, fallback: Option<&'static str>) -> &'static str {
    match own.get(key).and_then(|v| v.as_str()) {
        Some(s) => Box::leak(s.to_owned().into_boxed_str()),
        None => fallback.unwrap_or(""),
    }
}

fn loaded() -> &'static [Lang] {
    LOADED.get_or_init(|| {
        let mut all: Vec<Lang> = Vec::with_capacity(LANGUAGES.len());
        for language in LANGUAGES {
            let own = language.source.parse::<toml::Table>().unwrap_or_default();
            let lang = Lang::build(&own, all.first());
            all.push(lang);
        }
        all
    })
}

pub fn english() -> &'static Lang {
    &loaded()[0]
}

/// Returns the language and its id; unknown ids fall back to English.
pub fn get(id: &str) -> (&'static Lang, &'static str) {
    let i = LANGUAGES.iter().position(|l| l.id == id).unwrap_or(0);
    (&loaded()[i], LANGUAGES[i].id)
}

// ─── Formatting helpers ─────────────────────────────────────────────────────
pub fn fmt2(template: &str, a: &str, b: &str) -> String {
    let s = template.replacen("{}", a, 1);
    s.replacen("{}", b, 1)
}

pub fn fmt3(template: &str, a: &str, b: &str, c: &str) -> String {
    let s = template.replacen("{}", a, 1);
    let s = s.replacen("{}", b, 1);
    s.replacen("{}", c, 1)
}
