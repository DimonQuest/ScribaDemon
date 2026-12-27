use scribademon::models::{Jobs, Status, Store};
use tauri::State;
#[tauri::command]
pub fn model_status(
    store: State<'_, Store>,
    jobs: State<'_, Jobs>,
) -> Result<Status, &'static str> {
    store.status(&jobs)
}
#[tauri::command]
pub fn model_action(
    store: State<'_, Store>,
    jobs: State<'_, Jobs>,
    action: String,
    value: String,
) -> Result<(), &'static str> {
    match action.as_str() {
        "register" => store.register(std::path::Path::new(&value)),
        "remove" => store.remove(value.parse().map_err(|_| "model")?),
        _ => store.control(&jobs, &value, &action),
    }
}
