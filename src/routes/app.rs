//! App de clientes en app.xplaya.com (PWA del monedero).
//!
//! `main.rs` manda aquí las peticiones cuyo `Host` es el de `APP_URL`; el resto va
//! al router del sitio.
//!
//! La app sabe de quién es el monedero de dos formas:
//! - **Sesión** (`xp_sesion`): el celular está ligado con una passkey (alta desde el
//!   recibo en `routes/alta.rs`; para volver a entrar, `/passkey/entrar/*`). `/` muestra
//!   su monedero.
//! - **Sin sesión**: la URL `/monedero/{guid}` y la cookie `xp_monedero` que la recuerda,
//!   como en el paso 2. Se queda mientras haya clientes sin celular ligado.

use axum::{
    extract::{DefaultBodyLimit, Form, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use minijinja::context;
use serde::Deserialize;
use tower::ServiceBuilder;
use tower_http::{services::ServeFile, set_header::SetResponseHeaderLayer};
use uuid::Uuid;
use webauthn_rs::prelude::PublicKeyCredential;

use crate::{
    db,
    impresion,
    routes::{alta, alta::error_json, anuncio, chat, cuenta, fotos, google, imprimir, kiosko, kiosko_mostrar, monedero, notificaciones, perfil, tienda},
    AppState,
};

/// Cookie con el GUID del último monedero abierto en este celular.
const COOKIE_MONEDERO: &str = "xp_monedero";
/// Cookie con el token de sesión del celular ligado (en la BD solo está su hash).
const COOKIE_SESION: &str = "xp_sesion";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(inicio))
        .route("/listo", get(listo))
        .route("/entrar", post(entrar))
        .route("/salir", post(salir))
        .route("/manifest.webmanifest", get(manifest_sesion))
        .route("/monedero/{cliente_id}", get(monedero))
        .route("/monedero/{cliente_id}/manifest.webmanifest", get(manifest))
        .route("/alta/recibo/{ajuste_id}", get(alta::recibo))
        .route("/alta/recibo/{ajuste_id}/digitos", post(alta::digitos))
        .route("/alta/recibo/{ajuste_id}/datos", post(alta::datos))
        .route("/alta/recibo/{ajuste_id}/abonar", post(alta::abonar))
        .route("/alta/recibo/{ajuste_id}/solo-abonar", post(alta::solo_abonar))
        .route("/tienda", get(tienda::lista))
        .route("/tienda/pedido", post(tienda::crear_pedido))
        .route("/tienda/{nid}", get(tienda::detalle))
        .route("/carrito", get(tienda::carrito))
        .route("/imprimir", get(imprimir::lista))
        // El PDF puede pesar hasta 20 MB (+ lo del formulario); el resto de la app, 2 MB.
        .route("/imprimir", post(imprimir::subir).layer(DefaultBodyLimit::max(impresion::MAX_BYTES + 512 * 1024)))
        .route("/imprimir/mandar", post(imprimir::mandar))
        .route("/imprimir/{id}", get(imprimir::trabajo).post(imprimir::guardar))
        .route("/imprimir/{id}/cuenta", get(imprimir::cuenta))
        .route("/imprimir/{id}/pdf", get(imprimir::pdf))
        .route("/imprimir/{id}/quitar", post(imprimir::quitar))
        .route("/fotos", get(fotos::pagina))
        .route("/fotos/credencial", get(fotos::credencial))
        .route("/fotos/polaroid", get(fotos::polaroid))
        .route("/fotos/ine", get(fotos::ine))
        .route("/fotos/permiso", get(fotos::permiso))
        .route("/anuncio", get(anuncio::pagina))
        // Imagen de hasta 10 MB y los campos de texto.
        .route("/anuncio", post(anuncio::guardar).layer(DefaultBodyLimit::max(crate::anuncio::MAX_BYTES + 512 * 1024)))
        .route("/anuncio/imagen", get(anuncio::imagen))
        .route("/anuncio/quitar", post(anuncio::quitar))
        .route("/anuncio/volver-a-mandar", post(anuncio::volver_a_mandar))
        .route("/perfil", get(perfil::pagina))
        .route("/perfil/nombre", post(perfil::nombre))
        .route("/perfil/foto", get(perfil::foto))
        .route("/perfil/foto", post(perfil::subir_foto).layer(DefaultBodyLimit::max(crate::perfil::MAX_BYTES + 512 * 1024)))
        .route("/perfil/foto/quitar", post(perfil::quitar_foto))
        .route("/chat", get(chat::pagina))
        .route("/chat/anteriores", get(chat::anteriores))
        .route("/chat/eventos", get(chat::eventos))
        .route("/chat/sin-leer", get(chat::sin_leer))
        // Un archivo por petición: hasta el tope del video (95 MB, por Cloudflare) más el formulario.
        // El límite de cada clase (`CHAT_MB_*`) lo revisa la ruta mientras lo escribe a disco.
        .route(
            "/chat/archivo",
            post(chat::subir_archivo)
                .layer(DefaultBodyLimit::max((crate::chat::archivos::MB_VIDEO_TOPE * 1024 * 1024) as usize + 512 * 1024)),
        )
        .route("/chat/archivo/{mensaje}/{n}/{cual}", get(chat::archivo))
        .route("/chat/zip/{mensaje}", get(chat::zip))
        .route("/chat/compartir", post(chat::compartir_sin_sw))
        .route("/chat/mensaje", post(chat::mandar))
        .route("/chat/leido", post(chat::leido))
        .route("/chat/vaciar", post(chat::vaciar))
        .route("/chat/escribiendo", post(chat::escribiendo))
        .route("/chat/{id}/editar", post(chat::editar))
        .route("/chat/{id}/eliminar", post(chat::eliminar))
        .route("/cuenta/eventos", get(cuenta::eventos))
        .route("/cuenta/venta/{venta_id}", get(cuenta::venta))
        .route("/kiosko", get(kiosko::pantalla))
        .route("/kiosko/activar", get(kiosko::activar))
        .route("/kiosko/qr", get(kiosko::qr))
        .route("/kiosko/vitrina", get(kiosko::vitrina))
        .route("/kiosko/anuncios", get(anuncio::kiosko_lista))
        .route("/kiosko/anuncio/{id}", get(anuncio::kiosko_imagen))
        .route("/kiosko/producto/{nid}", get(kiosko::producto))
        .route("/kiosko/whatsapp", post(kiosko::whatsapp))
        .route(
            "/kiosko/mostrar",
            get(kiosko_mostrar::pagina)
                .post(kiosko_mostrar::subir)
                .layer(DefaultBodyLimit::max(kiosko_mostrar::MAX_BYTES + 512 * 1024)),
        )
        .route(
            "/kiosko/mostrar/pdf",
            post(kiosko_mostrar::subir_pdf).layer(DefaultBodyLimit::max(kiosko_mostrar::MAX_PDF_BYTES + 512 * 1024)),
        )
        .route("/kiosko/mostrar/quitar", post(kiosko_mostrar::quitar))
        .route("/kiosko/mostrar/eventos", get(kiosko_mostrar::eventos))
        .route("/kiosko/mostrar/imagen/{id}", get(kiosko_mostrar::imagen))
        .route("/kiosko/k/{codigo}", get(kiosko::escaneo))
        .route("/kiosko/s/{id}", get(kiosko::pagina))
        .route("/kiosko/s/{id}/datos", post(kiosko::datos))
        .route("/kiosko/s/{id}/codigo", post(kiosko::codigo))
        .route("/kiosko/s/{id}/solo-abonar", post(kiosko::solo_monedero))
        .route("/passkey/registro/inicio", post(alta::registro_inicio))
        .route("/passkey/registro/fin", post(alta::registro_fin))
        .route("/passkey/entrar/inicio", post(entrar_inicio))
        .route("/passkey/entrar/fin", post(entrar_fin))
        .route("/google/alta", post(google::alta))
        .route("/google/entrar", get(google::entrar))
        .route("/google/regreso", get(google::regreso))
        .route("/celular/uso", post(uso_como_app))
        .route("/notificaciones/suscripcion", post(notificaciones::suscribir))
        .route("/notificaciones/{id}/recibida", post(notificaciones::recibida))
        .route("/notificaciones/{id}/abierta", post(notificaciones::abierta))
        // El service worker tiene que servirse desde la raíz para controlar toda la
        // app (`scope: /`); por eso no va en `/static`. Se lee del disco como el resto
        // de estáticos, con `no-cache` para que cada despliegue se vea de inmediato.
        .route_service(
            "/sw.js",
            ServiceBuilder::new()
                .layer(SetResponseHeaderLayer::overriding(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("no-cache"),
                ))
                .service(ServeFile::new("static/app/sw.js")),
        )
        .route("/robots.txt", get(robots_txt))
        .fallback(|| async { Redirect::to("/") })
}

