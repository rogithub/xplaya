# CLAUDE.md — xplaya

Tienda en línea pública de la papelería, en **https://xplaya.com**.

Reemplaza `papeleria-ecomerce-web` (Angular 21 SSR) + `papeleria-ecomerce-api` (ASP.NET Core). El nuevo proyecto es Rust puro: accede directamente a PostgreSQL con sqlx, sin la capa intermedia del API .NET. El frontend está en discusión — ver sección Stack.

---

## Repos relacionados

| Repo | Ruta local | Rol |
|---|---|---|
| **xplaya** | `/mnt/storage/data/code/xplaya` | Este proyecto — reemplaza web + api |
| **papeleria-ecomerce-web** | `/mnt/storage/data/code/papeleria-ecomerce-web` | Predecesor — Angular 21 SSR (referencia) |
| **papeleria-ecomerce-api** | `/mnt/storage/data/code/papeleria-ecomerce-api` | Predecesor — ASP.NET Core API (referencia) |
| **Ro.Inventario.Core** | `/mnt/storage/data/code/inventario_papeleria/Ro.Inventario.Core` | Esquema y entidades — leer para entender el dominio y la BD (proyecto local dentro de inventario_papeleria) |
| **inventario_papeleria** | `/mnt/storage/data/code/inventario_papeleria` | POS interno — comparte la misma BD PostgreSQL |
| **Ro.Inventario.Charts** | `/mnt/storage/data/code/Ro.Inventario.Charts` | Referencia directa de arquitectura Rust para este proyecto |
| **k3s-manifests** | `/mnt/storage/data/code/k3s-manifests` | GitOps — ArgoCD, deployments del cluster |

---

## Arquitectura general

```mermaid
graph TD
    Browser["Navegador"]
    Axum["xplaya\nRust + Axum"]
    DB[("PostgreSQL\ninventario_papeleria")]
    Minio["MinIO\ncntnt.xplaya.com"]
    Superset["Superset\nAnalytics"]

    Browser -->|HTTP| Axum
    Axum -->|sqlx queries| DB
    Browser -->|imágenes| Minio
    DB -->|solo lectura| Superset

    subgraph "Cluster k3s — namespace papeleria"
        Axum
    end
```

---

## Stack

**Backend**
- Rust + Axum — servidor HTTP
- sqlx — queries SQL crudas a PostgreSQL (sin ORM)
- Minijinja — templates HTML SSR

**Frontend**
- HTMX — interacciones servidor: paginación, búsqueda incremental, envío de pedidos, consulta de saldo
- Alpine.js — estado cliente: carrito en localStorage, badge del header, toggles de UI
- Bulma — CSS puro sin JS propio, cargado desde CDN
- Sin build step — los tres desde CDN en el template base

**Infra**
- PostgreSQL compartida — base `inventario_papeleria`
- Despliegue: contenedor OCI amd64 en k3s (cluster x86) vía ArgoCD
- Namespace: `papeleria` (mismo que el predecessor)

---

## Estructura del proyecto

```
xplaya/
├── src/
│   ├── main.rs              # Startup: config, pool, router, middleware
│   ├── config.rs            # Variables de entorno (DATABASE_URL, PORT, etc.)
│   ├── db/
│   │   ├── mod.rs           # Pool de conexiones sqlx
│   │   ├── productos.rs     # Queries de catálogo
│   │   ├── pedidos.rs       # Crear cliente + pedido
│   │   └── monedero.rs      # Balance y historial de cashback
│   ├── routes/
│   │   ├── mod.rs           # Registro de todas las rutas
│   │   ├── productos.rs     # GET /productos, GET /productos/:id
│   │   ├── carrito.rs       # GET /carrito, POST /pedidos
│   │   ├── monedero.rs      # GET /monedero/:guid, GET /saldo, GET /recibo/:guid
│   │   └── pages.rs         # GET /resena, GET /terminos (páginas estáticas)
│   └── models/
│       ├── mod.rs
│       ├── producto.rs      # Structs de producto
│       ├── pedido.rs        # Structs de pedido / request
│       └── monedero.rs      # Structs de cashback
├── templates/
│   ├── base.html            # Layout: Bulma + HTMX + Alpine desde CDN
│   ├── productos/
│   │   ├── lista.html
│   │   ├── detalle.html
│   │   └── partials/
│   │       ├── card.html        # Fragmento HTMX — tarjeta de producto
│   │       └── paginacion.html  # Fragmento HTMX — controles de paginación
│   ├── carrito/
│   │   └── index.html
│   ├── monedero/
│   │   ├── app.html         # Monedero del cliente
│   │   ├── saldo.html       # Consulta de saldo
│   │   └── recibo.html      # Ticket de venta
│   └── pages/
│       ├── resena.html
│       └── terminos.html
├── static/
│   └── css/
│       └── main.css         # Estilos propios mínimos (todo lo demás es Bulma)
├── Containerfile            # Multi-stage; cross-compila (amd64 hoy, arm64 si se pide)
├── .env.example
└── CLAUDE.md
```

