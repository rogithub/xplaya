# ROADMAP — xplaya

> **Cómo usar este archivo:**
> Al iniciar una sesión nueva, lee este archivo primero. Encuentra el primer ⬜ de la lista de trabajo, lee la sección de detalle correspondiente más abajo, y arranca. Al terminar un paso, cámbialo a ✅ y anota en "Notas de sesiones" qué quedó hecho.

---

## Contexto

Papelería física en Playa del Carmen. Rust + Axum + sqlx + Minijinja + HTMX + Alpine.js + Bulma.
La web pública (`xplaya.com`) está en producción: catálogo, carrito/pedidos, monedero, recibos y cotizaciones.

**Proyectos involucrados:**
- `/mnt/storage/data/code/xplaya` — este proyecto (Rust+Axum)
- `/mnt/storage/data/code/inventario_papeleria` — POS, BD PostgreSQL compartida

---

## Lista de trabajo

### Base completada ✅

- ✅ Servidor base (Axum + Minijinja + Bulma/HTMX/Alpine)
- ✅ Catálogo `/productos` con paginación y búsqueda HTMX
- ✅ Detalle `/productos/:id` con galería Alpine
- ✅ Carrito Alpine + `POST /pedidos`
- ✅ Monedero, recibos, cotizaciones, URL cortas (`/app`, `/recibo`, `/cotizacion`, `/r/:code`)
- ✅ Página `/resena`
- ✅ SEO y Open Graph (meta tags, JSON-LD, OG dinámico por página)
- ✅ Soporte kits (compuestos) en catálogo, detalle y recibo
- ✅ Presentaciones de producto (unidad/caja/paquete)
- ✅ Página `/cortinas`
- ✅ Cashback potencial en cotizaciones
- ✅ QR de validación en impresiones de recibos y cotizaciones

### App de clientes (etapa 1: tarjeta del monedero)

Diseño completo en `APP_MONEDERO.md`. Se trabaja en la rama `develop`.

- ✅ Tarjeta de solo lectura con el diseño nuevo (`/monedero/{guid}`, 2026-11-09)
- ✅ `app.xplaya.com` + PWA instalable (2026-11-09)
- ✅ Tablas nuevas, términos y alta con passkey desde el recibo (2026-11-09, en producción el
  2026-11-10)
- ✅ Ver y desligar el celular en la ficha del cliente del POS (2026-11-10; el QR que caduca se
  descartó por ahora, ver `APP_MONEDERO.md`)
- ✅ Kiosko en tienda: QR de 30 s y código por WhatsApp desde el POS (2026-11-10, en producción
  con la Raspberry `chaac`)
- ✅ Menú del kiosko: WiFi para clientes y "te agregamos a WhatsApp" (2026-11-10)
- ✅ Pestaña "Tu reseña" en el kiosko: QR a la reseña de Google (2026-11-10)
- ✅ Pestaña "Haz tu pedido" en el kiosko (2026-11-10); reemplazada el mismo día por "Instala
  nuestra app", con el QR del monedero
- ✅ Pestaña "Nuestro WhatsApp" en el kiosko: QR del contacto de la papelería (2026-11-10)
- ✅ Pestaña "Fotos credencial" en el kiosko: QR a `imagina.xplaya.com/kiosko` (2026-11-10)
- ✅ Inicio del kiosko con Vitrina (monedero + productos al azar con QR) y cuadros (2026-11-10)
- ✅ Tienda dentro de la app: barra Monedero · Tienda · Carrito; el pedido sale a nombre del
  cliente de la sesión, sin pedir datos (2026-11-10)
- ✅ Se quedan separados app.xplaya.com y xplaya.com (2026-11-10); el carrito de xplaya.com
  tiene "Entrar con huella" (su propia sesión) y no pide datos a quien ya tiene la app
- ✅ **Cuenta de la caja en vivo** (2026-11-12): con el cliente elegido al empezar la venta, la app
  muestra la cuenta mientras se arma y al cobrar el monedero ganado y el saldo nuevo; Web Push al
  abrirla y al cobrar si la app no está en pantalla. POS → NATS `caja.cuenta` → SSE. Nota de
  diseño: `inventario_papeleria/docs/decisiones/2026-11-12-cuenta-en-vivo-en-la-app.md`.
- ✅ Notificación "pedido listo" (y "pagado"): Web Push desde la caja; desde el 24 nov 2026 la manda
  el mismo botón "Ya está listo" del POS que marca el pedido (`PedidoListoService`).
