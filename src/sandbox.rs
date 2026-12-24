//! Executable limit: Landlock (files) and seccomp (system calls), enforced by the kernel.
//! If the kernel does not apply all of it, this returns an error: the program never runs half protected.
use landlock::{
    Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreated, RulesetCreatedAttr, RulesetStatus, ABI,
};
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule,
};
use std::collections::BTreeMap;
use std::path::Path;

/// Minimum ABI: 3 (kernel 6.2) also controls truncating a file.
const MINIMUM: ABI = ABI::V3;

fn txt<E: std::fmt::Display>(e: E) -> String {
    format!("the kernel did not apply the limit (needs Landlock ABI 3+ and seccomp): {e}")
}

fn rule(rs: RulesetCreated, path: &Path, access: landlock::BitFlags<AccessFs>) -> Result<RulesetCreated, String> {
    let fd = PathFd::new(path).map_err(txt)?;
    rs.add_rule(PathBeneath::new(fd, access)).map_err(txt)
}

fn base() -> Result<RulesetCreated, String> {
    Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(MINIMUM))
        .map_err(txt)?
        .create()
        .map_err(txt)
}

fn enforce(rs: RulesetCreated) -> Result<(), String> {
    let s = rs.restrict_self().map_err(txt)?;
    if s.ruleset != RulesetStatus::FullyEnforced {
        return Err(txt("partial enforcement"));
    }
    Ok(())
}

fn filter(
    rules: BTreeMap<i64, Vec<SeccompRule>>,
    mismatch: SeccompAction,
    matched: SeccompAction,
) -> Result<(), String> {
    let arch = std::env::consts::ARCH.try_into().map_err(txt)?;
    let f = SeccompFilter::new(rules, mismatch, matched, arch).map_err(txt)?;
    let bpf: BpfProgram = f.try_into().map_err(txt)?;
    seccompiler::apply_filter(&bpf).map_err(txt)
}

/// Memory holding a document or the key must not become a core dump outside the folder.
/// RLIMIT_CORE is not enough when core_pattern is a pipe.
pub fn no_dumps() -> Result<(), String> {
    // SAFETY: prctl with integer arguments only.
    if unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) } != 0 {
        return Err("could not disable memory dumps".into());
    }
    Ok(())
}

/// Server: reads the inbox, writes only the state folder, opens no new connection.
/// Call with the listener already open and before creating threads.
pub fn server(inbox: &Path, state: &Path, program: &Path) -> Result<(), String> {
    let read = AccessFs::from_read(MINIMUM);
    let mut rs = base()?;
    rs = rule(rs, inbox, AccessFs::ReadFile | AccessFs::ReadDir)?;
    rs = rule(rs, state, AccessFs::from_all(MINIMUM))?;
    rs = rule(rs, program, AccessFs::ReadFile | AccessFs::Execute)?;
    // System libraries, needed to start the reader process.
    for p in ["/usr", "/lib", "/lib64"] {
        if Path::new(p).exists() {
            rs = rule(rs, Path::new(p), read)?;
        }
    }
    if Path::new("/etc/ld.so.cache").exists() {
        rs = rule(rs, Path::new("/etc/ld.so.cache"), AccessFs::ReadFile.into())?;
    }
    rs = rule(rs, Path::new("/dev/null"), AccessFs::ReadFile | AccessFs::WriteFile)?;
    rs = rule(rs, Path::new("/dev/urandom"), AccessFs::ReadFile.into())?;
    enforce(rs)?;

    #[allow(unused_mut)]
    let mut denied = vec![
        libc::SYS_socket,
        libc::SYS_connect,
        libc::SYS_bind,
        libc::SYS_listen,
        libc::SYS_sendmsg,
        libc::SYS_sendmmsg,
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_pidfd_getfd,
    ];
    // On x86_64 the x32 ABI repeats the calls under different numbers.
    #[cfg(target_arch = "x86_64")]
    {
        const X32: i64 = 0x4000_0000;
        let extras: Vec<i64> = [41, 42, 49, 50, 44, 518, 538, 425, 426, 427, 521, 539, 540, 438]
            .iter()
            .map(|n| X32 | n)
            .collect();
        denied.extend(extras);
    }
    let mut rules: BTreeMap<i64, Vec<SeccompRule>> =
        denied.into_iter().map(|n| (n, Vec::new())).collect();
    // sendto only on an accepted connection: with a destination address it is denied.
    let with_destination = SeccompCondition::new(4, SeccompCmpArgLen::Qword, SeccompCmpOp::Ne, 0)
        .and_then(|c| SeccompRule::new(vec![c]))
        .map_err(txt)?;
    rules.insert(libc::SYS_sendto, vec![with_destination]);
    filter(rules, SeccompAction::Allow, SeccompAction::Errno(libc::EPERM as u32))
}

/// Reader: reads only the inbox and makes only the listed calls. Any other call kills the process.
pub fn reader(inbox: &Path) -> Result<(), String> {
    no_dumps()?;
    // SAFETY: no invalid pointers; closes inherited descriptors and limits resources.
    unsafe {
        libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32);
        for (r, v) in [
            (libc::RLIMIT_CPU, 5),
            (libc::RLIMIT_AS, 512 << 20),
            (libc::RLIMIT_FSIZE, 0),
            (libc::RLIMIT_CORE, 0),
        ] {
            let l = libc::rlimit { rlim_cur: v, rlim_max: v };
            if libc::setrlimit(r, &l) != 0 {
                return Err("could not limit the reader resources".into());
            }
        }
    }
    let rs = rule(base()?, inbox, AccessFs::ReadFile | AccessFs::ReadDir)?;
    enforce(rs)?;
    let allowed = [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_openat,
        libc::SYS_close,
        libc::SYS_fstat,
        libc::SYS_newfstatat,
        libc::SYS_statx,
        libc::SYS_lseek,
        libc::SYS_mmap,
        libc::SYS_munmap,
        libc::SYS_mprotect,
        libc::SYS_mremap,
        libc::SYS_brk,
        libc::SYS_madvise,
        libc::SYS_futex,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_sigaltstack,
        libc::SYS_getrandom,
        libc::SYS_fcntl,
        libc::SYS_sched_yield,
        libc::SYS_restart_syscall,
    ];
    let rules = allowed.into_iter().map(|n| (n, Vec::new())).collect();
    filter(rules, SeccompAction::KillProcess, SeccompAction::Allow)
}
