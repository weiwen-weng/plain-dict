mod error;
mod library;
mod lookup;
mod protocol;
mod render;

use library::{AppState, LibraryView};
use lookup::{LookupResult, Suggestion};
use tauri::{AppHandle, Manager, Runtime};

#[tauri::command]
fn list_library(state: tauri::State<AppState>) -> Result<LibraryView, String> {
    let library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    Ok(library.view())
}

#[tauri::command]
fn import_mdx(path: String, state: tauri::State<AppState>) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.import_mdx(path)
}

#[tauri::command]
fn attach_mdd(
    dictionary_id: String,
    paths: Vec<String>,
    state: tauri::State<AppState>,
) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.attach_mdd(&dictionary_id, paths)
}

#[tauri::command]
fn remove_dictionary(
    dictionary_id: String,
    state: tauri::State<AppState>,
) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.remove_dictionary(&dictionary_id)
}

#[tauri::command]
fn detach_mdd(
    dictionary_id: String,
    mdd_path: String,
    state: tauri::State<AppState>,
) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.detach_mdd(&dictionary_id, &mdd_path)
}

#[tauri::command]
fn set_dictionary_enabled(
    dictionary_id: String,
    enabled: bool,
    state: tauri::State<AppState>,
) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.set_enabled(&dictionary_id, enabled)
}

#[tauri::command]
fn suggest(query: String, state: tauri::State<AppState>) -> Result<Vec<Suggestion>, String> {
    let library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    lookup::suggest(&library, &query)
}

#[tauri::command]
fn lookup(query: String, state: tauri::State<AppState>) -> Result<LookupResult, String> {
    let library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    lookup::lookup(&library, &query)
}

#[tauri::command]
fn record_history(query: String, state: tauri::State<AppState>) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.record_history(&query)
}

#[tauri::command]
fn clear_history(state: tauri::State<AppState>) -> Result<LibraryView, String> {
    let mut library = state
        .library
        .lock()
        .map_err(|_| "Dictionary library is unavailable.".to_string())?;
    library.clear_history()
}

fn data_dir<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = data_dir(app.handle()).map_err(|error| error.to_string())?;
            app.manage(AppState::new(dir));
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("dict", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                responder.respond(protocol::handle_dict_request(&app, &request));
            });
        })
        .invoke_handler(tauri::generate_handler![
            list_library,
            import_mdx,
            attach_mdd,
            remove_dictionary,
            detach_mdd,
            set_dictionary_enabled,
            suggest,
            lookup,
            record_history,
            clear_history
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use mdictlib::{MddBuilder, MdxBuilder};
    use tempfile::tempdir;

    use super::library::Library;
    use super::lookup::{lookup, resolve_headword, suggest};
    use super::render::{expand_stylesheet, stylesheet_from_header, wrap_entry_html};

    fn write_fixture_dict(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let mdx_path = dir.join("sample.mdx");
        let mdd_path = dir.join("sample.mdd");

        let mut mdx = MdxBuilder::new();
        mdx.header_attribute("Title", "Sample Dictionary").unwrap();
        mdx.header_attribute("StyleSheet", "1\r\n<i>\r\n</i>").unwrap();
        mdx.add_entry("color", "@@@LINK=colour").unwrap();
        mdx.add_entry(
            "colour",
            "`1`a shade`1`<img src=\"pic.png\"><link rel=\"stylesheet\" href=\"style.css\">",
        )
        .unwrap();
        mdx.add_entry("plain", "just text").unwrap();
        mdx.finish(File::create(&mdx_path).unwrap()).unwrap();

        let png = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 48, 0, 0, 0, 48,
            8, 6, 0, 0, 0, 87, 2, 249, 135, 0, 0, 0, 1, 115, 82, 71, 66, 0, 174, 206, 28, 233, 0, 0,
            0, 4, 103, 65, 77, 65, 0, 0, 177, 143, 11, 252, 97, 5, 0, 0, 0, 9, 112, 72, 89, 115, 0,
            0, 14, 195, 0, 0, 14, 195, 1, 199, 111, 168, 100, 0, 0, 0, 83, 73, 68, 65, 84, 104, 67,
            237, 207, 49, 13, 0, 32, 0, 192, 48, 28, 96, 20, 139, 104, 131, 31, 3, 11, 73, 143, 62,
            251, 54, 230, 218, 231, 103, 227, 13, 191, 49, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51,
            80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51,
            80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 187, 154, 45, 240, 30, 4, 84, 97,
            237, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let mut mdd = MddBuilder::new();
        mdd.header_attribute("Title", "Sample Resources").unwrap();
        mdd.add_resource("\\pic.png", &png).unwrap();
        mdd.add_resource("\\style.css", b"body{color:#123456;}").unwrap();
        mdd.finish(File::create(&mdd_path).unwrap()).unwrap();

        (mdx_path, mdd_path)
    }

    #[test]
    fn imports_dictionary_and_renders_fixture() {
        let temp = tempdir().unwrap();
        let data_dir = temp.path().join("data");
        let dict_dir = temp.path().join("dicts");
        std::fs::create_dir_all(&dict_dir).unwrap();
        let (mdx_path, mdd_path) = write_fixture_dict(&dict_dir);

        let mut library = Library::load(data_dir.clone());
        let view = library.import_mdx(&mdx_path).unwrap();
        assert_eq!(view.dictionaries.len(), 1);
        assert_eq!(view.dictionaries[0].title, "Sample Dictionary");

        let dict_id = view.dictionaries[0].id.clone();
        library
            .attach_mdd(&dict_id, vec![mdd_path.to_string_lossy().into_owned()])
            .unwrap();

        let suggestions = suggest(&library, "co").unwrap();
        assert!(suggestions.iter().any(|item| item.word == "color" || item.word == "colour"));

        let result = lookup(&library, "color").unwrap();
        assert_eq!(result.hits.len(), 1);
        assert_eq!(result.hits[0].headword, "colour");

        let open = library.dictionary(&dict_id).unwrap();
        let mdx = open.mdx.as_ref().unwrap();
        let headword = resolve_headword(mdx, "color").unwrap().unwrap();
        assert_eq!(headword, "colour");
        let entry = mdx.lookup(&headword).unwrap().unwrap();
        let rules = stylesheet_from_header(mdx.header().attribute("StyleSheet"));
        let html = wrap_entry_html(
            &expand_stylesheet(entry.text(), &rules),
            mdx.header().format(),
            &dict_id,
        );
        assert!(html.contains("<i>a shade</i>"));
        assert!(html.contains(&format!("/{dict_id}/res/pic.png")));

        let resource = open.mdds[0].lookup("\\pic.png").unwrap().unwrap();
        assert!(resource.bytes().starts_with(&[0x89, 0x50, 0x4E, 0x47]));

        library.record_history("color").unwrap();
        library.set_enabled(&dict_id, false).unwrap();

        let reloaded = Library::load(data_dir);
        let restored = reloaded.view();
        assert_eq!(restored.dictionaries.len(), 1);
        assert!(!restored.dictionaries[0].enabled);
        assert_eq!(restored.dictionaries[0].mdd_files.len(), 1);
        assert_eq!(restored.history, vec!["color".to_string()]);
    }
}
