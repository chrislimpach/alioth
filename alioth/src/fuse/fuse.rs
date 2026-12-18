// Copyright 2025 Google LLC
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     https://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

pub mod bindings;
pub mod passthrough;
pub mod remote;

use std::ffi::{FromBytesUntilNulError, OsStr};
use std::fmt::Debug;
use std::fs::File;
use std::io::{Error as IoError, IoSlice, IoSliceMut};

use alioth_macros::trace_error;
use snafu::Snafu;

use crate::errors::DebugTrace;

use self::bindings::{
    FuseAttrOut, FuseBatchForgetIn, FuseCreateIn, FuseCreateOut, FuseEntryOut, FuseFlushIn,
    FuseForgetIn, FuseFsyncIn, FuseGetattrIn, FuseInHeader, FuseInitIn, FuseInitOut, FuseIoctlIn,
    FuseIoctlOut, FuseLinkIn, FuseMkdirIn, FuseOpcode, FuseOpenIn, FuseOpenOut, FusePollIn,
    FusePollOut, FuseReadIn, FuseReleaseIn, FuseRename2In, FuseRenameIn, FuseSetattrIn,
    FuseSetupmappingFlag, FuseSetupmappingIn, FuseStatfsOut, FuseSyncfsIn, FuseWriteIn,
    FuseWriteOut,
};

#[trace_error]
#[derive(Snafu, DebugTrace)]
#[snafu(module, visibility(pub), context(suffix(false)))]
pub enum Error {
    #[snafu(display("Error from OS"), context(false))]
    System { error: std::io::Error },
    #[snafu(display("Node id {id:#x} does not exist"))]
    NodeId { id: u64 },
    #[snafu(display("Invalid C String "), context(false))]
    InvalidCString { error: FromBytesUntilNulError },
    #[snafu(display("Invalid file name {name:?}"))]
    InvalidFileName { name: Box<OsStr> },
    #[snafu(display("Unsupported flag {flag:#x} of {op:?}"))]
    Unsupported { op: FuseOpcode, flag: u32 },
    #[snafu(display("Directory was not opened"))]
    DirNotOpened,
    #[snafu(display("Invalid access mode {mode:#x}"))]
    InvalidAccMode { mode: i32 },
    #[snafu(display("File was not opened"))]
    FileNotOpened,
    #[snafu(display("Invalid file handle"))]
    InvalidFileHandle,
    #[snafu(display("Failed to setup DAX mappings"))]
    DaxMapping {
        source: Box<dyn DebugTrace + Send + Sync + 'static>,
    },
    #[snafu(display("Invalid DAX range: offset {offset:#x}, size {len:#x}"))]
    InvalidDaxRange { offset: u64, len: u64 },
}

impl From<&IoError> for Error {
    fn from(e: &IoError) -> Self {
        let code = e.raw_os_error().unwrap_or(libc::EINVAL);
        IoError::from_raw_os_error(code).into()
    }
}

