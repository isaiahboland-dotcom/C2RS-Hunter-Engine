//! The conversation with the launcher: what it offers, copied out of the
//! client's buffer, and what its refusals mean to the player.

use alloc::{string::String, vec::Vec};

use c2_net::lan::{Client, ClientError, ClientId, ErrorCode, Key, Link, PackageId, PackageKind};
use c2_net::PackIdentity;

use super::Kind;

/// More than any launcher offers one kind of device.
const MAX_BUILDS: usize = 100;
/// The launcher's own limit.
pub(crate) const MAX_FILES: usize = 20_000;

/// What a paired device shows on each connection.
#[derive(Clone, Copy)]
pub(crate) struct Credentials {
    pub client: ClientId,
    pub key: Key,
}

/// A build the launcher offers.
#[derive(Debug, Clone)]
pub(crate) struct Build {
    pub id: PackageId,
    pub kind: PackageKind,
    pub files: u32,
    pub bytes: u64,
    pub identity: Option<PackIdentity>,
    pub folder: String,
    pub title: String,
    pub areas: String,
    pub target: String,
    /// A console app's version.
    pub version: String,
}

#[derive(Debug, Clone)]
pub(crate) struct RemoteFile {
    pub path: String,
    pub size: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fail {
    /// The player stopped it.
    Cancelled,
    /// No connection, or it dropped.
    Lost,
    Refused {
        code: ErrorCode,
        attempts_left: u8,
    },
    Space {
        need: u64,
        free: u64,
    },
    /// The PC did not prove it is the one this device paired with.
    Unproven,
    /// The card failed.
    Card(String),
    /// What the PC sent cannot be used.
    Unusable(String),
}

/// Megabytes, as the launcher shows them.
pub(crate) fn mb(bytes: u64) -> String {
    crate::text::trf(
        crate::text::Key::OtherMb,
        &[&(bytes.saturating_add(500_000) / 1_000_000)],
    )
}

impl Fail {
    pub fn card(e: String) -> Self {
        Self::Card(e)
    }

    /// What to tell the player.
    pub fn text(&self) -> String {
        match self {
            Self::Cancelled => crate::text::tr(crate::text::Key::OtherStopped2).into(),
            Self::Lost => crate::text::tr(crate::text::Key::OtherNoConnectionToThePc).into(),
            Self::Refused { code, .. } => match code {
                ErrorCode::Version => {
                    crate::text::tr(crate::text::Key::OtherThisAppAndThePc).into()
                }
                ErrorCode::Unauthorized => {
                    crate::text::tr(crate::text::Key::OtherThePcNoLongerKnows).into()
                }
                ErrorCode::Banned => {
                    crate::text::tr(crate::text::Key::OtherThisDeviceIsBlockedAfter).into()
                }
                ErrorCode::PairingClosed => {
                    crate::text::tr(crate::text::Key::OtherThePcIsNotShowing).into()
                }
                ErrorCode::WrongCode => crate::text::tr(crate::text::Key::OtherWrongCode).into(),
                ErrorCode::NotFound | ErrorCode::Changed => {
                    crate::text::tr(crate::text::Key::OtherTheBuildChangedOnThe).into()
                }
                ErrorCode::Failed => {
                    crate::text::tr(crate::text::Key::OtherThePcCouldNotRead).into()
                }
                ErrorCode::Malformed | ErrorCode::Other(_) => {
                    crate::text::tr(crate::text::Key::OtherThePcRefusedTheRequest).into()
                }
            },
            Self::Space { need, free } => crate::text::trf(
                crate::text::Key::OtherNotEnoughFreeSpaceNeeded,
                &[&mb(*need), &mb(*free)],
            ),
            Self::Unproven => crate::text::tr(crate::text::Key::OtherThisPcCouldNotProve).into(),
            Self::Card(e) => crate::text::trf(crate::text::Key::OtherCardError, &[&e]),
            Self::Unusable(e) => crate::text::trf(crate::text::Key::OtherCannotUseWhatThePc, &[&e]),
        }
    }
}

impl<E> From<ClientError<E>> for Fail {
    fn from(e: ClientError<E>) -> Self {
        match e {
            ClientError::Link(_) | ClientError::Closed => Self::Lost,
            ClientError::Protocol => {
                Self::Unusable(crate::text::tr(crate::text::Key::OtherAnUnreadableReply).into())
            }
            ClientError::Refused {
                code,
                attempts_left,
            } => Self::Refused {
                code,
                attempts_left,
            },
            ClientError::HashMismatch => {
                Self::Unusable(crate::text::tr(crate::text::Key::OtherADamagedFile).into())
            }
            ClientError::Unproven => Self::Unproven,
        }
    }
}

/// The builds the launcher offers that `wanted` picks.
pub(crate) fn builds<L: Link>(
    client: &mut Client<L>,
    wanted: &dyn Fn(&Build) -> bool,
) -> Result<Vec<Build>, Fail> {
    let mut out = Vec::new();
    let mut next = Some(0);
    while let Some(start) = next {
        let page = client.packages(start)?;
        out.extend(
            page.iter()
                .map(|p| Build {
                    id: p.id,
                    kind: p.kind,
                    files: p.files,
                    bytes: p.bytes,
                    identity: p.identity,
                    folder: p.folder.into(),
                    title: p.title.into(),
                    areas: p.areas.into(),
                    target: p.target.into(),
                    version: p.version.into(),
                })
                .filter(|b| wanted(b)),
        );
        next = page.next_start();
        if out.len() >= MAX_BUILDS {
            out.truncate(MAX_BUILDS);
            break;
        }
    }
    Ok(out)
}

/// A build's files, in the launcher's order (a file's place is its number).
/// `limit`: more than this is not a build this device takes.
pub(crate) fn files<L: Link>(
    client: &mut Client<L>,
    build: &Build,
    limit: usize,
    go_on: &mut dyn FnMut(usize) -> bool,
) -> Result<Vec<RemoteFile>, Fail> {
    let too_many = || Fail::Unusable(crate::text::tr(crate::text::Key::OtherTooManyFiles).into());
    if build.files as usize > limit {
        return Err(too_many());
    }
    let mut out = Vec::new();
    let mut next = Some(0);
    while let Some(start) = next {
        if !go_on(out.len()) {
            return Err(Fail::Cancelled);
        }
        let page = client.files(build.id, start)?;
        if out.len() + page.len() > limit || page.total != build.files {
            return Err(too_many());
        }
        out.extend(page.iter().map(|f| RemoteFile {
            path: f.path.into(),
            size: f.size,
            sha256: f.sha256,
        }));
        next = page.next_start();
    }
    if out.len() != build.files as usize {
        return Err(Fail::Unusable(
            crate::text::tr(crate::text::Key::OtherTheFileListIsIncomplete).into(),
        ));
    }
    Ok(out)
}

/// The size of the file at a path, 0 if there is none.
pub(crate) fn file_len(kind: Kind) -> u64 {
    match kind {
        Kind::File(n) => n,
        _ => 0,
    }
}
