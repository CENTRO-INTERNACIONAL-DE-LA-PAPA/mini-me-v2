//! Documents: Quarto Markdown (`.qmd`) Assets of a Project that the user creates and edits in
//! the document view. A document is an ordinary Asset, so Files, attachments and the read
//! tools see it like any other file; this module only creates, reads and rewrites them.

pub mod comments;
pub mod quarto;
pub mod suggestions;

use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::library::SCRIBE;
use crate::projects::assets;
use crate::projects::paths::write_atomic;
use crate::projects::store::{Project, ProjectState};
use crate::projects::versions::{self, StoredContent, VersionReason};
use crate::protocol::{AssetRef, Author, AuthorKind, now_ms};

pub const EXTENSION: &str = ".qmd";
const MEDIA_TYPE: &str = "text/markdown";
/// In bytes; the same limit as for text files a Mini-Me saves.
const MAX_BYTES: usize = 2 * 1024 * 1024;
const REFERENCES: &str = "references.bib";
pub const MINI_ME_KEY: &str = "mini_me";

pub fn is_document(name: &str) -> bool {
    name.to_lowercase().ends_with(EXTENSION)
}

pub fn file_name(title: &str) -> String {
    assets::names::generated_name(&format!("{title}{EXTENSION}"))
}

/// A YAML header with `title`, `author` when given, and the `references` file listing Mini-Me.
/// Values are JSON strings, which YAML reads as quoted strings, so any title is safe.
pub fn header(title: &str, author: Option<&str>, references: &str) -> String {
    let quote = |value: &str| serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into());
    let mut header = format!("---\ntitle: {}\n", quote(title));
    if let Some(author) = author.map(str::trim).filter(|a| !a.is_empty()) {
        header.push_str(&format!("author: {}\n", quote(author)));
    }
    header.push_str(&format!(
        "bibliography: {}\nciteproc: true\nnocite: |\n  @{MINI_ME_KEY}\n---\n\n",
        quote(references)
    ));
    header
}

pub fn mini_me_entry() -> String {
    format!(
        "@software{{{MINI_ME_KEY},\n  title = {{Mini-Me}},\n  \
         author = {{{{International Potato Center (CIP)}}}},\n  year = {{{}}},\n  \
         url = {{https://github.com/CENTRO-INTERNACIONAL-DE-LA-PAPA/mini-me-v2}}\n}}\n",
        year_of_unix_days(now_ms().div_euclid(86_400_000))
    )
}

fn year_of_unix_days(days: i64) -> i64 {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    year_of_era + era * 400 + i64::from(march_month >= 10)
}

/// Stores the document `title` with `body` and its references file, both added by `by`: the
/// user's files are `upload`s, a Mini-Me's `generated`.
pub fn create(
    project: &Project,
    title: &str,
    author: Option<&str>,
    body: &str,
    by: &Author,
) -> AppResult<AssetRef> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::invalid_input("A document needs a title."));
    }
    if body.len() > MAX_BYTES {
        return Err(AppError::invalid_input("A document can be at most 2 MiB."));
    }
    let references = store(project, REFERENCES, mini_me_entry().as_bytes(), by)?;
    let mut text = header(title, author, &references.name);
    if !body.trim().is_empty() {
        text.push_str(&format!("{}\n", body.trim()));
    }
    store(project, &file_name(title), text.as_bytes(), by).inspect_err(|_| {
        let _ = assets::remove(project, references.id);
    })
}

fn store(project: &Project, name: &str, bytes: &[u8], by: &Author) -> AppResult<AssetRef> {
    let media_type = if is_document(name) { MEDIA_TYPE } else { "" };
    match by.kind {
        AuthorKind::User => assets::import::import_bytes(project, name, media_type, bytes, by),
        _ => assets::write_generated(project, name, media_type, bytes, by, false),
    }
}

pub fn keep_references(project: &Project, source: &str, user: &Author) -> AppResult<()> {
    let Some(name) = bibliography_name(source) else {
        return Ok(());
    };
    let wanted = name.to_lowercase();
    let present = assets::list(project, None)?
        .into_iter()
        .find(|a| a.name.to_lowercase() == wanted);
    let Some(asset) = present else {
        assets::import::import_bytes(project, &name, "", mini_me_entry().as_bytes(), user)?;
        return Ok(());
    };
    let path = assets::file_path(project, asset.id)?;
    let Ok(text) = String::from_utf8(std::fs::read(&path)?) else {
        return Ok(());
    };
    if has_mini_me_entry(&text) {
        return Ok(());
    }
    versions::check_before_write(project, asset.id)?;
    let text = format!("{}\n\n{}", text.trim_end(), mini_me_entry());
    let stored = versions::keep(project, text.as_bytes())?;
    let state = project.lock();
    write_atomic(&path, text.as_bytes())?;
    let mtime = versions::file_mtime(&path);
    record_saved(&state, asset.id, &stored, mtime, user)
}