impl Error {
    pub fn error_code(&self) -> i32 {
        match self {
            Error::System { error, .. } => error.raw_os_error().unwrap_or(libc::EINVAL),
            Error::NodeId { .. } => libc::ENOENT,
            Error::InvalidCString { .. } => libc::EINVAL,
            Error::InvalidFileName { .. } => libc::EINVAL,
            Error::Unsupported { .. } => libc::EOPNOTSUPP,
            Error::DirNotOpened { .. } => libc::EBADF,
            Error::InvalidAccMode { .. } => libc::EINVAL,
            Error::FileNotOpened { .. } => libc::EBADF,
            Error::InvalidFileHandle { .. } => libc::EBADF,
            Error::DaxMapping { .. } => libc::EINVAL,
            Error::InvalidDaxRange { .. } => libc::EINVAL,
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The Linux error number for a host error number: the guest is Linux, and
/// numbers above 34 (ERANGE) differ on macOS; an error with no Linux
/// counterpart becomes EIO.
#[cfg(target_os = "macos")]
pub fn linux_errno(code: i32) -> i32 {
    match code {
        1..=34 => code,
        libc::EAGAIN => 11,
        libc::EINPROGRESS => 115,
        libc::EALREADY => 114,
        libc::ENOTSOCK => 88,
        libc::EDESTADDRREQ => 89,
        libc::EMSGSIZE => 90,
        libc::EPROTOTYPE => 91,
        libc::ENOPROTOOPT => 92,
        libc::EPROTONOSUPPORT => 93,
        libc::ESOCKTNOSUPPORT => 94,
        libc::ENOTSUP | libc::EOPNOTSUPP => 95,
        libc::EPFNOSUPPORT => 96,
        libc::EAFNOSUPPORT => 97,
        libc::EADDRINUSE => 98,
        libc::EADDRNOTAVAIL => 99,
        libc::ENETDOWN => 100,
        libc::ENETUNREACH => 101,
        libc::ENETRESET => 102,
        libc::ECONNABORTED => 103,
        libc::ECONNRESET => 104,
        libc::ENOBUFS => 105,
        libc::EISCONN => 106,
        libc::ENOTCONN => 107,
        libc::ESHUTDOWN => 108,
        libc::ETOOMANYREFS => 109,
        libc::ETIMEDOUT => 110,
        libc::ECONNREFUSED => 111,
        libc::ELOOP => 40,
        libc::ENAMETOOLONG => 36,
        libc::EHOSTDOWN => 112,
        libc::EHOSTUNREACH => 113,
        libc::ENOTEMPTY => 39,
        libc::EUSERS => 87,
        libc::EDQUOT => 122,
        libc::ESTALE => 116,
        libc::EREMOTE => 66,
        libc::ENOLCK => 37,
        libc::ENOSYS => 38,
        libc::EOVERFLOW => 75,
        libc::ECANCELED => 125,
        libc::EIDRM => 43,
        libc::ENOMSG => 42,
        libc::EILSEQ => 84,
        libc::ENOATTR | libc::ENODATA => 61,
        libc::EBADMSG => 74,
        libc::EMULTIHOP => 72,
        libc::ENOLINK => 67,
        libc::ENOSR => 63,
        libc::ENOSTR => 60,
        libc::EPROTO => 71,
        libc::ETIME => 62,
        libc::ENOTRECOVERABLE => 131,
        libc::EOWNERDEAD => 130,
        _ => libc::EIO,
    }
}

/// The Linux error number for a host error number: the same on Linux.
#[cfg(not(target_os = "macos"))]
pub fn linux_errno(code: i32) -> i32 {
    code
}

macro_rules! fuse_no_impl {
    ($hdr:expr, $in_:expr) => {{
        log::debug!("unimplemented: hdr: {:?}, in: {:?}", $hdr, $in_);
        let err: IoError = IoError::from_raw_os_error(libc::ENOSYS);
        Err(Error::from(err))
    }};
}

macro_rules! fuse_method {
    ($name:ident, & $in_ty:ty, & $in_buf:ty, $out_ty:ty) => {
        fn $name(&mut self, hdr: &FuseInHeader, in_: &$in_ty, _buf: &$in_buf) -> Result<$out_ty> {
            fuse_no_impl!(hdr, in_)
        }
    };
    ($name:ident, & $in_ty:ty, &mut $out_buf:ty) => {
        fn $name(
            &mut self,
            hdr: &FuseInHeader,
            in_: &$in_ty,
            _buf: &mut $out_buf,
        ) -> Result<usize> {
            fuse_no_impl!(hdr, in_)
        }
    };
    ($name:ident, & $in_ty:ty, $out_ty:ty) => {
        fn $name(&mut self, hdr: &FuseInHeader, in_: &$in_ty) -> Result<$out_ty> {
            fuse_no_impl!(hdr, in_)
        }
    };
}

pub trait DaxRegion: Debug + Send + Sync + 'static {
    fn map(
        &self,
        m_offset: u64,
        fd: &File,
        f_offset: u64,
        len: u64,
        flag: FuseSetupmappingFlag,
    ) -> Result<()>;

    fn unmap(&self, m_offset: u64, len: u64) -> Result<()>;
}

pub trait Fuse {
    fuse_method!(init, &FuseInitIn, FuseInitOut);
    fuse_method!(get_attr, &FuseGetattrIn, FuseAttrOut);
    fuse_method!(set_attr, &FuseSetattrIn, FuseAttrOut);
    fuse_method!(batch_forget, &FuseBatchForgetIn, &[u8], ());
    fuse_method!(fsync, &FuseFsyncIn, ());
    fuse_method!(mkdir, &FuseMkdirIn, &[u8], FuseEntryOut);
    fuse_method!(symlink, &[u8], FuseEntryOut);
    fuse_method!(link, &FuseLinkIn, &[u8], FuseEntryOut);
    /// The target of the symbolic link `hdr.nodeid`.
    fn read_link(&mut self, hdr: &FuseInHeader) -> Result<Vec<u8>> {
        fuse_no_impl!(hdr, ())
    }
    fn statfs(&mut self, hdr: &FuseInHeader) -> Result<FuseStatfsOut> {
        fuse_no_impl!(hdr, ())
    }
    fuse_method!(open, &FuseOpenIn, FuseOpenOut);
    fuse_method!(open_dir, &FuseOpenIn, FuseOpenOut);
    fuse_method!(read_dir, &FuseReadIn, &mut [IoSliceMut]);
    fuse_method!(release_dir, &FuseReleaseIn, ());
    fuse_method!(lookup, &[u8], FuseEntryOut);
    fuse_method!(forget, &FuseForgetIn, ());
    fuse_method!(read, &FuseReadIn, &mut [IoSliceMut]);
    fuse_method!(poll, &FusePollIn, FusePollOut);
    fuse_method!(flush, &FuseFlushIn, ());
    fuse_method!(release, &FuseReleaseIn, ());
    fuse_method!(syncfs, &FuseSyncfsIn, ());
    fuse_method!(ioctl, &FuseIoctlIn, FuseIoctlOut);
    fuse_method!(get_xattr, &[u8], &mut [IoSliceMut]);
    fuse_method!(set_xattr, &[u8], ());
    fuse_method!(create, &FuseCreateIn, &[u8], FuseCreateOut);
    fuse_method!(write, &FuseWriteIn, &[IoSlice], FuseWriteOut);
    fuse_method!(unlink, &[u8], ());
    fuse_method!(rmdir, &[u8], ());
    fuse_method!(rename, &FuseRenameIn, &[u8], ());
    fuse_method!(rename2, &FuseRename2In, &[u8], ());
    fuse_method!(setup_mapping, &FuseSetupmappingIn, ());
    fuse_method!(remove_mapping, &[u8], ());
    fn set_dax_region(&mut self, dax_region: Box<dyn DaxRegion>);
    /// Serves a request whole, for a backend that hands requests on (to a
    /// FUSE server elsewhere) rather than serving each operation itself.
    /// `in_` is the request after its header; the reply after its header
    /// goes in `out`. Returns the reply's error, a Linux errno as the
    /// guest knows it (0 for success), and the size written to `out`; or
    /// `None`, the default, for the request to go to the methods above.
    fn forward(
        &mut self,
        hdr: &FuseInHeader,
        in_: &[IoSlice],
        out: &mut [IoSliceMut],
    ) -> Option<(i32, usize)> {
        let _ = (hdr, in_, out);
        None
    }
}
