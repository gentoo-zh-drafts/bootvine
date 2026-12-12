use std::{os::fd::BorrowedFd, ptr};

use rustix::{
    io::Errno,
    ioctl::{Getter, IntegerSetter, Opcode, Updater, ioctl},
    stdio::stdin,
};

const GIO_UNIMAP: Opcode = 0x4B66;
const VT_GETSTATE: Opcode = 0x5603;
const VT_ACTIVATE: Opcode = 0x5606;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct UnicodePair {
    pub(super) unicode: u16,
    pub(super) font_position: u16,
}

#[repr(C)]
struct UnicodeMap {
    count: u16,
    pairs: *mut UnicodePair,
}

#[repr(C)]
struct VtState {
    active: u16,
    _signal: u16,
    _state: u16,
}

enum UnicodeMapRead {
    Complete { pair_count: u16 },
    NeedsRoom { pair_count: u16 },
}

#[expect(
    unsafe_code,
    reason = "the virtual console ioctls have no safe binding in rustix"
)]
fn read_unicode_map(unicode_pairs: &mut [UnicodePair]) -> Result<UnicodeMapRead, Errno> {
    let mut unicode_map = UnicodeMap {
        count: u16::try_from(unicode_pairs.len())
            .expect("the buffer only grows to a count the kernel reported"),
        pairs: if unicode_pairs.is_empty() {
            ptr::null_mut()
        } else {
            unicode_pairs.as_mut_ptr()
        },
    };
    let reply = unsafe {
        ioctl(
            stdin(),
            Updater::<GIO_UNIMAP, UnicodeMap>::new(&mut unicode_map),
        )
    };
    match reply {
        Err(Errno::NOMEM) if usize::from(unicode_map.count) > unicode_pairs.len() => {
            Ok(UnicodeMapRead::NeedsRoom {
                pair_count: unicode_map.count,
            })
        }
        answered => answered.map(|()| UnicodeMapRead::Complete {
            pair_count: unicode_map.count,
        }),
    }
}

pub(super) fn console_unicode_pairs() -> Result<Vec<UnicodePair>, Errno> {
    let mut unicode_pairs = Vec::new();
    loop {
        match read_unicode_map(&mut unicode_pairs)? {
            UnicodeMapRead::Complete { pair_count } => {
                unicode_pairs.truncate(usize::from(pair_count));
                return Ok(unicode_pairs);
            }
            UnicodeMapRead::NeedsRoom { pair_count } => {
                unicode_pairs.resize(usize::from(pair_count), UnicodePair::default());
            }
        }
    }
}

#[expect(
    unsafe_code,
    reason = "the virtual console ioctls have no safe binding in rustix"
)]
pub(super) fn active_virtual_console(terminal: BorrowedFd<'_>) -> Result<u16, Errno> {
    let state: VtState = unsafe { ioctl(terminal, Getter::<VT_GETSTATE, VtState>::new()) }?;
    Ok(state.active)
}

#[expect(
    unsafe_code,
    reason = "the virtual console ioctls have no safe binding in rustix"
)]
pub(super) fn activate_virtual_console(terminal: BorrowedFd<'_>, number: u16) -> Result<(), Errno> {
    unsafe {
        ioctl(
            terminal,
            IntegerSetter::<VT_ACTIVATE>::new_usize(usize::from(number)),
        )
    }
}