// ── / ───────────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct InicioParams {
    pub error: Option<String>,
}

/// Con sesión, el monedero del celular ligado. Sin sesión: si el celular ya abrió un
/// monedero, va directo a él; si no, ofrece entrar con huella o buscar por teléfono.
async fn inicio(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<InicioParams>,
) -> Result<Response, StatusCode> {
    if let Some(cliente_id) = cliente_sesion(&state, &headers).await {
        match monedero::render_monedero(&state, cliente_id, true, true).await {
            Ok(html) => return Ok(html.into_response()),
            // El cliente ya no existe o salió del programa: se cierra la sesión.
            Err(StatusCode::NOT_FOUND) => return Ok(salir(State(state), headers).await.into_response()),
            Err(e) => return Err(e),
        }
    }
    if let Some(id) = cookie_monedero(&headers) {
        return Ok(Redirect::to(&format!("/monedero/{id}")).into_response());
    }

    render_inicio(&state, params.error, None)
}

/// Portada sin sesión: entrar con huella o consultar el saldo con el teléfono (`resultado`).
fn render_inicio(
    state: &AppState,
    error: Option<String>,
    resultado: Option<monedero::SaldoPorTelefono>,
) -> Result<Response, StatusCode> {
    let tmpl = state.tmpl.get_template("app/inicio.html").map_err(|e| {
        tracing::error!("Template app/inicio: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let html = tmpl
        .render(context! { error, resultado, en_app => true })
        .map_err(|e| {
            tracing::error!("Render app/inicio: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    Ok(Html(html).into_response())
}

/// "¡Listo!": a donde lleva el alta al crear la passkey (`alta::registro_fin`). Lista lo que
/// falta para tener la app completa (avisos, instalar). Sin sesión, a la portada.
async fn listo(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, StatusCode> {
    let Some(cliente_id) = cliente_sesion(&state, &headers).await else {
        return Ok(Redirect::to("/").into_response());
    };
    let Some(cliente) = db::monedero::monedero(&state.pool, cliente_id).await.map_err(|e| {
        tracing::error!("DB monedero {cliente_id}: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    else {
        return Ok(Redirect::to("/").into_response());
    };

    let tmpl = state.tmpl.get_template("app/listo.html").map_err(|e| {
        tracing::error!("Template app/listo: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let html = tmpl
        .render(context! { nombre => alta::primer_nombre(&cliente.nombre), en_app => true })
        .map_err(|e| {
            tracing::error!("Render app/listo: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    Ok(Html(html).into_response())
}

/// A la portada con un aviso (`?error=`). El texto va codificado: con los acentos tal cual,
/// el navegador lee la cabecera `Location` como Latin-1 y "está" sale "estÃ¡".
pub fn inicio_con_error(mensaje: &str) -> Response {
    Redirect::to(&format!("/?error={}", crate::avisos::codificar_url(mensaje))).into_response()
}

/// Valor de una cookie de la petición.
fn leer_cookie<'a>(headers: &'a HeaderMap, nombre: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|par| par.trim().split_once('='))
        .find(|(n, _)| *n == nombre)
        .map(|(_, valor)| valor)
}

/// Lee el GUID de la cookie `xp_monedero`, si existe y es válido.
fn cookie_monedero(headers: &HeaderMap) -> Option<Uuid> {
    leer_cookie(headers, COOKIE_MONEDERO).and_then(|v| v.parse().ok())
}

/// Token de la cookie de sesión, sin validarlo (eso lo hace la BD).
pub fn token_sesion(headers: &HeaderMap) -> Option<&str> {
    leer_cookie(headers, COOKIE_SESION)
}

/// Cliente de la sesión del celular, si tiene una válida. Un error de BD cuenta como
/// "sin sesión" (se registra en el log): la app sigue funcionando sin ella.
pub async fn cliente_sesion(state: &AppState, headers: &HeaderMap) -> Option<Uuid> {
    let token = token_sesion(headers)?;
    db::celulares::cliente_de_sesion(&state.pool, token)
        .await
        .inspect_err(|e| tracing::error!("cliente_de_sesion: {e}"))
        .ok()
        .flatten()
}

/// `Secure` solo con HTTPS, para que las cookies funcionen en http://app.localhost.
fn secure(state: &AppState) -> &'static str {
    if state.config.app_url.starts_with("https://") { "; Secure" } else { "" }
}

/// Cookie de sesión: un año, como la sesión en la BD.
pub fn cookie_sesion(state: &AppState, token: &str) -> String {
    format!(
        "{COOKIE_SESION}={token}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax{}",
        secure(state)
    )
}

// ── POST /entrar ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct EntrarForm {
    pub telefono: String,
}

/// Igual que `/saldo` en xplaya.com: con solo el teléfono, el saldo en la misma portada
/// (`SaldoPorTelefono`), no el monedero completo. Los errores vuelven a la portada.
async fn entrar(
    State(state): State<AppState>,
    Form(form): Form<EntrarForm>,
) -> Result<Response, StatusCode> {
    let Some(tel) = monedero::normalizar_telefono(&form.telefono) else {
        return Ok(inicio_con_error("Escribe tu teléfono a 10 dígitos."));
    };
    match monedero::saldo_por_telefono(&state, &tel).await? {
        Some(resultado) => render_inicio(&state, None, Some(resultado)),
        None => Ok(inicio_con_error("Ese teléfono no tiene monedero. Pídelo en caja en tu próxima compra.")),
    }
}

// ── /monedero/:cliente_id ───────────────────────────────────────────────────

/// La misma tarjeta que en xplaya.com, con la PWA activada. Guarda el GUID en una
/// cookie de un año para que `/` lleve directo aquí. Si es el monedero de la sesión,
/// manda a `/` (pasa al abrir una app instalada antes de ligar el celular).
async fn monedero(
    State(state): State<AppState>,
    Path(cliente_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    if cliente_sesion(&state, &headers).await == Some(cliente_id) {
        return Ok(Redirect::to("/").into_response());
    }
    let html = match monedero::render_monedero(&state, cliente_id, true, false).await {
        Ok(html) => html,
        // GUID inexistente (o el cliente salió del programa): se borra la cookie para
        // que `/` no vuelva a mandar aquí, y se muestra la portada.
        Err(StatusCode::NOT_FOUND) => {
            let borrar = format!("{COOKIE_MONEDERO}=; Path=/; Max-Age=0");
            return Ok(([(header::SET_COOKIE, borrar)], Redirect::to("/")).into_response());
        }
        Err(e) => return Err(e),
    };

    // HttpOnly: el JavaScript de la página no la necesita.
    let cookie = format!(
        "{COOKIE_MONEDERO}={cliente_id}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax{}",
        secure(&state)
    );
    Ok(([(header::SET_COOKIE, cookie)], html).into_response())
}

// ── /monedero/:cliente_id/manifest.webmanifest ──────────────────────────────

/// Manifest de la PWA. Es por cliente para que, al abrir la app instalada, entre
/// directo a su monedero (`start_url`), aun en iPhone, donde la app instalada no
/// comparte cookies con Safari. `id` es fijo: para el celular siempre es la misma app.
async fn manifest(State(state): State<AppState>, Path(cliente_id): Path<Uuid>) -> Response {
    manifest_json(&state, &format!("/monedero/{cliente_id}"))
}

/// Manifest para quien tiene el celular ligado: la app abre en `/`, que muestra su
/// monedero si hay sesión o le pide su huella si no (en iPhone, la primera vez que abre
/// la app instalada).
async fn manifest_sesion(State(state): State<AppState>) -> Response {
    manifest_json(&state, "/")
}

fn manifest_json(state: &AppState, start_url: &str) -> Response {
    let manifest = serde_json::json!({
        // La app se declara a sí misma: así `navigator.getInstalledRelatedApps()` le dice a
        // Chrome de Android, desde el navegador, que ya está instalada (aviso de instalar).
        "related_applications": [
            { "platform": "webapp", "url": format!("{}/manifest.webmanifest", state.config.app_url) }
        ],
        "id": "/",
        "name": "Monedero xplaya",
        "short_name": "xplaya",
        "description": "Tu monedero de la Papelería xplaya: saldo, vencimientos y código para caja.",
        "lang": "es-MX",
        "start_url": start_url,
        "scope": "/",
        "display": "standalone",
        "orientation": "portrait",
        // Compartir a la app (Android): fotos, documentos, textos o links desde otra app abren
        // el chat con eso listo para mandar. El POST lo atiende el service worker
        // (`static/app/sw.js`); los archivos nunca pasan por la memoria del servidor.
        "share_target": {
            "action": "/chat/compartir",
            "method": "POST",
            "enctype": "multipart/form-data",
            "params": {
                "title": "title",
                "text": "text",
                "url": "url",
                "files": [{ "name": "files", "accept": ["*/*"] }]
            }
        },
        "background_color": "#231916",
        "theme_color": "#231916",
        "icons": [
            // Los mismos íconos que el manifest de xplaya.com, incluida la versión maskable de
            // 192 px: sin ella, Android puede tomar la normal y meterla en un círculo blanco.
            { "src": "/static/img/favicon/web-app-manifest-192x192.png?v=4", "sizes": "192x192", "type": "image/png", "purpose": "any" },
            { "src": "/static/img/favicon/web-app-manifest-192x192.png?v=4", "sizes": "192x192", "type": "image/png", "purpose": "maskable" },
            { "src": "/static/img/favicon/web-app-manifest-512x512.png?v=4", "sizes": "512x512", "type": "image/png", "purpose": "any" },
            { "src": "/static/img/favicon/web-app-manifest-512x512.png?v=4", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
        ]
    });
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        manifest.to_string(),
    )
        .into_response()
}

// ── POST /salir ─────────────────────────────────────────────────────────────

/// Cierra la sesión de este celular (la passkey sigue ligada: puede volver a entrar con
/// su huella) y olvida el último monedero abierto.
async fn salir(State(state): State<AppState>, headers: HeaderMap) -> Response {
    cerrar_sesion_y_volver(&state, &headers, "/").await
}

/// "Salir" del carrito de xplaya.com: su sesión es aparte de la de la app (cada dominio la
/// suya), así que se cierra aquí y regresa al carrito.
pub async fn salir_sitio(State(state): State<AppState>, headers: HeaderMap) -> Response {
    cerrar_sesion_y_volver(&state, &headers, "/carrito").await
}

async fn cerrar_sesion_y_volver(state: &AppState, headers: &HeaderMap, destino: &str) -> Response {
    if let Some(token) = leer_cookie(headers, COOKIE_SESION)
        && let Err(e) = db::celulares::cerrar_sesion(&state.pool, token).await
    {
        tracing::error!("cerrar_sesion: {e}");
    }
    let mut resp = Redirect::to(destino).into_response();
    for nombre in [COOKIE_SESION, COOKIE_MONEDERO] {
        if let Ok(v) = HeaderValue::from_str(&format!("{nombre}=; Path=/; Max-Age=0")) {
            resp.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    resp
}

// ── POST /passkey/entrar/* ──────────────────────────────────────────────────

/// Reto para entrar con la passkey. No dice de quién: el celular ofrece la que tenga
/// para este dominio (passkey descubrible).
pub async fn entrar_inicio(State(state): State<AppState>) -> Response {
    match state.webauthn.start_discoverable_authentication() {
        Ok((opciones, estado)) => {
            let id = state.entradas.guardar(estado);
            Json(serde_json::json!({ "id": id, "opciones": opciones })).into_response()
        }
        Err(e) => {
            tracing::error!("start_discoverable_authentication: {e:?}");
            error_json(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo preparar la entrada. Intenta de nuevo.")
        }
    }
}

#[derive(Deserialize)]
pub struct EntrarFin {
    id: Uuid,
    credencial: PublicKeyCredential,
}

pub async fn entrar_fin(State(state): State<AppState>, Json(body): Json<EntrarFin>) -> Response {
    let Some(estado) = state.entradas.tomar(body.id) else {
        return error_json(StatusCode::GONE, "Pasó mucho tiempo. Toca el botón otra vez.");
    };
    let sin_monedero = || error_json(
        StatusCode::UNAUTHORIZED,
        "Ese acceso ya no está ligado a un monedero. Vuelve a ligar tu celular desde un recibo.",
    );

    let Ok((_, credential_id)) = state.webauthn.identify_discoverable_authentication(&body.credencial) else {
        return sin_monedero();
    };
    let (celular_id, mut passkey) = match db::celulares::por_credencial(&state.pool, credential_id).await {
        Ok(Some(c)) => c,
        Ok(None) => return sin_monedero(),
        Err(e) => {
            tracing::error!("por_credencial: {e}");
            return error_json(StatusCode::INTERNAL_SERVER_ERROR, "Algo falló de nuestro lado. Intenta de nuevo.");
        }
    };

    let resultado = match state.webauthn.finish_discoverable_authentication_v2(&body.credencial, estado, &passkey) {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("finish_discoverable_authentication: {e:?}");
            return error_json(StatusCode::UNAUTHORIZED, "No se pudo comprobar tu huella. Intenta de nuevo.");
        }
    };

    // El contador de la passkey se guarda solo si cambió.
    let cambio = passkey.update_credential(&resultado) == Some(true);
    let sesion = async {
        db::celulares::registrar_uso(&state.pool, celular_id, cambio.then_some(&passkey)).await?;
        let mut conn = state.pool.acquire().await?;
        db::celulares::crear_sesion(&mut conn, celular_id).await
    };
    match sesion.await {
        Ok(token) => {
            let cookie = cookie_sesion(&state, &token);
            ([(header::SET_COOKIE, cookie)], Json(serde_json::json!({ "ir": "/" }))).into_response()
        }
        Err(e) => {
            tracing::error!("crear_sesion: {e}");
            error_json(StatusCode::INTERNAL_SERVER_ERROR, "Algo falló de nuestro lado. Intenta de nuevo.")
        }
    }
}

// ── /robots.txt ─────────────────────────────────────────────────────────────

/// La app solo tiene datos personales: nada que indexar.
#[derive(Deserialize)]
struct UsoComoApp {
    sistema: Option<String>,
}

/// POST /celular/uso — la app se abrió desde el ícono (`display-mode: standalone`). La manda
/// `app.js` a lo más una vez al día; sin sesión no hay celular que marcar. Siempre 204 con
/// sesión: no hay nada que decirle al celular.
async fn uso_como_app(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UsoComoApp>,
) -> StatusCode {
    let Some(token) = token_sesion(&headers) else { return StatusCode::UNAUTHORIZED };
    let celular = match db::celulares::celular_de_sesion(&state.pool, token).await {
        Ok(Some(id)) => id,
        Ok(None) => return StatusCode::UNAUTHORIZED,
        Err(e) => {
            tracing::error!("celular_de_sesion: {e}");
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };
    let sistema = body.sistema.as_deref().filter(|s| sistema_valido(s));
    match db::celulares::registrar_como_app(&state.pool, celular, sistema).await {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(e) => {
            tracing::error!("registrar_como_app: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// "Android 15", "iOS 18.1": corto y sin nada raro, porque lo escribe el celular.
fn sistema_valido(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '.')
}

async fn robots_txt() -> Response {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "User-agent: *\nDisallow: /\n",
    )
        .into_response()
}