- ⬜ Notificaciones de abonos y vencimiento del monedero (diseño en `APP_MONEDERO.md`)
- ⬜ **Recordatorio de pago de servicios** (más adelante): clientes que pagan agua, luz o teléfono
  en la tienda reciben aviso antes de su fecha de corte. Usa la misma tabla `Notificaciones` (un
  tipo nuevo). Falta decidir de dónde sale la fecha: registrada en el POS por servicio del cliente,
  o deducida de sus pagos anteriores.

### Ideas para el kiosko (sin fecha)

- Cuenta en vivo en el kiosko: se hizo en la app de cada cliente en lugar del kiosko (2026-11-12,
  ver "App de clientes"): solo la ve él y no depende de la pantalla pública.
- ✅ **Buscar por número** (2026-11-12): el NID en el teclado de la pantalla muestra el producto en
  grande (fotos, videos de TikTok, precio, presentaciones, si hay). La opción de mandarlo desde el
  POS ("Mostrar en kiosko") quedó para después.
- ✅ **Mostrar un PDF en el kiosko** (2026-12-10): desde la PC de la papelería
  (`app.xplaya.com/kiosko/mostrar`, activada con el token del kiosko) se arrastra un PDF, se elige
  una página y si sale horizontal o girada (↻/↺, para ver la Elo de lado), y el kiosko la enseña
  a toda la pantalla al instante (SSE), con "Cerrar" y 3 minutos de tope. Raya en rojo los 5 mm de
  orilla que las impresoras de la tienda no imprimen y dice el tamaño de la hoja (aviso si no es
  carta, oficio, tabloide ni A4). También por API (`POST /kiosko/mostrar/pdf`, con su propio
  token) para el agente del POS.
- ✅ **Videos de TikTok incrustados** (2026-11-13) en el kiosko y en la página del producto; el POS
  ya solo acepta ligas de TikTok y guarda la completa.
- Imprimir: se descartó un flujo propio en imagina (subir archivos, acomodar fotos, Word a PDF):
  los clientes se atoran y le quitan tiempo a la caja. Lo cubre la pestaña "Nuestro WhatsApp".
- Turnos: se descartó (2026-11-11) un sistema de turnos (tomar turno en el kiosko, seguirlo en la
  app o en una página web sin app, botón "Siguiente" en el POS). Solo hay fila 2 o 3 días al año:
  no justifica tocar POS, kiosko y app, y nadie en caja tendría práctica con el botón. Esos días,
  números de papel. Si la fila se vuelve semanal, retomarlo.
- ⬜ **Carrito con código**: el pedido entra al momento y el teléfono se confirma con un código
  de 4 dígitos por WhatsApp (aviso en el POS y por ntfy, tema `pedidos`; con el puente
  `nats-ntfy`, ver "Avisos a la papelería"). Después: "Entrar con tu
  huella" para quien ya tiene la app.
- ✅ **Productos**: hecho como la Vitrina del inicio (2026-11-10); desde el mismo día muestra el
  inventario lento con más dinero parado.
- ⬜ **Lentos sin foto**: lista en el POS de los productos sin venderse en 60 días y sin foto,
  ordenada por dinero parado, para fotografiar primero esos (la vitrina solo muestra con foto).
- ⬜ **Medir la pantalla**: reporte semanal en Superset (altas de monedero desde el kiosko,
  contactos de WhatsApp, cuántos volvieron a comprar).

### Ganchos para la app: "Mis encargos" (por probar a mano primero)

**Problema (2026-11-13):** la app no tiene clientes reales; solo la tienen instalada los dueños. La
gente no la va a instalar si no le resuelve algo que hoy le cuesta. Se revisaron ideas y salió un
patrón común: **el cliente pide algo, la papelería lo atiende y la app le avisa**. Puede ser una
sola sección "Mis encargos" con estados y notificaciones, para tres servicios:

| Servicio | El cliente | La papelería | La app avisa |
|---|---|---|---|
| Impresiones | manda archivos + "cómo lo quiere" | imprime y acomoda | "Tu impresión está lista" |
| Paquetes | pone la dirección de la tienda a su nombre | lo guarda, foto de la etiqueta | "Tu paquete llegó" |
| Encargos | pega la liga de Amazon / Mercado Libre y paga en efectivo | lo compra con su tarjeta, cobra la diferencia | "Tu encargo llegó" |

