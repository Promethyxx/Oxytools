//! The closed lists of the tabs. Each value keeps the text id written in presets and settings.

use crate::modules::doc::PositionNumero;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A value picked among a fixed list, seen through its text id.
pub(crate) trait Choice {
    fn id(&self) -> &'static str;
    /// Selects the value named `id`, keeping the current one when the name is unknown.
    fn set_id(&mut self, id: &str);
}

macro_rules! choice_impls {
    ($name:ident { $($variant:ident => $id:literal),+ $(,)? }) => {
        impl $name {
            pub(crate) fn from_id(id: &str) -> Option<Self> {
                match id {
                    $($id => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl Choice for $name {
            fn id(&self) -> &'static str {
                match self {
                    $(Self::$variant => $id,)+
                }
            }

            fn set_id(&mut self, id: &str) {
                if let Some(value) = Self::from_id(id) {
                    *self = value;
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.id())
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.id())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let id = String::deserialize(deserializer)?;
                Self::from_id(&id).ok_or_else(|| D::Error::custom(format!("unknown value: {id}")))
            }
        }
    };
}

/// The first variant is the default one.
macro_rules! choice {
    ($name:ident { $first:ident => $first_id:literal $(, $variant:ident => $id:literal)* $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        pub(crate) enum $name {
            #[default]
            $first,
            $($variant,)*
        }

        choice_impls!($name { $first => $first_id $(, $variant => $id)* });
    };
}

choice!(ArchiveAction {
    Compress => "compress",
    Extract => "extract",
    Test => "test",
    Modify => "modify",
    Convert => "convert",
    Backup => "backup",
    Multi => "multi",
});

#[cfg(feature = "full")]
choice!(AudioAction {
    Convert => "Convert",
    Extract => "extract",
    Volume => "volume",
    Check => "check",
});

#[cfg(feature = "full")]
choice!(VideoAction {
    Convert => "Convert",
    Trim => "trim",
    Merge => "merge",
    Mux => "mux",
    SubExtract => "sub_extract",
    SubBurn => "sub_burn",
    SubConvert => "sub_convert",
    Thumbnail => "thumbnail",
    Check => "check",
});

choice!(DocAction {
    Convert => "Convert",
    Annotate => "pdf_annotate",
    Compress => "pdf_compress",
    Crop => "pdf_crop",
    DeletePages => "pdf_delete_pages",
    Merge => "pdf_merge",
    Numbers => "pdf_numbers",
    Organize => "pdf_organize",
    Protect => "pdf_protect",
    Repair => "pdf_repair",
    Rotate => "pdf_rotate",
    Sign => "pdf_sign",
    Split => "pdf_split",
    Unlock => "pdf_unlock",
    Watermark => "pdf_watermark",
});

choice!(ImageAction {
    Convert => "Convert",
    Crop => "crop",
    Exif => "exif",
    HtmlToImage => "html_to_image",
    Meme => "meme",
    Resize => "resize",
    Rotate => "rotate",
    Upscale => "upscale",
    Watermark => "watermark",
});

choice!(JxlMode {
    Lossless => "lossless",
    Folder => "folder",
    Pivot => "pivot",
});

choice!(RateMode {
    Preset => "preset",
    Crf => "crf",
    Bitrate => "bitrate",
});

choice!(RenameSection {
    Replace => "replace",
    Insert => "insert",
    Delete => "delete",
    Numbering => "numbering",
    Case => "case",
    Clean => "clean",
    Extension => "extension",
});

#[cfg(feature = "full")]
choice!(ScrapSection {
    Search => "search",
    Rename => "rename",
    Library => "library",
    Keys => "keys",
});

#[cfg(feature = "full")]
choice!(TagSection {
    Nfo => "nfo",
    Title => "title",
    Fields => "fields",
    Tracks => "tracks",
    Chapters => "chapters",
});

#[cfg(feature = "full")]
choice!(TagAction {
    Nfo => "nfo",
    Watched => "watched",
    Poster => "poster",
    NfoPoster => "nfo_poster",
    Reset => "reset",
    Title => "title",
    Fields => "fields",
    Track => "track",
    Chapters => "chapters",
    ChaptersAuto => "chapters_auto",
    ChaptersExport => "chapters_export",
    ChaptersRemove => "chapters_remove",
    Undo => "undo",
});

#[cfg(feature = "full")]
choice!(ScrapKind {
    Movie => "movie",
    Series => "series",
});

choice!(SettingsSection {
    General => "general",
    Performance => "performance",
    Config => "config",
    Menu => "menu",
    Logs => "logs",
});

choice_impls!(PositionNumero {
    BasCentre => "BasCentre",
    BasGauche => "BasGauche",
    BasDroite => "BasDroite",
    HautCentre => "HautCentre",
    HautGauche => "HautGauche",
    HautDroite => "HautDroite",
});
