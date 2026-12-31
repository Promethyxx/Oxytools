use super::*;

impl OxytoolsApp {
    /// Actions of the current tab in display order, empty for tabs without any.
    pub(super) fn actions(&self) -> Vec<(&'static str, &'static str)> {
        let lang = self.lang;
        let mut actions = match self.module_actif {
            ModuleType::Archive => vec![
                ("compress", lang.act_compress),
                ("extract", lang.act_extract),
                ("test", lang.act_test),
                ("modify", lang.act_modify),
                ("convert", lang.doc_convert),
                ("backup", lang.act_backup),
                ("multi", lang.act_multi),
            ],
            #[cfg(feature = "full")]
            ModuleType::Audio => vec![
                ("Convert", lang.doc_convert),
                ("extract", lang.audio_extract),
                ("volume", lang.audio_volume),
                ("check", lang.audio_check),
            ],
            ModuleType::Doc => vec![
                ("Convert", lang.doc_convert),
                ("pdf_annotate", lang.doc_pdf_annotate),
                ("pdf_compress", lang.doc_pdf_compress),
                ("pdf_crop", lang.doc_pdf_crop),
                ("pdf_delete_pages", lang.doc_pdf_delete_pages),
                ("pdf_merge", lang.doc_pdf_merge),
                ("pdf_numbers", lang.doc_pdf_number_pages),
                ("pdf_organize", lang.doc_pdf_organize),
                ("pdf_protect", lang.doc_pdf_protect),
                ("pdf_repair", lang.doc_pdf_repair),
                ("pdf_rotate", lang.doc_pdf_rotate),
                ("pdf_sign", lang.doc_pdf_sign),
                ("pdf_split", lang.doc_pdf_split),
                ("pdf_unlock", lang.doc_pdf_unlock),
                ("pdf_watermark", lang.doc_pdf_watermark),
            ],
            ModuleType::Image => vec![
                ("Convert", lang.doc_convert),
                ("crop", lang.img_crop),
                ("exif", lang.img_exif),
                ("html_to_image", lang.img_html_to_image),
                ("meme", lang.img_meme),
                ("resize", lang.img_resize),
                ("rotate", lang.img_rotate),
                ("upscale", lang.img_upscale),
                ("watermark", lang.img_watermark),
            ],
            #[cfg(feature = "full")]
            ModuleType::Video => vec![
                ("Convert", lang.doc_convert),
                ("trim", lang.video_act_trim),
                ("merge", lang.video_act_merge),
                ("mux", lang.video_act_mux),
                ("sub_extract", lang.video_act_sub_extract),
                ("sub_burn", lang.video_act_sub_burn),
                ("sub_convert", lang.video_act_sub_convert),
                ("thumbnail", lang.video_act_thumbnail),
                ("check", lang.audio_check),
            ],
            _ => Vec::new(),
        };
        crate::lang::sort_options(self.lang_id, &mut actions);
        actions
    }

    /// The chosen action of the current tab.
    pub(super) fn action_mut(&mut self) -> Option<&mut String> {
        match self.module_actif {
            ModuleType::Archive => Some(&mut self.archive.action),
            #[cfg(feature = "full")]
            ModuleType::Audio => Some(&mut self.audio.action),
            ModuleType::Doc => Some(&mut self.doc.action),
            ModuleType::Image => Some(&mut self.image.action),
            #[cfg(feature = "full")]
            ModuleType::Video => Some(&mut self.video.action),
            _ => None,
        }
    }
}
