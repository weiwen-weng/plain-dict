use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use mdictlib::{Limits, MddFile, MdxFile, OpenOptions};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::format_mdict_error;

const HISTORY_LIMIT: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStore {
    pub dictionaries: Vec<DictionaryRecord>,
    pub history: Vec<String>,
}

impl Default for LibraryStore {
    fn default() -> Self {
        Self {
            dictionaries: Vec::new(),
            history: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryRecord {
    pub id: String,
    pub title: String,
    pub mdx_path: String,
    pub mdd_paths: Vec<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MddView {
    pub path: String,
    pub file_name: String,
    pub missing: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryView {
    pub id: String,
    pub title: String,
    pub mdx_path: String,
    pub enabled: bool,
    pub missing: bool,
    pub error: Option<String>,
    pub entry_count: Option<u64>,
    pub mdd_files: Vec<MddView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    pub dictionaries: Vec<DictionaryView>,
    pub history: Vec<String>,
}

pub struct OpenDictionary {
    pub record: DictionaryRecord,
    pub mdx: Option<MdxFile>,
    pub mdds: Vec<MddFile>,
    pub mdd_errors: Vec<Option<String>>,
    pub error: Option<String>,
}

pub struct Library {
    data_dir: PathBuf,
    store: LibraryStore,
    open: HashMap<String, OpenDictionary>,
}

pub struct AppState {
    pub library: Mutex<Library>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            library: Mutex::new(Library::load(data_dir)),
        }
    }
}

impl Library {
    pub fn load(data_dir: PathBuf) -> Self {
        let store = read_store(&store_path(&data_dir)).unwrap_or_default();
        let mut library = Self {
            data_dir,
            store,
            open: HashMap::new(),
        };
        library.reopen_all();
        library
    }

    pub fn view(&self) -> LibraryView {
        LibraryView {
            dictionaries: self
                .store
                .dictionaries
                .iter()
                .map(|record| self.dictionary_view(record))
                .collect(),
            history: self.store.history.clone(),
        }
    }

    pub fn import_mdx(&mut self, path: impl AsRef<Path>) -> Result<LibraryView, String> {
        let path = canonicalize_existing(path.as_ref())?;
        if !has_extension(&path, "mdx") {
            return Err("Choose an .mdx dictionary file.".to_string());
        }
        if self
            .store
            .dictionaries
            .iter()
            .any(|record| same_path(&record.mdx_path, &path))
        {
            return Err("That dictionary is already imported.".to_string());
        }

        let mdx = open_mdx(&path)?;
        let title = dictionary_title(&mdx, &path);
        let record = DictionaryRecord {
            id: Uuid::new_v4().to_string(),
            title,
            mdx_path: path_to_string(&path),
            mdd_paths: Vec::new(),
            enabled: true,
        };
        self.open.insert(
            record.id.clone(),
            OpenDictionary {
                record: record.clone(),
                mdx: Some(mdx),
                mdds: Vec::new(),
                mdd_errors: Vec::new(),
                error: None,
            },
        );
        self.store.dictionaries.push(record);
        self.save()?;
        Ok(self.view())
    }

    pub fn attach_mdd(
        &mut self,
        dictionary_id: &str,
        paths: Vec<String>,
    ) -> Result<LibraryView, String> {
        let record_index = self
            .store
            .dictionaries
            .iter()
            .position(|record| record.id == dictionary_id)
            .ok_or_else(|| "Dictionary not found.".to_string())?;

        for raw in paths {
            let path = canonicalize_existing(Path::new(&raw))?;
            if !has_extension(&path, "mdd") {
                return Err("Choose .mdd resource files.".to_string());
            }
            let path_string = path_to_string(&path);
            if self.store.dictionaries[record_index]
                .mdd_paths
                .iter()
                .any(|existing| same_path(existing, &path))
            {
                continue;
            }
            let mdd = open_mdd(&path)?;
            self.store.dictionaries[record_index]
                .mdd_paths
                .push(path_string);
            if let Some(open) = self.open.get_mut(dictionary_id) {
                open.record = self.store.dictionaries[record_index].clone();
                open.mdds.push(mdd);
                open.mdd_errors.push(None);
            }
        }

        self.save()?;
        Ok(self.view())
    }

    pub fn remove_dictionary(&mut self, dictionary_id: &str) -> Result<LibraryView, String> {
        let before = self.store.dictionaries.len();
        self.store
            .dictionaries
            .retain(|record| record.id != dictionary_id);
        if self.store.dictionaries.len() == before {
            return Err("Dictionary not found.".to_string());
        }
        self.open.remove(dictionary_id);
        self.save()?;
        Ok(self.view())
    }

    pub fn detach_mdd(&mut self, dictionary_id: &str, mdd_path: &str) -> Result<LibraryView, String> {
        let record = self
            .store
            .dictionaries
            .iter_mut()
            .find(|record| record.id == dictionary_id)
            .ok_or_else(|| "Dictionary not found.".to_string())?;
        let before = record.mdd_paths.len();
        record
            .mdd_paths
            .retain(|path| !same_path_str(path, mdd_path));
        if record.mdd_paths.len() == before {
            return Err("Resource file not found.".to_string());
        }
        self.reopen_one(dictionary_id);
        self.save()?;
        Ok(self.view())
    }

    pub fn set_enabled(&mut self, dictionary_id: &str, enabled: bool) -> Result<LibraryView, String> {
        let record = self
            .store
            .dictionaries
            .iter_mut()
            .find(|record| record.id == dictionary_id)
            .ok_or_else(|| "Dictionary not found.".to_string())?;
        record.enabled = enabled;
        if let Some(open) = self.open.get_mut(dictionary_id) {
            open.record.enabled = enabled;
        }
        self.save()?;
        Ok(self.view())
    }

    pub fn record_history(&mut self, query: &str) -> Result<LibraryView, String> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(self.view());
        }
        self.store.history.retain(|item| item != query);
        self.store.history.insert(0, query.to_string());
        self.store.history.truncate(HISTORY_LIMIT);
        self.save()?;
        Ok(self.view())
    }

    pub fn clear_history(&mut self) -> Result<LibraryView, String> {
        self.store.history.clear();
        self.save()?;
        Ok(self.view())
    }

    pub fn enabled_dictionaries(&self) -> Vec<&OpenDictionary> {
        self.store
            .dictionaries
            .iter()
            .filter(|record| record.enabled)
            .filter_map(|record| self.open.get(&record.id))
            .filter(|open| open.mdx.is_some())
            .collect()
    }

    pub fn dictionary(&self, id: &str) -> Option<&OpenDictionary> {
        self.open.get(id)
    }

    fn reopen_all(&mut self) {
        self.open.clear();
        let ids: Vec<String> = self
            .store
            .dictionaries
            .iter()
            .map(|record| record.id.clone())
            .collect();
        for id in ids {
            self.reopen_one(&id);
        }
    }

    fn reopen_one(&mut self, dictionary_id: &str) {
        let Some(record) = self
            .store
            .dictionaries
            .iter()
            .find(|record| record.id == dictionary_id)
            .cloned()
        else {
            self.open.remove(dictionary_id);
            return;
        };

        let mut open = OpenDictionary {
            record: record.clone(),
            mdx: None,
            mdds: Vec::new(),
            mdd_errors: Vec::new(),
            error: None,
        };

        match open_mdx(Path::new(&record.mdx_path)) {
            Ok(mdx) => open.mdx = Some(mdx),
            Err(error) => open.error = Some(error),
        }

        for mdd_path in &record.mdd_paths {
            match open_mdd(Path::new(mdd_path)) {
                Ok(mdd) => {
                    open.mdds.push(mdd);
                    open.mdd_errors.push(None);
                }
                Err(error) => {
                    open.mdd_errors.push(Some(error));
                }
            }
        }

        self.open.insert(dictionary_id.to_string(), open);
    }

    fn dictionary_view(&self, record: &DictionaryRecord) -> DictionaryView {
        let open = self.open.get(&record.id);
        let missing = !Path::new(&record.mdx_path).is_file();
        let error = open.and_then(|item| item.error.clone()).or_else(|| {
            if missing {
                Some("Dictionary file is missing.".to_string())
            } else {
                None
            }
        });
        let entry_count = open.and_then(|item| item.mdx.as_ref().map(MdxFile::len));
        let mdd_files = record
            .mdd_paths
            .iter()
            .enumerate()
            .map(|(index, path)| {
                let missing = !Path::new(path).is_file();
                let error = open
                    .and_then(|item| item.mdd_errors.get(index).cloned().flatten())
                    .or_else(|| {
                        if missing {
                            Some("Resource file is missing.".to_string())
                        } else {
                            None
                        }
                    });
                MddView {
                    path: path.clone(),
                    file_name: file_name(path),
                    missing,
                    error,
                }
            })
            .collect();

        DictionaryView {
            id: record.id.clone(),
            title: record.title.clone(),
            mdx_path: record.mdx_path.clone(),
            enabled: record.enabled,
            missing,
            error,
            entry_count,
            mdd_files,
        }
    }

    fn save(&self) -> Result<(), String> {
        fs::create_dir_all(&self.data_dir).map_err(|error| error.to_string())?;
        let path = store_path(&self.data_dir);
        let json = serde_json::to_string_pretty(&self.store).map_err(|error| error.to_string())?;
        fs::write(path, json).map_err(|error| error.to_string())
    }
}

pub fn open_options() -> OpenOptions {
    OpenOptions::new().with_limits(Limits::large_dictionary())
}

fn open_mdx(path: &Path) -> Result<MdxFile, String> {
    if !path.is_file() {
        return Err("Dictionary file is missing.".to_string());
    }
    MdxFile::open_with_options(path, &open_options()).map_err(format_mdict_error)
}

fn open_mdd(path: &Path) -> Result<MddFile, String> {
    if !path.is_file() {
        return Err("Resource file is missing.".to_string());
    }
    MddFile::open_with_options(path, &open_options()).map_err(format_mdict_error)
}

fn dictionary_title(mdx: &MdxFile, path: &Path) -> String {
    mdx.header()
        .title()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Dictionary")
                .to_string()
        })
}

fn store_path(data_dir: &Path) -> PathBuf {
    data_dir.join("library.json")
}

fn read_store(path: &Path) -> Result<LibraryStore, String> {
    if !path.is_file() {
        return Ok(LibraryStore::default());
    }
    let json = fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&json).map_err(|error| error.to_string())
}

fn canonicalize_existing(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|_| format!("File not found: {}", path.display()))
}

fn has_extension(path: &Path, expected: &str) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case(expected))
        .unwrap_or(false)
}

fn path_to_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn same_path(stored: &str, path: &Path) -> bool {
    same_path_str(stored, &path_to_string(path))
}

fn same_path_str(left: &str, right: &str) -> bool {
    normalize_path(left) == normalize_path(right)
}

fn normalize_path(path: &str) -> String {
    path.replace('/', "\\").to_ascii_lowercase()
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_string()
}
