//! "Mostrar en el kiosko": desde la PC de la papelería se arrastra un PDF y el kiosko enseña una
//! de sus páginas a toda la pantalla, para que el cliente vea cómo quedaría antes de imprimir.
//!
//! - `GET /kiosko/mostrar`: la página de la PC. Ahí mismo (pdf.js en el navegador) la página
//!   elegida se vuelve imagen, ya girada si se eligió vertical: al servidor solo llega esa imagen,
//!   nunca el PDF.
//! - `POST /kiosko/mostrar`: guarda la imagen y avisa al kiosko. `POST /kiosko/mostrar/quitar`
//!   la quita.
//! - `GET /kiosko/mostrar/eventos`: SSE que escucha el kiosko (`kioskoMostrar` en app.js).
//! - `GET /kiosko/mostrar/imagen/{id}`: la imagen.
//!
//! Todo pide la cookie del kiosko (`kiosko::es_kiosko`): la PC se activa una vez con
//! `/kiosko/activar?t=TOKEN`, igual que la Raspberry. Vive en memoria (una sola imagen, la última)
//! porque xplaya corre con una réplica; al reiniciar el pod se pierde, y no importa.

use std::{
    convert::Infallible,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    body::Bytes,
    extract::{Multipart, Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Response,
    },
};
use minijinja::context;
use tokio::sync::watch;
use uuid::Uuid;

use crate::{routes::kiosko::es_kiosko, AppState};

/// Cuánto se queda la imagen en el kiosko si nadie toca "Cerrar".
pub const DURACION: Duration = Duration::from_secs(3 * 60);
/// Tope de la imagen que sube la PC (un JPEG de ~2400 px pesa 1 o 2 MB).
pub const MAX_BYTES: usize = 10 * 1024 * 1024;

pub struct Imagen {
    pub id: Uuid,
    bytes: Bytes,
    tipo: &'static str,
    desde: Instant,
}

impl Imagen {
    /// Lo que le falta para quitarse sola; `None` si ya venció.
    fn restante(&self) -> Option<Duration> {
        DURACION.checked_sub(self.desde.elapsed()).filter(|d| !d.is_zero())
    }
}

/// Lo que el kiosko debe enseñar ahora: la última imagen o nada.
pub struct Pantalla {
    actual: watch::Sender<Option<Arc<Imagen>>>,
}

impl Default for Pantalla {
    fn default() -> Self {
        Self { actual: watch::Sender::new(None) }
    }
}

impl Pantalla {
    fn actual(&self) -> Option<Arc<Imagen>> {
        self.actual.borrow().clone()
    }
}

/// JPEG o PNG por sus primeros bytes; lo demás no se acepta.
fn tipo_imagen(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else {
        None
    }
}

pub async fn pagina(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !es_kiosko(&state, &headers) {
        return (StatusCode::FORBIDDEN, "Esta computadora no está activada para el kiosko.").into_response();
    }
    match state
        .tmpl
        .get_template("app/kiosko_mostrar.html")
        .and_then(|t| t.render(context! { en_app => true, max_mb => MAX_BYTES / (1024 * 1024) }))
    {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            tracing::error!("Render app/kiosko_mostrar: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn subir(State(state): State<AppState>, headers: HeaderMap, mut multipart: Multipart) -> Response {
    if !es_kiosko(&state, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut imagen = None;
    loop {
        match multipart.next_field().await {
            Ok(Some(campo)) if campo.name() == Some("imagen") => match campo.bytes().await {
                Ok(b) => imagen = Some(b),
                Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
            },
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        }
    }
    let Some(bytes) = imagen else { return StatusCode::BAD_REQUEST.into_response() };
    let Some(tipo) = tipo_imagen(&bytes) else { return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response() };
    let id = Uuid::new_v4();
    state.kiosko_mostrar.actual.send_replace(Some(Arc::new(Imagen { id, bytes, tipo, desde: Instant::now() })));
    tracing::info!("kiosko: mostrar imagen {id}");
    StatusCode::NO_CONTENT.into_response()
}

pub async fn quitar(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !es_kiosko(&state, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    state.kiosko_mostrar.actual.send_replace(None);
    StatusCode::NO_CONTENT.into_response()
}

pub async fn imagen(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<Uuid>) -> Response {
    if !es_kiosko(&state, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match state.kiosko_mostrar.actual() {
        Some(img) if img.id == id => (
            [(header::CONTENT_TYPE, img.tipo), (header::CACHE_CONTROL, "private, no-store")],
            img.bytes.clone(),
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Eventos para el kiosko:
/// - `mostrar`: `{"id": "...", "ms": 123}`, la imagen y cuántos milisegundos le quedan.
/// - `quitar`: no hay nada que enseñar.
///
/// Al conectarse llega lo que hay en ese momento (si el kiosko se recarga, la vuelve a enseñar
/// con el tiempo que le quedaba).
pub async fn eventos(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !es_kiosko(&state, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut rx = state.kiosko_mostrar.actual.subscribe();
    rx.mark_changed(); // el primer `changed()` regresa enseguida con lo de ahora
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.changed().await.ok()?;
        let actual = rx.borrow_and_update().clone();
        let evento = match actual.as_ref().and_then(|img| Some((img.id, img.restante()?))) {
            Some((id, resta)) => Event::default()
                .event("mostrar")
                .data(serde_json::json!({ "id": id, "ms": resta.as_millis() as u64 }).to_string()),
            // `null` y no vacío: EventSource no entrega los eventos sin datos.
            None => Event::default().event("quitar").data("null"),
        };
        Some((Ok::<_, Infallible>(evento), rx))
    });
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_jpeg_y_png() {
        assert_eq!(tipo_imagen(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(tipo_imagen(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(tipo_imagen(b"%PDF-1.7"), None);
    }
}
