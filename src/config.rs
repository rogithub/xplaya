#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub content_base_url: String,
    pub site_url: String,
    pub gotenberg_url: String,
    pub imagina_url: String,
    /// URL pública de la app de clientes (PWA del monedero). Las peticiones cuyo
    /// `Host` coincide con esta URL van al router de la app; el resto, al sitio.
    pub app_url: String,
    /// Dominio de las passkeys (RP ID de WebAuthn). Una passkey solo sirve en este
    /// dominio y sus subdominios: con `xplaya.com`, la de app.xplaya.com también
    /// funcionaría en el kiosko u otro subdominio. En desarrollo: `app.localhost`.
    pub passkey_rp_id: String,
    /// Token del kiosko de la tienda (`routes/kiosko.rs`). Vacío: el kiosko está apagado.
    /// Firma también los QR de 30 s, así que nadie fuera puede generar uno válido.
    pub kiosko_token: String,
    /// Token de la API "mostrar en el kiosko" (`routes/kiosko_mostrar.rs`), aparte del de la
    /// pantalla: el del kiosko firma los QR. Vacío: la API está apagada.
    pub kiosko_api_token: String,
    /// Código de tienda del Perfil de Negocio de Google (feed de inventario local).
    /// Sin él, `/feeds/google-local.xml` responde 404.
    pub google_store_code: Option<String>,
    /// Llave privada VAPID de las notificaciones Web Push (`push.rs`), base64url de 32 bytes.
    /// Vacía: la app no ofrece notificaciones.
    pub vapid_private_key: String,
    /// Llave Ed25519 (base64url, 32 bytes) que firma el permiso de fotos para imagina (`fotos.rs`).
    pub fotos_llave_privada: String,
    /// NATS para enterarse al instante de notificaciones nuevas (`push.rs`). Usuario `xplaya`:
    /// solo puede leer su consumer del stream NOTIFICACIONES. Sin usuario, solo la revisión
    /// periódica de la tabla.
    pub nats_url: String,
    pub nats_usuario: String,
    pub nats_password: String,
    /// MinIO del autoservicio de impresión (`minio.rs`), usuario `xplaya-impresiones`: solo el
    /// bucket `papeleria-impresiones`. Sin usuario, "Imprime tú solito" no aparece en la app.
    pub minio_endpoint: String,
    pub minio_usuario: String,
    pub minio_password: String,
    /// Loki: cada trabajo del autoservicio de impresión se registra como los de la PC de la
    /// papelería (`job="papeleria-pc"`, `tipo="impresion"`), para los mismos tableros. Vacío: no.
    pub loki_url: String,
    /// Keycloak para "Entrar con Google" (`google.rs`): `https://…/realms/xplaya` y el secreto
    /// del cliente `xplaya`. Sin los dos, el botón no aparece.
    pub keycloak_issuer: String,
    pub keycloak_client_secret: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: std::env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3000),
            database_url: std::env::var("DATABASE_URL")
                .expect("DATABASE_URL no está configurada"),
            content_base_url: std::env::var("CONTENT_BASE_URL")
                .unwrap_or_else(|_| "https://cntnt.xplaya.com".to_string()),
            site_url: std::env::var("SITE_URL")
                .unwrap_or_else(|_| "https://xplaya.com".to_string()),
            gotenberg_url: std::env::var("GOTENBERG_URL")
                .unwrap_or_else(|_| "http://gotenberg-service.gotenberg.svc.cluster.local:3000".to_string()),
            imagina_url: std::env::var("IMAGINA_URL")
                .unwrap_or_else(|_| "https://imagina.xplaya.com".to_string()),
            app_url: std::env::var("APP_URL")
                .unwrap_or_else(|_| "https://app.xplaya.com".to_string()),
            passkey_rp_id: std::env::var("PASSKEY_RP_ID")
                .unwrap_or_else(|_| "xplaya.com".to_string()),
            kiosko_token: std::env::var("KIOSKO_TOKEN").unwrap_or_default().trim().to_string(),
            kiosko_api_token: std::env::var("KIOSKO_API_TOKEN").unwrap_or_default().trim().to_string(),
            google_store_code: std::env::var("GOOGLE_STORE_CODE")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            vapid_private_key: std::env::var("VAPID_PRIVATE_KEY").unwrap_or_default(),
            fotos_llave_privada: std::env::var("FOTOS_LLAVE_PRIVADA").unwrap_or_default(),
            nats_url: std::env::var("NATS_URL")
                .unwrap_or_else(|_| "nats://nats.nats.svc.cluster.local:4222".to_string()),
            nats_usuario: std::env::var("NATS_USUARIO").unwrap_or_default().trim().to_string(),
            nats_password: std::env::var("NATS_PASSWORD").unwrap_or_default().trim().to_string(),
            minio_endpoint: std::env::var("MINIO_ENDPOINT")
                .unwrap_or_else(|_| "http://minio.minio-system.svc.cluster.local:9000".to_string()),
            minio_usuario: std::env::var("MINIO_USUARIO").unwrap_or_default().trim().to_string(),
            minio_password: std::env::var("MINIO_PASSWORD").unwrap_or_default().trim().to_string(),
            loki_url: std::env::var("LOKI_URL")
                .unwrap_or_else(|_| "http://loki.monitoring.svc.cluster.local:3100/loki/api/v1/push".to_string())
                .trim()
                .to_string(),
            keycloak_issuer: std::env::var("KEYCLOAK_ISSUER").unwrap_or_default().trim().to_string(),
            keycloak_client_secret: std::env::var("KEYCLOAK_CLIENT_SECRET").unwrap_or_default().trim().to_string(),
        }
    }

    /// `Host` de `app_url` (sin esquema ni ruta), en minúsculas: "app.xplaya.com"
    /// en producción, "app.localhost:3000" en desarrollo.
    pub fn app_host(&self) -> String {
        host(&self.app_url)
    }

    /// Lo mismo de `site_url`: "xplaya.com", o "localhost:3000" en desarrollo.
    pub fn site_host(&self) -> String {
        host(&self.site_url)
    }
}

fn host(url: &str) -> String {
    let sin_esquema = url.split("://").nth(1).unwrap_or(url);
    sin_esquema.split('/').next().unwrap_or("").to_lowercase()
}
