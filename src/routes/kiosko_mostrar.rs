//! "Mostrar en el kiosko": la pantalla del kiosko enseña una página de un PDF, para que el cliente
//! vea cómo quedaría antes de imprimir. Dos formas de mandarla:
//!
//! - **La PC de la papelería** (`GET /kiosko/mostrar`, con la cookie del kiosko): se arrastra el
//!   PDF y pdf.js lo vuelve imagen en el navegador; `POST /kiosko/mostrar` sube esa imagen.
//! - **La API** (`POST /kiosko/mostrar/pdf`, con `Authorization: Bearer KIOSKO_API_TOKEN`): recibe
//!   el PDF y aquí se vuelve imagen con `pdftoppm` (poppler). Es para el agente del POS:
//!
//!   ```text
//!   curl -H "Authorization: Bearer $TOKEN" -F archivo=@invitacion.pdf -F pagina=1 \
//!        -F giro=0 -F orilla=true https://app.xplaya.com/kiosko/mostrar/pdf
//!   curl -X POST -H "Authorization: Bearer $TOKEN" https://app.xplaya.com/kiosko/mostrar/quitar
//!   ```
//!
//! El token de la API es otro que el del kiosko: el del kiosko firma los QR del monedero, y este
//! solo pone cosas en la pantalla.
//!
//! En los dos casos llega la página **limpia y derecha**, con sus datos (tamaño en puntos PDF, giro
//! y si se marca la orilla). La orilla que no se imprime, la leyenda y el giro los pinta el kiosko
//! con el mismo código que la vista previa de la PC (`static/app/hoja.js`).
//!
//! - `GET /kiosko/mostrar/eventos`: SSE que escucha el kiosko (`kioskoMostrar` en app.js).
//! - `GET /kiosko/mostrar/imagen/{id}`: la imagen.
//!
//! Vive en memoria (una sola imagen, la última) porque xplaya corre con una réplica; al reiniciar
//! el pod se pierde, y no importa.

use std::{
    convert::Infallible,
    path::Path as RutaArchivo,
    process::Stdio,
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
    Json,
};
use minijinja::context;
use serde::Serialize;
use serde_json::json;
use tokio::{process::Command, sync::watch};
use uuid::Uuid;

use crate::{routes::kiosko::es_kiosko, AppState};

/// Cuánto se queda la imagen en el kiosko si nadie toca "Cerrar".
pub const DURACION: Duration = Duration::from_secs(3 * 60);
/// Tope de la imagen que sube la PC (un JPEG de ~2400 px pesa 1 o 2 MB).
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Tope del PDF que recibe la API.
pub const MAX_PDF_BYTES: usize = 50 * 1024 * 1024;

/// La imagen final cabe en esto (la Elo es de 1920×1080; un poco más para que se lea nítido).
/// Lo mismo que `ANCHO` y `ALTO` en `static/app/hoja.js`.
const ANCHO: f64 = 2400.0;
const ALTO: f64 = 1350.0;
/// Alto de la tira de la leyenda, en proporción al ancho de la hoja (`TIRA` en hoja.js).
const TIRA: f64 = 0.08;

/// Las hojas en que imprime la tienda, en mm (ancho × alto, derecha). Las usa también la página
/// de la PC (se le pasan en la plantilla).
pub const HOJAS: [(&str, u32, u32); 4] =
    [("Carta", 216, 279), ("Oficio", 216, 340), ("Tabloide", 279, 432), ("A4", 210, 297)];

/// Cómo se ve la hoja en el kiosko.
#[derive(Clone, Copy, Serialize)]
pub struct Forma {
    /// Tamaño de la página derecha (ya con su /Rotate), en puntos PDF.
    ancho_pt: f64,
    alto_pt: f64,
    /// 0, 90 o 270: cuánto se gira en la pantalla.
    giro: u16,
    /// Marcar los 5 mm que las impresoras no imprimen.
    orilla: bool,
}

pub struct Imagen {
    pub id: Uuid,
    bytes: Bytes,
    tipo: &'static str,
    forma: Forma,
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

    fn mostrar(&self, bytes: Bytes, tipo: &'static str, forma: Forma) -> Uuid {
        let id = Uuid::new_v4();
        self.actual.send_replace(Some(Arc::new(Imagen { id, bytes, tipo, forma, desde: Instant::now() })));
        id
    }
}

