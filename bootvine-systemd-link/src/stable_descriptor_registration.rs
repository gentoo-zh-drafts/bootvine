#![expect(
    unsafe_code,
    reason = "tokio registers descriptors only through an unsafe constructor"
)]

use std::{
    io,
    os::fd::{AsRawFd, OwnedFd},
};

use tokio::io::{Interest, unix::AsyncFd};

use crate::descriptor_streams::DirectoryWatch;

mod sealed_descriptor {
    pub(crate) trait SealedDescriptor {}
}

pub(crate) trait StableDescriptor: AsRawFd + sealed_descriptor::SealedDescriptor {}

impl sealed_descriptor::SealedDescriptor for OwnedFd {}
impl StableDescriptor for OwnedFd {}

impl sealed_descriptor::SealedDescriptor for DirectoryWatch {}
impl StableDescriptor for DirectoryWatch {}

pub(crate) fn register_descriptor<Descriptor: StableDescriptor>(
    descriptor: Descriptor,
    interest: Interest,
) -> io::Result<AsyncFd<Descriptor>> {
    Ok(unsafe { AsyncFd::register_with_interest(descriptor, interest) }?)
}
