use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Html,
};
use minijinja::context;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    db::{self, pedidos, productos::ProductoEnlace},
    models::pedido::CrearPedidoRequest,
    routes::app::cliente_sesion,
};

#[derive(Deserialize)]
pub struct CarritoParams {
    /// Enlace de carrito lleno: `1124x2,1229x1` (número de producto × cantidad).
    pub p: Option<String>,
}

/// Un producto del enlace con su cantidad, listo para `$store.carrito.combinar`.
#[derive(Serialize)]
struct ItemEnlace {
    #[serde(flatten)]
    producto: ProductoEnlace,
    cantidad: i32,
}

const MAX_PRODUCTOS_ENLACE: usize = 50;
const MAX_CANTIDAD_ENLACE: i32 = 999;

/// `1124x2,1229` → `[(1124, 2), (1229, 1)]`. Sin cantidad es 1; un producto repetido se suma.
/// Lo que no se entiende se ignora: el enlace lo arma una IA y el cliente revisa el carrito.
fn leer_enlace(p: &str) -> Vec<(i32, i32)> {
    let mut items: Vec<(i32, i32)> = Vec::new();
    for parte in p.split(',') {
        let (nid, cantidad) = parte.trim().split_once(['x', 'X']).unwrap_or((parte.trim(), "1"));
        let (Ok(nid), Ok(cantidad)) = (nid.trim().parse::<i32>(), cantidad.trim().parse::<i32>()) else {
            continue;
        };
        if nid <= 0 || cantidad <= 0 {
            continue;
        }
        let cantidad = cantidad.min(MAX_CANTIDAD_ENLACE);
        if let Some(item) = items.iter_mut().find(|i| i.0 == nid) {
            item.1 = (item.1 + cantidad).min(MAX_CANTIDAD_ENLACE);
        } else if items.len() < MAX_PRODUCTOS_ENLACE {
            items.push((nid, cantidad));
        }
    }
    items
}

/// Con `?p=` llega un enlace de carrito lleno (lo arman las IAs, ver `llms_txt`): nombres y
/// precios salen de la base, nunca del enlace, y el navegador los combina con su carrito.
/// Si el celular ya entró con su huella en la app, la cookie de sesión también llega aquí
/// (es de `xplaya.com`): el carrito muestra a nombre de quién va y no pide datos.
pub async fn pagina(
    State(state): State<AppState>,
    Query(params): Query<CarritoParams>,
    headers: HeaderMap,
) -> Result<Html<String>, StatusCode> {
    let pedidos_enlace = params.p.as_deref().map(leer_enlace).unwrap_or_default();
    let mut enlace: Vec<ItemEnlace> = Vec::new();
    let mut no_disponibles: Vec<i32> = Vec::new();
    if !pedidos_enlace.is_empty() {
        let nids: Vec<i32> = pedidos_enlace.iter().map(|i| i.0).collect();
        let mut productos = db::productos::para_enlace(&state.pool, &nids).await.map_err(|e| {
            tracing::error!("Productos del enlace de carrito: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
        // En el orden del enlace.
        for (nid, cantidad) in pedidos_enlace {
            match productos.iter().position(|p| p.nid == nid) {
                Some(i) => enlace.push(ItemEnlace { producto: productos.swap_remove(i), cantidad }),
                None => no_disponibles.push(nid),
            }
        }
    }

    let nombre = match cliente_sesion(&state, &headers).await {
        Some(id) => db::altas::nombre_cliente(&state.pool, id).await.unwrap_or_else(|e| {
            tracing::error!("Nombre del cliente {id}: {e}");
            None
        }),
        None => None,
    };
    let html = state
        .tmpl
        .get_template("carrito/index.html")
        .and_then(|t| t.render(context! { nombre, enlace, no_disponibles }))
        .map_err(|e| {
            tracing::error!("Error template carrito: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    Ok(Html(html))
}

/// Responde solo 201, sin identificadores: la ruta es pública y reutiliza al cliente por su
/// teléfono, así que devolver su GUID (o el del pedido, cuya cotización enlaza al monedero)
/// dejaría ver el monedero de cualquiera con solo saber su número.
pub async fn crear_pedido(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CrearPedidoRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    if req.items.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "El carrito está vacío.".into()));
    }
    if req.items.iter().any(|i| i.cantidad <= Decimal::ZERO) {
        return Err((StatusCode::BAD_REQUEST, "Revisa las cantidades de tu carrito.".into()));
    }
    // Con sesión de la app: a nombre de ese cliente, sin nombre ni teléfono.
    if let Some(cliente_id) = cliente_sesion(&state, &headers).await {
        let pedido_uid = pedidos::crear_para_cliente(&state.pool, cliente_id, &req.items)
            .await
            .map_err(|e| {
                tracing::error!("Error creando pedido con sesión: {}", e);
                (StatusCode::INTERNAL_SERVER_ERROR, "Error interno del servidor.".into())
            })?;
        state.avisos.pedido_nuevo(&state.pool, &state.config.site_url, pedido_uid, "xplaya.com");
        return Ok(StatusCode::CREATED);
    }

    // Normalizar teléfono: solo dígitos, últimos 10
    let tel: String = req.telefono.chars().filter(|c| c.is_ascii_digit()).collect();
    let tel = if tel.len() >= 10 { tel[tel.len() - 10..].to_string() } else { tel };

    if tel.len() != 10 {
        return Err((StatusCode::BAD_REQUEST, "El teléfono debe tener 10 dígitos.".into()));
    }
    if req.nombre.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "El nombre es requerido.".into()));
    }

    let pedido_uid = pedidos::crear(&state.pool, req.nombre.trim(), &tel, &req.items)
        .await
        .map_err(|e| {
            tracing::error!("Error creando pedido: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno del servidor.".into())
        })?;

    state.avisos.pedido_nuevo(&state.pool, &state.config.site_url, pedido_uid, "xplaya.com");
    Ok(StatusCode::CREATED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enlace_de_carrito() {
        assert_eq!(leer_enlace("1124x2,1229x1"), vec![(1124, 2), (1229, 1)]);
        assert_eq!(leer_enlace(" 1124X2 , 1229 "), vec![(1124, 2), (1229, 1)]);
        assert_eq!(leer_enlace("5x1,5x2"), vec![(5, 3)]);
    }

    #[test]
    fn enlace_con_basura() {
        assert!(leer_enlace("").is_empty());
        assert_eq!(leer_enlace("abc,5x-1,5x0,-3x1,5x1.5,<script>,7x2"), vec![(7, 2)]);
        assert_eq!(leer_enlace("5x99999,5x99999"), vec![(5, MAX_CANTIDAD_ENLACE)]);
        let muchos: Vec<String> = (1..=80).map(|n| n.to_string()).collect();
        assert_eq!(leer_enlace(&muchos.join(",")).len(), MAX_PRODUCTOS_ENLACE);
    }
}
