Smart Library

A local-first document search engine for your PDF and EPUB collections. Index your books and search across all content using lightning-fast keyword matching. All processing happens locally on your machine.

Features

- Multi-Format Support: Parses and extracts text from both PDF and EPUB files.
- Fast Keyword Search: Full-Text Search (FTS5) via SQLite for instant results across your entire library.
- Library Scanning: Automatically detects books, extracts metadata (title, author), and organizes your collection.
- Sidebar Navigation: Browse all indexed books in a clean, clickable sidebar.
- Context-Aware Opening: Opens PDFs directly to the specific page where the relevant text was found (via Adobe Reader integration).
- Progress Tracking: Real-time progress bar shows indexing status as books are processed.
- Local Processing: Everything runs on your machine. No internet, no cloud, no accounts required.

Tech Stack

- Backend: Rust, rusqlite (with FTS5), lopdf, epub, rayon, tokio.
- Frontend: Tauri 2, Vanilla JavaScript, HTML5, CSS3.
- Build System: Cargo, npm.

Installation and Setup

Prerequisites:
- Rust (Latest stable): https://www.rust-lang.org/tools/install
- Node.js (v18+): https://nodejs.org/
- OS-specific Tauri dependencies: https://tauri.app/start/prerequisites/

Running Locally:

1. Clone the repository:
   git clone https://github.com/AntigonusMonophthalmus/smart-library.git
   cd smart-library

2. Install frontend dependencies:
   npm install

3. Start the development server:
   npm run tauri dev

Building for Production:

npm run tauri build

How It Works

1. Library Scanning: The app scans a folder for PDF and EPUB files, extracting metadata like title and author.
2. Text Extraction: Text is extracted from each document (page-by-page for PDFs, chapter-by-chapter for EPUBs).
3. Indexing: Extracted text is stored in a SQLite FTS5 virtual table, enabling instant full-text search.
4. Searching: When you enter a query, SQLite's FTS5 engine finds all matching passages and returns them with context snippets.
5. Opening Results: Clicking "Open Book" launches the file in your default reader, jumping to the exact page where the match was found.

Usage

1. Click "Select Folder" to choose your ebooks directory.
2. Click "Build Search Index" to process all books (progress bar shows status).
3. Use the search bar to find keywords across your entire library.
4. Click "Open Book" on any result to jump to the relevant page.

License

This project is licensed under the MIT License. See the LICENSE file for details.
