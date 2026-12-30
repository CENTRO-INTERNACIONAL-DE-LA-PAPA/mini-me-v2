//! Per-Project PDF library store backed by `library_documents` and its FTS5 index.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::store::{Project, ProjectState, parse_id};
use crate::protocol::{new_id, now_ms};

pub const DEFAULT_SEARCH_LIMIT: usize = 30;
const MAX_FTS_TOKENS: usize = 32;

const DOCUMENT_COLUMNS: &str = "d.id, d.asset_id, a.name, d.extracted_asset_id, d.title, \
                                d.summary, d.tags, d.source_url, d.doi, d.page_count, \
                                d.created_at, d.updated_at";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LibraryDocument {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub asset_name: String,
    pub extracted_asset_id: Option<Uuid>,
    pub title: String,
    pub summary: String,
    pub tags: Vec<String>,
    pub source_url: Option<String>,
    pub doi: Option<String>,
    pub page_count: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AddedLibraryDocument {
    pub document: LibraryDocument,
    pub total_count: usize,
    /// Previous `extracted_asset_id` replaced on update and no longer referenced by any entry.
    pub replaced_extracted_asset_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddLibraryDocument {
    pub asset_id: Uuid,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub extracted_asset_id: Option<Uuid>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub page_count: Option<i64>,
}

struct StoredDocument {
    id: String,
    asset_id: String,
    asset_name: String,
    extracted_asset_id: Option<String>,
    title: String,
    summary: String,
    tags: String,
    source_url: Option<String>,
    doi: Option<String>,
    page_count: Option<i64>,
    created_at: i64,
    updated_at: i64,
}

impl StoredDocument {
    fn read(row: &rusqlite::Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            asset_id: row.get(1)?,
            asset_name: row.get(2)?,
            extracted_asset_id: row.get(3)?,
            title: row.get(4)?,
            summary: row.get(5)?,
            tags: row.get(6)?,
            source_url: row.get(7)?,
            doi: row.get(8)?,
            page_count: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    }

    fn into_document(self) -> AppResult<LibraryDocument> {
        Ok(LibraryDocument {
            id: parse_id(&self.id, "library document ID")?,
            asset_id: parse_id(&self.asset_id, "asset ID")?,
            asset_name: self.asset_name,
            extracted_asset_id: self
                .extracted_asset_id
                .map(|id| parse_id(&id, "extracted asset ID"))
                .transpose()?,
            title: self.title,
            summary: self.summary,
            tags: serde_json::from_str(&self.tags)?,
            source_url: self.source_url,
            doi: self.doi,
            page_count: self.page_count,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut cleaned = Vec::new();
    let mut seen = HashSet::new();
    for tag in tags {
        let trimmed = tag.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
            cleaned.push(trimmed.to_string());
        }
    }
    cleaned
}

fn verify_project_asset(project: &Project, conn: &Connection, asset_id: Uuid) -> AppResult<String> {
    let (name, rel_path): (String, String) = conn
        .query_row(
            "SELECT name, rel_path FROM assets WHERE id = ?1",
            params![asset_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::invalid_input("That file is not part of this Project."))?;
    project.paths.resolve(&rel_path)?;
    Ok(name)
}

fn count_documents(conn: &Connection) -> AppResult<usize> {
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM library_documents", [], |row| {
        row.get(0)
    })?;
    Ok(usize::try_from(total).unwrap_or(0))
}

fn sql_limit(limit: Option<usize>) -> i64 {
    limit.map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX))
}

fn fts_query(raw: &str) -> Option<String> {
    let mut terms = Vec::new();
    let mut seen = HashSet::new();
    for token in raw.split(|c: char| !c.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        if seen.insert(token.to_lowercase()) {
            terms.push(format!("\"{token}\"*"));
            if terms.len() == MAX_FTS_TOKENS {
                break;
            }
        }
    }
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" OR "))
    }
}

