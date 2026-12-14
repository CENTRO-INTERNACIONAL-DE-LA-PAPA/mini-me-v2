use super::*;

pub fn origin() -> Origin {
    Origin {
        installation_id: new_id(),
        user_id: new_id(),
    }
}

/// The user, as the author of the files tests import.
pub fn user() -> crate::protocol::Author {
    crate::protocol::Author {
        kind: crate::protocol::AuthorKind::User,
        id: "u".into(),
    }
}

pub fn temp_project() -> (tempfile::TempDir, Project) {
    temp_project_sharing(Arc::new(Mutex::new(Consent::default())))
}

pub fn temp_project_sharing(consent: Arc<Mutex<Consent>>) -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let root = ensure_data_root(dir.path(), DATA_FOLDER_NAME).unwrap();
    let summary = create(&root, "Test Project").unwrap();
    let project = open(&summary, origin(), consent).unwrap();
    (dir, project)
}