Los fragmentos que HTMX reemplaza viven en `templates/*/partials/`.  
Un archivo por tema en `db/` y un archivo por grupo de rutas en `routes/`.

---

## Páginas a implementar

### Heredadas de `papeleria-ecomerce-web`

| Ruta | Descripción |
|---|---|
| `/` → `/productos` | Redirect |
| `/productos` | Catálogo con paginación y búsqueda |
| `/productos/:id` | Detalle de producto |
| `/carrito` | Carrito de compras — envía pedido sin auth, o lo manda escrito por WhatsApp. `?p=1124x2,1229x1` (número de producto × cantidad) lo abre lleno: son los enlaces que arman las IAs (`llms.txt`) |
| `/resena` | Página de reseñas/testimonios |
| `/logo-oficial` | Logos oficiales (3 versiones en SVG) con descargas y pruebas de color. Página autocontenida y `noindex`; la genera el skill `logo-designer`, no se edita a mano |

### Nuevas — vistas públicas del POS (migradas fuera del POS)

| Ruta | GUID es... | Descripción | Origen en POS (retirada el 26 sep 2026) |
|---|---|---|---|
| `/recibo/{guid}` | `Ajustes.Id` | Ticket de venta | `/Recibo/{id:guid}` |
| `/cotizacion/{guid}` | `Pedidos.Id` | Cotización/pedido | `/Cotizacion/{id:guid}` |
| `/monedero/{guid}` | `Clientes.Id` | Monedero del cliente (cashback) | `/App/{clienteId:guid}` |
| `/saldo` | — | Busca cliente por teléfono → solo saldo y vencimiento, nombre tapado (no lleva a `/monedero/{guid}`) | `/saldo` |
| `/terminos` | — | Lee `Settings`: `DIAS_VIGENCIA_MONEDERO`, `TIPO_CAMBIO_MONEDERO` | `/Terminos` |

**Ninguna ruta requiere autenticación.** El acceso al monedero se protege solo con el GUID del cliente.

---

## Endpoints de API actuales (referencia del predecesor)

| Método | Path | Descripción |
|---|---|---|
| `GET` | `/api/productos` | Lista paginada (`pagina`, `rows`, `search?`) |
| `GET` | `/api/productos/{id}` | Detalle de producto |
| `POST` | `/api/pedidos` | Crea pedido; crea `Clientes` si el teléfono no existe |

`POST /api/pedidos` recibe `{ nombre, telefono, items[] }` → devuelve `{ pedidoId, pedidoUid, clienteId }`.  
Si el teléfono ya existe en `Clientes`, reutiliza ese registro.

---

## Base de datos

El esquema canónico está en `inventario_papeleria/Ro.Inventario.Core/dbscripts/postgresql_inventario.sql`.

### Tablas clave para este proyecto

| Tabla | Descripción |
|---|---|
| `Clientes` | Clientes. `Telefono` único y requerido. `Email` único y nullable. Sin auth. |
| `Pedidos` | Cotizaciones/pedidos online. `Estatus`: 0=Nuevo, 1=Pagado, 2=Entregado. `Origen`: 0=Tienda, 1=EnLinea. |
| `Ajustes` | Ventas del POS. `TipoAjuste`: 0=Venta, 1=Merma, 2=IngresoSinCompra. |
| `AjustesProductos` | Líneas de cada venta. |
| `MonederoGenerados` | Cashback generado por venta. Tiene `FechaExpiracion`. |
| `MonederoRedimidos` | Cashback usado. |
| `v_ajuste_producto_monedero` | Vista: `DineroDigitalDisponible` y `DineroDigitalGastado` por entrada. |
| `v_ventas_monedero` | Vista: cashback agrupado por venta (`AjusteId`). |

### Enums (columnas INT)

