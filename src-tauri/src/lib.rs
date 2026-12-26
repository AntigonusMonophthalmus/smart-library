use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::io::Read;
use regex::Regex;
use rusqlite::{Connection, Result as SqliteResult};
use lopdf::Document;
use tauri::Manager;
use tauri::Emitter;

#[derive(Serialize, Deserialize, Clone)]
pub struct BookMetadata {
    pub title: String,
    pub author: String,
    pub file_name: String,
    pub path: String,
    pub format: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct IndexedBook {
    pub title: String,
    pub author: String,
    pub path: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct SearchResult {
    pub title: String,
    pub author: String,
    pub snippet: String,
    pub path: String,
    pub page_num: i32,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct SemanticSearchResult {
    pub title: String,
    pub author: String,
    pub snippet: String,
    pub path: String,
    pub page_num: i32,
    pub similarity: f32,
}

fn html_to_text(html: &str) -> String {
    let script_re = Regex::new(r"(?is)<script.*?>.*?</script>").unwrap();
    let style_re = Regex::new(r"(?is)<style.*?>.*?</style>").unwrap();
    let text = script_re.replace_all(html, " ");
    let text = style_re.replace_all(&text, " ");

    let block_re = Regex::new(r"(?i)(</p>|</div>|</h1>|</h2>|</h3>|</h4>|</h5>|</h6>|</li>|<br\s*/?>)").unwrap();
    let text = block_re.replace_all(&text, "\n");

    let tag_re = Regex::new(r"(?s)<[^>]*>").unwrap();
    let text = tag_re.replace_all(&text, " ");

    let decoded = html_escape::decode_html_entities(&text).to_string();
    let mut lines = Vec::new();
    for line in decoded.lines() {
        let cleaned = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !cleaned.is_empty() {
            lines.push(cleaned);
        }
    }
    lines.join("\n")
}

// Helper to get the correct database path (AppData folder)
fn get_db_path(app: &tauri::AppHandle) -> std::path::PathBuf {
    let mut path = app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    path.push("library.db");
    
    // Ensure the directory exists
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    
    path
}

fn get_db_connection(app: &tauri::AppHandle) -> SqliteResult<Connection> {
    Connection::open(get_db_path(app))
}

fn init_db(app: &tauri::AppHandle) -> SqliteResult<()> {
    let conn = get_db_connection(app)?;
    conn.execute(
        "CREATE VIRTUAL TABLE IF NOT EXISTS books_fts USING fts5(title, author, content, path, page_num)",
        [],
    )?;
    Ok(())
}

#[tauri::command]
fn scan_library(folder_path: String) -> Result<Vec<BookMetadata>, String> {
    let path = Path::new(&folder_path);
    if !path.exists() || !path.is_dir() {
        return Err("Invalid or non-existent folder path".to_string());
    }

    let mut books = Vec::new();
    let entries = fs::read_dir(path).map_err(|e| format!("Failed to read directory: {}", e))?;

    for entry in entries {
        if let Ok(entry) = entry {
            let file_path = entry.path();
            if file_path.is_dir() { continue; }

            let extension = file_path.extension()
                .and_then(|s| s.to_str()).map(|s| s.to_lowercase()).unwrap_or_default();

            match extension.as_str() {
                "epub" => {
                    let mut title = file_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string();
                    let mut author = "Unknown Author".to_string();

                    if let Ok(book) = epub::doc::EpubDoc::new(&file_path) {
                        for meta in &book.metadata {
                            if meta.property == "title" { title = meta.value.clone(); }
                            else if meta.property == "creator" { author = meta.value.clone(); }
                        }
                    }

                    books.push(BookMetadata {
                        title, author,
                        file_name: file_path.file_name().and_then(|s| s.to_str()).unwrap_or("unknown.epub").to_string(),
                        path: file_path.to_string_lossy().to_string(),
                        format: "EPUB".to_string(),
                    });
                }
                "pdf" => {
                    let doc = match Document::load(&file_path) {
                        Ok(d) => d,
                        Err(_) => {
                            books.push(BookMetadata {
                                title: file_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string(),
                                author: "Unknown Author".to_string(),
                                file_name: file_path.file_name().and_then(|s| s.to_str()).unwrap_or("unknown.pdf").to_string(),
                                path: file_path.to_string_lossy().to_string(),
                                format: "PDF".to_string(),
                            });
                            continue;
                        }
                    };

                    let mut title = file_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string();
                    let mut author = "Unknown Author".to_string();

                    if let Ok(info) = doc.trailer.get(b"Info") {
                        if let Ok(info_dict) = info.as_dict() {
                            if let Ok(title_obj) = info_dict.get(b"Title") {
                                if let Ok(title_bytes) = title_obj.as_str() {
                                    let t = String::from_utf8_lossy(title_bytes).to_string();
                                    if !t.trim().is_empty() { title = t; }
                                }
                            }
                            if let Ok(author_obj) = info_dict.get(b"Author") {
                                if let Ok(author_bytes) = author_obj.as_str() {
                                    let a = String::from_utf8_lossy(author_bytes).to_string();
                                    if !a.trim().is_empty() { author = a; }
                                }
                            }
                        }
                    }

                    books.push(BookMetadata {
                        title, author,
                        file_name: file_path.file_name().and_then(|s| s.to_str()).unwrap_or("unknown.pdf").to_string(),
                        path: file_path.to_string_lossy().to_string(),
                        format: "PDF".to_string(),
                    });
                }
                _ => {}
            }
        }
    }
    books.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(books)
}

#[tauri::command]
fn build_search_index(folder_path: String, app: tauri::AppHandle) -> Result<String, String> {
    init_db(&app).map_err(|e| format!("DB init failed: {}", e))?;
    let conn = get_db_connection(&app).map_err(|e| format!("DB connect failed: {}", e))?;

    conn.execute("DELETE FROM books_fts", []).map_err(|e| e.to_string())?;

    let path = Path::new(&folder_path);
    let entries: Vec<_> = fs::read_dir(path)
        .map_err(|e| format!("Failed to read dir: {}", e))?
        .filter_map(|e| e.ok())
        .collect();

    let total_files = entries.len();
    let mut indexed_count = 0;
    let mut processed_count = 0;

    for entry in entries {
        let file_path = entry.path();
        let file_name = file_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        
        processed_count += 1;
        let _ = app.emit("indexing-progress", serde_json::json!({
            "current": processed_count,
            "total": total_files,
            "file_name": file_name
        }));

        if file_path.is_dir() { continue; }
        
        let ext = file_path.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()).unwrap_or_default();
        let path_str = file_path.to_string_lossy().to_string();
        
        let process_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match ext.as_str() {
                "epub" => {
                    let mut title = file_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string();
                    let mut author = "Unknown".to_string();

                    if let Ok(book) = epub::doc::EpubDoc::new(&file_path) {
                        for meta in &book.metadata {
                            if meta.property == "title" { title = meta.value.clone(); }
                            else if meta.property == "creator" { author = meta.value.clone(); }
                        }
                    }

                    let mut text = String::new();
                    if let Ok(file) = fs::File::open(&file_path) {
                        if let Ok(mut archive) = zip::ZipArchive::new(file) {
                            for i in 0..archive.len() {
                                if let Ok(mut entry) = archive.by_index(i) {
                                    let name = entry.name().to_lowercase();
                                    if name.ends_with(".xhtml") || name.ends_with(".html") {
                                        let mut html = String::new();
                                        if entry.read_to_string(&mut html).is_ok() {
                                            text.push_str(&html_to_text(&html));
                                            text.push_str(" ");
                                        }
                                    }
                                }
                            }
                        }
                    }
                    
                    if !text.trim().is_empty() {
                        conn.execute(
                            "INSERT INTO books_fts (title, author, content, path, page_num) VALUES (?1, ?2, ?3, ?4, ?5)",
                            rusqlite::params![&title, &author, &text, &path_str, 0], 
                        ).ok();
                        return Some(1);
                    }
                    None
                }
                "pdf" => {
                    let doc = match Document::load(&file_path) {
                        Ok(d) => d,
                        Err(_) => return None,
                    };

                    let mut title = file_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string();
                    let mut author = "Unknown Author".to_string();

                    if let Ok(info) = doc.trailer.get(b"Info") {
                        if let Ok(info_dict) = info.as_dict() {
                            if let Ok(title_obj) = info_dict.get(b"Title") {
                                if let Ok(title_bytes) = title_obj.as_str() {
                                    let t = String::from_utf8_lossy(title_bytes).to_string();
                                    if !t.trim().is_empty() { title = t; }
                                }
                            }
                            if let Ok(author_obj) = info_dict.get(b"Author") {
                                if let Ok(author_bytes) = author_obj.as_str() {
                                    let a = String::from_utf8_lossy(author_bytes).to_string();
                                    if !a.trim().is_empty() { author = a; }
                                }
                            }
                        }
                    }

                    let pages = doc.get_pages();
                    let mut pdf_indexed = false;

                    for page_num in pages.keys() {
                        if let Ok(text) = doc.extract_text(&[*page_num]) {
                            if !text.trim().is_empty() {
                                conn.execute(
                                    "INSERT INTO books_fts (title, author, content, path, page_num) VALUES (?1, ?2, ?3, ?4, ?5)",
                                    rusqlite::params![&title, &author, &text, &path_str, *page_num as i32],
                                ).ok();
                                pdf_indexed = true;
                            }
                        }
                    }
                    if pdf_indexed { Some(1) } else { None }
                }
                _ => None,
            }
        }));

