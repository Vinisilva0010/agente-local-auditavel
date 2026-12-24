//! Limite executável: Landlock (arquivos) e seccomp (chamadas de sistema), impostos pelo kernel.
//! Se o kernel não aplicar tudo, devolve erro: o programa não roda "meio protegido".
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

/// ABI mínima: a 3 (kernel 6.2) controla também truncar arquivo.
const MINIMA: ABI = ABI::V3;

fn txt<E: std::fmt::Display>(e: E) -> String {
    format!("o kernel não aplicou o limite (precisa de Landlock ABI 3+ e seccomp): {e}")
}

fn regra(rs: RulesetCreated, caminho: &Path, acesso: landlock::BitFlags<AccessFs>) -> Result<RulesetCreated, String> {
    let fd = PathFd::new(caminho).map_err(txt)?;
    rs.add_rule(PathBeneath::new(fd, acesso)).map_err(txt)
}

fn base() -> Result<RulesetCreated, String> {
    Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(MINIMA))
        .map_err(txt)?
        .create()
        .map_err(txt)
}

fn aplicar(rs: RulesetCreated) -> Result<(), String> {
    let s = rs.restrict_self().map_err(txt)?;
    if s.ruleset != RulesetStatus::FullyEnforced {
        return Err(txt("aplicação parcial"));
    }
    Ok(())
}

fn filtro(
    regras: BTreeMap<i64, Vec<SeccompRule>>,
    fora_da_lista: SeccompAction,
    na_lista: SeccompAction,
) -> Result<(), String> {
    let arq = std::env::consts::ARCH.try_into().map_err(txt)?;
    let f = SeccompFilter::new(regras, fora_da_lista, na_lista, arq).map_err(txt)?;
    let bpf: BpfProgram = f.try_into().map_err(txt)?;
    seccompiler::apply_filter(&bpf).map_err(txt)
}

/// Memória com documento ou chave não pode virar core dump fora da pasta.
/// RLIMIT_CORE não basta quando o core_pattern é um pipe.
pub fn sem_despejo() -> Result<(), String> {
    // SAFETY: prctl só com argumentos inteiros.
    if unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) } != 0 {
        return Err("não consegui impedir despejo de memória".into());
    }
    Ok(())
}

/// Servidor: lê a entrada, escreve só no estado, não abre nenhuma conexão nova.
/// Chamar com o listener já aberto e antes de criar threads.
pub fn servidor(entrada: &Path, estado: &Path, programa: &Path) -> Result<(), String> {
    let leitura = AccessFs::from_read(MINIMA);
    let mut rs = base()?;
    rs = regra(rs, entrada, AccessFs::ReadFile | AccessFs::ReadDir)?;
    rs = regra(rs, estado, AccessFs::from_all(MINIMA))?;
    rs = regra(rs, programa, AccessFs::ReadFile | AccessFs::Execute)?;
    // Bibliotecas do sistema, para conseguir iniciar o processo leitor.
    for p in ["/usr", "/lib", "/lib64"] {
        if Path::new(p).exists() {
            rs = regra(rs, Path::new(p), leitura)?;
        }
    }
    if Path::new("/etc/ld.so.cache").exists() {
        rs = regra(rs, Path::new("/etc/ld.so.cache"), AccessFs::ReadFile.into())?;
    }
    rs = regra(rs, Path::new("/dev/null"), AccessFs::ReadFile | AccessFs::WriteFile)?;
    rs = regra(rs, Path::new("/dev/urandom"), AccessFs::ReadFile.into())?;
    aplicar(rs)?;

    #[allow(unused_mut)]
    let mut negadas = vec![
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
    // Em x86_64 a ABI x32 repete as chamadas com outro número.
    #[cfg(target_arch = "x86_64")]
    {
        const X32: i64 = 0x4000_0000;
        let extras: Vec<i64> = [41, 42, 49, 50, 44, 518, 538, 425, 426, 427, 521, 539, 540, 438]
            .iter()
            .map(|n| X32 | n)
            .collect();
        negadas.extend(extras);
    }
    let mut regras: BTreeMap<i64, Vec<SeccompRule>> =
        negadas.into_iter().map(|n| (n, Vec::new())).collect();
    // sendto só em conexão já aceita: com endereço de destino é negado.
    let com_destino = SeccompCondition::new(4, SeccompCmpArgLen::Qword, SeccompCmpOp::Ne, 0)
        .and_then(|c| SeccompRule::new(vec![c]))
        .map_err(txt)?;
    regras.insert(libc::SYS_sendto, vec![com_destino]);
    filtro(regras, SeccompAction::Allow, SeccompAction::Errno(libc::EPERM as u32))
}

/// Leitor: só lê a pasta de entrada e só faz as chamadas da lista. Qualquer outra mata o processo.
pub fn leitor(entrada: &Path) -> Result<(), String> {
    sem_despejo()?;
    // SAFETY: chamadas sem ponteiros inválidos; fecham descritores herdados e limitam recursos.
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
                return Err("não consegui limitar recursos do leitor".into());
            }
        }
    }
    let rs = regra(base()?, entrada, AccessFs::ReadFile | AccessFs::ReadDir)?;
    aplicar(rs)?;
    let permitidas = [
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
    let regras = permitidas.into_iter().map(|n| (n, Vec::new())).collect();
    filtro(regras, SeccompAction::KillProcess, SeccompAction::Allow)
}