**Datos que lo justifican (BD, 10 nov 2025 – 9 nov 2026):** copias e impresión fueron $55,599 de
$210,274 vendidos: **26.4 %** del total y **31.7 %** sin los servicios trasladados (63 pagos de
servicio por $32,702). Aparecen en **3,212 de 5,352 tickets (60 %)**. Imagina (el editor para
acomodar imágenes) no lo usan: quieren mandar los archivos y que la papelería los acomode, como por
WhatsApp. La competencia cercana imprime con chorro de tinta, más lento y cobra aparte el acomodo.

**Plan:**
- ⬜ **Probar paquetes y encargos sin sistema, un mes:** anuncio (letrero, estado de WhatsApp,
  TikTok), un producto en el POS ("Resguardo de paquete $X", "Encargo") y libreta o fotos; avisar
  por WhatsApp. Contar cuántos llegan y cuántos repiten. Antes del anuncio decidir: cuánto se
  cobra, cuántos días se guarda un paquete, si se aceptan paquetes contra entrega y qué
  devoluciones se cubren en los encargos.
- ⬜ **"Mandar a imprimir" en la app (versión mínima):** archivos (compartir desde el celular en
  Android con *share target*; botón "Subir archivo" en cualquiera, porque iPhone no tiene share
  target) + texto libre de cómo lo quiere → MinIO (bucket `papeleria-impresiones`) + tabla
  `TrabajosImpresion` (repo del POS) → aviso por ntfy (`avisos.impresiones`) con liga para ver los
  archivos y botón a WhatsApp → "Listo" → Web Push al cliente. Sin precios, pagos ni panel en el
  POS. Falta decidir: solo clientes con passkey (recomendado), días que se guardan los archivos
  (propuesta: 7 tras "Listo"), tipos y tamaños (PDF, JPG, PNG, HEIC; 10 archivos de 25 MB) y si
  "Listo" se marca también desde el POS.
