use axum::{
    extract::{Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Json},
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, IpAddr};
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{CorsLayer, AllowOrigin};
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use url::Url;
use moka::future::Cache;
use chrono::{Timelike, Datelike};

#[derive(Debug, Deserialize)]
struct RssQuery {
    url: String,
    #[serde(default = "default_count")]
    count: usize,
}

fn default_count() -> usize {
    10
}

// Cache key: URL + count
#[derive(Clone, Debug, Hash, Eq, PartialEq)]
struct CacheKey {
    url: String,
    count: usize,
}

// App state com cache
#[derive(Clone)]
struct AppState {
    cache: Cache<CacheKey, RssResponse>,
}

#[derive(Debug, Serialize, Clone)]
struct RssResponse {
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<Vec<RssItem>>,
}

#[derive(Debug, Serialize, Clone)]
struct RssItem {
    title: String,
    link: String,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub_date: Option<String>,
}

// Whitelist de URLs permitidas
const ALLOWED_DOMAINS: &[&str] = &[
    "cartilha.cert.br",
    "www.cert.br",
    "cert.br",
];

fn is_url_allowed(url_str: &str) -> Result<Url, String> {
    // Parse URL
    let url = Url::parse(url_str)
        .map_err(|_| "URL inválida".to_string())?;

    // Verificar se é HTTP ou HTTPS
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("Apenas URLs HTTP/HTTPS são permitidas".to_string());
    }

    // Obter host
    let host = url.host_str()
        .ok_or("URL sem host válido".to_string())?;

    // Bloquear IPs privados e localhost
    if let Ok(ip) = host.parse::<IpAddr>() {
        if ip.is_loopback() || ip.is_unspecified() {
            return Err("Acesso a localhost/loopback não permitido".to_string());
        }
        
        // Bloquear IPs privados
        if let IpAddr::V4(ipv4) = ip {
            let octets = ipv4.octets();
            // 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16 (link-local)
            if octets[0] == 10
                || (octets[0] == 172 && (16..32).contains(&octets[1]))
                || (octets[0] == 192 && octets[1] == 168)
                || (octets[0] == 169 && octets[1] == 254)
            {
                return Err("Acesso a redes privadas não permitido".to_string());
            }
        }
    }

    // Verificar whitelist de domínios
    let is_allowed = ALLOWED_DOMAINS.iter().any(|&allowed_domain| {
        host == allowed_domain || host.ends_with(&format!(".{}", allowed_domain))
    });

    if !is_allowed {
        return Err(format!("Domínio '{}' não está na whitelist", host));
    }

    Ok(url)
}

// Função auxiliar para buscar e cachear RSS
async fn fetch_and_cache_rss(
    url: &str,
    count: usize,
    cache: &Cache<CacheKey, RssResponse>,
) -> Result<RssResponse, String> {
    // Validar URL
    let validated_url = is_url_allowed(url)?;

    // Fetch RSS
    let response = reqwest::get(validated_url.as_str())
        .await
        .map_err(|e| format!("Falha ao buscar o feed RSS: {}", e))?;

    let content = response
        .bytes()
        .await
        .map_err(|e| format!("Erro ao ler resposta: {}", e))?;

    // Parse RSS
    let channel = rss::Channel::read_from(&content[..])
        .map_err(|e| format!("Erro ao processar o feed RSS: {}", e))?;

    // Convert items
    let items: Vec<RssItem> = channel
        .items()
        .iter()
        .take(count)
        .map(|item| RssItem {
            title: item.title().unwrap_or("Sem título").to_string(),
            link: item.link().unwrap_or("").to_string(),
            description: item.description().unwrap_or("").to_string(),
            pub_date: item.pub_date().map(|s| s.to_string()),
        })
        .collect();

    let response = RssResponse {
        status: "success".to_string(),
        message: None,
        items: Some(items),
    };

    // Armazenar no cache
    let cache_key = CacheKey {
        url: url.to_string(),
        count,
    };
    cache.insert(cache_key, response.clone()).await;

    Ok(response)
}

