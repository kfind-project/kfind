use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(PartialEq, Eq)]
pub(super) enum Destination {
    Missing,
    File(String, fs::Permissions),
    Link(PathBuf),
    Other,
}

impl Destination {
    pub(super) fn read(path: &Path) -> io::Result<Self> {
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_symlink() => Ok(Self::Link(fs::read_link(path)?)),
            Ok(meta) if meta.is_file() => {
                Ok(Self::File(fs::read_to_string(path)?, meta.permissions()))
            }
            Ok(_) => Ok(Self::Other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::Missing),
            Err(error) => Err(error),
        }
    }

    fn verify(&self, path: &Path) -> io::Result<()> {
        if Self::read(path)? != *self {
            return Err(io::Error::other("destination changed since inspection"));
        }
        if matches!(self,Self::File(_, permissions) if permissions.readonly()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    pub(super) fn remove(&self, path: &Path) -> io::Result<()> {
        self.verify(path)?;
        fs::remove_file(path)
    }

    pub(super) fn write(&self, path: &Path, contents: &str) -> io::Result<()> {
        self.stage(path, |file| {
            file.write_all(contents.as_bytes())?;
            if let Self::File(_, permissions) = self {
                if permissions.readonly() {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                file.set_permissions(permissions.clone())?;
            }
            file.sync_all()
        })
    }

    fn stage(
        &self,
        path: &Path,
        prepare: impl FnOnce(&mut fs::File) -> io::Result<()>,
    ) -> io::Result<()> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        prepare(file.as_file_mut())?;
        self.publish(path, file.into_temp_path())
    }

    pub(super) fn publish(&self, path: &Path, temporary: tempfile::TempPath) -> io::Result<()> {
        if matches!(self, Self::Missing) {
            temporary.persist_noclobber(path)?;
        } else {
            self.verify(path)?;
            temporary.persist(path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_preparation_cleans_up_only_the_staged_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("SKILL.md");
        fs::write(&path, "original").unwrap();
        let original = Destination::read(&path).unwrap();
        for written in ["partial", "complete"] {
            let error = original
                .stage(&path, |file| {
                    file.write_all(written.as_bytes())?;
                    Err(io::ErrorKind::StorageFull.into())
                })
                .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::StorageFull);
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
            assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        }
    }

    #[test]
    fn readonly_destination_survives_update_and_removal() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("config");
        fs::write(&path, "original").unwrap();
        let permissions = path.metadata().unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        let original = Destination::read(&path).unwrap();
        for result in [original.write(&path, "update"), original.remove(&path)] {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        fs::set_permissions(&path, permissions).unwrap();
    }
}
