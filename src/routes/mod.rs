pub mod admin;
pub mod albums;
pub mod auth;
pub mod download;
pub mod events;
pub mod folders;
pub mod stream;
pub mod upload_tus;
pub mod videos;
pub mod webdav;

use crate::state::AppState;
use axum::{
    extract::DefaultBodyLimit,
    middleware,
    routing::{delete, get, patch, post},
    Router,
};

/// Body limits: 2 MiB for the normal JSON API, 5 MiB for album cover uploads,
/// unlimited for TUS chunks and WebDAV PUT (both stream implicitly chunked bodies).
const API_BODY_LIMIT: usize = 2 * 1024 * 1024;
const COVER_BODY_LIMIT: usize = 5 * 1024 * 1024;

pub fn create_router(state: AppState) -> Router {
    // Session-gated JSON API (the auth middleware decides per path/method).
    let api = Router::new()
        // Video Routes
        .route("/api/videos", get(videos::list_videos))
        .route("/api/suggestions", get(videos::get_suggestions))
        .route("/api/tags", get(videos::list_tags))
        .route(
            "/api/videos/:id",
            get(videos::get_video)
                .patch(videos::update_video)
                .delete(videos::delete_video),
        )
        .route("/api/videos/:id/pin", patch(videos::pin_video))
        // Folder Routes
        .route(
            "/api/folders",
            get(folders::list_folders).post(folders::create_folder),
        )
        .route(
            "/api/folders/:id",
            patch(folders::update_folder).delete(folders::delete_folder),
        )
        // Album Routes
        .route(
            "/api/albums",
            get(albums::list_albums).post(albums::create_album),
        )
        .route(
            "/api/albums/:id",
            get(albums::get_album)
                .patch(albums::update_album)
                .delete(albums::delete_album),
        )
        .route(
            "/api/albums/:id/videos",
            get(albums::list_album_videos)
                .post(albums::add_videos_to_album)
                .delete(albums::remove_videos_from_album),
        )
        // Realtime SSE
        .route("/api/events", get(events::sse_handler))
        // Download Routes
        .route("/download/:id", get(download::download_single))
        .route("/api/videos/bulk-download", post(download::bulk_download))
        // Streaming & Asset Routes
        .route("/stream/:id", get(stream::stream_video))
        .route("/thumb/:id", get(stream::get_thumb))
        .route("/storyboard/:id", get(stream::get_storyboard))
        .route("/clip/:id", get(stream::get_clip))
        .route("/cover-image/:albumId", get(albums::get_cover_image))
        // Auth Routes
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/sessions", get(auth::list_sessions))
        .route("/api/auth/sessions/:id", delete(auth::delete_session))
        .route(
            "/api/auth/webdav-tokens",
            get(auth::list_webdav_tokens).post(auth::create_webdav_token),
        )
        .route(
            "/api/auth/webdav-tokens/:id",
            delete(auth::delete_webdav_token),
        )
        // Admin Routes (role Admin enforced by the middleware)
        .route(
            "/api/admin/users",
            get(admin::list_users).post(admin::create_user),
        )
        .route(
            "/api/admin/users/:id",
            patch(admin::update_user).delete(admin::delete_user),
        )
        .layer(DefaultBodyLimit::max(API_BODY_LIMIT));

    // Album cover upload keeps its own (larger) limit.
    let covers = Router::new()
        .route("/api/albums/:id/cover", post(albums::set_album_cover))
        .layer(DefaultBodyLimit::max(COVER_BODY_LIMIT));

    // Large streaming uploads: TUS chunks and WebDAV PUT.
    let unbounded = Router::new()
        .route("/api/upload/tus", post(upload_tus::create_upload))
        .route(
            "/api/upload/tus/:id",
            get(upload_tus::get_upload_offset)
                .head(upload_tus::get_upload_offset)
                .patch(upload_tus::upload_chunk)
                .delete(upload_tus::terminate_upload),
        )
        .route("/webdav", axum::routing::any(webdav::webdav_handler))
        .route("/webdav/", axum::routing::any(webdav::webdav_handler))
        .route("/webdav/*path", axum::routing::any(webdav::webdav_handler))
        .layer(DefaultBodyLimit::disable());

    api.merge(covers)
        .merge(unbounded)
        // Outermost: session gate for every private path.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::auth::middleware::require_auth,
        ))
        .with_state(state)
}
