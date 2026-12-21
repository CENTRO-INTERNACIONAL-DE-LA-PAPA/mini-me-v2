//! Built-in document templates: one folder each, with `template.json`, `body.qmd` and a layout.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

use super::quarto::{self, Layout};

#[derive(Deserialize)]
struct Meta {
    name: String,
    description: String,
    format: String,
}

#[derive(Serialize)]
pub struct TemplateInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

pub struct Template {
    pub body: String,
    pub format: String,
}

fn meta(folder: &Path) -> Option<Meta> {
    let text = std::fs::read_to_string(folder.join("template.json")).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn list(dir: &Path) -> AppResult<Vec<TemplateInfo>> {
    let mut templates = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let folder = entry?.path();
        let (Some(id), Some(meta)) = (folder.file_name().and_then(|n| n.to_str()), meta(&folder))
        else {
            continue;
        };
        templates.push(TemplateInfo {
            id: id.to_string(),
            name: meta.name,
            description: meta.description,
        });
    }
    templates.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(templates)
}

pub fn read(dir: &Path, id: &str) -> AppResult<Template> {
    let unknown = || AppError::invalid_input(format!("There is no template \"{id}\"."));
    if id.is_empty() || id.starts_with('.') || id.contains(['/', '\\']) {
        return Err(unknown());
    }
    let folder = dir.join(id);
    let meta = meta(&folder).ok_or_else(unknown)?;
    let body = std::fs::read_to_string(folder.join("body.qmd")).map_err(|_| unknown())?;
    Ok(Template {
        body,
        format: meta.format,
    })
}

pub fn layout_of(dir: &Path, source: &str) -> Option<Layout> {
    let format = quarto::header_format(source)?;
    let folders = std::fs::read_dir(dir).ok()?;
    folders.flatten().map(|e| e.path()).find_map(|folder| {
        let extensions = folder.join("_extensions");
        let provides = meta(&folder)?.format == format;
        (provides && extensions.is_dir()).then(|| Layout {
            format: format.clone(),
            extensions,
        })
    })
}
