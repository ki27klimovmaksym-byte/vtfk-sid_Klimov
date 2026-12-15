//! Читання UTF-8 і незалежна обробка файлів з журналом інцидентів.
use std::io::{self, Write};

#[derive(Debug, PartialEq, Eq)]
pub enum ReadLogError {
    NotFound(String),
    PermissionDenied,
    Corrupted { offset: usize },
}

fn classify_io_error(path: &str, err: io::Error) -> ReadLogError {
    match err.kind() {
        io::ErrorKind::PermissionDenied => ReadLogError::PermissionDenied,
        // За контрактом брифінгу решта помилок I/O належить до NotFound.
        _ => ReadLogError::NotFound(path.to_string()),
    }
}

pub fn read_log(path: &str) -> Result<String, ReadLogError> {
    let bytes = std::fs::read(path).map_err(|err| classify_io_error(path, err))?;
    let text = String::from_utf8(bytes).map_err(|err| ReadLogError::Corrupted {
        offset: err.utf8_error().valid_up_to(),
    })?;
    Ok(text)
}

/// Декодування прочитаних рядків засобами попереднього модуля ядра.
pub fn decode_log(path: &str) -> Result<Vec<String>, ReadLogError> {
    let text = read_log(path)?;
    Ok(text
        .lines()
        .map(|line| crate::logscan::decode_fragment(line.to_owned()))
        .collect())
}

pub fn read_log_logged(path: &str, log_path: &str) -> Result<String, ReadLogError> {
    match read_log(path) {
        Ok(content) => Ok(content),
        Err(err) => {
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path)
            {
                // Помилка журналу не підміняє початкову помилку читання.
                let _ = writeln!(file, "{path:?}: {err:?}");
            }
            Err(err)
        }
    }
}

pub fn process_all(paths: &[&str], log_path: &str) -> usize {
    let mut ok_count = 0;
    for path in paths {
        if read_log_logged(path, log_path).is_ok() {
            ok_count += 1;
        }
    }
    ok_count
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "sidkit-intel-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&root).expect("create isolated fixture");
            Self(root)
        }
        fn path(&self, name: &str) -> String {
            self.0
                .join(name)
                .to_str()
                .expect("UTF-8 fixture path")
                .to_owned()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn clean_missing_corrupted_and_logscan() {
        let f = Fixture::new();
        let clean = f.path("clean.txt");
        std::fs::write(&clean, "sector-b7\nкоординати\n").unwrap();
        assert_eq!(read_log(&clean), Ok("sector-b7\nкоординати\n".into()));
        assert_eq!(
            decode_log(&clean).unwrap(),
            vec![
                "SECTOR-B7 / оригінал: sector-b7",
                "КООРДИНАТИ / оригінал: координати"
            ]
        );
        let missing = f.path("missing.txt");
        assert_eq!(read_log(&missing), Err(ReadLogError::NotFound(missing)));
        let broken = f.path("broken.bin");
        std::fs::write(&broken, b"SID \xff\xfe\x00broken\n").unwrap();
        assert_eq!(
            read_log(&broken),
            Err(ReadLogError::Corrupted { offset: 4 })
        );
        assert_eq!(
            decode_log(&broken),
            Err(ReadLogError::Corrupted { offset: 4 })
        );
        std::fs::write(&broken, [0xd0, 0x90, 0xe2, 0x82]).unwrap();
        assert_eq!(
            read_log(&broken),
            Err(ReadLogError::Corrupted { offset: 2 })
        );
    }

    #[test]
    fn continues_after_failures_and_appends_exactly_one_incident_per_failure() {
        let f = Fixture::new();
        let clean = f.path("clean.txt");
        let broken = f.path("broken.bin");
        let missing = f.path("missing.txt");
        let journal = f.path("incidents.log");
        std::fs::write(&clean, "last file is still read").unwrap();
        std::fs::write(&broken, [0xff]).unwrap();
        std::fs::write(&journal, "previous incident\n").unwrap();
        assert_eq!(
            process_all(&[&missing, &clean, &broken, &clean], &journal),
            2
        );
        let log = std::fs::read_to_string(&journal).unwrap();
        assert_eq!(log.lines().count(), 3);
        assert!(log.starts_with("previous incident\n"));
        assert!(log.contains(&format!("{missing:?}: NotFound")));
        assert!(log.contains(&format!("{broken:?}: Corrupted {{ offset: 0 }}")));
        assert_eq!(process_all(&[], &journal), 0);
        assert_eq!(std::fs::read_to_string(&journal).unwrap(), log);
        assert_eq!(
            read_log_logged(&broken, &journal),
            Err(ReadLogError::Corrupted { offset: 0 })
        );
        assert_eq!(
            std::fs::read_to_string(&journal).unwrap().lines().count(),
            4
        );
    }

    #[test]
    fn unavailable_journal_preserves_error_and_does_not_stop_batch() {
        let f = Fixture::new();
        let journal = f.path("absent-dir/incidents.log");
        let missing = f.path("missing");
        let clean = f.path("clean");
        std::fs::write(&clean, "ok").unwrap();
        assert_eq!(
            read_log_logged(&missing, &journal),
            Err(ReadLogError::NotFound(missing.clone()))
        );
        assert_eq!(process_all(&[&missing, &clean], &journal), 1);
    }

    #[test]
    fn empty_and_long_line_variant_7() {
        let f = Fixture::new();
        let path = f.path("long-line.txt");
        std::fs::write(&path, "").unwrap();
        assert_eq!(read_log(&path), Ok(String::new()));
        let text = "sector-b7 ".repeat(100_000); // 1 000 000 байтів, жодного переносу.
        std::fs::write(&path, &text).unwrap();
        let start = std::time::Instant::now();
        let actual = read_log(&path).unwrap();
        println!(
            "variant N=7: {} bytes, elapsed {:?}",
            actual.len(),
            start.elapsed()
        );
        assert_eq!(actual, text);
        assert_eq!(actual.lines().count(), 1);
    }

    #[test]
    fn permission_denied_classification_preserves_category() {
        assert_eq!(
            classify_io_error("secret", io::Error::from(io::ErrorKind::PermissionDenied)),
            ReadLogError::PermissionDenied
        );
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_returns_permission_denied_for_non_root() {
        use std::os::unix::fs::PermissionsExt;
        let f = Fixture::new();
        let path = f.path("unreadable.txt");
        std::fs::write(&path, "secret").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        let result = read_log(&path);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let uid = std::process::Command::new("id").arg("-u").output().unwrap();
        if String::from_utf8_lossy(&uid.stdout).trim() == "0" {
            println!("permission integration check skipped: root bypasses mode bits");
        } else {
            assert_eq!(result, Err(ReadLogError::PermissionDenied));
        }
    }
}
