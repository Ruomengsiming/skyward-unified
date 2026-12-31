// The numbering serves the phone's own driver and the host tests.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

#[cfg(target_os = "android")]
use crate::parcel::Parcel;
#[cfg(target_os = "android")]
use crate::status;
#[cfg(target_os = "android")]
use anyhow::{Context, Result};

/// The directory every program registers with and looks things up in.
const DIRECTORY: &str = "android.os.IServiceManager";

/// What the directory numbers the methods it is asked by here. It numbers
/// its methods in the order its interface declares them, and Android 16
/// declared two lookups of its own ahead of the rest; the directory is the
/// recovery's own program, so the version the recovery was built as says
/// which numbering it keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Methods {
    /// Ask for a service without waiting for one that has not registered
    /// yet.
    check_service: u32,
    /// Register a service.
    add_service: u32,
    /// List the names registered at the dump priorities given.
    list_services: u32,
    /// Ask whether the phone says it has a service, whether or not it is
    /// running.
    is_declared: u32,
}

/// The first version of Android whose directory declares the two lookups.
const LOOKUPS_DECLARED: u32 = 36;

/// How the directory of a recovery built as Android version `sdk` numbers
/// its methods.
fn methods_of(sdk: u32) -> Methods {
    match sdk >= LOOKUPS_DECLARED {
        true => Methods { check_service: 3, add_service: 5, list_services: 6, is_declared: 9 },
        false => Methods { check_service: 2, add_service: 3, list_services: 4, is_declared: 7 },
    }
}

/// The two numberings the directory might keep: the one `sdk` suggests
/// first, then the other one. The sdk says which version this recovery was
/// built as, but the directory numbers its methods from its own build, so
/// the guess can be one branch off — a recovery's own `isDeclared` is
/// known not to answer the way the numbering the sdk implies expects (see
/// the note in `skyward`'s `secure.rs`). Both branches are worth a try
/// before any caller gives up on the directory.
fn primary_and_alternate(sdk: u32) -> (Methods, Methods) {
    // Any sdk below the first version that declares the lookups takes the
    // older branch, so one below that version names the older branch.
    let older = methods_of(LOOKUPS_DECLARED - 1);
    let newer = methods_of(LOOKUPS_DECLARED);
    match methods_of(sdk) == newer {
        true => (newer, older),
        false => (older, newer),
    }
}

/// How `driver.rs` words a transaction the driver itself failed, which is
/// what an unknown transaction number looks like from out here: the
/// directory never saw a method at that number, rather than answering it.
const DRIVER_FAILED: &str = "driver with error";

/// Whether `error` is the driver failing the transaction outright, the
/// way it reports UNKNOWN_TRANSACTION. A directory that knows the number
/// answers instead — true or false alike — and a directory that is gone
/// says so differently, so only this wording means "try the other
/// numbering".
fn is_wrong_numbering(error: &anyhow::Error) -> bool {
    format!("{error:#}").contains(DRIVER_FAILED)
}

/// The recovery's own version, which its property files give.
const SDK: &str = "ro.build.version.sdk";

/// Ask the directory whether it describes its own name, numbered by
/// `number`. The directory always describes itself, so any answer — true
/// or false alike — means the directory has a method at that number; only
/// a driver failure means the number is one it does not know.
#[cfg(target_os = "android")]
fn describes_with(binder: &crate::driver::Binder, number: Methods) -> Result<bool> {
    let directory = binder.directory()?;
    let mut call = Parcel::call(DIRECTORY);
    call.string(DIRECTORY);
    let what = format!("ask whether {DIRECTORY} is described");
    let reply = directory.transact(number.is_declared, &call).with_context(|| what.clone())?;
    let mut read = reply.read();
    status::ok(&mut read).with_context(|| what.clone())?;
    read.bool().with_context(|| what)
}

// The numbering this thread found the directory to answer by. Binder
// state is thread-bound, so a numbering that worked on this thread's
// handle is the directory's numbering, and the probe need run only once
// per thread. A probe that failed for any reason other than both numbers
// being refused is left out of the cache, so the next call tries again.
#[cfg(target_os = "android")]
thread_local! {
    static NUMBERING: std::cell::RefCell<Option<Methods>> = const { std::cell::RefCell::new(None) };
}

