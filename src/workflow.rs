// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Workflows: chained actions saved as presets
// ═══════════════════════════════════════════════════════════════

use crate::app_state::{ModuleType, OxytoolsApp};
use crate::choices::ArchiveAction;
#[cfg(feature = "full")]
use crate::choices::{Choice, ScrapKind, ScrapSection, TagAction, TagSection};
#[cfg(feature = "full")]
use crate::modules;
use crate::{log_error, log_info};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[cfg(feature = "full")]
pub(crate) mod scrap_step;

const PRESETS_FILE: &str = "workflows.toml";

/// The tab a step runs in. Every build keeps every name, so that a preset is never altered.
#[derive(Clone, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Module {
    #[default]
    Empty,
    Archive,
    Audio,
    Doc,
    Image,
    Rename,
    Video,
    Tag,
    Scrap,
    Other(String),
}

impl Module {
    pub fn id(&self) -> &str {
        match self {
            Self::Empty => "",
            Self::Archive => "archive",
            Self::Audio => "audio",
            Self::Doc => "doc",
            Self::Image => "image",
            Self::Rename => "rename",
            Self::Video => "video",
            Self::Tag => "tag",
            Self::Scrap => "scrap",
            Self::Other(id) => id,
        }
    }

    pub fn module_type(&self) -> Option<ModuleType> {
        match self {
            Self::Archive => Some(ModuleType::Archive),
            #[cfg(feature = "full")]
            Self::Audio => Some(ModuleType::Audio),
            Self::Doc => Some(ModuleType::Doc),
            Self::Rename => Some(ModuleType::Rename),
            Self::Image => Some(ModuleType::Image),
            #[cfg(feature = "full")]
            Self::Video => Some(ModuleType::Video),
            #[cfg(feature = "full")]
            Self::Tag => Some(ModuleType::Tag),
            #[cfg(feature = "full")]
            Self::Scrap => Some(ModuleType::Scrapper),
            #[cfg(not(feature = "full"))]
            Self::Audio | Self::Video | Self::Tag | Self::Scrap => None,
            Self::Empty | Self::Other(_) => None,
        }
    }

    fn action_key(&self) -> &'static str {
        match self {
            Self::Archive => "archive_action",
            Self::Audio => "audio_action",
            Self::Video => "video_action",
            Self::Doc => "doc_action",
            Self::Image => "image_action",
            Self::Tag => "tag_action",
            Self::Scrap => "scrap_kind",
            Self::Rename | Self::Empty | Self::Other(_) => "rename_action",
        }
    }
}

impl From<&str> for Module {
    fn from(id: &str) -> Self {
        match id {
            "" => Self::Empty,
            "archive" => Self::Archive,
            "audio" => Self::Audio,
            "doc" => Self::Doc,
            "image" => Self::Image,
            "rename" => Self::Rename,
            "video" => Self::Video,
            "tag" => Self::Tag,
            "scrap" => Self::Scrap,
            other => Self::Other(other.into()),
        }
    }
}

impl From<String> for Module {
    fn from(id: String) -> Self {
        id.as_str().into()
    }
}

