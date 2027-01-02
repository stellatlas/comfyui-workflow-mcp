use std::io::Write;
use std::path::{Path, PathBuf};

// Probed once at startup: a read-only mount must surface here, not after a 30 second run.
pub(super) fn ensure_output_dir_writable(root: &Path) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let (probe, mut file) = create_probe_file(root)?;
    let write_result = file.write_all(b"ok").map_err(|e| e.to_string());
    drop(file);
    let remove_result = match std::fs::remove_file(&probe) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    };
    write_result?;
    remove_result
}

fn create_probe_file(root: &Path) -> Result<(PathBuf, std::fs::File), String> {
    for attempt in 0..100 {
        let path = root.join(format!(".write-probe-{}-{attempt}", std::process::id()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.to_string()),
        }
    }
    Err("too many write-probe files in output_dir".to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::ensure_output_dir_writable;
    use std::path::Path;
    use std::sync::{Arc, Barrier};
    use std::thread;
    use tempfile::TempDir;

    fn probe_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn concurrent_probes_share_a_directory_without_collisions() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("out");
        fs::create_dir_all(&root).unwrap();
        let barrier = Arc::new(Barrier::new(8));

        let threads: Vec<_> = (0..8)
            .map(|_| {
                let root = root.clone();
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    ensure_output_dir_writable(&root)
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap().unwrap();
        }

        let leftovers = probe_names(&root);
        assert!(leftovers.is_empty(), "leftover probes: {leftovers:?}");
    }

    #[test]
    fn probe_skips_an_existing_candidate_name() {
        let dir = TempDir::new().unwrap();
        let occupied = dir
            .path()
            .join(format!(".write-probe-{}-0", std::process::id()));
        fs::write(&occupied, b"keep").unwrap();

        ensure_output_dir_writable(dir.path()).unwrap();

        assert_eq!(fs::read(&occupied).unwrap(), b"keep");
        assert_eq!(
            probe_names(dir.path()),
            vec![occupied.file_name().unwrap().to_string_lossy().into_owned()]
        );
    }
}
