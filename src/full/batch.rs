//! Audio and video settings of a batch.

use crate::app_state::Core;
use crate::choices::{AudioAction, VideoAction};
use crate::modules;

pub(crate) struct Media {
    pub(crate) copie: bool,
    pub(crate) keep_video: bool,
    pub(crate) video_speed: u32,
    pub(crate) video_codec: String,
    pub(crate) video_accel: String,
    pub(crate) video_action: VideoAction,
    pub(crate) video_opts: modules::video::ConvertOpts,
    pub(crate) video_trim_start: String,
    pub(crate) video_trim_end: String,
    pub(crate) video_thumb_time: String,
    pub(crate) video_sub_format: String,
    pub(crate) video_sub_offset: f64,
    pub(crate) audio_action: AudioAction,
    pub(crate) audio_qualite: u32,
    pub(crate) volume: modules::audio::Volume,
}

impl Core {
    pub(crate) fn media_batch(&self) -> Media {
        let copie = self.full.video.copie_flux;
        let keep_video = self.full.video.keep_quality;
        let video_speed = self.full.video.speed;
        let video_codec = self.full.video.codec.clone();
        let video_accel = self.full.video.accel.clone();
        let video_action = self.full.video.action;
        let video_opts = modules::video::ConvertOpts {
            rate_mode: self.full.video.rate_mode,
            crf: self.full.video.crf,
            bitrate_kbps: self.full.video.bitrate,
            height: self.full.video.height,
            tonemap: self.full.video.tonemap,
            audio_langs: self.full.video.audio_langs.clone(),
            no_subs: self.full.video.no_subs,
            normalize: self
                .full
                .video
                .normalize
                .then(|| modules::loudness::target(self.full.video.broadcast)),
            loudness: Vec::new(),
        };
        let video_trim_start = self.full.video.trim_start.clone();
        let video_trim_end = self.full.video.trim_end.clone();
        let video_thumb_time = self.full.video.thumb_time.clone();
        let video_sub_format = self.full.video.sub_format.clone();
        let video_sub_offset = self.full.video.sub_offset;
        let audio_action = self.full.audio.action;
        let audio_qualite = if self.full.audio.keep_quality {
            0
        } else {
            self.full.audio.qualite
        };
        let volume = modules::audio::Volume {
            percent: self.full.audio.volume,
            limiter: self.full.audio.limiter,
            normalize: self
                .full
                .audio
                .normalize
                .then(|| modules::loudness::target(self.full.audio.broadcast)),
        };
        Media {
            copie,
            keep_video,
            video_speed,
            video_codec,
            video_accel,
            video_action,
            video_opts,
            video_trim_start,
            video_trim_end,
            video_thumb_time,
            video_sub_format,
            video_sub_offset,
            audio_action,
            audio_qualite,
            volume,
        }
    }
}
