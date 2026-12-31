use scribademon::models::Store;
#[test]
fn local_registration_survives_restart_and_forgetting_preserves_original_files() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local");
    let store = Store::open(&dir.path().join("managed")).unwrap();
    assert!(store.register(&local).is_err());
    std::fs::create_dir_all(local.join("am")).unwrap();
    std::fs::create_dir_all(local.join("conf")).unwrap();
    std::fs::write(local.join("am/final.mdl"), b"fixture").unwrap();
    std::fs::write(local.join("conf/model.conf"), b"fixture").unwrap();
    store.register(&local).unwrap();
    store.register(&local).unwrap();
    let other = Store::open(&dir.path().join("managed")).unwrap();
    assert_eq!(other.installed().unwrap().len(), 1);
    other.remove(other.installed().unwrap()[0].id).unwrap();
    assert!(store.installed().unwrap().is_empty());
    assert!(local.join("am/final.mdl").is_file());
}

#[test]
fn bundled_models_are_listed_as_installed_but_not_managed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("managed")).unwrap();
    let bundled = dir.path().join("bundled");
    let model = bundled.join("vosk-model-small-ru-0.22");
    std::fs::create_dir_all(model.join("am")).unwrap();
    std::fs::create_dir_all(model.join("conf")).unwrap();
    std::fs::write(model.join("am/final.mdl"), b"fixture").unwrap();
    std::fs::write(model.join("conf/model.conf"), b"fixture").unwrap();
    let store = store.with_bundled(Some(bundled));
    let rows = store.installed().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "vosk-model-small-ru-0.22");
    assert!(!rows[0].managed);
    assert!(store.remove(rows[0].id).is_err());
}

#[test]
#[ignore = "Set VOSK_ZIP to the verified small RU archive"]
fn corrupt_update_keeps_previous_model() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let name = "vosk-model-small-ru-0.22";
    let part = dir.path().join(format!("{name}.part"));
    std::fs::copy(std::env::var_os("VOSK_ZIP").unwrap(), &part).unwrap();
    store.install(name).unwrap();
    let old = store.installed().unwrap().remove(0);
    assert!(old.managed);
    std::fs::copy(std::env::var_os("VOSK_ZIP").unwrap(), &part).unwrap();
    std::io::Write::write_all(
        &mut std::fs::OpenOptions::new().write(true).open(&part).unwrap(),
        b"broken",
    )
    .unwrap();
    assert_eq!(store.install(name), Err("checksum"));
    assert_eq!(store.installed().unwrap()[0].path, old.path);
    let path = std::path::Path::new(&old.path);
    assert!(path.join("am/final.mdl").is_file());
    store.remove(old.id).unwrap();
    assert!(!path.exists());
}
#[test]
#[ignore = "Network smoke test: downloads the small English model from the GitHub mirror"]
fn downloads_a_model_from_the_mirror() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let jobs = scribademon::models::Jobs::default();
    let name = "vosk-model-small-en-us-0.15";
    store.control(&jobs, name, "start").unwrap();
    for _ in 0..600 {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let installed = store.installed().unwrap();
        if let Some(model) = installed.iter().find(|row| row.name == name) {
            assert!(model.managed);
            assert!(std::path::Path::new(&model.path).join("am/final.mdl").is_file());
            return;
        }
        if store.status(&jobs).unwrap().active.is_empty() {
            panic!("{:?}", store.status(&jobs).unwrap().error);
        }
    }
    panic!("download failed");
}

#[test]
#[ignore = "Network smoke test for official Vosk source"]
fn resume_existing_partial_download() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let jobs = scribademon::models::Jobs::default();
    let name = "vosk-model-small-ru-0.22";
    let part = dir.path().join(format!("{name}.part"));
    std::fs::copy(std::env::var_os("VOSK_ZIP").unwrap(), &part).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&part)
        .unwrap()
        .set_len(46000000)
        .unwrap();
    store.control(&jobs, name, "start").unwrap();
    for _ in 0..300 {
        std::thread::sleep(std::time::Duration::from_millis(300));
        if !store.installed().unwrap().is_empty() {
            return;
        }
        if store.status(&jobs).unwrap().active.is_empty() {
            panic!("{:?}", store.status(&jobs).unwrap().error);
        }
    }
    panic!("resume failed");
}
