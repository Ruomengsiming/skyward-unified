//! The phone's boot control: which slot the bootloader starts next, and
//! what it holds of each slot. The phone's own service does the work, as
//! the bootloader reads it from where only the phone's own code knows to
//! write it.
//!
//! A phone has one of two kinds of boot control: the newer kind, registered
//! with the service directory, or the older kind, a hardware service. The
//! newer kind is taken where the phone describes one, as Android's own
//! update_engine takes it.

use crate::{BootSlots, MergeStatus, Slot};
use anyhow::{bail, Context, Result};
use skyward_binder::driver::{Binder, Handle};
use skyward_binder::hidl::{self, Answer, Message};
use skyward_binder::parcel::{Parcel, Reader};
use skyward_binder::{service, status};

/// The newer kind, as it registers with the service directory.
pub const SERVICE: &str = "android.hardware.boot.IBootControl/default";
const INTERFACE: &str = "android.hardware.boot.IBootControl";

/// The older kind, by the version that also tells which slot starts next.
/// Each of its methods is called by the name of the version it came with,
/// which the service checks.
pub const HARDWARE_SERVICE: &str = "android.hardware.boot@1.2::IBootControl";
const FIRST: &str = "android.hardware.boot@1.0::IBootControl";
/// The version that tells the bootloader where an update stands.
const MERGE: &str = "android.hardware.boot@1.1::IBootControl";
const INSTANCE: &str = "default";

/// The methods, numbered as the newer kind numbers them.
const GET_ACTIVE: u32 = 1;
const GET_MERGE_STATUS: u32 = 4;
const IS_BOOTABLE: u32 = 6;
const IS_SUCCESSFUL: u32 = 7;
const SET_ACTIVE_SLOT: u32 = 9;
const SET_SNAPSHOT_MERGE_STATUS: u32 = 11;

/// The methods, numbered as the older kind numbers them: the first
/// version's in their order, then those each later version added.
const SET_ACTIVE: u32 = 4;
const BOOTABLE: u32 = 6;
const SUCCESSFUL: u32 = 7;
const SET_MERGE_STATUS: u32 = 9;
const MERGE_STATUS: u32 = 10;
const ACTIVE: u32 = 11;

/// How a service answers when it has no `getActiveBootSlot` to call at all:
/// the kernel-style error number (odin's @1.1 answers -74), or Android's
/// UNKNOWN_TRANSACTION that a binder stub raises for a method it does not
/// implement (-2147483647, the value this phone's @1.1 answers on the wire).
const NO_GET_ACTIVE: [i32; 2] = [-74, -2147483647];

/// How the older kind answers whether something holds of a slot.
const NO: i32 = 0;
const YES: i32 = 1;

