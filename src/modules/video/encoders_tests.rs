use super::*;

fn line(codec: &str, crf: Option<u32>) -> String {
    options_materielles(&format!("{codec}_vaapi"), codec, 3, crf)
        .join(std::ffi::OsStr::new(" "))
        .to_string_lossy()
        .into_owned()
}

#[test]
fn vaapi_quality_follows_the_scale_of_each_codec() {
    assert_eq!(line("h264", Some(20)), "-rc_mode CQP -global_quality 20");
    assert_eq!(line("av1", Some(20)), "-rc_mode CQP -global_quality 80");
    assert_eq!(line("hevc", Some(0)), "-rc_mode CQP -global_quality 1");
    assert_eq!(line("hevc", None), "");
}

#[test]
fn vaapi_frames_are_uploaded_and_only_h264_is_forced_to_8_bit() {
    assert_eq!(filtre_vaapi("h264"), "format=nv12,hwupload");
    assert_eq!(filtre_vaapi("hevc"), "format=nv12|p010,hwupload");
    assert_eq!(nom_encodeur("hevc", "vaapi").as_deref(), Some("hevc_vaapi"));
    assert_eq!(nom_encodeur("vp9", "vaapi"), None);
}
