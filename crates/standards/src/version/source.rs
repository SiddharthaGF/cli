/// Which version of the standard to read.
///
/// This is policy, not presentation: the command line maps its flags onto this
/// type, and everything downstream depends on it instead of on the flag struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The latest published release, resolved on the remote.
    LatestRelease,
    /// The current state of the repository's default branch.
    Branch,
    /// An explicit tag or commit.
    Rev(String),
}

impl Source {
    /// A branch moves, so it must be fetched again on every run.
    pub fn is_mutable(&self) -> bool {
        matches!(self, Self::Branch)
    }
}

pub(crate) fn repository_parts(repo: &str) -> Result<(&str, &str), crate::Error> {
    repo.split_once('/')
        .filter(|(owner, name)| {
            !owner.is_empty()
                && owner
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && !matches!(*name, "" | "." | "..")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
        .ok_or_else(|| crate::Error::Repo { value: repo.into() })
}

#[cfg(test)]
mod tests {
    use super::Source;

    #[test]
    fn only_a_branch_is_mutable() {
        assert!(!Source::LatestRelease.is_mutable());
        assert!(Source::Branch.is_mutable());
        assert!(!Source::Rev("v1.0.0".to_string()).is_mutable());
    }
}