        if let Ok(Some(_)) = process_result {
            indexed_count += 1;
        }
    }

    Ok(format!("Successfully indexed {} books!", indexed_count))
}

#[tauri::command]
fn search_library(query: String, app: tauri::AppHandle) -> Result<Vec<SearchResult>, String> {
    init_db(&app).map_err(|e| format!("DB init failed: {}", e))?;
    let conn = get_db_connection(&app).map_err(|e| format!("DB connect failed: {}", e))?;

    let mut stmt = conn.prepare(
        "SELECT title, author, snippet(books_fts, 2, '<mark>', '</mark>', '...', 64) as snippet, path, page_num 
         FROM books_fts 
         WHERE books_fts MATCH ?1 
         LIMIT 30"
    ).map_err(|e| e.to_string())?;

    let results = stmt.query_map([query], |row| {
        Ok(SearchResult {
            title: row.get(0)?,
            author: row.get(1)?,
            snippet: row.get(2)?,
            path: row.get(3)?,
            page_num: row.get(4)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut found = Vec::new();
    for result in results {
        found.push(result.map_err(|e| e.to_string())?);
    }

    Ok(found)
}
#[tauri::command]
fn get_indexed_books(app: tauri::AppHandle) -> Result<Vec<IndexedBook>, String> {
    init_db(&app).map_err(|e| format!("DB init failed: {}", e))?;
    let conn = get_db_connection(&app).map_err(|e| format!("DB connect failed: {}", e))?;

    // Use DISTINCT because PDFs are indexed page-by-page, but we only want one entry per book
    let mut stmt = conn.prepare(
        "SELECT DISTINCT title, author, path FROM books_fts ORDER BY title ASC"
    ).map_err(|e| e.to_string())?;

    let results = stmt.query_map([], |row| {
        Ok(IndexedBook {
            title: row.get(0)?,
            author: row.get(1)?,
            path: row.get(2)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut books = Vec::new();
    for result in results {
        books.push(result.map_err(|e| e.to_string())?);
    }

    Ok(books)
}
#[tauri::command]
fn open_book(path: String) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(&["/C", "start", "", &path])
            .spawn()
            .map_err(|e| format!("Failed to open book: {}", e))?;
    }
    
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open book: {}", e))?;
    }
    
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open book: {}", e))?;
    }
    
    Ok("Book opened successfully".to_string())
}

#[tauri::command]
fn select_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Select your Library Folder")
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Initialize the database in the correct AppData folder on startup
            let _ = init_db(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_library, 
            build_search_index, 
            search_library, 
            get_indexed_books,
            open_book,
            select_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}