//! Demo mode (`KUBUNO_DEMO_MODE=1`, set by the core on a public demo instance).
//!
//! In the demo the module never calls a third party on behalf of a tester:
//!
//! * web radio and IPTV: no station or channel can be added or edited, the
//!   discovery directories are not queried and the stream proxies are closed;
//! * metadata providers (TMDB, OMDb, TVmaze, Wikidata, MusicBrainz, Deezer,
//!   TheAudioDB, lyrics sites) are never queried: the identify / refresh routes
//!   and the background enrichment worker are off, and the built-in radio and
//!   TV catalogues are not seeded;
//! * trailer search (scrapes a video site) is off.
//!
//! Local libraries, playback of the user's own files, playlists and listening
//! history keep working. [`demo_guard`] enforces the route list on every request.

use std::sync::atomic::{AtomicBool, Ordering};

use axum::{
    body::Body,
    extract::{Request, State},
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

use crate::state::AppState;

/// Message shown by every refusal.
pub const DEMO_DISABLED_MESSAGE: &str = "Disabled in the demo";

static DEMO: AtomicBool = AtomicBool::new(false);

/// Records the demo switch once at startup, for the service functions that have
/// no access to the settings.
pub fn init(on: bool) {
    DEMO.store(on, Ordering::Relaxed);
}

/// `true` when the module runs in demo mode (see [`init`]).
pub fn enabled() -> bool {
    DEMO.load(Ordering::Relaxed)
}

/// `true` when the demo forbids `method path`. `path` is as the module routes
/// it; a leading `/api/v1/media` or `/media` is tolerated.
pub fn is_blocked(method: &Method, path: &str) -> bool {
    let p = path
        .strip_prefix("/api/v1/media")
        .or_else(|| path.strip_prefix("/media").filter(|r| r.starts_with('/')))
        .unwrap_or(path);
    let read = matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
    let under = |prefix: &str| {
        p == prefix || p.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
    };
    let segs: Vec<&str> = p.trim_matches('/').split('/').collect();

    // Directories and stream proxies: they fetch a user-supplied or third-party URL.
    if p == "/radio/discover" || p == "/tv/discover" || under("/tv/proxy") {
        return true;
    }
    if segs.len() == 4 && segs[1] == "stations" && segs[0] == "radio" && segs[3] == "stream" {
        return true;
    }
    if segs.len() == 4 && segs[0] == "tv" && segs[1] == "channels" && segs[3] == "stream" {
        return true;
    }
    // Metadata providers and trailer search.
    if p == "/movies/trailer-search" || p == "/admin/enrich" {
        return true;
    }
    if segs.len() == 3
        && matches!(segs[0], "movies" | "shows" | "artists" | "albums")
        && matches!(segs[2], "identify" | "refresh-meta")
    {
        return true;
    }
    if read {
        return false;
    }
    // A station or channel is just a URL the server would proxy.
    p == "/radio/stations"
        || p == "/tv/channels"
        || (segs.len() == 3 && segs[0] == "radio" && segs[1] == "stations" && matches!(*method, Method::PATCH | Method::PUT))
}

/// Layer refusing the requests of [`is_blocked`] with a 403.
pub async fn demo_guard(State(state): State<AppState>, req: Request<Body>, next: Next) -> Response {
    if state.settings.demo_mode && is_blocked(req.method(), req.uri().path()) {
        tracing::info!(method = %req.method(), path = %req.uri().path(), "Demo mode: request refused");
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "DEMO_DISABLED",
                "message": DEMO_DISABLED_MESSAGE,
                "demo": true,
            })),
        )
            .into_response();
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocked(m: Method, p: &str) -> bool {
        is_blocked(&m, p)
    }

    #[test]
    fn external_routes_are_refused() {
        let id = "0b9d3f5e-0000-4000-8000-000000000001";
        for (m, p) in [
            (Method::GET, "/radio/discover".to_string()),
            (Method::GET, "/tv/discover".to_string()),
            (Method::GET, "/tv/proxy".to_string()),
            (Method::GET, format!("/radio/stations/{id}/stream")),
            (Method::GET, format!("/tv/channels/{id}/stream")),
            (Method::POST, "/radio/stations".to_string()),
            (Method::PATCH, format!("/radio/stations/{id}")),
            (Method::POST, "/tv/channels".to_string()),
            (Method::GET, "/movies/trailer-search".to_string()),
            (Method::POST, "/admin/enrich".to_string()),
            (Method::GET, format!("/movies/{id}/identify")),
            (Method::POST, format!("/shows/{id}/identify")),
            (Method::POST, format!("/albums/{id}/refresh-meta")),
            (Method::POST, format!("/artists/{id}/refresh-meta")),
            (Method::GET, format!("/api/v1/media/radio/stations/{id}/stream")),
        ] {
            assert!(blocked(m.clone(), &p), "{m} {p} must be refused");
        }
    }

    #[test]
    fn local_features_stay_available() {
        let id = "0b9d3f5e-0000-4000-8000-000000000001";
        for (m, p) in [
            (Method::GET, "/movies".to_string()),
            (Method::GET, format!("/movies/{id}")),
            (Method::GET, "/radio/stations".to_string()),
            (Method::DELETE, format!("/radio/stations/{id}")),
            (Method::POST, format!("/radio/stations/{id}/favorite")),
            (Method::GET, "/tv/channels".to_string()),
            (Method::GET, format!("/tracks/{id}/lyrics")),
            (Method::POST, "/playlists".to_string()),
            (Method::POST, "/libraries".to_string()),
            (Method::GET, format!("/stream/{id}/master.m3u8")),
        ] {
            assert!(!blocked(m.clone(), &p), "{m} {p} must stay available");
        }
    }

    #[test]
    fn switch_is_global() {
        init(true);
        assert!(enabled());
        init(false);
        assert!(!enabled());
    }
}