fn list_rows(conn: &Connection, limit: Option<usize>) -> AppResult<(Vec<LibraryDocument>, usize)> {
    let sql = format!(
        "SELECT {DOCUMENT_COLUMNS} FROM library_documents d \
         JOIN assets a ON a.id = d.asset_id \
         ORDER BY d.updated_at DESC, d.created_at DESC, d.id DESC \
         LIMIT ?1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![sql_limit(limit)], StoredDocument::read)?;
    let mut documents = Vec::new();
    for row in rows {
        documents.push(row?.into_document()?);
    }
    let total = count_documents(conn)?;
    Ok((documents, total))
}

fn unreferenced_extracted(
    conn: &Connection,
    extracted_id: Option<String>,
    owner_asset_id: Uuid,
) -> AppResult<Option<Uuid>> {
    let Some(raw) = extracted_id else {
        return Ok(None);
    };
    let parsed = parse_id(&raw, "extracted asset ID")?;
    if parsed == owner_asset_id {
        return Ok(None);
    }
    let refs: i64 = conn.query_row(
        "SELECT COUNT(*) FROM library_documents WHERE extracted_asset_id = ?1",
        params![raw],
        |row| row.get(0),
    )?;
    Ok((refs == 0).then_some(parsed))
}

/// Inserts or updates a library document for `input.asset_id`, preserving its original `id` and
/// `created_at` on update. Fails with `invalid_input` if any referenced Asset is not in `project`.
pub fn add(project: &Project, input: AddLibraryDocument) -> AppResult<AddedLibraryDocument> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::invalid_input("A library document needs a title."));
    }
    if input.page_count.is_some_and(|n| n < 0) {
        return Err(AppError::invalid_input("Page count cannot be negative."));
    }
    let summary = input.summary.trim().to_string();
    let tags = clean_tags(input.tags);
    let tags_json = serde_json::to_string(&tags)?;
    let source_url = clean_optional(input.source_url);
    let doi = clean_optional(input.doi);
    let extracted_id_str = input.extracted_asset_id.map(|id| id.to_string());
    let asset_id_str = input.asset_id.to_string();

    let state = project.lock();
    let tx = state.conn.unchecked_transaction()?;
    let asset_name = verify_project_asset(project, &tx, input.asset_id)?;
    if let Some(extracted_id) = input.extracted_asset_id {
        verify_project_asset(project, &tx, extracted_id)?;
    }

    let existing: Option<(String, i64, Option<String>)> = tx
        .query_row(
            "SELECT id, created_at, extracted_asset_id FROM library_documents WHERE asset_id = ?1",
            params![asset_id_str],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    let now = now_ms();
    let (id, created_at, previous_extracted) = match existing {
        Some((existing_id, created_at, old_extracted)) => {
            tx.execute(
                "UPDATE library_documents \
                 SET extracted_asset_id = ?1, title = ?2, summary = ?3, tags = ?4, \
                     source_url = ?5, doi = ?6, page_count = ?7, updated_at = ?8 \
                 WHERE asset_id = ?9",
                params![
                    extracted_id_str,
                    title,
                    summary,
                    tags_json,
                    source_url,
                    doi,
                    input.page_count,
                    now,
                    asset_id_str
                ],
            )?;
            let changed = old_extracted != extracted_id_str;
            (
                parse_id(&existing_id, "library document ID")?,
                created_at,
                changed.then_some(old_extracted).flatten(),
            )
        }
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO library_documents \
                 (id, asset_id, extracted_asset_id, title, summary, tags, source_url, doi, \
                  page_count, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id.to_string(),
                    asset_id_str,
                    extracted_id_str,
                    title,
                    summary,
                    tags_json,
                    source_url,
                    doi,
                    input.page_count,
                    now,
                    now
                ],
            )?;
            (id, now, None)
        }
    };

    let replaced_extracted_asset_id =
        unreferenced_extracted(&tx, previous_extracted, input.asset_id)?;
    let total_count = count_documents(&tx)?;
    tx.commit()?;

    Ok(AddedLibraryDocument {
        document: LibraryDocument {
            id,
            asset_id: input.asset_id,
            asset_name,
            extracted_asset_id: input.extracted_asset_id,
            title,
            summary,
            tags,
            source_url,
            doi,
            page_count: input.page_count,
            created_at,
            updated_at: now,
        },
        total_count,
        replaced_extracted_asset_id,
    })
}

