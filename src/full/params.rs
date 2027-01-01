//! Preset settings of the complete version.

use crate::app_state::Core;
use crate::workflow::step_params;

step_params!(
    capture_media, apply_media;
    audio_action => full.audio.action,
    audio_qualite => full.audio.qualite,
    keep_quality_audio => full.audio.keep_quality,
    audio_volume => full.audio.volume,
    audio_limiter => full.audio.limiter,
    audio_normalize => full.audio.normalize,
    audio_broadcast => full.audio.broadcast,
    copie_flux => full.video.copie_flux,
    video_speed => full.video.speed,
    keep_quality_video => full.video.keep_quality,
    video_codec => full.video.codec,
    video_accel => full.video.accel,
    video_action => full.video.action,
    video_rate_mode => full.video.rate_mode,
    video_crf => full.video.crf,
    video_bitrate => full.video.bitrate,
    video_height => full.video.height,
    video_tonemap => full.video.tonemap,
    video_audio_langs => full.video.audio_langs,
    video_no_subs => full.video.no_subs,
    video_normalize => full.video.normalize,
    video_broadcast => full.video.broadcast,
    video_trim_start => full.video.trim_start,
    video_trim_end => full.video.trim_end,
    video_thumb_time => full.video.thumb_time,
    video_sub_format => full.video.sub_format,
    video_sub_offset => full.video.sub_offset,
    tag_edit_val => full.tag.edit_val,
    tag_fields => full.tag.fields,
    tag_track_kind => full.tag.track_kind,
    tag_track_number => full.tag.track_number,
    tag_track_default => full.tag.track_default,
    tag_track_forced => full.tag.track_forced,
    tag_track_lang => full.tag.track_lang,
    tag_track_name => full.tag.track_name,
    tag_chapter_minutes => full.tag.chapter_minutes,
    tag_chapters => full.tag.chapters,
    fetch_fanart => full.scrap.fetch_fanart,
    fetch_clearlogo => full.scrap.fetch_clearlogo,
    use_custom_nfo => full.tag.use_custom_nfo,
    custom_nfo_path => full.tag.custom_nfo_path,
    use_custom_poster => full.tag.use_custom_poster,
    custom_poster_path => full.tag.custom_poster_path,
);

impl Core {
    pub(crate) fn capture_full(&self, table: &mut toml::Table) {
        self.capture_media(table);
    }

    pub(crate) fn apply_full(&mut self, table: &toml::Table) {
        // A preset without these two leaves the tracks as they are.
        self.full.tag.track_default = None;
        self.full.tag.track_forced = None;
        self.apply_media(table);
    }
}
