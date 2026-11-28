#![expect(
    unsafe_code,
    reason = "tokio registers descriptors only through an unsafe constructor"
)]

use std::{
    fs::File,
    io::{self, Stdin},
    os::fd::AsRawFd,
};

use tokio::io::{Interest, unix::AsyncFd};

mod sealed_descriptor {
    pub(crate) trait SealedDescriptor {}
}

pub(crate) trait StableDescriptor: AsRawFd + sealed_descriptor::SealedDescriptor {}

impl sealed_descriptor::SealedDescriptor for File {}
impl StableDescriptor for File {}

impl sealed_descriptor::SealedDescriptor for Stdin {}
impl StableDescriptor for Stdin {}

pub(crate) fn register_descriptor<Descriptor: StableDescriptor>(
    descriptor: Descriptor,
    interest: Interest,
) -> io::Result<AsyncFd<Descriptor>> {
    Ok(unsafe { AsyncFd::register_with_interest(descriptor, interest) }?)
}