/// Searches indexed documents with a sanitized FTS5 query, falling back to `list` when `query`
/// has no searchable words.
pub fn search(
    project: &Project,
    query: &str,
    limit: Option<usize>,
) -> AppResult<(Vec<LibraryDocument>, usize)> {
    let limit = limit.unwrap_or(DEFAULT_SEARCH_LIMIT);
    let state = project.lock();
    let Some(match_expr) = fts_query(query) else {
        return list_rows(&state.conn, Some(limit));
    };
    let sql = format!(
        "SELECT {DOCUMENT_COLUMNS} FROM library_documents_fts \
         JOIN library_documents d ON d.rowid = library_documents_fts.rowid \
         JOIN assets a ON a.id = d.asset_id \
         WHERE library_documents_fts MATCH ?1 \
         ORDER BY bm25(library_documents_fts), d.updated_at DESC, d.created_at DESC, d.id DESC \
         LIMIT ?2"
    );
    let mut stmt = state.conn.prepare(&sql)?;
    let rows = stmt.query_map(
        params![match_expr, sql_limit(Some(limit))],
        StoredDocument::read,
    )?;
    let mut documents = Vec::new();
    for row in rows {
        documents.push(row?.into_document()?);
    }
    let total = count_documents(&state.conn)?;
    Ok((documents, total))
}

/// Lists indexed documents in the Project, newest first.
pub fn list(project: &Project, limit: Option<usize>) -> AppResult<(Vec<LibraryDocument>, usize)> {
    list_rows(&project.lock().conn, limit)
}

pub fn indexed_asset_ids(state: &ProjectState) -> AppResult<HashSet<Uuid>> {
    let mut stmt = state
        .conn
        .prepare("SELECT asset_id FROM library_documents")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut ids = HashSet::new();
    for row in rows {
        ids.insert(parse_id(&row?, "asset ID")?);
    }
    Ok(ids)
}