- 🔄 **Chat de la app con la caja:** diseño cerrado el 19 nov 2026, en `CHAT.md` (avance por etapas en
  https://claude.ai/artifact/UfNTCHwqPsWu19eS4gzqcn). Etapa 2 (base) hecha y probada en producción el 19 nov; sigue la 3a (chat de texto en la app).
- ⬜ **Después, con números:** cotización y pedido desde el POS, y fijar fecha
  para que los trabajos de impresión lleguen por la app.

**Reglas que salieron de la plática:**
- **WhatsApp se queda** para dudas, clientes nuevos y sobre todo los **estados**, donde la
  publicidad de TikTok llega gratis porque la gente tiene guardado el número. Una app no iguala
  ese alcance. Un chat propio sirve ligado a cada encargo, no para reemplazar WhatsApp.
- **Primero que la app sea tan fácil como WhatsApp, luego pedir que la usen.** Con la ventaja de
  precio y rapidez frente a la competencia, se puede pedir con fecha, pero no antes de que la
  versión mínima funcione bien.
- **Encargos:** revisar antes los términos de Amazon Prime (parecen prohibir comprar para
  revender) y las condiciones de Mercado Libre; que paguen por adelantado; separar la tarjeta de
  los gastos de la tienda.
- **Paquetes:** los programas formales (puntos de entrega de Mercado Libre, Amazon, paqueterías)
  piden estar registrado como negocio; por cuenta propia se puede desde ya. Hace falta una regla de
  responsabilidad (valor máximo, "no respondemos por el contenido").

**Descartado o en espera:**
- **Cobro en línea con Mercado Pago** (2026-11-13): 3.49 % + $4 + IVA por venta al instante; la
  cuota fija hace caros los trabajos chicos (~$5.68 de recargo en $20, ~$6.95 en $50, contra ~$0.84 y
  ~$2.11 con la terminal). Los anticipos siguen por transferencia. CoDi: revisar cuando la reforma
  llegue a los bancos.
- **Lista de útiles escolares:** se surte una vez al año, poco, y la escuela cercana los regala.
- **Escáner de código de barras para clientes** (`BarcodeDetector`, solo Chrome de Android): en
  espera. Solo 706 de 2,083 productos del catálogo (34 %) tienen código capturado.

### Entrar con Google si el celular no puede crear passkey (plan acordado 2026-11-14)

Caso real: cliente con Android **sin PIN ni bloqueo de pantalla**; el celular se niega a crear
passkeys. Google no pide bloqueo, así que sirve. Orden en el alta: **passkey** → si falla,
**"Entrar con Google"** → si tampoco, **"Solo crea mi monedero"** (ya existe). Quien crea su
passkey no ve cambios. Seguridad: igual que una passkey en un celular sin bloqueo; ventaja extra,
si pierde la sesión vuelve a entrar con Google sin ir a la tienda.

Va por el **Keycloak del cluster** (realm `xplaya`, Google como proveedor), como ya estaba previsto
en `k3s-manifests` (*Identidad — Keycloak*). Se guarda el `sub` del usuario, no el correo, en la
fila del celular ligado (sigue la regla de un celular por cliente).

**Pasos:**
- ✅ **1. Google Cloud (a mano, 2026-11-14):** cliente OAuth y pantalla de consentimiento (solo `openid`).
- ✅ **2. Realm `xplaya-dev` (2026-11-14):** Google como proveedor, cliente `xplaya`, ir directo a Google
  (`kc_idp_hint`). Se desarrolla contra la URL de Tailscale.
- ✅ **3. Datos (repo del POS, 2026-11-14):** `GoogleSub` en `ClienteCelulares`; `CredentialId`/`Passkey`
  pasan a opcionales.
- ✅ **4. xplaya (2026-11-14, probado en dev):** botón en el alta (si falla la passkey) y en la entrada, ruta de regreso que
  valida el token, ligar y crear sesión como con passkey.
- ✅ **5. Producción (2026-11-14):** `auth.xplaya.com` por el túnel solo con las rutas del realm (fase 3 de
  Keycloak), realm `xplaya`, secret en SealedSecret.

### Autoservicio de impresión: "Imprime tú solito" (plan acordado 2026-11-14)

"No hagas filas, imprime tú solito." Una opción más de la app (solo con huella). **Solo PDF, blanco
y negro, carta.** Lo demás (fotos, color, acomodos) se pide en caja o por WhatsApp.

**Flujo:**
1. En la app (en casa o en la tienda) sube **un PDF**, elige páginas (todas o "1-3, 5"), copias y
   una cara / doble cara (por el lado largo). Ve el total: **$1 por cara impresa** (caras × copias;
   la doble cara solo ahorra papel). El trabajo queda **preparado**.
2. Toca **"Mandar a la papelería"** desde donde esté, como si lo mandara por WhatsApp (sin QR
   del kiosko desde el 2026-11-17: la caja decide cuándo imprimir).
3. **En el POS**, aviso flotante: "Nayelli · 14 caras · $14 [K1] [K2] [Dejar para después]". La
   cajera elige impresora; guarda quién autorizó. Lo dejado para después, con error o ya impreso
   sigue en **Impresoras → Impresiones** (imprimir, descargar el PDF, borrar).
4. **xplaya imprime** por IPP en esa Kyocera (páginas, copias, caras, ajustar a carta), espera a
   que termine y entonces crea el **pedido a nombre del cliente** (origen 2 = Autoservicio,
   producto b/n de esa impresora × caras); registra el trabajo en Loki (`job="papeleria-pc"`,
   `tipo=impresion`). Si falla: estado `error`, el aviso del POS lo dice y se puede mandar a la otra.
5. **El cliente pasa por sus hojas** y se cobra el pedido (Pedidos → Vender, ya existe). En la app
   cada trabajo enseña sus pasos: mandado → imprimiendo → listo → recogido (recogido = el pedido
   se cobró y se entregó).

**Impresoras** (consultadas por IPP el 2026-11-14; las dos aceptan `application/pdf`, carta por
omisión, rangos de páginas, copias, doble cara y `print-scaling` fit):

| Clave | Impresora | IPP | Producto b/n |
|---|---|---|---|
| K1 | Kyocera ECOSYS M2040dn | `ipp://192.168.0.6:631/ipp/print` | COPIA / IMPRESION BN REFK1 |
| K2 | Kyocera ECOSYS MA5500ifx | `ipps://192.168.0.9:443/ipp/print` (redirige http → https, certificado propio) | COPIA / IMPRESION BN REFK2 |

**Límites:** 20 MB y 100 hojas por trabajo; el PDF se borra a los 7 días (también si nunca se mandó).

**Pasos:**
- ✅ **1. Datos (repo del POS):** tabla `TrabajosImpresion`, impresoras del autoservicio en
  `Settings`, `OrigenPedido.Autoservicio = 2`. SQL para producción.
- ✅ **2. App (xplaya, 2026-11-14):** subir, elegir, total, preparado; mandar con el QR del kiosko
  (`routes/imprimir.rs`). MinIO: bucket, usuario y SealedSecret `xplaya-minio`; el respaldo a R2
  omite el bucket. Se prende con `MINIO_USUARIO`/`MINIO_PASSWORD` en el deployment.
- ✅ **3. POS (2026-11-14):** aviso flotante con [K1] [K2] [Rechazar] → estado `autorizado` y NATS
  `impresion.autorizada`.
- ✅ **4. Imprimir (xplaya, 2026-11-14):** `src/autoservicio.rs` + `src/ipp.rs`: toma el trabajo,
  IPP a la Kyocera, espera el fin, pedido, aviso al cliente, Loki. Probado con hojas de verdad en
  K1 (una cara, página 1) y K2 (doble cara). Permisos NATS en k3s-manifests.
- ✅ **Sin QR (2026-11-17):** se manda desde donde esté; pasos en la app; Impresoras → Impresiones
  en el POS (pendientes y ya impresos, descargar PDF, borrar); "Dejar para después" en lugar de
  "Rechazar"; sin el cuadro Imprimir del kiosko.
- ⬜ **Prueba en producción** de punta a punta: celular → caja → impresora → recoger y cobrar.
- ⬜ **5. Cobrar:** ya existe (Pedidos → Vender).
- Después: desactivar el botón de una impresora apagada (su `printer-state` por IPP).
- 🔨 **Copia de INE, primera parte (2026-12-12):** Fotos → Copia de INE: cámara con marco, esquinas,
  hoja carta y PDF para compartir o guardar, todo en el celular. Falta probarla impresa con una INE
  de verdad y después "Mandar a la papelería" (la cola de abajo, borrando el PDF al imprimirse).
- ⬜ **Siguiente tipo de trabajo: copia de INE / credencial (b/n).** Cuando el autoservicio de PDF
  ya funcione. En la app, "Copia de INE": la cámara abre con un marco del tamaño de la credencial
  (ID-1, 8.56 × 5.4 cm; imagina ya encuadra la cámara a una proporción en su kiosko de foto
  carnet), toma frente y vuelta, se ajustan las 4 esquinas con el dedo si salió chueca y se arma
  una hoja carta con las dos caras a tamaño real, en b/n. Ese PDF entra a la misma cola (QR del
  kiosko → la caja autoriza → imprime → pedido). Cuidar: vista previa de la hoja antes de mandar
  (reflejos, foto borrosa) y **borrar las imágenes en cuanto se imprimen** (CURP, domicilio,
  firma), no a los 7 días; nunca mostrarlas en el kiosko. Si una oficina pide fotocopia "de
  verdad", sigue siendo en mostrador.

### Anuncios del kiosko: "Tu anuncio en la tienda" (2026-11-17)

- [x] POS: tabla `Anuncios` y Contactos → Anuncios del kiosko (aprobar, no aprobar con motivo, quitar).
- [x] App: poner imagen 9:16 o texto con color, cambiarlo, quitarlo, volver a mandarlo.
- [x] Kiosko: franja derecha 9:16, un anuncio cada 10 s y la invitación.
- [ ] Producción: `anuncios-minio.sh` en curicaueri, la tabla en la BD y probar en la Elo.
- [ ] Sin fecha: videos de TikTok por link (descartado por ahora).

### Avisos a la papelería por ntfy (por revisar)

Desde el 12 nov 2026 hay un puente **`nats-ntfy`** (github.com/rogithub/nats-ntfy): cualquier
programa publica en NATS `avisos.<topic>` el JSON de ntfy y le llega al celular de quien esté
suscrito. Es para avisar a **personas de la papelería** (a los clientes los avisa el Web Push de la
app). Para sumar un aviso: publicar desde el programa (patrón en `src/avisos.rs`), dar el permiso
en NATS y usar un topic `papeleria-*` (así le llega a `dayana` y a `ro` sin tocar ntfy).

- ✅ **Código del alta del kiosko** al celular de la papelería, con botón a WhatsApp (2026-11-12),
  topic `papeleria-kiosko`.
- ✅ **Pedido nuevo en línea** (carrito de xplaya.com y tienda de la app) (2026-11-12), topic
  `pedidos`: número, productos, total y teléfono, con botones a la cotización y a WhatsApp.
- ✅ **"Agrégame a WhatsApp"** del kiosko (2026-11-12), topic `papeleria-kiosko`: teléfono, si ya
  es cliente, y botón que abre WhatsApp con el saludo escrito.
- ⬜ **Foto carnet / polaroid de imagina**: pedido nuevo en el kiosko de imagina, con botón al panel
  admin. Va en el repo de pdfeitor (`kiosko-carnet.md`, "Futuro").
- ⬜ **POS / agente de la PC de la papelería**: trabajo de impresión fallido o agente sin
  responder. El POS ya publica en NATS (.NET); le faltaría el permiso de `avisos.>`.

### Confianza en caja y llegada desde la IA (plan acordado 2026-11-24)

- ✅ **Paso 1 — Confianza en la venta del POS** (repo `inventario_papeleria`, `baeca5d`, 24 nov 2026):
  `Clientes.NoConfiable`, `DIAS_SIN_RECOGER=1` en `Settings`, `Pedidos.FechaListo` (botón "Ya está
  listo"; separa encargos hechos de cotizaciones), vista `v_confianza_clientes` y distintivo de color
  al agregar un cliente en Ventas/Nuevo y Ventas/Touch. La marca pide motivo y queda en
  `ClientesConfianzaHistorial`. Reemplaza la marca a mano en WhatsApp.
- ✅ **Paso 2 — Medir visitas desde IA** (24 nov 2026): con Umami (`analytics.xplaya.com`), que
  ya está en xplaya.com: fuentes (chatgpt.com, perplexity.ai…) y `utm_source=chatgpt.com`. Sin
  tabla nueva. La app **no** va en `llms.txt`: sin cuenta, quien llega desde una IA no puede entrar.
- ⏸ **Cuentas sin verificar** (`CUENTAS.md`): pospuesto hasta tener datos del paso 2.

### Envíos a domicilio (plan acordado 2026-11-28)

Diseño, reglas y decisiones en `ENVIOS.md`. Envíos locales con un proveedor de viajes (hoy Didi)
pedido por la tienda; `api_paqueteria` en pausa.

- ✅ **Etapa 1 en el POS** (repo `inventario_papeleria`, 27 nov 2026): tabla `Envios`, diálogo 🚚
  en Pedidos/Mes, tres renglones (Paquetería, Comisión de envío, Empaque) y estados por fechas.
- ✅ **La cotización ya muestra los renglones sin el proveedor**: no requirió cambios.
- ⬜ **Etapa A — el cliente manda su ubicación** desde `/cotizacion/{uid}`. xplaya escribe en
  `Envios` y avisa por el chat y por `avisos.pedidos`. En el POS: que el diálogo 🚚 abierto no
  pise lo del cliente (ver los riesgos en `ENVIOS.md`). Entrar en modo plan antes de empezar.
- ⬜ **Etapa B — avance del envío** en la cotización, y avisos push `envio_cotizado` y
  `envio_salio` (los publica el POS).
- ⬜ **Etapa C — enlace de seguimiento** del proveedor (columna nueva en `Envios`, en el POS).

### Pendiente sin fecha

- ✖ ~~**ANALYTICS** — middleware que inserta en `Visitas`~~: descartado el 24 nov 2026, lo cubre Umami (`analytics.xplaya.com`).

---

## Retirado (2026-09-26)

Se retiraron el **kiosko táctil** (`/kiosko/*`), la **búsqueda semántica** (fallback con embeddings bge-m3) y las **FamiliasSemanticas** (tiles de categorías del kiosko):

- El kiosko era un piloto sin fecha: depende de mobiliario para los kioskos físicos. Las pantallas Elo se usan hoy en la venta touch del POS (`inventario_papeleria`).
- Los embeddings (`vector(1024)` por producto) triplicaban el tamaño de la BD (~10 → ~34 MB) y crecían ~4 KB por producto nuevo, para un fallback de búsqueda con muy poco tráfico.
- En la BD se quitaron `Productos.embedding`, `EmbeddingGeneratedAt`, `FamiliaSemanticaId`, la tabla `FamiliasSemanticas`, la extensión `vector` y el cliente de sistema "Kiosko en tienda" (`ID_CLIENTE_KIOSKO`). En k3s: `bge-embeddings`, el CronJob `embeddings-ingest` y el secret `papeleria-kiosko-secret`.

**Para retomarlo:** `git checkout kiosko-v1` tiene el código completo del kiosko y del fallback semántico, y este ROADMAP con el diseño detallado de cada fase (teclado en pantalla, token por cookie HttpOnly, pedidos con `Origen=0`, curación de las 37 familias). Los scripts de BD retirados están en el historial de `inventario_papeleria` (`dbchanges/`, `EMBEDDINGS_PLAN.md`).

**Lección que conviene no perder:** nunca `TRUNCATE ... CASCADE` sobre una tabla referenciada por `Productos` — en 2026-07-01 vació `Productos` y 13 tablas más en producción (se recuperó del backup de R2).