fn bibliography_name(source: &str) -> Option<String> {
    let header = source
        .trim_start()
        .strip_prefix("---\n")?
        .split("\n---")
        .next()?;
    let value = header
        .lines()
        .find_map(|line| line.strip_prefix("bibliography:"))?
        .trim();
    let name = value.trim_matches(|c| c == '"' || c == '\'');
    let plain = !name.is_empty()
        && !value.starts_with('[')
        && !name.contains(['/', '\\'])
        && assets::names::check_name(name).is_ok();
    plain.then(|| name.to_string())
}

fn has_mini_me_entry(text: &str) -> bool {
    text.split('@').skip(1).any(|entry| {
        entry.split_once('{').is_some_and(|(_, rest)| {
            rest.trim_start()
                .strip_prefix(MINI_ME_KEY)
                .is_some_and(|after| after.trim_start().starts_with(','))
        })
    })
}

/// A document's text and when its file last changed (Unix ms), as the document view opens it.
#[derive(Debug, Serialize)]
pub struct OpenedDocument {
    pub text: String,
    pub modified_at: Option<i64>,
}

pub fn open(project: &Project, id: Uuid) -> AppResult<OpenedDocument> {
    let path = document_path(project, id)?;
    versions::check(project, id)?;
    let text = read(project, id)?;
    let modified_at = std::fs::metadata(&path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_millis() as i64);
    Ok(OpenedDocument { text, modified_at })
}

/// A thread's or suggestion's passage as the document view tracks it while the user edits.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Anchor {
    pub id: Uuid,
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Anchors {
    pub threads: Vec<Anchor>,
    pub suggestions: Vec<Anchor>,
}

/// The text between UTF-16 offsets `start` and `end`; none when they do not mark a passage.
pub fn passage(text: &str, start: u32, end: u32) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (start, end) = (start as usize, end as usize);
    if start >= end || end > units.len() {
        return None;
    }
    String::from_utf16(&units[start..end]).ok()
}

pub fn read(project: &Project, id: Uuid) -> AppResult<String> {
    let path = document_path(project, id)?;
    String::from_utf8(std::fs::read(path)?)
        .map_err(|_| AppError::invalid_input("This document is not readable text."))
}

/// Replaces the document's text as `write` does and moves its threads and suggestions to
/// `anchors`, without recording a version.
pub fn save(project: &Project, id: Uuid, text: &str, anchors: &Anchors) -> AppResult<()> {
    write(project, id, text, None, anchors, None)
}

/// Replaces the document's text as `save` does and records a version authored by `author` if the
/// content changed.
pub fn save_version(
    project: &Project,
    id: Uuid,
    text: &str,
    anchors: &Anchors,
    author: &Author,
) -> AppResult<()> {
    write(
        project,
        id,
        text,
        None,
        anchors,
        Some((author, VersionReason::Saved)),
    )
}

/// Records the document's present file as a version authored by `author` if its content differs
/// from the latest version.
pub fn record_version(project: &Project, id: Uuid, author: &Author) -> AppResult<()> {
    let path = document_path(project, id)?;
    let bytes = std::fs::read(&path)?;
    let stored = versions::keep(project, bytes.as_slice())?;
    let mtime = versions::file_mtime(&path);
    record_saved(&project.lock(), id, &stored, mtime, author)
}

fn record_saved(
    state: &ProjectState,
    id: Uuid,
    stored: &StoredContent,
    mtime: Option<i64>,
    author: &Author,
) -> AppResult<()> {
    let tx = state.conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE assets SET size_bytes = ?1, checked_modified_at = ?2 WHERE id = ?3",
        params![stored.size_bytes, mtime, id.to_string()],
    )?;
    versions::record(&tx, id, stored, Some(author), VersionReason::Saved)?;
    tx.commit()?;
    Ok(())
}

/// Writes through a temporary file, so a failed write leaves the previous content whole; records
/// `added_by` and a version when given.
fn write(
    project: &Project,
    id: Uuid,
    text: &str,
    added_by: Option<&Author>,
    anchors: &Anchors,
    version: Option<(&Author, VersionReason)>,
) -> AppResult<()> {
    if text.len() > MAX_BYTES {
        return Err(AppError::invalid_input("A document can be at most 2 MiB."));
    }
    let path = document_path(project, id)?;
    let stored = match version {
        Some(_) => Some(versions::keep(project, text.as_bytes())?),
        None => None,
    };
    // Held until the size is recorded, so saves that overlap (typing, closing, exporting, a
    // draft ending) take turns with the temporary file instead of writing it at once.
    let state = project.lock();
    write_atomic(&path, text.as_bytes())?;
    let mtime = versions::file_mtime(&path);
    let tx = state.conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE assets SET size_bytes = ?1, checked_modified_at = ?2, \
         added_by_kind = COALESCE(?3, added_by_kind), \
         added_by_id = COALESCE(?4, added_by_id) WHERE id = ?5",
        params![
            text.len() as i64,
            mtime,
            added_by.map(|a| a.kind.as_str()),
            added_by.map(|a| a.id.as_str()),
            id.to_string()
        ],
    )?;
    comments::move_anchors(&tx, id, text, &anchors.threads)?;
    suggestions::move_anchors(&tx, id, text, &anchors.suggestions)?;
    if let (Some((author, reason)), Some(stored)) = (version, stored.as_ref()) {
        versions::record(&tx, id, stored, Some(author), reason)?;
    }
    tx.commit()?;
    Ok(())
}

