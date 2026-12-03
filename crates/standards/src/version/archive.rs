use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::Error;

/// Extracts a repository `.tar.gz` snapshot into `destination`.
///
/// This is the only place that touches untrusted archive bytes, so it is also
/// the only place that has to defend against them: the leading
/// `owner-repo-sha/` member is dropped, only plain path components survive, and
/// symlinks or devices are never materialized.
pub fn extract(tarball: &[u8], destination: &Path) -> Result<(), Error> {
    let decoder = flate2::read::GzDecoder::new(tarball);
    let mut archive = tar::Archive::new(decoder);

    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();

        let relative: PathBuf = path
            .components()
            .skip(1)
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part),
                _ => None,
            })
            .collect();

        if relative.as_os_str().is_empty() {
            continue;
        }

        let target = destination.join(&relative);
        match entry.header().entry_type() {
            tar::EntryType::Directory => fs::create_dir_all(&target)?,
            tar::EntryType::Regular => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut file = fs::File::create(&target)?;
                std::io::copy(&mut entry, &mut file)?;
            }
            // Symlinks, hard links and devices are deliberately not materialized.
            _ => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::extract;
    use crate::test_support::{TempDir, tarball};

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).expect("read file")
    }

    #[test]
    fn drops_the_archive_root_component() {
        let temp = TempDir::new();
        let tarball = tarball(&[
            ("acme-standards-abc123/.github/labels.yml", "- name: bug\n"),
            ("acme-standards-abc123/docs/background.md", "# Why\n"),
        ]);

        extract(&tarball, temp.path()).expect("extract");

        assert_eq!(
            read(&temp.path().join(".github/labels.yml")),
            "- name: bug\n"
        );
        assert_eq!(read(&temp.path().join("docs/background.md")), "# Why\n");
        assert!(
            !temp.path().join("acme-standards-abc123").exists(),
            "the archive root must be stripped"
        );
    }

    #[test]
    fn entries_cannot_escape_the_destination() {
        let temp = TempDir::new();
        let destination = temp.path().join("version");
        std::fs::create_dir_all(&destination).expect("mkdir");

        // `tar::Builder::append_data` refuses to write `..` paths, so the
        // hostile entry is assembled straight into the header, exactly the way
        // a malicious archive would arrive.
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(encoder);

        let mut ok = tar::Header::new_gnu();
        ok.set_size(3);
        ok.set_mode(0o644);
        ok.set_cksum();
        builder
            .append_data(&mut ok, "root/.github/labels.yml", "ok\n".as_bytes())
            .unwrap();

        let mut escape = tar::Header::new_old();
        escape.set_size(8);
        escape.set_mode(0o644);
        {
            let raw = escape.as_old_mut();
            let name = b"root/../../escaped.txt";
            raw.name[..name.len()].copy_from_slice(name);
        }
        escape.set_cksum();
        builder.append(&escape, "escaped\n".as_bytes()).unwrap();

        let tarball = builder
            .into_inner()
            .expect("finish tar")
            .finish()
            .expect("finish gzip");

        extract(&tarball, &destination).expect("extract");

        assert_eq!(read(&destination.join(".github/labels.yml")), "ok\n");
        assert!(
            !temp.path().join("escaped.txt").exists(),
            "a parent-directory entry escaped the destination"
        );
    }
}
