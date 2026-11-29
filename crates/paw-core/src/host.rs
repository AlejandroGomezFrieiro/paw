//! What a build without the feature `native` says when Lua asks for a
//! service of the host that the build does not have.

/// A service of the host that this build of paw does not have.
#[derive(Clone, Copy, Debug, thiserror::Error)]
pub(crate) enum NotInBuild {
    #[error("helper programs are not in this build of paw")]
    HelperPrograms,
    #[error("sockets are not in this build of paw")]
    Sockets,
}
