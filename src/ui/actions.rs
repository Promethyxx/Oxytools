use super::*;
use crate::choices::{ArchiveAction, Choice, DocAction, ImageAction};
#[cfg(feature = "full")]
use crate::choices::{AudioAction, VideoAction};

impl OxytoolsApp {
    /// Actions of the current tab in display order, empty for tabs without any.
    pub(crate) fn actions(&self) -> Vec<(&'static str, &'static str)> {
        let lang = self.core.lang;
        let mut actions = match self.core.selection.module_actif {
            ModuleType::Archive => vec![
                (ArchiveAction::Compress.id(), lang.act_compress),
                (ArchiveAction::Extract.id(), lang.act_extract),
                (ArchiveAction::Test.id(), lang.act_test),
                (ArchiveAction::Modify.id(), lang.act_modify),
                (ArchiveAction::Convert.id(), lang.doc_convert),
                (ArchiveAction::Backup.id(), lang.act_backup),
                (ArchiveAction::Multi.id(), lang.act_multi),
            ],
            #[cfg(feature = "full")]
            ModuleType::Audio => vec![
                (AudioAction::Convert.id(), lang.doc_convert),
                (AudioAction::Extract.id(), lang.audio_extract),
                (AudioAction::Volume.id(), lang.audio_volume),
                (AudioAction::Check.id(), lang.audio_check),
            ],
            ModuleType::Doc => vec![
                (DocAction::Convert.id(), lang.doc_convert),
                (DocAction::Annotate.id(), lang.doc_pdf_annotate),
                (DocAction::Compress.id(), lang.doc_pdf_compress),
                (DocAction::Crop.id(), lang.doc_pdf_crop),
                (DocAction::DeletePages.id(), lang.doc_pdf_delete_pages),
                (DocAction::Merge.id(), lang.doc_pdf_merge),
                (DocAction::Numbers.id(), lang.doc_pdf_number_pages),
                (DocAction::Organize.id(), lang.doc_pdf_organize),
                (DocAction::Protect.id(), lang.doc_pdf_protect),
                (DocAction::Repair.id(), lang.doc_pdf_repair),
                (DocAction::Rotate.id(), lang.doc_pdf_rotate),
                (DocAction::Sign.id(), lang.doc_pdf_sign),
                (DocAction::Split.id(), lang.doc_pdf_split),
                (DocAction::Unlock.id(), lang.doc_pdf_unlock),
                (DocAction::Watermark.id(), lang.doc_pdf_watermark),
            ],
            ModuleType::Image => vec![
                (ImageAction::Convert.id(), lang.doc_convert),
                (ImageAction::Crop.id(), lang.img_crop),
                (ImageAction::Exif.id(), lang.img_exif),
                (ImageAction::HtmlToImage.id(), lang.img_html_to_image),
                (ImageAction::Meme.id(), lang.img_meme),
                (ImageAction::Resize.id(), lang.img_resize),
                (ImageAction::Rotate.id(), lang.img_rotate),
                (ImageAction::Upscale.id(), lang.img_upscale),
                (ImageAction::Watermark.id(), lang.img_watermark),
            ],
            #[cfg(feature = "full")]
            ModuleType::Video => vec![
                (VideoAction::Convert.id(), lang.doc_convert),
                (VideoAction::Trim.id(), lang.video_act_trim),
                (VideoAction::Merge.id(), lang.video_act_merge),
                (VideoAction::Mux.id(), lang.video_act_mux),
                (VideoAction::SubExtract.id(), lang.video_act_sub_extract),
                (VideoAction::SubBurn.id(), lang.video_act_sub_burn),
                (VideoAction::SubConvert.id(), lang.video_act_sub_convert),
                (VideoAction::Thumbnail.id(), lang.video_act_thumbnail),
                (VideoAction::Check.id(), lang.audio_check),
            ],
            _ => Vec::new(),
        };
        crate::lang::sort_options(self.core.lang_id, &mut actions);
        actions
    }

    /// The chosen action of the current tab.
    pub(crate) fn action_mut(&mut self) -> Option<&mut dyn Choice> {
        match self.core.selection.module_actif {
            ModuleType::Archive => Some(&mut self.core.archive.action),
            #[cfg(feature = "full")]
            ModuleType::Audio => Some(&mut self.core.full.audio.action),
            ModuleType::Doc => Some(&mut self.core.doc.action),
            ModuleType::Image => Some(&mut self.core.image.action),
            #[cfg(feature = "full")]
            ModuleType::Video => Some(&mut self.core.full.video.action),
            _ => None,
        }
    }
}
