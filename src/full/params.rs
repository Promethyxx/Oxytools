//! Preset settings of the complete version.

use crate::app_state::Core;
use crate::workflow::step_params;

step_params!(
    capture_media, apply_media;
    audio_action => audio.action,
    audio_qualite => audio.qualite,
    keep_quality_audio => audio.keep_quality,
    audio_volume => audio.volume,
    audio_limiter => audio.limiter,
    audio_normalize => audio.normalize,
    audio_broadcast => audio.broadcast,
    copie_flux => video.copie_flux,
    video_speed => video.speed,
    keep_quality_video => video.keep_quality,
    video_codec => video.codec,
    video_accel => video.accel,
    video_action => video.action,
    video_rate_mode => video.rate_mode,
    video_crf => video.crf,
    video_bitrate => video.bitrate,
    video_height => video.height,
    video_tonemap => video.tonemap,
    video_audio_langs => video.audio_langs,
    video_no_subs => video.no_subs,
    video_normalize => video.normalize,
    video_broadcast => video.broadcast,
    video_trim_start => video.trim_start,
    video_trim_end => video.trim_end,
    video_thumb_time => video.thumb_time,
    video_sub_format => video.sub_format,
    video_sub_offset => video.sub_offset,
    tag_edit_val => tag.edit_val,
    tag_fields => tag.fields,
    tag_track_kind => tag.track_kind,
    tag_track_number => tag.track_number,
    tag_track_default => tag.track_default,
    tag_track_forced => tag.track_forced,
    tag_track_lang => tag.track_lang,
    tag_track_name => tag.track_name,
    tag_chapter_minutes => tag.chapter_minutes,
    tag_chapters => tag.chapters,
    fetch_fanart => scrap.fetch_fanart,
    fetch_clearlogo => scrap.fetch_clearlogo,
    use_custom_nfo => tag.use_custom_nfo,
    custom_nfo_path => tag.custom_nfo_path,
    use_custom_poster => tag.use_custom_poster,
    custom_poster_path => tag.custom_poster_path,
);

impl Core {
    pub(crate) fn capture_full(&self, table: &mut toml::Table) {
        self.capture_media(table);
    }

    pub(crate) fn apply_full(&mut self, table: &toml::Table) {
        // A preset without these two leaves the tracks as they are.
        self.tag.track_default = None;
        self.tag.track_forced = None;
        self.apply_media(table);
    }
}