async fn fetch_rss(
    State(state): State<Arc<AppState>>,
    Query(params): Query<RssQuery>,
) -> impl IntoResponse {
    let cache_key = CacheKey {
        url: params.url.clone(),
        count: params.count,
    };

    // Verificar cache primeiro
    if let Some(cached_response) = state.cache.get(&cache_key).await {
        tracing::info!("Cache HIT para: {} (count: {})", params.url, params.count);
        return (StatusCode::OK, Json(cached_response));
    }

    tracing::info!("Cache MISS - Fetching RSS from: {}", params.url);

    // Validar URL
    let validated_url = match is_url_allowed(&params.url) {
        Ok(url) => url,
        Err(e) => {
            tracing::warn!("URL rejeitada: {} - Erro: {}", params.url, e);
            let error_response = RssResponse {
                status: "error".to_string(),
                message: Some(format!("URL não permitida: {}", e)),
                items: None,
            };
            return (StatusCode::BAD_REQUEST, Json(error_response));
        }
    };

    // Buscar e cachear
    match fetch_and_cache_rss(&params.url, params.count, &state.cache).await {
        Ok(response) => {
            tracing::info!("Successfully fetched {} items", response.items.as_ref().map(|i| i.len()).unwrap_or(0));
            (StatusCode::OK, Json(response))
        }
        Err(e) => {
            tracing::error!("Error fetching RSS: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(RssResponse {
                    status: "error".to_string(),
                    message: Some(e),
                    items: None,
                }),
            )
        }
    }
}

async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "RSS API",
        "version": "0.1.0"
    }))
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rss_api=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Inicializar cache
    // TTL: 24 horas, Max entries: 100
    let cache = Cache::builder()
        .max_capacity(100)
        .time_to_live(Duration::from_secs(86400)) // 24 horas
        .build();

    let state = Arc::new(AppState { cache });

    tracing::info!("Cache inicializado com TTL de 24 horas");

    // Tarefa em background para pré-aquecer cache diariamente
    let state_clone = state.clone();
    tokio::spawn(async move {
        loop {
            // Aguardar até às 6h da manhã
            let now = chrono::Local::now();
            let target_time = if now.hour() < 6 {
                now.date_naive().and_hms_opt(6, 0, 0).unwrap()
            } else {
                (now.date_naive() + chrono::Days::new(1)).and_hms_opt(6, 0, 0).unwrap()
            };
            
            let naive_now = now.naive_local();
            let duration_until_target = (target_time - naive_now).to_std().unwrap_or(Duration::from_secs(3600));
            
            tracing::info!("Próxima atualização automática do cache em: {:?}", duration_until_target);
            tokio::time::sleep(duration_until_target).await;
            
            // Atualizar cache
            tracing::info!("Iniciando atualização automática do cache...");
            match fetch_and_cache_rss(
                "https://cartilha.cert.br/rss/cartilha-rss.xml",
                3,
                &state_clone.cache,
            ).await {
                Ok(_) => tracing::info!("Cache atualizado automaticamente com sucesso"),
                Err(e) => tracing::error!("Erro ao atualizar cache automaticamente: {}", e),
            }
        }
    });

    // Configure CORS - Apenas para gov.br
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(
            |origin: &header::HeaderValue, _request_parts: &_| {
                origin.as_bytes().ends_with(b".gov.br")
                    || origin.as_bytes() == b"https://www.gov.br"
            },
        ))
        .allow_methods([axum::http::Method::GET, axum::http::Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);

    // Build our application with routes
    let app = Router::new()
        .route("/api/rss", get(fetch_rss))
        .route("/health", get(health_check))
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], 3000));
    tracing::info!("RSS API Server listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind to address");

    axum::serve(listener, app)
        .await
        .expect("Failed to start server");
}