/// How the directory reachable through `binder` numbers its methods: the
/// guess from the sdk unless a probe shows otherwise. The probe asks with
/// the sdk's number first and, if the driver fails that transaction, with
/// the other numbering; either a plain answer settles it. If the driver
/// fails both, the sdk's guess is kept anyway — its other numbers may
/// still be the directory's — and cached, so each call meets the
/// directory's own answer for its own number instead of a probe error
/// standing in for it.
#[cfg(target_os = "android")]
fn methods(binder: &crate::driver::Binder) -> Result<Methods> {
    if let Some(found) = NUMBERING.with(|numbering| *numbering.borrow()) {
        return Ok(found);
    }
    let sdk = skyward_sys::prop(SDK).with_context(|| format!("the recovery says no {SDK}"))?;
    let sdk: u32 = sdk.parse().with_context(|| format!("{SDK} is {sdk:?}"))?;
    let (primary, alternate) = primary_and_alternate(sdk);
    match describes_with(binder, primary) {
        Ok(_) => {
            NUMBERING.with(|numbering| *numbering.borrow_mut() = Some(primary));
            return Ok(primary);
        }
        Err(e) if is_wrong_numbering(&e) => {}
        Err(e) => return Err(e),
    }
    match describes_with(binder, alternate) {
        Ok(_) => {
            NUMBERING.with(|numbering| *numbering.borrow_mut() = Some(alternate));
            Ok(alternate)
        }
        Err(e) if is_wrong_numbering(&e) => {
            NUMBERING.with(|numbering| *numbering.borrow_mut() = Some(primary));
            Ok(primary)
        }
        Err(e) => Err(e),
    }
}

/// Every dump priority a service can register at, and the one a service
/// registers at that asks for none.
const DUMP_PRIORITY_ALL: i32 = 0b1111;
const DUMP_PRIORITY_DEFAULT: i32 = 0b1000;

/// Ask any object which process serves it. libbinder answers this itself,
/// for every object, before any interface sees the call.
const DEBUG_PID: u32 = u32::from_be_bytes(*b"_PID");

/// Ask any object which interface it serves, which libbinder answers the
/// same way.
const INTERFACE: u32 = u32::from_be_bytes(*b"_NTF");

/// Ask a service which version of its interface it serves. Every service
/// of the newer kind answers this, numbered from the top of the range its
/// own methods are numbered from the bottom of.
const INTERFACE_VERSION: u32 = 0x00ff_ffff;

/// Which version of `interface` a service serves. It answers this only
/// once it has taken the call as one for that interface, so a service that
/// will not answer it is one that turns the call away before reading
/// anything of what it carries.
#[cfg(target_os = "android")]
pub fn version(service: &crate::driver::Handle, interface: &str) -> Result<i32> {
    let what = format!("ask which version of {interface} is served");
    let reply = service.transact(INTERFACE_VERSION, &Parcel::call(interface)).with_context(|| what.clone())?;
    let mut read = reply.read();
    status::ok(&mut read).with_context(|| what.clone())?;
    read.i32().with_context(|| what)
}

/// The service registered under `name`, or `None` while nothing has
/// registered it.
#[cfg(target_os = "android")]
pub fn find<'a>(binder: &'a crate::driver::Binder, name: &str) -> Result<Option<crate::driver::Handle<'a>>> {
    let directory = binder.directory()?;
    let mut call = Parcel::call(DIRECTORY);
    call.string(name);
    let reply = directory.transact(methods(binder)?.check_service, &call).with_context(|| format!("look up {name}"))?;
    let mut read = reply.read();
    status::ok(&mut read).with_context(|| format!("look up {name}"))?;
    match read.object().with_context(|| format!("read what the directory answered for {name}"))? {
        Some(handle) => Ok(Some(crate::driver::Handle::hold(binder, handle)?)),
        None => Ok(None),
    }
}

/// Register the object this program serves under `number`, through
/// `binder`, as the service `name`: for every program to find, none of
/// them in a sandbox, at no dump priority of its own. The directory takes
/// a hardware service only where the phone's description names it.
#[cfg(target_os = "android")]
pub fn add(binder: &crate::driver::Binder, name: &str, number: u64) -> Result<()> {
    let directory = binder.directory()?;
    let mut call = Parcel::call(DIRECTORY);
    call.string(name);
    call.object(number);
    call.bool(false);
    call.i32(DUMP_PRIORITY_DEFAULT);
    let reply = directory.transact(methods(binder)?.add_service, &call).with_context(|| format!("register {name}"))?;
    status::ok(&mut reply.read()).with_context(|| format!("register {name}"))
}