/// Writes `body` after `header`, the document's current text. A document that was only a YAML
/// header becomes Scribe's in Files; an empty draft changes nothing.
pub fn save_draft(
    project: &Project,
    id: Uuid,
    header: &str,
    body: &str,
    user: &Author,
) -> AppResult<()> {
    let body = body.trim();
    if body.is_empty() {
        return Ok(());
    }
    record_version(project, id, user)?;
    let scribe = Author {
        kind: AuthorKind::MiniMe,
        id: SCRIBE.to_string(),
    };
    let added_by = only_header(header).then_some(&scribe);
    let text = format!("{}\n\n{body}\n", header.trim_end_matches('\n'));
    write(
        project,
        id,
        &text,
        added_by,
        &Anchors::default(),
        Some((&scribe, VersionReason::Saved)),
    )
}

/// Whether `text` is a YAML header with nothing after it.
fn only_header(text: &str) -> bool {
    let Some(rest) = text.trim_start().strip_prefix("---\n") else {
        return false;
    };
    rest.split_once("\n---")
        .is_some_and(|(_, after)| after.trim().is_empty())
}

/// The name of the PDF exported from the document `name`: `report.qmd` gives `report.pdf`.
pub fn pdf_name(name: &str) -> String {
    let stem = if is_document(name) {
        &name[..name.len() - EXTENSION.len()]
    } else {
        name
    };
    assets::names::generated_name(&format!("{stem}.pdf"))
}

/// Stores it as a generated Asset added by whoever added the document, else by `user`, replacing an
/// earlier PDF of the same name.
pub fn store_pdf(
    project: &Project,
    id: Uuid,
    name: &str,
    pdf: &[u8],
    user: &Author,
) -> AppResult<AssetRef> {
    let author = assets::added_by(project, id)?.unwrap_or_else(|| user.clone());
    assets::replace_or_write_generated(project, &pdf_name(name), "application/pdf", pdf, &author)
}

/// The file of the Asset `id`, which must be a document of this Project.
fn document_path(project: &Project, id: Uuid) -> AppResult<std::path::PathBuf> {
    let asset = assets::find(&project.lock(), id)?;
    if !is_document(&asset.name) {
        return Err(AppError::invalid_input(format!(
            "\"{}\" is not a document.",
            asset.name
        )));
    }
    assets::file_path(project, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::test_support::temp_project;

    fn user() -> Author {
        Author {
            kind: AuthorKind::User,
            id: "u".into(),
        }
    }

    #[test]
    fn only_documents_are_saved() {
        let (_dir, project) = temp_project();
        let csv = assets::import::import_bytes(
            &project,
            "field-trial.csv",
            "text/csv",
            b"a,b\n",
            &user(),
        )
        .unwrap();
        let error = save(&project, csv.id, "# Not a table", &Anchors::default()).unwrap_err();
        assert_eq!(error.code, "invalid_input");
        let path = assets::file_path(&project, csv.id).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"a,b\n");
    }

    #[test]
    fn a_blank_draft_keeps_the_text() {
        let (_dir, project) = temp_project();
        let asset = create(&project, "Trial design", None, "", &user()).unwrap();
        let header = read(&project, asset.id).unwrap();
        save_draft(
            &project,
            asset.id,
            &header,
            "\n# Summary\n\nYield fell.\n\n",
            &user(),
        )
        .unwrap();
        save_draft(&project, asset.id, &header, "   ", &user()).unwrap();
        assert!(read(&project, asset.id).unwrap().ends_with("Yield fell.\n"));
    }

    #[test]
    fn a_failed_save_leaves_the_document_whole() {
        let (_dir, project) = temp_project();
        let asset = create(&project, "Report", None, "", &user()).unwrap();
        let path = assets::file_path(&project, asset.id).unwrap();
        // A directory where the temporary file would go makes the write fail.
        std::fs::create_dir(path.with_extension("qmd.tmp")).unwrap();
        assert!(save(&project, asset.id, "# New", &Anchors::default()).is_err());
        assert_eq!(
            read(&project, asset.id).unwrap(),
            header("Report", None, "references.bib")
        );
    }
}
