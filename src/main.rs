use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize; // Removed unused 'Deserialize'
use sqlx::{sqlite::SqlitePoolOptions, FromRow, Pool, Sqlite};
use std::{net::SocketAddr, sync::Arc}; // Removed unused 'PathBuf'
use tokio::{fs, time};
use tower_http::cors::CorsLayer;

const UPLOAD_DIR: &str = "./uploads";
const DB_URL: &str = "sqlite://files.db?mode=rwc";

// --- Database Model ---
#[derive(Debug, Serialize, FromRow)]
struct FileRecord {
    id: String,
    filename: String,
    filepath: String,
    created_at: DateTime<Utc>,
}

// --- App State ---
struct AppState {
    db: Pool<Sqlite>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Setup Environment
    fs::create_dir_all(UPLOAD_DIR).await?;
    
    // 2. Setup Database
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(DB_URL)
        .await?;

    // Create table if not exists
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS files (
            id TEXT PRIMARY KEY,
            filename TEXT NOT NULL,
            filepath TEXT NOT NULL,
            created_at DATETIME NOT NULL
        )",
    )
    .execute(&pool)
    .await?;

    let shared_state = Arc::new(AppState { db: pool.clone() });

    // 3. Start Background Cleanup Task (2 Hour Retention)
    let cleaner_state = shared_state.clone();
    tokio::spawn(async move {
        let mut interval = time::interval(time::Duration::from_secs(60)); // Check every minute
        loop {
            interval.tick().await;
            if let Err(e) = cleanup_expired_files(&cleaner_state.db).await {
                eprintln!("Cleanup error: {}", e);
            }
        }
    });

    // 4. Setup Router
    let app = Router::new()
        .route("/", get(serve_ui))
        .route("/upload", post(upload_file))
        .route("/files", get(list_files))
        .route("/download/:id", get(download_file))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024 * 1024)) 
        .layer(CorsLayer::permissive())
        .with_state(shared_state);

    // 5. Serve
    let port = 3912;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    
    // --- IP Detection Logic ---
    let local_ip = get_local_ip().unwrap_or_else(|| "127.0.0.1".to_string());
    
    println!("----------------------------------------------------------");
    println!("Server Online!");
    println!("▶ On this machine: http://localhost:{}", port);
    println!("▶ From LAN (Phone/Laptop): http://{}:{}", local_ip, port);
    println!("----------------------------------------------------------");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

// --- Helper to find Local IP ---
fn get_local_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // We connect to a public IP (Google DNS) to find out which local interface 
    // routes to the internet. No actual data is sent.
    socket.connect("8.8.8.8:80").ok()?;
    socket.local_addr().ok().map(|addr| addr.ip().to_string())
}

// --- Handlers ---

// 1. Serve Embedded Frontend
async fn serve_ui() -> Html<&'static str> {
    Html(include_str!("index.html"))
}

// 2. Upload Handler
async fn upload_file(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    while let Ok(Some(field)) = multipart.next_field().await {
        let filename = field.file_name().unwrap_or("unknown").to_string();
        let file_id = uuid::Uuid::new_v4().to_string();
        let filepath = format!("{}/{}", UPLOAD_DIR, file_id);

        // Stream file to disk
        let data = match field.bytes().await {
            Ok(data) => data,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };

        if let Err(_) = fs::write(&filepath, data).await {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }

        // Save metadata to DB
        let now = Utc::now();
        let query = "INSERT INTO files (id, filename, filepath, created_at) VALUES (?, ?, ?, ?)";
        if let Err(e) = sqlx::query(query)
            .bind(&file_id)
            .bind(&filename)
            .bind(&filepath)
            .bind(now)
            .execute(&state.db)
            .await 
        {
            eprintln!("DB Error: {}", e);
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    StatusCode::OK.into_response()
}

// 3. List Files Handler
async fn list_files(State(state): State<Arc<AppState>>) -> Json<Vec<FileRecord>> {
    let files = sqlx::query_as::<_, FileRecord>("SELECT * FROM files ORDER BY created_at DESC")
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();
    Json(files)
}

// 4. Download Handler
async fn download_file(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let record = sqlx::query_as::<_, FileRecord>("SELECT * FROM files WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .unwrap_or(None);

    if let Some(record) = record {
        match fs::read(&record.filepath).await {
            Ok(file_content) => {
                let headers = [
                    (header::CONTENT_TYPE, "application/octet-stream"),
                    (header::CONTENT_DISPOSITION, &format!("attachment; filename=\"{}\"", record.filename)),
                ];
                return (headers, file_content).into_response();
            }
            Err(_) => return StatusCode::NOT_FOUND.into_response(),
        }
    }
    StatusCode::NOT_FOUND.into_response()
}

// --- Background Logic ---

async fn cleanup_expired_files(db: &Pool<Sqlite>) -> Result<(), sqlx::Error> {
    // Threshold: 2 hours ago
    let threshold = Utc::now() - Duration::hours(2);

    // 1. Get files to delete
    let expired_files = sqlx::query_as::<_, FileRecord>("SELECT * FROM files WHERE created_at < ?")
        .bind(threshold)
        .fetch_all(db)
        .await?;

    for file in expired_files {
        // Remove from Disk
        let _ = fs::remove_file(file.filepath).await;
        
        // Remove from DB
        sqlx::query("DELETE FROM files WHERE id = ?")
            .bind(file.id)
            .execute(db)
            .await?;
            
        println!("Cleaned up expired file: {}", file.filename);
    }

    Ok(())
}