/// El nombre de la hoja ("Carta") o sus medidas si no es ninguna de `HOJAS`.
#[derive(Serialize, Debug, PartialEq)]
pub struct Tamano {
    nombre: String,
    texto: String,
    conocida: bool,
}

fn mm(pt: f64) -> u32 {
    (pt * 25.4 / 72.0).round() as u32
}

/// Igual que `tamanoHoja` en hoja.js: ±2 mm, derecha o acostada.
pub fn tamano(ancho_pt: f64, alto_pt: f64) -> Tamano {
    let (w, h) = (mm(ancho_pt), mm(alto_pt));
    let (chico, grande) = if w < h { (w, h) } else { (h, w) };
    let medidas = format!("{w} × {h} mm");
    match HOJAS.iter().find(|(_, a, b)| chico.abs_diff(*a) <= 2 && grande.abs_diff(*b) <= 2) {
        Some((nombre, _, _)) => Tamano { nombre: nombre.to_string(), texto: format!("{nombre} · {medidas}"), conocida: true },
        None => Tamano { nombre: medidas.clone(), texto: medidas, conocida: false },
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

fn leer_giro(texto: &str) -> Option<u16> {
    match texto.trim() {
        "" | "0" => Some(0),
        "90" => Some(90),
        "270" | "-90" => Some(270),
        _ => None,
    }
}

fn leer_bool(texto: &str) -> Option<bool> {
    match texto.trim().to_lowercase().as_str() {
        "" | "true" | "1" | "si" | "sí" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Una página de verdad: ni cero ni negativa ni absurda (más de 5 m).
fn medida_valida(pt: f64) -> bool {
    pt.is_finite() && pt > 1.0 && pt < 14_400.0
}

/// `Authorization: Bearer <KIOSKO_API_TOKEN>`.
fn es_api(state: &AppState, headers: &HeaderMap) -> bool {
    let esperado = &state.config.kiosko_api_token;
    !esperado.is_empty()
        && headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .is_some_and(|t| t.trim() == esperado)
}

fn error_api(status: StatusCode, mensaje: &str) -> Response {
    (status, Json(json!({ "error": mensaje }))).into_response()
}

// ── La PC de la papelería ──────────────────────────────────────────────────

pub async fn pagina(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !es_kiosko(&state, &headers) {
        return (StatusCode::FORBIDDEN, "Esta computadora no está activada para el kiosko.").into_response();
    }
    let hojas: Vec<_> = HOJAS.iter().map(|(n, a, b)| json!([n, a, b])).collect();
    match state
        .tmpl
        .get_template("app/kiosko_mostrar.html")
        .and_then(|t| t.render(context! { en_app => true, max_mb => MAX_BYTES / (1024 * 1024), hojas => hojas }))
    {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            tracing::error!("Render app/kiosko_mostrar: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// La página ya hecha imagen en la PC, con `giro`, `orilla`, `ancho_pt` y `alto_pt`.
pub async fn subir(State(state): State<AppState>, headers: HeaderMap, mut multipart: Multipart) -> Response {
    if !es_kiosko(&state, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let (mut imagen, mut giro, mut orilla, mut ancho, mut alto) = (None, Some(0), Some(true), None, None);
    loop {
        match multipart.next_field().await {
            Ok(Some(campo)) => {
                let nombre = campo.name().unwrap_or_default().to_string();
                if nombre == "imagen" {
                    match campo.bytes().await {
                        Ok(b) => imagen = Some(b),
                        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
                    }
                    continue;
                }
                let Ok(texto) = campo.text().await else { return StatusCode::BAD_REQUEST.into_response() };
                match nombre.as_str() {
                    "giro" => giro = leer_giro(&texto),
                    "orilla" => orilla = leer_bool(&texto),
                    "ancho_pt" => ancho = texto.trim().parse::<f64>().ok(),
                    "alto_pt" => alto = texto.trim().parse::<f64>().ok(),
                    _ => {}
                }
            }
            Ok(None) => break,
            Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        }
    }
    let (Some(bytes), Some(giro), Some(orilla), Some(ancho_pt), Some(alto_pt)) = (imagen, giro, orilla, ancho, alto) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !medida_valida(ancho_pt) || !medida_valida(alto_pt) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(tipo) = tipo_imagen(&bytes) else { return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response() };
    let id = state.kiosko_mostrar.mostrar(bytes, tipo, Forma { ancho_pt, alto_pt, giro, orilla });
    tracing::info!("kiosko: mostrar imagen {id} (PC)");
    StatusCode::NO_CONTENT.into_response()
}

// ── La API ─────────────────────────────────────────────────────────────────

/// `POST /kiosko/mostrar/pdf`: `archivo` (el PDF), `pagina` (1 si no viene), `giro` (0, 90 o
/// 270; 0 si no viene) y `orilla` (true si no viene). Responde qué se mostró:
/// `{"pagina": 1, "paginas": 3, "hoja": "Carta · 216 × 279 mm", "conocida": true, "segundos": 180}`.
/// `conocida: false` = no es carta, oficio, tabloide ni A4: hay que revisar el tamaño.
pub async fn subir_pdf(State(state): State<AppState>, headers: HeaderMap, mut multipart: Multipart) -> Response {
    if !es_api(&state, &headers) {
        return error_api(StatusCode::UNAUTHORIZED, "Falta el token de la API o no es el correcto.");
    }
    let (mut pdf, mut pagina, mut giro, mut orilla) = (None, Some(1u32), Some(0), Some(true));
    loop {
        match multipart.next_field().await {
            Ok(Some(campo)) => {
                let nombre = campo.name().unwrap_or_default().to_string();
                if nombre == "archivo" {
                    match campo.bytes().await {
                        Ok(b) => pdf = Some(b),
                        Err(_) => return error_api(StatusCode::PAYLOAD_TOO_LARGE, "El PDF pesa más de 50 MB o no llegó completo."),
                    }
                    continue;
                }
                let Ok(texto) = campo.text().await else {
                    return error_api(StatusCode::BAD_REQUEST, "Un campo no llegó completo.");
                };
                match nombre.as_str() {
                    "pagina" => pagina = texto.trim().parse().ok().filter(|p| *p >= 1),
                    "giro" => giro = leer_giro(&texto),
                    "orilla" => orilla = leer_bool(&texto),
                    _ => {}
                }
            }
            Ok(None) => break,
            Err(_) => return error_api(StatusCode::PAYLOAD_TOO_LARGE, "El PDF pesa más de 50 MB o no llegó completo."),
        }
    }
    let Some(pdf) = pdf.filter(|b| b.starts_with(b"%PDF")) else {
        return error_api(StatusCode::BAD_REQUEST, "Falta el campo `archivo` con un PDF.");
    };
    let Some(pagina) = pagina else { return error_api(StatusCode::BAD_REQUEST, "`pagina` tiene que ser un número desde 1.") };
    let Some(giro) = giro else { return error_api(StatusCode::BAD_REQUEST, "`giro` tiene que ser 0, 90 o 270.") };
    let Some(orilla) = orilla else { return error_api(StatusCode::BAD_REQUEST, "`orilla` tiene que ser true o false.") };

    let render = match render_pagina(&pdf, pagina, giro, orilla).await {
        Ok(r) => r,
        Err(Fallo::Cliente(m)) => return error_api(StatusCode::UNPROCESSABLE_ENTITY, &m),
        Err(Fallo::Servidor(m)) => {
            tracing::error!("kiosko mostrar pdf: {m}");
            return error_api(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo convertir el PDF en imagen.");
        }
    };
    let tam = tamano(render.forma.ancho_pt, render.forma.alto_pt);
    let id = state.kiosko_mostrar.mostrar(render.jpeg, "image/jpeg", render.forma);
    tracing::info!("kiosko: mostrar imagen {id} (API, página {pagina} de {})", render.paginas);
    Json(json!({
        "pagina": pagina,
        "paginas": render.paginas,
        "hoja": tam.texto,
        "conocida": tam.conocida,
        "segundos": DURACION.as_secs(),
    }))
    .into_response()
}

enum Fallo {
    /// El PDF o lo que se pidió no sirve (dañado, con contraseña, página que no existe).
    Cliente(String),
    /// Falta poppler, se tardó demasiado, etc.
    Servidor(String),
}

struct Render {
    jpeg: Bytes,
    paginas: u32,
    forma: Forma,
}

/// La página `pagina` en JPEG, derecha, del tamaño para que (con la tira de la leyenda y el giro)
/// llene la pantalla igual que la de la PC. Usa `pdfinfo` para las medidas y `pdftoppm` para la
/// imagen, sobre un archivo temporal que se borra al terminar.
async fn render_pagina(pdf: &[u8], pagina: u32, giro: u16, orilla: bool) -> Result<Render, Fallo> {
    let ruta = std::env::temp_dir().join(format!("xplaya-kiosko-{}.pdf", Uuid::new_v4()));
    tokio::fs::write(&ruta, pdf).await.map_err(|e| Fallo::Servidor(format!("temporal: {e}")))?;
    let r = render_archivo(&ruta, pagina, giro, orilla).await;
    let _ = tokio::fs::remove_file(&ruta).await;
    r
}

async fn render_archivo(ruta: &RutaArchivo, pagina: u32, giro: u16, orilla: bool) -> Result<Render, Fallo> {
    // Primero cuántas páginas tiene: con una que no existe, pdfinfo -f/-l solo falla.
    let total = correr(Command::new("pdfinfo").arg(ruta)).await?;
    let total = leer_pdfinfo(&String::from_utf8_lossy(&total), 0).map(|d| d.paginas).unwrap_or(0);
    if pagina > total {
        return Err(Fallo::Cliente(format!("El PDF tiene {total} página(s); no existe la {pagina}.")));
    }
    let p = pagina.to_string();
    let info = correr(Command::new("pdfinfo").args(["-f", &p, "-l", &p]).arg(ruta)).await?;
    let info = String::from_utf8_lossy(&info);
    let Some(datos) = leer_pdfinfo(&info, pagina).filter(|d| d.ancho > 0.0 && d.alto > 0.0) else {
        return Err(Fallo::Servidor(format!("pdfinfo sin medidas: {info}")));
    };
    // Derecha = con su /Rotate aplicado, como la pinta pdftoppm.
    let (ancho_pt, alto_pt) = if datos.rotacion % 180 == 90 { (datos.alto, datos.ancho) } else { (datos.ancho, datos.alto) };
    let tira = if orilla { ancho_pt * TIRA } else { 0.0 };
    let (w1, h1) = (ancho_pt, alto_pt + tira);
    let escala = if giro == 90 || giro == 270 { (ANCHO / h1).min(ALTO / w1) } else { (ANCHO / w1).min(ALTO / h1) };
    let dpi = (72.0 * escala).round().max(10.0).to_string();
    let jpeg = correr(
        Command::new("pdftoppm")
            .args(["-f", &p, "-l", &p, "-singlefile", "-jpeg", "-jpegopt", "quality=90", "-r", &dpi])
            .arg(ruta),
    )
    .await?;
    if tipo_imagen(&jpeg) != Some("image/jpeg") {
        return Err(Fallo::Servidor("pdftoppm no devolvió un JPEG".into()));
    }
    Ok(Render { jpeg: Bytes::from(jpeg), paginas: datos.paginas, forma: Forma { ancho_pt, alto_pt, giro, orilla } })
}

/// Corre un programa de poppler (30 s de tope) y regresa su salida. Si falla, lo que dijo en
/// stderr: con un PDF dañado o con contraseña es culpa del archivo, no del servidor.
async fn correr(cmd: &mut Command) -> Result<Vec<u8>, Fallo> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    let salida = match tokio::time::timeout(Duration::from_secs(30), cmd.output()).await {
        Err(_) => return Err(Fallo::Servidor("poppler tardó más de 30 s".into())),
        Ok(Err(e)) => return Err(Fallo::Servidor(format!("no se pudo correr poppler: {e}"))),
        Ok(Ok(s)) => s,
    };
    if salida.status.success() {
        return Ok(salida.stdout);
    }
    let err = String::from_utf8_lossy(&salida.stderr).to_lowercase();
    if err.contains("password") || err.contains("incorrect") {
        Err(Fallo::Cliente("El PDF tiene contraseña.".into()))
    } else if err.contains("wrong page range") || err.contains("first page") {
        Err(Fallo::Cliente("Esa página no existe en el PDF.".into()))
    } else {
        Err(Fallo::Cliente(format!("No se pudo leer el PDF ({}).", err.lines().next().unwrap_or("dañado").trim())))
    }
}

struct DatosPdf {
    paginas: u32,
    ancho: f64,
    alto: f64,
    rotacion: u32,
}

/// De la salida de `pdfinfo -f N -l N`: `Pages:`, `Page    N size: W x H pts …` y
/// `Page    N rot:  R`.
fn leer_pdfinfo(texto: &str, pagina: u32) -> Option<DatosPdf> {
    let mut paginas = None;
    let mut medidas = None;
    let mut rotacion = 0;
    let prefijo = format!("Page {pagina} ");
    for linea in texto.lines() {
        let compacta = linea.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(n) = compacta.strip_prefix("Pages: ") {
            paginas = n.trim().parse().ok();
        } else if let Some(resto) = compacta.strip_prefix(&prefijo) {
            if let Some(m) = resto.strip_prefix("size: ") {
                let partes: Vec<&str> = m.split(' ').collect();
                if let [w, "x", h, ..] = partes.as_slice()
                    && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
                {
                    medidas = Some((w, h));
                }
            } else if let Some(r) = resto.strip_prefix("rot: ") {
                rotacion = r.trim().parse().unwrap_or(0);
            }
        }
    }
    let paginas = paginas?;
    // Página fuera de rango: pdfinfo no imprime sus medidas; basta con saber cuántas hay.
    let (ancho, alto) = medidas.unwrap_or((0.0, 0.0));
    Some(DatosPdf { paginas, ancho, alto, rotacion })
}

// ── Las dos ────────────────────────────────────────────────────────────────

/// Con la cookie del kiosko (la PC) o con el token de la API.
pub async fn quitar(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !es_kiosko(&state, &headers) && !es_api(&state, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    state.kiosko_mostrar.actual.send_replace(None);
    StatusCode::NO_CONTENT.into_response()
}

// ── El kiosko ──────────────────────────────────────────────────────────────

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
/// - `mostrar`: `{"id", "ms", "hoja", "forma": {ancho_pt, alto_pt, giro, orilla}}`: la imagen,
///   cuántos milisegundos le quedan, el nombre de la hoja para la leyenda y cómo pintarla.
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
        let evento = match actual.as_ref().and_then(|img| Some((img, img.restante()?))) {
            Some((img, resta)) => Event::default().event("mostrar").data(
                json!({
                    "id": img.id,
                    "ms": resta.as_millis() as u64,
                    "hoja": tamano(img.forma.ancho_pt, img.forma.alto_pt).nombre,
                    "forma": img.forma,
                })
                .to_string(),
            ),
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

    #[test]
    fn nombra_las_hojas_de_la_tienda() {
        assert_eq!(tamano(612.0, 792.0).texto, "Carta · 216 × 279 mm");
        assert_eq!(tamano(595.28, 841.89).nombre, "A4");
        assert_eq!(tamano(612.0, 963.0).nombre, "Oficio");
        // Acostada también cuenta.
        assert_eq!(tamano(1224.0, 792.0).nombre, "Tabloide");
        let raro = tamano(609.4, 850.4);
        assert!(!raro.conocida);
        assert_eq!(raro.texto, "215 × 300 mm");
    }

    #[test]
    fn lee_giro_y_orilla() {
        assert_eq!(leer_giro(""), Some(0));
        assert_eq!(leer_giro("90"), Some(90));
        assert_eq!(leer_giro("-90"), Some(270));
        assert_eq!(leer_giro("45"), None);
        assert_eq!(leer_bool("false"), Some(false));
        assert_eq!(leer_bool("sí"), Some(true));
        assert_eq!(leer_bool("quizá"), None);
    }

    #[test]
    fn lee_la_salida_de_pdfinfo() {
        let salida = "Title:          x\nPages:          3\nPage    2 size: 612 x 792 pts (letter)\nPage    2 rot:  90\nFile size:      1234 bytes\n";
        let d = leer_pdfinfo(salida, 2).unwrap();
        assert_eq!((d.paginas, d.ancho, d.alto, d.rotacion), (3, 612.0, 792.0, 90));
        // Página que no existe: solo el total.
        let d = leer_pdfinfo("Pages:          1\n", 5).unwrap();
        assert_eq!(d.paginas, 1);
        assert!(leer_pdfinfo("nada", 1).is_none());
    }
}