| Columna | Valores |
|---|---|
| `Ajustes.TipoAjuste` | `0`=Venta, `1`=Merma, `2`=IngresoSinCompra |
| `Pedidos.Estatus` | `0`=Nuevo, `1`=Pagado, `2`=Entregado |
| `Pedidos.Origen` | `0`=Tienda, `1`=EnLinea |
| `Contactos.Tipo` | `0`=Cliente, `1`=Proveedor |

### Tabla ShortUrls — acortador de URLs

```sql
CREATE TABLE ShortUrls (
    Code        VARCHAR(10)  PRIMARY KEY,  -- base62 aleatorio, ej: "xK9mPq"
    Tipo        VARCHAR(20)  NOT NULL,     -- 'recibo' | 'cotizacion' | 'monedero'
    TargetId    UUID         NOT NULL,
    FechaCreado TIMESTAMP    NOT NULL DEFAULT NOW()
);
```

- URL pública: `xplaya.com/r/{code}` → redirect 301 al destino completo
- **xplaya** genera el código y hace el redirect (ruta `GET /r/:code`)
- **El POS** inserta en `ShortUrls` al crear una venta o pedido
- El POS muestra la URL completa en su UI; el botón "Copiar para cliente" usa la URL corta
- Documentar también en `inventario_papeleria/Ro.Inventario.Core/dbscripts/postgresql_inventario.sql`

### Trampas críticas del dominio

**JOIN que multiplica pagos — nunca hacer esto:**
```sql
-- MAL: si el ticket tiene 8 productos, SUM(Pago) se multiplica 8 veces
SELECT SUM(a.Pago) FROM Ajustes a JOIN AjustesProductos ap ON a.Id = ap.AjusteId
```
Calcular pagos solo desde `Ajustes`; datos de líneas desde `AjustesProductos` en subqueries separados.

**Stock — nunca reconstruirlo.** Usar siempre `v_stock` o `v_inventario`.

**Ingresos trasladados:** servicios donde `PrecioCompraPromedio = PrecioVenta` no son ganancia real. Ver `v_ingresos_trasladados`.

---

## Despliegue

- Namespace k3s: `papeleria`
- NodePort: **30517**
- Imagen: `ghcr.io/rogithub/...` (amd64), siempre `latest`
- Variables de entorno: `DATABASE_URL` (connection string PostgreSQL)
- Manifiestos en `k3s-manifests/workloads/papeleria/`
- Secrets vía SealedSecrets — **nunca commitear secrets en texto plano**

---

## Variables de entorno