/// The phone's boot control, as this program talks to it.
pub enum BootControl<'a> {
    Newer(Handle<'a>),
    Older(Handle<'a>),
}

/// The slot the bootloader starts next, as the running boot control tells
/// it.
pub fn next_slot() -> Result<Slot> {
    let (binder, hardware) = (Binder::open()?, Binder::hardware()?);
    let control = BootControl::open(&binder, &hardware)?;
    control.active()
}

/// Call `method` of the newer kind with what `args` writes, and read what
/// it answered with `answer`.
fn newer<T>(control: &Handle, method: u32, args: impl FnOnce(&mut Parcel), answer: impl FnOnce(&mut Reader) -> Result<T>) -> Result<T> {
    let mut call = Parcel::call(INTERFACE);
    args(&mut call);
    let reply = control.transact(method, &call)?;
    let mut read = reply.read();
    status::ok(&mut read)?;
    answer(&mut read)
}

/// Call `method` of the older kind, by the name of the version it came
/// with, with what `args` writes, and read what it answered with `answer`.
fn older<T>(
    control: &Handle,
    version: &str,
    method: u32,
    args: impl FnOnce(&mut Message),
    answer: impl FnOnce(&mut Answer) -> Result<T>,
) -> Result<T> {
    let mut call = Message::call(version);
    args(&mut call);
    let reply = control.transact(method, &call)?;
    let mut read = Answer::new(reply.bytes());
    read.status()?;
    answer(&mut read)
}

/// The slot a number the boot control gave names.
fn finish_active(number: i32) -> Result<Slot> {
    match number {
        0 => Ok(Slot::A),
        1 => Ok(Slot::B),
        other => bail!("the boot control says slot {other} starts next"),
    }
}

/// Whether `error` is one of the answers a service gives when it simply has
/// no `getActiveBootSlot`, rather than a real failure of the call.
fn lacks_get_active(error: &anyhow::Error) -> bool {
    let said = format!("{error:#}");
    NO_GET_ACTIVE.iter().any(|code| said.contains(&code.to_string()))
}

impl<'a> BootControl<'a> {
    /// Reach the running boot control: the newer kind through `binder`
    /// where the phone describes one, the older kind through `hardware`
    /// otherwise. Say so where it is not running. Only a directory that
    /// plainly says "yes" earns the newer kind: no answer, no directory,
    /// or a numbering it will not take all fall through to the older
    /// kind, the same way the key service chooses (see `keyservice.rs`),
    /// because the HIDL service can be registered where the directory
    /// cannot describe it.
    pub fn open(binder: &'a Binder, hardware: &'a Binder) -> Result<BootControl<'a>> {
        let not_running = |name: &str| format!("{name} is not running; the phone's boot control has to be started first");
        match service::declared(binder, SERVICE) {
            Ok(true) => {
                let control = service::find(binder, SERVICE)?.with_context(|| not_running(SERVICE))?;
                Ok(BootControl::Newer(control))
            }
            Ok(false) | Err(_) => {
                // The older kind is registered under the version it was built
                // as, which differs from phone to phone (odin only registers
                // @1.1, never @1.2); each version's methods are called by the
                // name of the version they came with, so whichever answers is
                // taken.
                for version in [HARDWARE_SERVICE, MERGE, FIRST] {
                    if let Some(handle) = hidl::find(hardware, version, INSTANCE)? {
                        return Ok(BootControl::Older(handle));
                    }
                }
                bail!("{HARDWARE_SERVICE} is not running; the phone's boot control has to be started first")
            }
        }
    }

    /// The slot the bootloader starts next.
    pub fn active(&self) -> Result<Slot> {
        let number = match self {
            BootControl::Newer(c) => newer(c, GET_ACTIVE, |_| {}, |r| r.i32()),
            BootControl::Older(c) => {
                // The version that tells which slot starts next differs from
                // phone to phone; whichever answers is taken. Some @1.1
                // services (odin's among them) have no getActiveBootSlot at
                // all and answer one of `NO_GET_ACTIVE` for it; the slot the
                // phone runs from is then the best there is.
                let mut last = None;
                for interface in [HARDWARE_SERVICE, MERGE, FIRST] {
                    match older(c, interface, ACTIVE, |_| {}, |r| r.i32()) {
                        Ok(number) => return finish_active(number),
                        Err(e) => last = Some(e),
                    }
                }
                if let Some(e) = last.filter(|e| !lacks_get_active(e)) {
                    return Err(e).context("ask which slot starts next");
                }
                // getActiveBootSlot is not served, so the fallback runs in
                // three steps: QTI's boot control keeps the slot it was
                // told in the boot disk's GPT instead (a two-state diff on
                // the real device showed the GPT changing across a switch
                // while misc stayed still), and that is asked first; where
                // the GPT says nothing or cannot be read, the booted slot
                // is the best there is — the bootloader last started it,
                // and will start it again unless something switched it
                // while the phone ran.
                if let Ok(Some(slot)) = crate::gpt::active_from_gpt() {
                    return Ok(slot);
                }
                return crate::current_slot()?.context("the phone says no slot runs from it");
            }
        }
        .context("ask which slot starts next")?;
        finish_active(number)
    }

    /// What it holds of the slots now.
    pub fn slots(&self) -> Result<BootSlots> {
        let mut slots = BootSlots { active: self.active()?, bootable: [false; 2], successful: [false; 2] };
        for slot in [Slot::A, Slot::B] {
            let at = slot.number() as usize;
            slots.bootable[at] = self.bootable(slot).with_context(|| format!("ask whether slot {} starts", slot.letter()))?;
            slots.successful[at] = self.successful(slot).with_context(|| format!("ask whether slot {} has started fully", slot.letter()))?;
        }
        Ok(slots)
    }

    fn bootable(&self, slot: Slot) -> Result<bool> {
        match self {
            BootControl::Newer(c) => newer(c, IS_BOOTABLE, |p| p.i32(slot.number() as i32), |r| r.bool()),
            BootControl::Older(c) => older(c, FIRST, BOOTABLE, |m| m.u32(slot.number()), answered),
        }
    }

    fn successful(&self, slot: Slot) -> Result<bool> {
        match self {
            BootControl::Newer(c) => newer(c, IS_SUCCESSFUL, |p| p.i32(slot.number() as i32), |r| r.bool()),
            BootControl::Older(c) => older(c, FIRST, SUCCESSFUL, |m| m.u32(slot.number()), answered),
        }
    }

    /// Where an update stands, as the bootloader is told.
    pub fn merge_status(&self) -> Result<MergeStatus> {
        let said = match self {
            BootControl::Newer(c) => newer(c, GET_MERGE_STATUS, |_| {}, |r| r.i32()),
            BootControl::Older(c) => older(c, MERGE, MERGE_STATUS, |_| {}, |r| r.i32()),
        }
        .context("ask where an update stands")?;
        Ok(match said {
            0 => MergeStatus::None,
            1 => MergeStatus::Unknown,
            2 => MergeStatus::Snapshotted,
            3 => MergeStatus::Merging,
            4 => MergeStatus::Cancelled,
            other => bail!("the boot control says an update stands at {other}"),
        })
    }

    /// Tell the bootloader where an update stands.
    pub fn set_merge_status(&self, status: MergeStatus) -> Result<()> {
        let what = || format!("tell the bootloader an update stands at {status:?}");
        let done = match self {
            BootControl::Newer(c) => newer(c, SET_SNAPSHOT_MERGE_STATUS, |p| p.i32(status as i32), |_| Ok(true)),
            BootControl::Older(c) => older(c, MERGE, SET_MERGE_STATUS, |m| m.u32(status as u32), |r| r.bool()),
        }
        .with_context(what)?;
        if !done {
            bail!("the boot control would not {}", what());
        }
        Ok(())
    }

    /// Have the bootloader start `slot` next. The boot control gives it the
    /// tries a slot gets and takes away any mark that it does not start.
    pub fn set_active(&self, slot: Slot) -> Result<()> {
        let what = || format!("have slot {} start next", slot.letter());
        match self {
            BootControl::Newer(c) => newer(c, SET_ACTIVE_SLOT, |p| p.i32(slot.number() as i32), |_| Ok(())).with_context(what),
            BootControl::Older(c) => {
                // The answer is whether it worked, and why not in text it
                // points at.
                let why = older(c, FIRST, SET_ACTIVE, |m| m.u32(slot.number()), |r| {
                    let done = r.pointed()?;
                    if done.first().is_some_and(|&b| b != 0) {
                        return Ok(None);
                    }
                    let why = r.pointed()?;
                    Ok(Some(String::from_utf8_lossy(why.split(|&b| b == 0).next().unwrap_or_default()).into_owned()))
                })
                .with_context(what)?;
                match why {
                    None => Ok(()),
                    Some(why) => bail!("the boot control would not {}: {why}", what()),
                }
            }
        }
    }
}

/// Whether what the older kind was asked holds of a slot.
fn answered(read: &mut Answer) -> Result<bool> {
    match read.i32()? {
        YES => Ok(true),
        NO => Ok(false),
        other => bail!("the boot control answered {other}"),
    }
}
