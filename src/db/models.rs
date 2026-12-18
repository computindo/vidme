use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

// Bedakan field absen vs null eksplisit (patch field semantics):
// tanpa ini, JSON null pada Option<Option<T>> ter-deserialize jadi None
// (outer) — sama dengan field absen — sehingga "set ke NULL" tidak pernah jalan.
fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct DoubleOptionVisitor<T>(std::marker::PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for DoubleOptionVisitor<T> {
        type Value = Option<Option<T>>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("option")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(Some(None))
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(Some(None))
        }

        fn visit_some<D2>(self, deserializer: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            T::deserialize(deserializer).map(Some).map(Some)
        }
    }

    deserializer.deserialize_option(DoubleOptionVisitor(std::marker::PhantomData))
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub filename: String,
    pub folder_id: Option<String>,
    pub duration: Option<i64>,
    pub size_bytes: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub is_portrait: i64,
    pub is_pinned: i64,
    pub status: Option<String>,
    pub has_480p: i64,
    pub has_360p: i64,
    pub has_storyboard: i64,
    pub has_microclip: i64,
    pub fps: Option<f64>,
    pub tags: Option<String>,
    pub created_at: Option<String>,
    // vidme-v020-model: owner of the upload (role gating in the web UI).
    pub uploaded_by: Option<String>,
}

/// vidme-v020-tags: `GET /api/tags` row — distinct tag with its video count.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderTree {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub created_at: Option<String>,
    pub video_count: i64,
    pub children: Vec<FolderTree>,
}

/// Uniform paginated collection envelope: `{ items, total, limit, offset }`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateVideoPayload {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub folder_id: Option<Option<String>>,
    // double option: `"tags": null` clears the column, absent leaves it alone.
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub tags: Option<Option<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PinVideoPayload {
    pub is_pinned: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateFolderPayload {
    pub name: String,
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateFolderPayload {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub parent_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Default)]
pub struct VideoMeta {
    pub duration: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub is_portrait: bool,
    pub fps: Option<f64>,
    pub codec: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Album {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub cover_video_id: Option<String>,
    pub cover_image: Option<String>,
    pub created_at: Option<String>,
    pub video_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateAlbumPayload {
    pub name: String,
    pub description: Option<String>,
    pub cover_video_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateAlbumPayload {
    pub name: Option<String>,
    // double option: `"description": null` clears the column, absent keeps it.
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub cover_video_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AlbumMembersPayload {
    pub video_ids: Vec<String>,
}