| Variable | Requerida | Default | Descripción |
|---|---|---|---|
| `DATABASE_URL` | Sí | — | `postgres://user:pass@host/inventario_papeleria` |
| `PORT` | No | `3000` | Puerto HTTP — nunca hardcodeado, k3s asigna el NodePort externamente |
| `APP_URL` | No | `https://app.xplaya.com` | URL de la app de clientes (PWA del monedero). Las peticiones con ese `Host` van a `routes/app.rs`; el resto, al sitio. En desarrollo: `http://app.localhost:3000` |
| `PASSKEY_RP_ID` | No | `xplaya.com` | Dominio de las passkeys de la app (RP ID de WebAuthn). En desarrollo: `app.localhost` |
| `KIOSKO_TOKEN` | No | — | Token del kiosko de la tienda (`app.xplaya.com/kiosko`): se activa una vez con `/kiosko/activar?t=TOKEN` y firma los QR de 30 s. Vacío: kiosko apagado. Va en SealedSecret |
| `KIOSKO_API_TOKEN` | No | — | API "mostrar en el kiosko" (`routes/kiosko_mostrar.rs`): `POST /kiosko/mostrar/pdf` con `Authorization: Bearer TOKEN` pone una página de un PDF en la pantalla del kiosko (la usa el agente del POS). Aparte de `KIOSKO_TOKEN`, que firma los QR. Necesita `pdftoppm`/`pdfinfo` (poppler-utils, en el Containerfile). Vacío: API apagada. SealedSecret `xplaya-kiosko-api` (`k3s-manifests/scripts/sellar-kiosko-api-xplaya.sh`) |
| `VAPID_PRIVATE_KEY` | No | — | Llave privada VAPID de las notificaciones Web Push (`src/push.rs`), base64url de 32 bytes; la pública se deriva de ella. Vacía: la app no ofrece notificaciones. Una por ambiente; la de producción va en SealedSecret. Cómo generarla: `.env.example` |
| `NATS_URL` / `NATS_USUARIO` / `NATS_PASSWORD` | No | `nats://nats.nats.svc.cluster.local:4222` / — / — | Usuario `xplaya` de NATS: lee el consumer `xplaya` del stream `NOTIFICACIONES` para entregar avisos al instante (`src/push.rs`), publica `avisos.papeleria-kiosko` (código del kiosko) y `avisos.pedidos` (pedido en línea) para el celular de la papelería por el puente `nats-ntfy` (`src/avisos.rs`), y escucha `caja.cuenta`, la cuenta de la caja en vivo para la app (`src/caja.rs`), e `impresion.autorizada`, los trabajos del autoservicio de impresión que la caja autorizó (`src/autoservicio.rs`; sin NATS, los encuentra revisando la tabla cada 20 s). También lee el consumer `xplaya` del stream `CHAT` y guarda el chat en `Mensajes` (`src/chat/`, diseño en `CHAT.md`). Sin usuario, solo la revisión de la tabla cada 2 minutos y sin avisos a la papelería. SealedSecret `xplaya-nats` |
| `MINIO_ENDPOINT` / `MINIO_USUARIO` / `MINIO_PASSWORD` | No | `http://minio.minio-system.svc.cluster.local:9000` / — / — | Autoservicio de impresión (`src/minio.rs`, `routes/imprimir.rs`): usuario `xplaya-impresiones` de MinIO, que solo lee, escribe y borra en los buckets `papeleria-impresiones` (PDFs de clientes, 7 días; sin respaldo a R2), `papeleria-anuncios` (imágenes de los anuncios del kiosko, `routes/anuncio.rs`), `papeleria-chat` (archivos del chat, 90 días, sin respaldo a R2; `CHAT.md`) y `papeleria-perfiles` (fotos de Mi perfil, sin vencimiento, con respaldo a R2; `routes/perfil.rs`). Sin usuario: no aparecen la pestaña Imprimir, "Tu anuncio en la tienda" ni la foto de Mi perfil. SealedSecret `xplaya-minio` (`k3s-manifests/scripts/minio-xplaya.sh`: los cuatro buckets, sus vencimientos y la política; `--clave` cambia la contraseña y la sella) |
| `FOTOS_LLAVE_PRIVADA` | No | — | Fotos en la app (`src/fotos.rs`, `routes/fotos.rs`): llave Ed25519 (base64url, 32 bytes) que firma el permiso con el que el celular manda sus fotos de credencial o polaroid **directo a imagina** (`GET /fotos/permiso`). imagina tiene la pública (`XPLAYA_LLAVE_PUBLICA`). El estado del pedido llega por NATS `imagina.pedidos` (stream IMAGINA, consumer `xplaya`) a la tabla `PedidosFotos`. Vacía: no hay Fotos. SealedSecret `xplaya-fotos` (`k3s-manifests/scripts/sellar-fotos-xplaya.sh`) |
| `LOKI_URL` | No | `http://loki.monitoring.svc.cluster.local:3100/loki/api/v1/push` | Cada trabajo impreso por el autoservicio se registra en Loki como los de la PC de la papelería (`job="papeleria-pc"`, `tipo="impresion"`). Vacía: no se registra (en desarrollo, déjala vacía para no mezclar pruebas en los tableros) |
| `KEYCLOAK_ISSUER` / `KEYCLOAK_CLIENT_SECRET` | No | — / — | "Entrar con Google" (`src/google.rs`, `routes/google.rs`) por el Keycloak del cluster (realm `xplaya`, cliente `xplaya`, Google como proveedor), para celulares que no pueden crear passkey (Android sin bloqueo de pantalla). Se guarda el `sub` en `ClienteCelulares.GoogleSub`. Sin los dos: el botón no aparece. En desarrollo, realm `xplaya-dev`; el secreto de producción va en SealedSecret |
| `CONTENT_BASE_URL` | No | `https://cntnt.xplaya.com` | Base URL de imágenes en MinIO. Sin cliente MinIO — solo construcción de URL: `{CONTENT_BASE_URL}/papeleria-fotos-productos/{filename}` |

Si `CONTENT_BASE_URL` no está definida, las imágenes no se muestran — comportamiento aceptable en desarrollo local.  
Copiar `.env.example` a `.env` para desarrollo. `.env` está en `.gitignore`.

## Desarrollo local

```bash
cp .env.example .env   # completar DATABASE_URL
cargo run
# http://localhost:3000       → sitio (xplaya.com)
# http://app.localhost:3000   → app de clientes (con APP_URL=http://app.localhost:3000)
```

### Dos dominios, un servidor