/// Every name registered with the directory, the directory's own among
/// them.
#[cfg(target_os = "android")]
pub fn names(binder: &crate::driver::Binder) -> Result<Vec<String>> {
    let directory = binder.directory()?;
    let mut call = Parcel::call(DIRECTORY);
    call.i32(DUMP_PRIORITY_ALL);
    let reply = directory.transact(methods(binder)?.list_services, &call).context("list what has registered")?;
    let mut read = reply.read();
    status::ok(&mut read).context("list what has registered")?;
    let count = read.i32().context("read how many have registered")?;
    anyhow::ensure!(count >= 0, "the directory says {count} have registered");
    (0..count).map(|_| read.string().context("read a registered name")).collect()
}

/// The process that serves an object.
#[cfg(target_os = "android")]
pub fn pid(service: &crate::driver::Handle) -> Result<u32> {
    let reply = service.transact(DEBUG_PID, &Parcel::default()).context("ask which process serves an object")?;
    let pid = reply.read().i32().context("read which process serves an object")?;
    u32::try_from(pid).with_context(|| format!("an object says process {pid} serves it"))
}

/// The interface an object serves, by its full name.
#[cfg(target_os = "android")]
pub fn interface(service: &crate::driver::Handle) -> Result<String> {
    let reply = service.transact(INTERFACE, &Parcel::default()).context("ask which interface an object serves")?;
    reply.read().string().context("read which interface an object serves")
}

/// Whether the phone's own description says it has this service. The
/// directory turns away a hardware service the description does not name,
/// so a service that will not register is often one the directory cannot
/// see described.
#[cfg(target_os = "android")]
pub fn declared(binder: &crate::driver::Binder, name: &str) -> Result<bool> {
    let directory = binder.directory()?;
    let mut call = Parcel::call(DIRECTORY);
    call.string(name);
    let reply = directory.transact(methods(binder)?.is_declared, &call).with_context(|| format!("ask whether {name} is described"))?;
    let mut read = reply.read();
    status::ok(&mut read).with_context(|| format!("ask whether {name} is described"))?;
    read.bool().with_context(|| format!("read whether {name} is described"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The positions of getService, checkService, addService, listServices,
    /// registerForNotifications, unregisterForNotifications and isDeclared
    /// in IServiceManager.aidl, and of the two lookups Android 16 put after
    /// the first and the second of them.
    #[test]
    fn the_directory_of_android_16_numbers_its_methods_two_and_four_further_on() {
        assert_eq!(methods_of(33), Methods { check_service: 2, add_service: 3, list_services: 4, is_declared: 7 }, "the 13 Ultra's recovery");
        assert_eq!(methods_of(35), methods_of(33));
        assert_eq!(methods_of(36), Methods { check_service: 3, add_service: 5, list_services: 6, is_declared: 9 }, "the 17 Ultra's recovery");
        assert_eq!(methods_of(37), methods_of(36));
    }

    /// The alternate numbering is always the branch the sdk's guess did
    /// not take, whichever side of Android 16 the guess falls on, so the
    /// probe covers both numberings the directory could be keeping.
    #[test]
    fn the_alternate_numbering_is_the_branch_the_sdk_guess_did_not_take() {
        let (primary, alternate) = primary_and_alternate(34);
        assert_eq!(primary, methods_of(34), "sdk 34 guesses the older numbering");
        assert_eq!(alternate, methods_of(36), "the alternate is the newer numbering");
        let (primary, alternate) = primary_and_alternate(36);
        assert_eq!(primary, methods_of(36), "sdk 36 guesses the newer numbering");
        assert_eq!(alternate, methods_of(34), "the alternate is the older numbering");
    }

    /// Only the driver failing the transaction outright — how
    /// UNKNOWN_TRANSACTION reaches this code — counts as the number being
    /// wrong; a dead directory or a refusal by the driver for another
    /// reason must not send the probe down the other numbering.
    #[test]
    fn only_a_transaction_the_driver_itself_failed_counts_as_a_wrong_numbering() {
        let unknown = anyhow::anyhow!(
            "ask whether android.os.IServiceManager is described: the call failed in the driver with error -2147483647"
        );
        assert!(is_wrong_numbering(&unknown), "UNKNOWN_TRANSACTION is the numbering mismatch the probe looks for");
        let gone = anyhow::anyhow!("look up x: the other side is gone");
        assert!(!is_wrong_numbering(&gone), "a directory that is gone is not a numbering mismatch");
        let refused = anyhow::anyhow!("look up x: the driver refused the call");
        assert!(!is_wrong_numbering(&refused), "a driver refusal without an error code is not this failure");
        let answered_no = anyhow::anyhow!("read whether x is described: the parcel held no boolean");
        assert!(!is_wrong_numbering(&answered_no), "a malformed answer means the number was right");
    }
}