/// Removes any library entry for `asset_id` and clears references to it as an extracted text Asset.
/// Returns the removed entry's `extracted_asset_id` when no other library entry still points to it.
pub fn delete_for_asset(conn: &Connection, asset_id: Uuid) -> AppResult<Option<Uuid>> {
    let id = asset_id.to_string();
    let extracted: Option<String> = conn
        .query_row(
            "SELECT extracted_asset_id FROM library_documents WHERE asset_id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    conn.execute(
        "DELETE FROM library_documents WHERE asset_id = ?1",
        params![id],
    )?;
    conn.execute(
        "UPDATE library_documents SET extracted_asset_id = NULL WHERE extracted_asset_id = ?1",
        params![id],
    )?;
    unreferenced_extracted(conn, extracted, asset_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::assets;
    use crate::projects::test_support::{temp_project, user};

    fn add_pdf(project: &Project, name: &str) -> Uuid {
        assets::import::import_bytes(project, name, "application/pdf", b"%PDF-1.4\n", &user())
            .unwrap()
            .id
    }

    fn doc_input(asset_id: Uuid, title: &str, summary: &str, tags: &[&str]) -> AddLibraryDocument {
        AddLibraryDocument {
            asset_id,
            title: title.into(),
            summary: summary.into(),
            tags: tags.iter().map(|t| (*t).into()).collect(),
            extracted_asset_id: None,
            source_url: None,
            doi: None,
            page_count: Some(8),
        }
    }

    #[test]
    fn add_persists_upserts_in_place_and_lists_newest_first() {
        let (_dir, project) = temp_project();
        let pdf1 = add_pdf(&project, "canete_trial.pdf");
        let extracted = assets::write_generated(
            &project,
            "canete_extracted.md",
            "text/markdown",
            b"# Text",
            &user(),
            true,
        )
        .unwrap()
        .id;

        let first = add(
            &project,
            doc_input(
                pdf1,
                "Cañete trial",
                "Irrigation deficit study.",
                &["drought", "potato"],
            ),
        )
        .unwrap();
        assert_eq!(first.total_count, 1);
        assert_eq!(first.replaced_extracted_asset_id, None);
        assert_eq!(first.document.asset_name, "canete_trial.pdf");
        assert!(indexed_asset_ids(&project.lock()).unwrap().contains(&pdf1));

        let updated = add(
            &project,
            AddLibraryDocument {
                extracted_asset_id: Some(extracted),
                source_url: Some("https://example.org/canete.pdf".into()),
                doi: Some("10.1234/canete".into()),
                ..doc_input(
                    pdf1,
                    "Cañete trial (revised)",
                    "Frost resistance study.",
                    &["frost"],
                )
            },
        )
        .unwrap();
        assert_eq!(updated.total_count, 1);
        assert_eq!(updated.replaced_extracted_asset_id, None);
        assert_eq!(updated.document.id, first.document.id);
        assert_eq!(updated.document.created_at, first.document.created_at);
        assert!(updated.document.updated_at >= first.document.updated_at);
        assert_eq!(updated.document.extracted_asset_id, Some(extracted));

        let extracted_v2 = assets::write_generated(
            &project,
            "canete_extracted_v2.md",
            "text/markdown",
            b"# Text v2",
            &user(),
            true,
        )
        .unwrap()
        .id;
        let reindexed = add(
            &project,
            AddLibraryDocument {
                extracted_asset_id: Some(extracted_v2),
                ..doc_input(
                    pdf1,
                    "Cañete trial (revised)",
                    "Frost resistance study.",
                    &["frost"],
                )
            },
        )
        .unwrap();
        assert_eq!(reindexed.replaced_extracted_asset_id, Some(extracted));

        let (old_hits, _) = search(&project, "irrigation", None).unwrap();
        assert!(old_hits.is_empty());
        let (new_hits, _) = search(&project, "frost", None).unwrap();
        assert_eq!(new_hits.len(), 1);
        assert_eq!(new_hits[0].id, first.document.id);

        let pdf2 = add_pdf(&project, "huancayo_trial.pdf");
        let second = add(
            &project,
            doc_input(
                pdf2,
                "Huancayo trial",
                "Yield across altitudes.",
                &["yield"],
            ),
        )
        .unwrap();
        assert_eq!(second.total_count, 2);

        let (listed, total) = list(&project, None).unwrap();
        assert_eq!(total, 2);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, second.document.id);
    }

    #[test]
    fn add_rejects_assets_from_another_project() {
        let (_dir_a, project_a) = temp_project();
        let (_dir_b, project_b) = temp_project();
        let local_pdf = add_pdf(&project_a, "local.pdf");
        let foreign_pdf = add_pdf(&project_b, "foreign.pdf");

        let err = add(
            &project_a,
            doc_input(foreign_pdf, "Foreign", "Summary", &[]),
        )
        .unwrap_err();
        assert_eq!(err.code, "invalid_input");

        let err = add(
            &project_a,
            AddLibraryDocument {
                extracted_asset_id: Some(foreign_pdf),
                ..doc_input(local_pdf, "Local", "Summary", &[])
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "invalid_input");

        let (listed, total) = list(&project_a, None).unwrap();
        assert!(listed.is_empty());
        assert_eq!(total, 0);
    }

    #[test]
    fn search_sanitizes_malformed_fts5_queries_and_falls_back_when_blank() {
        let (_dir, project) = temp_project();
        let pdf = add_pdf(&project, "late_blight.pdf");
        add(
            &project,
            doc_input(
                pdf,
                "Cañete late-blight resistance",
                "Field study in Peru during 2024.",
                &["late-blight", "peru"],
            ),
        )
        .unwrap();

        let (hits, total) = search(&project, "late-blight (Peru): 2024?", None).unwrap();
        assert_eq!(total, 1);
        assert_eq!(hits.len(), 1);

        let (hits, _) = search(&project, "canete", None).unwrap();
        assert_eq!(hits.len(), 1);

        let (hits, _) = search(&project, "NOT OR AND NEAR * ^ \"((( )))", None).unwrap();
        assert!(hits.is_empty());

        let (fallback, total) = search(&project, "??? --- ()", None).unwrap();
        assert_eq!(total, 1);
        assert_eq!(fallback.len(), 1);
    }

    #[test]
    fn deleting_or_replacing_an_asset_cleans_up_the_library_and_hidden_extracted_file() {
        let (_dir, project) = temp_project();
        let pdf = add_pdf(&project, "old_report.pdf");
        let extracted = assets::write_generated(
            &project,
            "old_report_extracted.md",
            "text/markdown",
            b"Extracted",
            &user(),
            true,
        )
        .unwrap()
        .id;
        let extracted_path = assets::file_path(&project, extracted).unwrap();
        add(
            &project,
            AddLibraryDocument {
                extracted_asset_id: Some(extracted),
                ..doc_input(pdf, "Old report", "Late blight field notes.", &["blight"])
            },
        )
        .unwrap();

        let files = assets::files::project_files(&project, 10).unwrap();
        assert!(files.iter().any(|f| f.asset.id == pdf && f.indexed));

        assets::delete(&project, pdf).unwrap();
        let (listed, total) = list(&project, None).unwrap();
        assert!(listed.is_empty());
        assert_eq!(total, 0);
        let (hits, _) = search(&project, "blight", None).unwrap();
        assert!(hits.is_empty());
        assert!(indexed_asset_ids(&project.lock()).unwrap().is_empty());
        assert!(!extracted_path.exists());
        assert!(assets::find(&project.lock(), extracted).is_err());

        // Replacing an indexed PDF removes its stale entry and hidden Markdown Asset.
        let replaced_pdf = add_pdf(&project, "trial.pdf");
        let replaced_extracted = assets::write_generated(
            &project,
            "trial_extracted.md",
            "text/markdown",
            b"Old version",
            &user(),
            true,
        )
        .unwrap()
        .id;
        let replaced_extracted_path = assets::file_path(&project, replaced_extracted).unwrap();
        add(
            &project,
            AddLibraryDocument {
                extracted_asset_id: Some(replaced_extracted),
                ..doc_input(replaced_pdf, "Trial v1", "Outdated findings.", &["trial"])
            },
        )
        .unwrap();
        assets::replace_or_write_generated(
            &project,
            "trial.pdf",
            "application/pdf",
            b"%PDF-1.7 new\n",
            &user(),
        )
        .unwrap();
        assert!(list(&project, None).unwrap().0.is_empty());
        assert!(!replaced_extracted_path.exists());
        assert!(assets::find(&project.lock(), replaced_extracted).is_err());

        // Removing only the extracted Asset clears the link while keeping the PDF indexed.
        let pdf2 = add_pdf(&project, "kept.pdf");
        let kept_extracted = assets::write_generated(
            &project,
            "kept_extracted.md",
            "text/markdown",
            b"Kept",
            &user(),
            true,
        )
        .unwrap()
        .id;
        add(
            &project,
            AddLibraryDocument {
                extracted_asset_id: Some(kept_extracted),
                ..doc_input(pdf2, "Kept", "Still indexed.", &["kept"])
            },
        )
        .unwrap();
        assets::remove(&project, kept_extracted).unwrap();
        let (listed, _) = list(&project, None).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].extracted_asset_id, None);
    }
}
