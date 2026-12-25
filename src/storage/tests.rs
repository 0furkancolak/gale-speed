use std::time::{Duration, UNIX_EPOCH};

use super::*;

/// Removed with the test. The name is only used by one test.
struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("gale-speed-{name}-{}", std::process::id())))
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn results_are_listed_in_the_order_they_were_saved() {
    let directory = TemporaryDirectory::new("order");
    let save = |seconds| {
        save_in(&directory.0, &Json::Integer(seconds), UNIX_EPOCH + Duration::from_secs(seconds)).unwrap()
    };
    let (later, earlier, same_second) = (save(100), save(5), save(5));
    fs::write(directory.0.join("notes.txt"), "not a result").unwrap();
    assert_eq!(list_in(&directory.0).unwrap(), [earlier.clone(), same_second, later]);
    assert!(earlier.ends_with("19700101T000005Z.json"));
    assert_eq!(read(&earlier).unwrap(), "5\n");
}

#[test]
fn oversized_files_are_refused() {
    let directory = TemporaryDirectory::new("size");
    fs::create_dir_all(&directory.0).unwrap();
    let path = directory.0.join("large.json");
    File::create(&path).unwrap().set_len(LARGEST_FILE + 1).unwrap();
    assert!(read(&path).unwrap_err().to_string().contains("too large"));
}