impl From<Module> for String {
    fn from(module: Module) -> Self {
        module.id().into()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Step {
    pub module: Module,
    pub params: toml::Table,
}

impl Step {
    /// A numbered row whose operation has not been chosen yet.
    pub fn empty() -> Self {
        Self {
            module: Module::Empty,
            params: toml::Table::new(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.module == Module::Empty
    }
    pub fn text(&self, key: &str) -> &str {
        self.params.get(key).and_then(|v| v.as_str()).unwrap_or("")
    }
    pub fn module_type(&self) -> Option<ModuleType> {
        self.module.module_type()
    }
    pub fn action(&self) -> &str {
        match self.module {
            Module::Rename | Module::Empty | Module::Other(_) => "",
            _ => self.text(self.module.action_key()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Default, Serialize, Deserialize)]
struct PresetFile {
    #[serde(default)]
    preset: Vec<Preset>,
}

pub struct Run {
    next: usize,
    originals: Vec<PathBuf>,
}

/// The step whose settings are open in its tab.
pub struct Editing {
    pub index: usize,
    saved: toml::Table,
    /// What the row held before its tab was opened, restored on cancel.
    previous: Step,
}

#[derive(Default)]
pub struct Workflow {
    pub editing: Option<Editing>,
    pub steps: Vec<Step>,
    pub name: String,
    pub presets: Vec<Preset>,
    pub run: Option<Run>,
    pub message: String,
    #[cfg(feature = "full")]
    pub pending: scrap_step::PendingChoice,
}

// Passwords are left out on purpose: a preset is a plain text file.
macro_rules! step_params {
    ($($(#[$cfg:meta])? $key:ident => $($field:ident).+),* $(,)?) => {
        impl OxytoolsApp {
            pub(crate) fn capture_params(&self) -> toml::Table {
                let mut table = toml::Table::new();
                $(
                    $(#[$cfg])?
                    {
                        if let Ok(value) = toml::Value::try_from(&self.$($field).+) {
                            table.insert(stringify!($key).into(), value);
                        }
                    }
                )*
                table
            }
            pub(crate) fn apply_params(&mut self, table: &toml::Table) {
                #[cfg(feature = "full")]
                {
                    self.tag.track_default = None;
                    self.tag.track_forced = None;
                }
                $(
                    $(#[$cfg])?
                    {
                        if let Some(value) = table
                            .get(stringify!($key))
                            .and_then(|v| v.clone().try_into().ok())
                        {
                            self.$($field).+ = value;
                        }
                    }
                )*
            }
        }
    };
}

step_params!(
    format_choisi => format_choisi,
    ratio_img => image.ratio,
    keep_quality_image => image.keep_quality,
    archive_action => archive.action,
    archive_single => archive.single,
    archive_volume => archive.volume,
    archive_niveau => archive.niveau,
    keep_quality_archive => archive.keep_quality,
    archive_backup_source => archive.backup_source,
    archive_backup_dest => archive.backup_dest,
    archive_backup_exclusions => archive.backup_exclusions,
    archive_multi_source => archive.multi_source,
    #[cfg(feature = "full")]
    audio_action => audio.action,
    #[cfg(feature = "full")]
    audio_qualite => audio.qualite,
    #[cfg(feature = "full")]
    keep_quality_audio => audio.keep_quality,
    #[cfg(feature = "full")]
    audio_volume => audio.volume,
    #[cfg(feature = "full")]
    audio_limiter => audio.limiter,
    #[cfg(feature = "full")]
    audio_normalize => audio.normalize,
    #[cfg(feature = "full")]
    audio_broadcast => audio.broadcast,
    #[cfg(feature = "full")]
    copie_flux => video.copie_flux,
    #[cfg(feature = "full")]
    video_speed => video.speed,
    #[cfg(feature = "full")]
    keep_quality_video => video.keep_quality,
    #[cfg(feature = "full")]
    video_codec => video.codec,
    #[cfg(feature = "full")]
    video_accel => video.accel,
    #[cfg(feature = "full")]
    video_action => video.action,
    #[cfg(feature = "full")]
    video_rate_mode => video.rate_mode,
    #[cfg(feature = "full")]
    video_crf => video.crf,
    #[cfg(feature = "full")]
    video_bitrate => video.bitrate,
    #[cfg(feature = "full")]
    video_height => video.height,
    #[cfg(feature = "full")]
    video_tonemap => video.tonemap,
    #[cfg(feature = "full")]
    video_audio_langs => video.audio_langs,
    #[cfg(feature = "full")]
    video_no_subs => video.no_subs,
    #[cfg(feature = "full")]
    video_normalize => video.normalize,
    #[cfg(feature = "full")]
    video_broadcast => video.broadcast,
    #[cfg(feature = "full")]
    video_trim_start => video.trim_start,
    #[cfg(feature = "full")]
    video_trim_end => video.trim_end,
    #[cfg(feature = "full")]
    video_thumb_time => video.thumb_time,
    #[cfg(feature = "full")]
    video_sub_format => video.sub_format,
    #[cfg(feature = "full")]
    video_sub_offset => video.sub_offset,
    #[cfg(feature = "full")]
    tag_edit_val => tag.edit_val,
    #[cfg(feature = "full")]
    tag_fields => tag.fields,
    #[cfg(feature = "full")]
    tag_track_kind => tag.track_kind,
    #[cfg(feature = "full")]
    tag_track_number => tag.track_number,
    #[cfg(feature = "full")]
    tag_track_default => tag.track_default,
    #[cfg(feature = "full")]
    tag_track_forced => tag.track_forced,
    #[cfg(feature = "full")]
    tag_track_lang => tag.track_lang,
    #[cfg(feature = "full")]
    tag_track_name => tag.track_name,
    #[cfg(feature = "full")]
    tag_chapter_minutes => tag.chapter_minutes,
    #[cfg(feature = "full")]
    tag_chapters => tag.chapters,
    #[cfg(feature = "full")]
    fetch_fanart => scrap.fetch_fanart,
    #[cfg(feature = "full")]
    fetch_clearlogo => scrap.fetch_clearlogo,
    #[cfg(feature = "full")]
    use_custom_nfo => tag.use_custom_nfo,
    #[cfg(feature = "full")]
    custom_nfo_path => tag.custom_nfo_path,
    #[cfg(feature = "full")]
    use_custom_poster => tag.use_custom_poster,
    #[cfg(feature = "full")]
    custom_poster_path => tag.custom_poster_path,
    rename_cfg => rename.cfg,
    image_action => image.action,
    jxl_mode => image.jxl_mode,
    rotation_angle => image.rotation_angle,
    crop_x => image.crop_x,
    crop_y => image.crop_y,
    crop_width => image.crop_width,
    crop_height => image.crop_height,
    resize_width => image.resize_width,
    resize_height => image.resize_height,
    resize_max_kb => image.resize_max_kb,
    img_wm_texte => image.wm_texte,
    img_wm_taille => image.wm_taille,
    img_wm_opacite => image.wm_opacite,
    img_meme_top => image.meme_top,
    img_meme_bottom => image.meme_bottom,
    img_upscale_factor => image.upscale_factor,
    ico_size_16 => image.ico_size_16,
    ico_size_32 => image.ico_size_32,
    ico_size_64 => image.ico_size_64,
    ico_size_128 => image.ico_size_128,
    ico_size_256 => image.ico_size_256,
    ico_size_512 => image.ico_size_512,
    ico_size_custom => image.ico_size_custom,
    ico_custom_w => image.ico_custom_w,
    doc_action => doc.action,
    pdf_rotation_angle => doc.pdf_rotation_angle,
    pdf_pages_spec => doc.pdf_pages_spec,
    pdf_crop_x => doc.pdf_crop_x,
    pdf_crop_y => doc.pdf_crop_y,
    pdf_crop_w => doc.pdf_crop_w,
    pdf_crop_h => doc.pdf_crop_h,
    pdf_num_debut => doc.pdf_num_debut,
    pdf_num_position => doc.pdf_num_position,
    pdf_num_taille => doc.pdf_num_taille,
    pdf_compress_niveau => doc.pdf_compress_niveau,
    pdf_compress_images => doc.pdf_compress_images,
    pdf_allow_print => doc.pdf_allow_print,
    pdf_allow_copy => doc.pdf_allow_copy,
    pdf_wm_texte => doc.pdf_wm_texte,
    pdf_wm_taille => doc.pdf_wm_taille,
    pdf_wm_opacite => doc.pdf_wm_opacite,
    pdf_nouvel_ordre => doc.pdf_nouvel_ordre,
    pdf_annot_texte => doc.pdf_annot_texte,
    pdf_annot_x => doc.pdf_annot_x,
    pdf_annot_y => doc.pdf_annot_y,
    pdf_annot_w => doc.pdf_annot_w,
    pdf_annot_h => doc.pdf_annot_h,
    pdf_sign_nom => doc.pdf_sign_nom,
    pdf_sign_position => doc.pdf_sign_position,
    pdf_sign_taille => doc.pdf_sign_taille,
);

/// The output formats an operation offers, the default one first.
fn formats(module: &Module, action: &str) -> &'static [&'static str] {
    match (module, action) {
        (Module::Archive, "compress") => &[
            "zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz", "tar.lz4", "tar.zst", "gz", "bz2",
            "xz", "lz4", "zst",
        ],
        (Module::Archive, "convert" | "multi") => &crate::modules::archive::CONTAINER_FORMATS,
        (Module::Audio, "Convert") => &["mp3", "aac", "flac", "m4a", "ogg", "opus", "wav"],
        (Module::Video, "Convert") => &["mp4", "mkv", "webm", "mov", "ts", "avi", "gif"],
        (Module::Video, "trim" | "merge") => &["mkv", "mp4", "webm", "mov", "ts"],
        (Module::Video, "sub_burn") => &["mkv", "mp4", "webm"],
        (Module::Image, "Convert" | "resize") => &[
            "png", "jpg", "webp", "jxl", "gif", "tiff", "exr", "ico", "pdf",
        ],
        (Module::Doc, "Convert") => &[
            "pdf", "csv", "docx", "epub", "html", "md", "odt", "rtf", "txt", "xlsx",
        ],
        _ => &[],
    }
}

fn default_format(params: &mut toml::Table, module: &Module, action: &str) {
    let formats = formats(module, action);
    let current = params.get("format_choisi").and_then(|v| v.as_str());
    if let Some(default) = formats.first()
        && !current.is_some_and(|c| formats.contains(&c))
    {
        params.insert("format_choisi".into(), (*default).into());
    }
}

/// Files written by one successful job, so the next step can take them as input.
/// The names mirror what `jobs.rs` and the modules write.
#[allow(clippy::too_many_arguments)]
pub fn job_outputs(
    module: ModuleType,
    action: &str,
    format: &str,
    jxl_mode: &str,
    input: &Path,
    stem: &str,
    output: &Path,
) -> Vec<PathBuf> {
    let parent = input.parent().unwrap_or(Path::new(""));
    let format = format.to_lowercase();
    match (module, action) {
        (ModuleType::Archive, "extract") => files_in(output),
        (ModuleType::Archive, "test") => vec![input.to_path_buf()],
        #[cfg(feature = "full")]
        (ModuleType::Audio | ModuleType::Video, "check") => vec![input.to_path_buf()],
        (ModuleType::Doc, "pdf_split") => files_in(&parent.join(format!("{stem}_pages"))),
        (ModuleType::Doc, "pdf_merge") => vec![parent.join("merged_oxytools.pdf")],
        (ModuleType::Image, "Convert") if format == "jxl" => match jxl_mode {
            "folder" => {
                let dir = parent.file_name().unwrap_or_default().to_string_lossy();
                let root = parent.parent().unwrap_or(parent);
                vec![root.join(format!("{dir} jxl")).join(format!("{stem}.jxl"))]
            }
            "pivot" => vec![parent.join(format!("{stem}_pivot.jxl"))],
            _ => vec![parent.join(format!("{stem}.jxl"))],
        },
        _ => vec![output.to_path_buf()],
    }
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect(),
        Err(e) => {
            log_error(&format!("Workflow: cannot read {dir:?}: {e}"));
            Vec::new()
        }
    };
    files.sort();
    files
}

impl OxytoolsApp {
    pub(crate) fn load_presets(&mut self) {
        let path = self.config_dir().join(PRESETS_FILE);
        if !path.exists() {
            return;
        }
        let file = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|c| toml::from_str::<PresetFile>(&c).map_err(|e| e.to_string()));
        match file {
            Ok(file) => self.workflow.presets = file.preset,
            Err(e) => log_error(&format!("Workflow: cannot load {path:?}: {e}")),
        }
    }

    fn write_presets(&self) -> Result<(), String> {
        let file = PresetFile {
            preset: self.workflow.presets.clone(),
        };
        let content = toml::to_string_pretty(&file).map_err(|e| e.to_string())?;
        let dir = self.config_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(PRESETS_FILE), content).map_err(|e| e.to_string())
    }

    fn persist_presets(&mut self) {
        self.workflow.message = match self.write_presets() {
            Ok(()) => String::new(),
            Err(e) => {
                log_error(&format!("Workflow: cannot save presets: {e}"));
                self.lang.wf_save_error.replace("{}", &e)
            }
        };
    }

    /// Saves the current steps under the typed name, replacing a preset of the same name.
    pub(crate) fn save_preset(&mut self) {
        let name = self.workflow.name.trim().to_string();
        if name.is_empty() || !self.steps_complete() {
            return;
        }
        let preset = Preset {
            name,
            steps: self.workflow.steps.clone(),
        };
        match self
            .workflow
            .presets
            .iter_mut()
            .find(|p| p.name == preset.name)
        {
            Some(existing) => *existing = preset,
            None => self.workflow.presets.push(preset),
        }
        self.persist_presets();
    }

    pub(crate) fn delete_preset(&mut self, index: usize) {
        if index < self.workflow.presets.len() {
            self.workflow.presets.remove(index);
            self.persist_presets();
        }
    }

    pub(crate) fn batch_running(&self) -> bool {
        self.exec.batch.lock().running()
    }

    pub(crate) fn steps_complete(&self) -> bool {
        !self.workflow.steps.is_empty() && !self.workflow.steps.iter().any(Step::is_empty)
    }

    /// Adds a step from the current settings, as if its tab had been confirmed.
    #[cfg(test)]
    pub(crate) fn add_step(&mut self, module: &str, action: &str) {
        let mut params = self.capture_params();
        let module = Module::from(module);
        params.insert(module.action_key().into(), action.into());
        default_format(&mut params, &module, action);
        self.workflow.steps.push(Step { module, params });
    }

    /// Puts the tab `module` on a row and opens it.
    pub(crate) fn choose_tab(&mut self, index: usize, module: Module) {
        let Some(step) = self.workflow.steps.get_mut(index) else {
            return;
        };
        let previous = step.clone();
        if step.module != module {
            *step = Step {
                module,
                params: toml::Table::new(),
            };
        }
        self.open_step(index, previous);
    }

    /// Opens the tab of a step with the settings of that step.
    pub(crate) fn edit_step(&mut self, index: usize) {
        if let Some(previous) = self.workflow.steps.get(index).cloned() {
            self.open_step(index, previous);
        }
    }

    fn open_step(&mut self, index: usize, previous: Step) {
        let Some(step) = self.workflow.steps.get(index).cloned() else {
            return;
        };
        let Some(module) = step.module_type() else {
            return;
        };
        let saved = self.capture_params();
        self.module_actif = module;
        self.load_config();
        self.apply_params(&step.params);
        #[cfg(feature = "full")]
        self.open_section_of(module, step.action());
        self.workflow.message.clear();
        self.workflow.editing = Some(Editing {
            index,
            saved,
            previous,
        });
    }

    /// Shows the section that holds the button of the step.
    #[cfg(feature = "full")]
    fn open_section_of(&mut self, module: ModuleType, action: &str) {
        match module {
            ModuleType::Scrapper => self.scrap.section = ScrapSection::Search,
            ModuleType::Tag => {
                let section = match TagAction::from_id(action) {
                    Some(TagAction::Title) => TagSection::Title,
                    Some(TagAction::Fields) => TagSection::Fields,
                    Some(TagAction::Track) => TagSection::Tracks,
                    Some(
                        TagAction::Chapters | TagAction::ChaptersAuto | TagAction::ChaptersRemove,
                    ) => TagSection::Chapters,
                    _ => TagSection::Nfo,
                };
                self.tag.section = section;
            }
            _ => {}
        }
    }

    /// Stores the settings of the open tab in the edited step, with `action` when
    /// it was chosen by a button of that tab.
    pub(crate) fn finish_edit(&mut self, action: Option<&str>) {
        let Some(editing) = self.workflow.editing.take() else {
            return;
        };
        let mut params = self.capture_params();
        if let Some(step) = self.workflow.steps.get_mut(editing.index) {
            let key = step.module.action_key();
            // These tabs have no action field: the step is the only place that holds it.
            if matches!(step.module, Module::Rename | Module::Tag | Module::Scrap) {
                let value = match step.module {
                    Module::Rename => "apply",
                    _ => action.unwrap_or_else(|| step.text(key)),
                };
                params.insert(key.into(), value.into());
            }
            let chosen = params.get(key).and_then(|v| v.as_str()).unwrap_or("");
            let chosen = chosen.to_string();
            default_format(&mut params, &step.module, &chosen);
            step.params = params;
        }
        self.leave_tab(&editing.saved);
    }

    /// Leaves the open tab without changing the step.
    pub(crate) fn close_edit(&mut self) {
        let Some(editing) = self.workflow.editing.take() else {
            return;
        };
        if let Some(step) = self.workflow.steps.get_mut(editing.index) {
            *step = editing.previous;
        }
        self.leave_tab(&editing.saved);
    }

    /// Restores the settings of the edited tab and goes back to the workflow.
    fn leave_tab(&mut self, saved: &toml::Table) {
        self.apply_params(saved);
        self.save_config();
        self.module_actif = ModuleType::Workflow;
    }

    pub(crate) fn rename_clicked(&mut self) {
        if self.workflow.editing.is_some() {
            self.finish_edit(Some("apply"));
        } else {
            self.apply_rename();
        }
    }

    fn apply_rename(&mut self) {
        // Nothing is renamed with only part of the rules.
        if let Some(error) = self.rename.cfg.regex_error() {
            self.rename.results = self
                .current_files
                .iter()
                .map(|file| crate::modules::rename::RenameResult {
                    original: file.clone(),
                    new_name: file
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    success: false,
                    error: Some(error.clone()),
                })
                .collect();
            return;
        }
        let previews = crate::modules::rename::preview(&self.current_files, &self.rename.cfg);
        self.rename.results = crate::modules::rename::apply_renames(&previews);
        let mut applied = Vec::new();
        for r in self.rename.results.iter().filter(|r| r.success) {
            let parent = r.original.parent().unwrap_or(Path::new(""));
            let renamed = parent.join(&r.new_name);
            let originals = self
                .workflow
                .run
                .iter_mut()
                .flat_map(|run| run.originals.iter_mut());
            for file in self.current_files.iter_mut().chain(originals) {
                if *file == r.original {
                    file.clone_from(&renamed);
                }
            }
            applied.push(crate::modules::rename::RenameResult {
                original: r.original.clone(),
                new_name: r.new_name.clone(),
                success: true,
                error: None,
            });
        }
        if !applied.is_empty() {
            self.rename.undo_stack.push(applied);
        }
    }

    fn run_rename(&mut self) {
        self.apply_rename();
        let failed: Vec<String> = self
            .rename
            .results
            .iter()
            .filter_map(|r| r.error.clone())
            .collect();
        for e in &failed {
            log_error(&format!("Workflow: rename: {e}"));
        }
        let mut batch = self.exec.batch.lock();
        batch.failures = failed.len();
        batch.outputs = self.current_files.clone();
    }

    /// True when the first step reads the file list and nothing has been dropped.
    pub(crate) fn needs_files(&self) -> bool {
        self.current_files.is_empty()
            && !self.workflow.steps.first().is_some_and(|s| {
                matches!(
                    ArchiveAction::from_id(s.action()),
                    Some(ArchiveAction::Backup | ArchiveAction::Multi)
                )
            })
    }

    fn run_backup(&mut self) {
        let exclusions: Vec<&str> = self
            .archive
            .backup_exclusions
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let result = crate::modules::archive::backup_zip(
            Path::new(&self.archive.backup_source),
            Path::new(&self.archive.backup_dest),
            &exclusions,
        );
        let (outputs, failures, status) = match result {
            Ok(path) => {
                let status = self.lang.arc_backup_ok.replace("{}", &path.to_string());
                (vec![PathBuf::from(path.to_string())], 0, status)
            }
            Err(e) => {
                log_error(&format!("Workflow: backup: {e}"));
                let status = self.lang.arc_backup_error.replace("{}", &e.to_string());
                (Vec::new(), 1, status)
            }
        };
        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = status;
        let mut batch = self.exec.batch.lock();
        batch.failures = failures;
        batch.outputs = outputs;
    }

    fn subfolders(&self) -> Vec<PathBuf> {
        let parent = Path::new(&self.archive.multi_source);
        match std::fs::read_dir(parent) {
            Ok(entries) => {
                let mut folders: Vec<PathBuf> = entries
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                folders.sort();
                folders
            }
            Err(e) => {
                log_error(&format!("Workflow: cannot read {parent:?}: {e}"));
                Vec::new()
            }
        }
    }

    pub(crate) fn start_workflow(&mut self, ctx: &egui::Context) {
        if !self.steps_complete() || self.needs_files() || self.batch_running() {
            return;
        }
        #[cfg(feature = "full")]
        if self
            .workflow
            .steps
            .iter()
            .any(|s| s.module == Module::Scrap)
            && self.tmdb_api_key.is_empty()
            && std::env::var("TMDB_API_KEY").is_err()
        {
            self.workflow.message = self.lang.scrap_error_no_key.into();
            return;
        }
        self.workflow.run = Some(Run {
            next: 0,
            originals: self.current_files.clone(),
        });
        self.start_next_step(ctx);
    }

    fn start_next_step(&mut self, ctx: &egui::Context) {
        let Some(index) = self.workflow.run.as_ref().map(|r| r.next) else {
            return;
        };
        let Some((step, module)) = self
            .workflow
            .steps
            .get(index)
            .and_then(|s| s.module_type().map(|m| (s.clone(), m)))
        else {
            self.stop_workflow(index);
            return;
        };
        log_info(&format!(
            "Workflow: step {}/{} | module={} action={}",
            index + 1,
            self.workflow.steps.len(),
            step.module.id(),
            step.action()
        ));
        self.workflow.message = crate::lang::fmt2(
            self.lang.wf_running,
            &(index + 1).to_string(),
            &self.workflow.steps.len().to_string(),
        );
        if let Some(run) = self.workflow.run.as_mut() {
            run.next += 1;
        }

        // The workers copy every setting when they are spawned, so the tabs can be restored
        // right after the batch is started.
        let saved_params = self.capture_params();
        let saved_module = self.module_actif;
        self.module_actif = module;
        self.apply_params(&step.params);
        match module {
            #[cfg(feature = "full")]
            ModuleType::Tag => {
                match TagAction::from_id(step.action()) {
                    Some(action) => self.run_tag(action),
                    None => {
                        log_error(&format!("Workflow: unknown tag action: {}", step.action()));
                        self.exec.batch.lock().failures = 1;
                    }
                }
                ctx.request_repaint();
            }
            #[cfg(feature = "full")]
            ModuleType::Scrapper => {
                let kind = ScrapKind::from_id(step.action()).unwrap_or_default();
                self.start_scrap_step(kind, ctx.clone());
            }
            ModuleType::Rename => {
                self.run_rename();
                ctx.request_repaint();
            }
            ModuleType::Archive
                if ArchiveAction::from_id(step.action()) == Some(ArchiveAction::Backup) =>
            {
                self.run_backup();
                ctx.request_repaint();
            }
            ModuleType::Archive
                if ArchiveAction::from_id(step.action()) == Some(ArchiveAction::Multi) =>
            {
                self.current_files = self.subfolders();
                self.lancer_batch(ctx.clone());
            }
            _ => self.lancer_batch(ctx.clone()),
        }
        self.apply_params(&saved_params);
        self.module_actif = saved_module;
    }

    #[cfg(feature = "full")]
    pub(crate) fn tag_clicked(&mut self, action: TagAction) {
        if self.workflow.editing.is_some() {
            self.finish_edit(Some(action.id()));
        } else {
            self.run_tag(action);
        }
    }

    #[cfg(feature = "full")]
    fn run_tag(&mut self, action: TagAction) {
        use modules::tag;
        let backups = self.config_dir().join("tag_backups");
        let files = if action == TagAction::Reset {
            crate::utils::expand_to_mkv(&self.current_files)
        } else {
            self.current_files.clone()
        };
        let custom_nfo = self
            .tag
            .custom_nfo_path
            .clone()
            .filter(|_| self.tag.use_custom_nfo);
        let custom_poster = self
            .tag
            .custom_poster_path
            .clone()
            .filter(|_| self.tag.use_custom_poster);
        let (mut ok, mut err) = (0usize, 0usize);
        for path in &files {
            let nfo = custom_nfo
                .clone()
                .unwrap_or_else(|| path.with_extension("nfo"));
            let add_poster = || match &custom_poster {
                Some(poster) => tag::injecter_poster_custom(path, poster),
                None => tag::ajouter_images_mkv(path),
            };
            // Nothing is written to a file that could not be saved first.
            let saved = match action {
                TagAction::Undo | TagAction::ChaptersExport => Ok(()),
                _ => modules::mkv::backup(&backups, path),
            };
            let result = saved.and_then(|()| match action {
                TagAction::Undo => modules::mkv::restore(&backups, path),
                TagAction::Fields => modules::mkv::set_fields(path, &self.tag.fields),
                TagAction::Track => modules::mkv::edit_track(path, &self.track_edit()),
                TagAction::Chapters => modules::mkv::set_chapters(path, &self.tag.chapters),
                TagAction::ChaptersRemove => modules::mkv::set_chapters(path, ""),
                TagAction::ChaptersAuto => match crate::utils::get_duration_secs(path) {
                    Some(duration) => modules::mkv::set_chapters(
                        path,
                        &modules::mkv::interval_chapters(duration, self.tag.chapter_minutes),
                    ),
                    None => Err("unknown duration".into()),
                },
                TagAction::ChaptersExport => modules::mkv::export_chapters(path).map(|_| ()),
                TagAction::Watched => {
                    tag::marquer_vu(path, &path.with_extension("nfo"), self.lang_id)
                }
                TagAction::Nfo => tag::appliquer_tags(path, &nfo),
                TagAction::Poster => add_poster(),
                TagAction::NfoPoster => {
                    let tags = tag::appliquer_tags(path, &nfo);
                    let poster = add_poster();
                    tags.and(poster)
                }
                TagAction::Reset => tag::supprimer_tous_tags(path),
                TagAction::Title => tag::modifier_tag(path, "title", &self.tag.edit_val),
            });
            match result {
                Ok(()) => ok += 1,
                Err(e) => {
                    log_error(&format!("tag {action} {path:?}: {e}"));
                    err += 1;
                }
            }
        }
        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = format!("✅ {ok} | ⚠️ {err}");
        let mut batch = self.exec.batch.lock();
        batch.failures = err;
        batch.outputs = if ok > 0 {
            self.current_files.clone()
        } else {
            Vec::new()
        };
    }

    #[cfg(feature = "full")]
    fn track_edit(&self) -> modules::mkv::TrackEdit {
        let filled = |text: &str| Some(text.trim().to_string()).filter(|t| !t.is_empty());
        modules::mkv::TrackEdit {
            kind: self.tag.track_kind.clone(),
            number: self.tag.track_number,
            default: self.tag.track_default,
            forced: self.tag.track_forced,
            language: filled(&self.tag.track_lang),
            // A lone dash removes the name.
            name: filled(&self.tag.track_name).map(|n| if n == "-" { String::new() } else { n }),
        }
    }

    /// Called on every frame: starts the next step once the running batch is over.
    pub(crate) fn advance_workflow(&mut self, ctx: &egui::Context) {
        if self.workflow.run.is_none() || self.batch_running() {
            return;
        }
        let (failures, mut outputs) = {
            let mut batch = self.exec.batch.lock();
            (batch.failures, std::mem::take(&mut batch.outputs))
        };
        outputs.retain(|p| p.exists());
        outputs.sort();
        outputs.dedup();
        let done = self.workflow.run.as_ref().map_or(0, |r| r.next);
        if failures > 0 || outputs.is_empty() {
            self.stop_workflow(done.saturating_sub(1));
        } else if done < self.workflow.steps.len() {
            self.current_files = outputs;
            self.start_next_step(ctx);
        } else {
            if let Some(run) = self.workflow.run.take() {
                self.current_files = run.originals;
            }
            #[cfg(feature = "full")]
            self.follow_scrap_renames();
            self.workflow.message = self.lang.wf_done.into();
        }
    }

    fn stop_workflow(&mut self, index: usize) {
        log_error(&format!("Workflow: stopped at step {}", index + 1));
        if let Some(run) = self.workflow.run.take() {
            self.current_files = run.originals;
        }
        self.workflow.message = self.lang.wf_failed.replace("{}", &(index + 1).to_string());
    }
}
