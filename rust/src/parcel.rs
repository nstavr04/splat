//! Files travel as they are. Folders travel as a zip each.
use std::{path::{Path, PathBuf}, process::Command};
use tempfile::TempDir;

/// Keeps packed folders alive until the transfer finishes, including declined and failed throws.
pub struct Prepared { files: Vec<PathBuf>, _archives: Vec<TempDir> }
impl Prepared { pub fn files(&self) -> &[PathBuf] { &self.files } }

pub fn prepare(files: &[PathBuf]) -> Option<Prepared> {
    prepare_with(files, |folder, out| Command::new("/usr/bin/ditto").args(["-c", "-k", "--norsrc", "--keepParent"]).arg(folder).arg(out).status().ok()?.success().then_some(()))
}
fn prepare_with(files: &[PathBuf], mut pack: impl FnMut(&Path, &Path) -> Option<()>) -> Option<Prepared> {
    let mut prepared = Prepared { files: vec![], _archives: vec![] };
    for f in files {
        if !f.is_dir() { prepared.files.push(f.clone()); continue }
        let dir = tempfile::Builder::new().prefix("splat-pack-").tempdir().ok()?;
        let out = dir.path().join(format!("{}.zip", f.file_name()?.to_string_lossy()));
        pack(f, &out)?;
        prepared.files.push(out); prepared._archives.push(dir);
    }
    Some(prepared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test] fn archives_live_until_the_prepared_throw_is_dropped() {
        let source = tempfile::tempdir().unwrap(); let folder = source.path().join("folder"); fs::create_dir(&folder).unwrap();
        let file = folder.join("example.txt"); fs::write(&file, "original").unwrap();
        let prepared = prepare(&[file.clone(), folder.clone()]).unwrap();
        let archive = prepared.files()[1].clone(); let dir = archive.parent().unwrap().to_path_buf();
        assert_eq!(prepared.files()[0], file); assert!(archive.metadata().unwrap().len() > 0);
        drop(prepared);
        assert!(!dir.exists()); assert_eq!(fs::read_to_string(file).unwrap(), "original"); assert!(folder.is_dir());
    }

    #[test] fn a_later_packing_failure_removes_all_archives() {
        let source = tempfile::tempdir().unwrap(); let folders: Vec<_> = ["first", "second"].map(|n| source.path().join(n)).into();
        for f in &folders { fs::create_dir(f).unwrap() }
        let mut outputs = vec![];
        let prepared = prepare_with(&folders, |_, out| {
            fs::write(out, "partial archive").unwrap(); outputs.push(out.to_path_buf());
            (outputs.len() == 1).then_some(())
        });
        assert!(prepared.is_none()); assert_eq!(outputs.len(), 2);
        for out in outputs { assert!(!out.parent().unwrap().exists()) }
        for folder in folders { assert!(folder.is_dir()) }
    }
}