`main.rs` arma dos routers y elige uno por el `Host` de cada petición: `app.xplaya.com` va a
`routes/app.rs` (PWA del monedero, layout `templates/app/base.html`, sin Bulma) y todo lo demás al
sitio. Diseño completo de la app en `APP_MONEDERO.md`.

La app usa sesiones con passkey (`src/passkeys.rs`, `routes/alta.rs`, `db/celulares.rs`). Para
probar el alta en desarrollo: `APP_URL=http://app.localhost:3000 PASSKEY_RP_ID=app.localhost`, y el
recibo de una venta de la última semana. Para el kiosko: `KIOSKO_TOKEN=lo-que-sea`, abrir
`http://app.localhost:3000/kiosko/activar?t=lo-que-sea`. El código de 4 dígitos de cada solicitud
está en `KioskoSolicitudes` (en el POS sale en el aviso flotante). Las tablas (`ClienteCelulares`, `CelularSesiones`,
`AltasRecibo`) y `fn_asignar_cliente_venta` se definen en el repo del POS.

## Calidad de código — Clippy

Correr antes de cada commit:

```bash
cargo clippy
```

- **No usar `#![deny(clippy::all)]`** en el código — convierte warnings en errores y cada versión nueva de Clippy puede agregar reglas que bloqueen la compilación sin razón de negocio.
- Si un lint específico no aplica al contexto, silenciarlo en la línea con `#[allow(clippy::nombre_del_lint)]`, nunca globalmente.
- El patrón idiomático para `if let` anidados es colapsarlos con `&&`: `if let Some(v) = x && let Ok(d) = v.parse() { ... }`.

---

## Modo de trabajo con AI

- **Avance real**: construir el proyecto a ritmo normal. Mezclar conceptos está bien — el objetivo es tener algo funcionando, no aislar temas.
- **Explicar al escribir**: al introducir algo nuevo (Rust, Axum, sqlx, HTMX, Alpine), explicar brevemente qué hace y por qué se usa aquí. Sin pausas formales.
- **El usuario pregunta**: no hacer preguntas de comprensión. El usuario revisa el código, pregunta cuando algo no queda claro.
- **REVISIONES.md**: actualizar después de cada commit — qué archivos mirar, qué hace el cambio. Entradas más recientes arriba.
- **PLAN_DE_DESARROLLO.md**: hoja de ruta con pasos. Marcar cada paso como completado al terminarlo.
- **El usuario dirige**: proponer opciones ante decisiones de diseño, no tomarlas solo.
- **Claridad sobre sofisticación**: no abstraer hasta que la repetición lo justifique.

---

## Convenciones

- Código en inglés (variables, funciones, módulos); textos de UI en español.
- Un archivo por "tema" en `db/` (e.g., `db/productos.rs`, `db/pedidos.rs`, `db/monedero.rs`).
- Un handler por ruta en `routes/`.
- Templates en `templates/`; fragmentos HTMX en `templates/partials/`.
- CSS/JS propio (mínimo) en `static/`; librerías externas desde CDN — no bundlear.
- Rust: código explícito sobre abstracciones elegantes — este es un proyecto de práctica, no aprendizaje, pero la claridad sigue siendo prioritaria.
- No añadir capas de abstracción que no aporten funcionalidad real.
- Images siempre `latest` (proyecto propio, un solo consumer).
- `/static` se sirve con caché `immutable` de un año. **CSS y JS** se enlazan con `{{ estatico("css/app.css") }}`: el servidor les pone la huella de su contenido (`?h=…`, `src/estaticos.rs`), así que no hay que versionarlos a mano, y un archivo pedido con la huella de otra versión (reinicios) sale con `no-store`. **Imágenes**: si cambias el contenido de una ya publicada, actualiza el `?v=` de cada referencia (por ejemplo `favicon.svg?v=3`).

### Convenciones de templates — URLs y escape

Minijinja auto-escapa `/` a `&#x2f;` en variables de tipo `String`. Regla:

| Origen de la URL | Qué hacer en el template |
|---|---|
| `site_url` (global) | Nada — ya viene como `safe_string` desde Rust |
| `format!("{}/ruta/{}", content_base_url, f)` en Rust | Usar `\| safe` en el template: `{{ url \| safe }}` |
| Texto literal en el template (`/static/img/logo.png`) | Nada — el texto literal no se escapa |
| JSON-LD dentro de `<script>` | Usar `\| tojson` — maneja sus propias comillas y marca la salida como safe |

Para sobreescribir metas OG/Twitter por página usar `{% block meta_social %}` y `{% block meta_description %}`, nunca agregar tags duplicados en `{% block head %}`.
