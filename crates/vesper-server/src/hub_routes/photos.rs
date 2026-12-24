//! Photos between the hub and its screens (decisions D41 to D47, W31): the picture an installed screen
//! asks for, prepared at its photo field's size, and the photos the hub draws into the pictures
//! it makes itself (picture frames, the panel's mirrors and previews).

use super::{blocking, hub, ApiError, ApiResult, Pic};
use crate::auth::Screen;
use crate::photos::{self as service, fingerprint};
use crate::routes::AppState;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;
use vesper_core::photo::{panel_field_px, ANY};
use vesper_core::scene::{photo_visits, Link, Model, PhotoVisits};
use vesper_types::{WidgetData, WidgetSet};

/// The header carrying a photo's day taken (`YYYY-MM-DD`), for a screen's caption.
pub const TAKEN_HEADER: &str = "x-vesper-photo-taken";

/// The `photos` widget, when the hub shows photos.
pub(crate) fn widget(s: &AppState) -> Option<WidgetData<Value>> {
    s.hub.as_ref()?.photos.as_ref().map(|p| p.widget())
}

fn visits(p: &Pic, widgets: &WidgetSet) -> PhotoVisits {
    let mut m = Model::new(p.now, &p.layout, widgets);
    m.link = Link::Live;
    m.pin = p.pin;
    m.card = p.card.as_ref().map(super::CardText::card);
    photo_visits(&m)
}

/// Put into `p` the photos it draws, prepared at its photo field's size and decoded. A still
/// picture is drawn settled on its page, so it looks its photo up as [`ANY`]. A preview deals
/// no photo: it shows the one its visit was dealt, else the one a held page shows.
pub(super) async fn fill(s: &AppState, p: &mut Pic, widgets: &WidgetSet) {
    let Some(photos) = s.hub.as_ref().and_then(|h| h.photos.clone()) else {
        return;
    };
    let v = visits(p, widgets);
    if v.drawn.is_empty() {
        return;
    }
    let field = panel_field_px(p.size.0, p.size.1, p.fit);
    let fp = fingerprint(&p.layout);
    let drawn: Vec<i64> = if p.animated {
        v.drawn
    } else {
        v.drawn.last().copied().into_iter().collect()
    };
    for d in drawn {
        let visit = (d != ANY).then_some((fp, d));
        let label = if p.animated { d } else { ANY };
        if let Some(ph) = photos.decoded(visit, field, label, p.deals).await {
            p.photos.push(ph);
        }
    }
}

/// Prepare the next photo `p`'s screen will show, in the background, so it is ready on its turn.
pub(super) fn warm_next(s: &AppState, p: &Pic, widgets: &WidgetSet) {
    let Some(photos) = s.hub.as_ref().and_then(|h| h.photos.clone()) else {
        return;
    };
    let Some(next) = visits(p, widgets).next else {
        return;
    };
    let field = panel_field_px(p.size.0, p.size.1, p.fit);
    let fp = fingerprint(&p.layout);
    tokio::spawn(async move {
        let _ = photos.photo(Some((fp, next)), field).await;
    });
}

#[derive(Deserialize)]
pub(super) struct PhotoQuery {
    /// The rotation slot (`Schedule::index`); absent for a page held on the photos.
    visit: Option<i64>,
    w: u32,
    h: u32,
}

/// A screen's photo for `visit`, prepared at its photo field's `w` by `h` pixels (past 3840 a
/// side or a 4K screen's pixels, the largest of that shape within them, which the screen scales
/// up): a JPEG with an ETag (the same picture again is a 304 with no body) and
/// `X-Vesper-Photo-Taken` when its day is known. 204 when there is no photo to show now (none
/// listed, or none that can be fetched this minute): the screen says so on the page rather than
/// leaving it blank.
pub(super) async fn screen_photo(
    State(s): State<AppState>,
    Screen(w): Screen,
    Query(q): Query<PhotoQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let photos = hub(&s)?.photos.clone().ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "this hub shows no photos (widgets.photos is not set)",
        )
    })?;
    let Some(field) = service::clamp_field(q.w, q.h) else {
        return Err(ApiError::keyed(
            StatusCode::UNPROCESSABLE_ENTITY,
            "w",
            format!(
                "a photo field is at least {} pixels each way",
                service::FIELD_SIDE_MIN
            ),
        ));
    };
    let layout = blocking(&hub(&s)?.store, move |st| {
        Ok(st.screen_render(None, Some(w.id))?.layout)
    })
    .await?;
    let visit = q.visit.map(|v| (fingerprint(&layout), v));
    let Some(r) = photos.photo(visit, field).await else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let etag = format!("\"{}\"", r.name.trim_end_matches(".jpg"));
    let same = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|t| t.trim() == etag || t.trim() == "*"));
    let mut res = if same {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        (
            [(header::CONTENT_TYPE, "image/jpeg")],
            r.jpeg.as_ref().clone(),
        )
            .into_response()
    };
    let h = res.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&etag) {
        h.insert(header::ETAG, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    if let Some(v) = r
        .taken
        .as_deref()
        .and_then(|t| HeaderValue::from_str(t).ok())
    {
        h.insert(TAKEN_HEADER, v);
    }
    Ok(res)
}
